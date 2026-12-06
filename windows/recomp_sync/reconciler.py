"""Reconciler do PC — gatilhos 2 e 3 (o watcher cuida do gatilho 1).

Gatilho 2 — arquivo novo/alterado na pasta do save:
  Verifica a pasta do save a cada 5 s (tamanho + mtime, sem hash a
  cada poll). Se algo mudou, espera o arquivo parar de mudar
  (debounce de 5 s sem nenhuma alteração) e, SÓ com o jogo fechado,
  sincroniza pasta do jogo -> store.

Gatilho 3 — aparelhos se reconheceram na rede:
  Quando o celular descobre o PC (broadcast UDP) ou no tick
  periódico, reconcilia store <-> pasta do jogo, SÓ com o jogo
  fechado. É assim que o save que veio do celular chega à pasta do
  jogo ANTES de o usuário abrir o jogo — sem nenhum sync na abertura.

Desempenho (sem dependências novas — nada de watchdog):
- O tick periódico NÃO é fixo: quando nada muda, o intervalo dobra
  a cada reconciliação sem alterações (30 s -> 60 s -> 120 s -> 240 s,
  teto de 300 s); qualquer mudança, ou uma descoberta na rede, repõe
  os 30 s. O PC não precisa de verificar o store de 30 em 30 s para
  sempre quando o celular nem está em casa.
- O gatilho 2 (arquivo alterado) continua a ser uma varredura leve
  por tempo (fingerprint de tamanho+mtime a cada 5 s, SEM hash):
  eventos de ficheiro a sério exigiriam o watchdog (dependência nova)
  ou ReadDirectoryChangesW por ctypes (só Windows, frágil) — a
  varredura de stats é barata e chega: o sync em si só corre depois
  do debounce, com o jogo fechado. O watcher, por seu lado, já reage
  a eventos (transições parado->rodando / rodando->parado) em vez de
  agir a cada poll — ver watcher.py.
- Log: "nada a fazer" só se regista na primeira vez e quando muda de
  "houve sync" para "nada a fazer" — antes, cada tick periódico
  escrevia uma linha no Registro para sempre.

Regra de ouro: se o jogo estiver rodando, NÃO copia nada em nenhum
sentido. O reconcile é adiado para a próxima verificação.
"""
from __future__ import annotations

import fnmatch
import stat
import threading
import time
from pathlib import Path

from .sync_core import (
    apply_plan_local,
    dir_non_empty,
    plan_sync,
    prune_backups,
    scan_folder,
)


def _fingerprint(folder: Path, include: list[str] | None = None) -> dict[str, tuple[int, float]]:
    """{rel: (tamanho, mtime)} — barato, sem hash; basta para detectar mudança.

    Leveza (1.1): um só stat() por arquivo (antes eram dois:
    is_file() + stat()) e atalho quando include é ["*"] (o padrão de
    quase todos os jogos) — sem fnmatch por arquivo nesse caso.
    """
    out: dict[str, tuple[int, float]] = {}
    if not folder.is_dir():
        return out
    match_all = not include or include == ["*"]
    for p in sorted(folder.rglob("*")):
        try:
            st = p.stat()
        except OSError:
            continue
        if not stat.S_ISREG(st.st_mode):
            continue
        rel = p.relative_to(folder).as_posix()
        if not match_all and not any(
                fnmatch.fnmatch(rel, pat) or fnmatch.fnmatch(p.name, pat)
                for pat in include):
            continue
        out[rel] = (st.st_size, st.st_mtime)
    return out


class Reconciler(threading.Thread):
    def __init__(self, game_id: str, game_folder: Path, store_dir: Path,
                 backup_root: Path, game_is_running,
                 poll_s: float = 5.0, debounce_s: float = 5.0,
                 reconcile_s: float = 30.0, log=print,
                 include: list[str] | None = None,
                 on_event=None, initial_mode=None,
                 reconcile_max_s: float = 300.0):
        super().__init__(daemon=True, name=f"reconciler-{game_id}")
        self.game_id = game_id
        self.game_folder = Path(game_folder)
        self.store_dir = Path(store_dir)
        self.backup_root = Path(backup_root)
        self.game_is_running = game_is_running  # callable -> bool
        self.include = include
        self.poll_s = poll_s
        self.debounce_s = debounce_s
        self.reconcile_s = reconcile_s
        # Teto do intervalo adaptativo (ver docstring do módulo):
        # sem mudanças, o tick periódico espaça até este valor.
        self.reconcile_max_s = reconcile_max_s
        self.log = log
        # on_event(game_id, event, detail): "synced" {direction, changed} |
        # "deferred" {} (jogo aberto) | "sync_error" {message} |
        # "awaiting_initial" {} | "initial_done" {source}.
        self.on_event = on_event or (lambda *a: None)
        # initial_mode() -> (estado, origem) do sync inicial, ver
        # recomp_sync/initial.py. Sem ele, comporta-se como "done".
        self.initial_mode = initial_mode or (lambda: ("done", None))
        self._stop = threading.Event()
        self._trigger = threading.Event()  # gatilho 3: descoberta na rede
        self._last_fp = _fingerprint(self.game_folder, self.include)
        self._changed_since: float | None = None
        self._last_reconcile = time.time()  # o tick periódico conta a partir daqui
        # Desempenho: reconciliações sem alterações seguidas (para o
        # intervalo adaptativo) e se a última reconciliação teve
        # alterações (para só registar "nada a fazer" na mudança de
        # estado — ver _sync_both_ways).
        self._idle_reconciles = 0
        self._last_sync_had_changes: bool | None = None
        # Chave do último aviso "só uma vez" (ver _log_once).
        self._last_log_key: str | None = None

    def trigger_discovery(self) -> None:
        """Chamado quando o celular descobre o PC na rede (gatilho 3)."""
        self._trigger.set()
        # Uma descoberta é atividade: o tick periódico volta ao
        # intervalo base (a próxima reconciliação é já esta).
        self._idle_reconciles = 0

    def _reconcile_interval(self) -> float:
        """Intervalo atual do tick periódico: dobra a cada
        reconciliação sem alterações, até ao teto. Qualquer mudança
        (ou uma descoberta) repõe o intervalo base."""
        return min(self.reconcile_s * (2 ** self._idle_reconciles),
                   self.reconcile_max_s)

    def _log_once(self, key: str, msg: str) -> None:
        """Regista ``msg`` só quando ``key`` muda (ex.: o jogo abriu
        e o sync fica adiado: uma linha, não uma a cada poll de 5 s
        enquanto o jogo estiver aberto). A chave é limpa quando um
        sync real corre — ver _sync_both_ways / _sync_initial."""
        if self._last_log_key != key:
            self._last_log_key = key
            self.log(msg)

    def _sync_both_ways(self, why: str) -> None:
        """Reconcilia store <-> pasta do jogo. SÓ chamar com o jogo fechado."""
        if self.game_is_running():
            self._log_once("deferred-running",
                           f"[reconciler] jogo rodando — sync adiado ({why})")
            self.on_event(self.game_id, "deferred", {"why": why})
            return
        # Sync inicial: sem escolha, não se sincroniza nada. Com a
        # escolha feita, o sync é forçado na direção escolhida (nunca
        # pelo mtime) e só depois volta à regra normal.
        state, source = self.initial_mode()
        if state == "pending":
            self._log_once("deferred-initial",
                           "[reconciler] sync inicial por escolher — sem sync")
            self.on_event(self.game_id, "awaiting_initial", {})
            return
        if state == "awaiting":
            if source == "pc":
                self._sync_initial("pc", why)
            elif source == "android":
                if dir_non_empty(self.store_dir):
                    self._sync_initial("android", why)
                else:
                    self._log_once(
                        "deferred-initial-android",
                        "[reconciler] sync inicial à espera do "
                        "celular enviar o save — sem sync")
                    self.on_event(self.game_id, "awaiting_initial", {})
            return
        self._last_log_key = None  # um sync real limpa o "só uma vez"
        plan = plan_sync(scan_folder(self.game_folder, self.include),
                         scan_folder(self.store_dir, self.include))
        # local = pasta do jogo (PC); remote = store (veio do celular).
        # "pull" = Celular mais recente; "push" = PC mais recente.
        pulls = sum(1 for a in plan.actions if a.direction == "pull")
        pushes = sum(1 for a in plan.actions if a.direction == "push")
        changed = apply_plan_local(plan, self.game_folder, self.store_dir,
                                   self.backup_root, self.game_id, log=self.log,
                                   include=self.include)
        # Desempenho: sem alterações, o intervalo do tick periódico
        # dobra (até ao teto); com alterações, repõe o intervalo base.
        # E "nada a fazer" só se regista na primeira vez e na mudança
        # de estado (de "houve sync" para "nada a fazer") — sem isto,
        # cada tick periódico escrevia uma linha no Registro.
        had_changes = bool(changed)
        if had_changes:
            self.log(f"[reconciler] sincronizado ({why}): {len(changed)} arquivo(s)")
            self._idle_reconciles = 0
        else:
            if self._last_sync_had_changes is not False:
                self.log(f"[reconciler] nada a fazer ({why})")
            self._idle_reconciles += 1
        self._last_sync_had_changes = had_changes
        prune_backups(self.backup_root, self.game_id, keep=20)
        if not plan.actions:
            direction = "iguais"
        elif pulls and not pushes:
            direction = "Celular"
        elif pushes and not pulls:
            direction = "PC"
        else:
            direction = "ambos"
        self.on_event(self.game_id, "synced",
                      {"direction": direction, "changed": len(changed),
                       "why": why})
        self._last_fp = _fingerprint(self.game_folder, self.include)
        self._changed_since = None
        self._last_reconcile = time.time()

    def _sync_initial(self, source: str, why: str) -> None:
        """Sync inicial forçado na direção escolhida, com backup do
        lado substituído. Depois marca o sync inicial como feito."""
        from .sync_core import force_copy_folder
        self._last_log_key = None  # um sync real limpa o "só uma vez"
        if source == "pc":
            self.log(f"[reconciler] sync inicial (origem: PC) — PC -> store ({why})")
            changed = force_copy_folder(
                self.game_folder, self.store_dir, self.backup_root,
                self.game_id, include=self.include, log=self.log)
            direction = "PC"
        else:
            self.log(f"[reconciler] sync inicial (origem: celular) — store -> PC ({why})")
            changed = force_copy_folder(
                self.store_dir, self.game_folder, self.backup_root,
                self.game_id, include=self.include, log=self.log)
            direction = "Celular"
        prune_backups(self.backup_root, self.game_id, keep=20)
        self.on_event(self.game_id, "initial_done", {"source": source})
        self.on_event(self.game_id, "synced",
                      {"direction": direction, "changed": len(changed),
                       "why": "sync inicial"})
        self._last_fp = _fingerprint(self.game_folder, self.include)
        self._changed_since = None
        self._last_reconcile = time.time()

    def poll_once(self) -> None:
        now = time.time()
        # Gatilho 3: descoberta na rede (ou tick periódico, com
        # intervalo adaptativo — ver _reconcile_interval).
        was_discovery = self._trigger.is_set()
        if was_discovery or now - self._last_reconcile >= self._reconcile_interval():
            self._trigger.clear()
            self._sync_both_ways(
                "dispositivo descoberto na rede" if was_discovery
                else "verificação periódica")
            return
        # Gatilho 2: arquivo novo/alterado na pasta do save.
        fp = _fingerprint(self.game_folder, self.include)
        if fp != self._last_fp:
            if self._changed_since is None:
                self.log("[reconciler] mudança na pasta do save — a aguardar estabilizar")
                self._changed_since = now
            self._last_fp = fp
            return
        if self._changed_since is not None and now - self._changed_since >= self.debounce_s:
            self.log("[reconciler] pasta do save estável — a sincronizar")
            self._sync_both_ways("arquivo novo/alterado no save")

    def run(self):
        self.log("[reconciler] ativo: vigia pasta do save + reconcilia com o store")
        while not self._stop.is_set():
            try:
                self.poll_once()
            except Exception as exc:
                self.log(f"[reconciler] erro: {exc}")
                self.on_event(self.game_id, "sync_error", {"message": str(exc)})
            self._stop.wait(self.poll_s)

    def stop(self):
        self._stop.set()

"""Reconciler do PC — gatilhos 2 e 3 (o watcher cuida do gatilho 1).

Gatilho 2 — arquivo novo/alterado na pasta do save:
  Verifica a pasta do save a cada 5 s (tamanho + mtime, sem hash a
  cada poll). Se algo mudou, espera o arquivo parar de mudar
  (debounce de 5 s sem nenhuma alteração) e, SÓ com o jogo fechado,
  sincroniza pasta do jogo -> store.

Gatilho 3 — aparelhos se reconheceram na rede:
  Quando o celular descobre o PC (broadcast UDP) ou a cada 30 s,
  reconcilia store <-> pasta do jogo, SÓ com o jogo fechado. É assim
  que o save que veio do celular chega à pasta do jogo ANTES de o
  usuário abrir o jogo — sem nenhum sync na abertura.

Regra de ouro: se o jogo estiver rodando, NÃO copia nada em nenhum
sentido. O reconcile é adiado para a próxima verificação.
"""
from __future__ import annotations

import fnmatch
import threading
import time
from pathlib import Path

from .sync_core import apply_plan_local, plan_sync, prune_backups, scan_folder


def _fingerprint(folder: Path, include: list[str] | None = None) -> dict[str, tuple[int, float]]:
    """{rel: (tamanho, mtime)} — barato, sem hash; basta para detectar mudança."""
    out: dict[str, tuple[int, float]] = {}
    if not folder.is_dir():
        return out
    for p in sorted(folder.rglob("*")):
        if p.is_file():
            rel = p.relative_to(folder).as_posix()
            if include and not any(
                    fnmatch.fnmatch(rel, pat) or fnmatch.fnmatch(p.name, pat)
                    for pat in include):
                continue
            st = p.stat()
            out[rel] = (st.st_size, st.st_mtime)
    return out


class Reconciler(threading.Thread):
    def __init__(self, game_id: str, game_folder: Path, store_dir: Path,
                 backup_root: Path, game_is_running,
                 poll_s: float = 5.0, debounce_s: float = 5.0,
                 reconcile_s: float = 30.0, log=print,
                 include: list[str] | None = None,
                 on_event=None, initial_mode=None):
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

    def trigger_discovery(self) -> None:
        """Chamado quando o celular descobre o PC na rede (gatilho 3)."""
        self._trigger.set()

    def _sync_both_ways(self, why: str) -> None:
        """Reconcilia store <-> pasta do jogo. SÓ chamar com o jogo fechado."""
        if self.game_is_running():
            self.log(f"[reconciler] jogo rodando — sync adiado ({why})")
            self.on_event(self.game_id, "deferred", {"why": why})
            return
        # Sync inicial: sem escolha, não se sincroniza nada. Com a
        # escolha feita, o sync é forçado na direção escolhida (nunca
        # pelo mtime) e só depois volta à regra normal.
        state, source = self.initial_mode()
        if state == "pending":
            self.log("[reconciler] sync inicial por escolher — sem sync")
            self.on_event(self.game_id, "awaiting_initial", {})
            return
        if state == "awaiting":
            if source == "pc":
                self._sync_initial("pc", why)
            elif source == "android":
                if any(self.store_dir.rglob("*")):
                    self._sync_initial("android", why)
                else:
                    self.log("[reconciler] sync inicial à espera do "
                             "celular enviar o save — sem sync")
                    self.on_event(self.game_id, "awaiting_initial", {})
            return
        plan = plan_sync(scan_folder(self.game_folder, self.include),
                         scan_folder(self.store_dir, self.include))
        # local = pasta do jogo (PC); remote = store (veio do celular).
        # "pull" = Celular mais recente; "push" = PC mais recente.
        pulls = sum(1 for a in plan.actions if a.direction == "pull")
        pushes = sum(1 for a in plan.actions if a.direction == "push")
        changed = apply_plan_local(plan, self.game_folder, self.store_dir,
                                   self.backup_root, self.game_id, log=self.log,
                                   include=self.include)
        if changed:
            self.log(f"[reconciler] sincronizado ({why}): {len(changed)} arquivo(s)")
        else:
            self.log(f"[reconciler] nada a fazer ({why})")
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
        # Gatilho 3: descoberta na rede (ou tick de 30 s).
        was_discovery = self._trigger.is_set()
        if was_discovery or now - self._last_reconcile >= self.reconcile_s:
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

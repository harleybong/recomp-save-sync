"""Watcher do jogo no PC — sync SÓ quando o jogo FECHA.

Regra de ouro (correção do Harley, 2026-12-05): NUNCA sincronizar
enquanto o jogo estiver aberto/rodando. Por isso este watcher:
  parado -> rodando  = jogo ABRIU: NÃO faz nada (só registra).
                        O save certo já está na pasta, porque a última
                        sincronização aconteceu no fecho anterior ou
                        quando os aparelhos se encontraram na rede.
  rodando -> parado  = jogo FECHOU: copia pasta do jogo -> store
                        (se a pasta do jogo for mais recente).
                        Antes, espera 2 s: o jogo pode ainda estar
                        escrevendo o save.
  Em ambos os casos, backup antes de sobrescrever (sync_core).

A sincronização no outro sentido (store -> pasta do jogo, com o save
que veio do celular) é feita pelo reconciler, em segundo plano e SÓ
com o jogo fechado — ver reconciler.py. O watcher nunca copia nada
enquanto o jogo está rodando.

Detecção de processo:
  - Windows: `tasklist` (sem dependências) ou psutil, se instalado.
  - Linux/macOS (para testar nesta VM): leitura de /proc ou `pgrep`.

Desempenho: o poll de 2 s só lê a tabela de processos (psutil, sem
janela; tasklist só como fallback, sempre com CREATE_NO_WINDOW) e
só AGE nas transições (abriu/fechou) — nunca a cada poll. Não há
varredura de ficheiros aqui: quem vigia a pasta do save é o
reconciler (fingerprint leve de tamanho+mtime a cada 5 s, sem hash
— ver reconciler.py). Eventos de ficheiro a sério exigiriam o
watchdog (dependência nova) ou ReadDirectoryChangesW por ctypes
(só Windows, frágil); a varredura de stats é barata e chega.
"""
from __future__ import annotations

import subprocess
import sys
import threading
import time
from pathlib import Path

from .sync_core import apply_plan_local, plan_sync, prune_backups, scan_folder


def is_process_running(names: list[str]) -> bool:
    wanted = {n.lower() for n in names}
    if sys.platform.startswith("win"):
        # Primeiro psutil (sem janela nenhuma) — é instalado pelo
        # build-installer junto com o PyInstaller. Só usa tasklist
        # como fallback, e sempre com CREATE_NO_WINDOW: sem essa flag
        # o Windows abre (e pisca) uma janela de cmd a cada poll
        # (2 s), que era o bug relatado pelo Harley em 2026-12-05.
        try:
            import psutil  # type: ignore
            for p in psutil.process_iter(["name"]):
                if (p.info.get("name") or "").lower() in wanted:
                    return True
            return False
        except ImportError:
            pass
        except Exception:
            pass
        try:
            kwargs: dict = {}
            if hasattr(subprocess, "CREATE_NO_WINDOW"):
                kwargs["creationflags"] = subprocess.CREATE_NO_WINDOW
            out = subprocess.run(
                ["tasklist", "/FO", "CSV", "/NH"], capture_output=True,
                text=True, timeout=10, **kwargs).stdout.lower()
            return any(n in out for n in wanted)
        except (subprocess.SubprocessError, OSError):
            return False
    # Linux / macOS: psutil se houver, senão /proc.
    try:
        import psutil  # type: ignore
        for p in psutil.process_iter(["name"]):
            if (p.info.get("name") or "").lower() in wanted:
                return True
        return False
    except ImportError:
        pass
    try:
        for proc in Path("/proc").iterdir():
            if not proc.name.isdigit():
                continue
            try:
                cmd = (proc / "cmdline").read_bytes().decode(
                    "utf-8", "ignore").lower()
                if any(n in cmd for n in wanted):
                    return True
            except OSError:
                continue
    except OSError:
        pass
    return False


class GameWatcher(threading.Thread):
    def __init__(self, game_id: str, game_folder: Path, store_dir: Path,
                 backup_root: Path, process_names: list[str],
                 poll_s: float = 2.0, log=print,
                 include: list[str] | None = None,
                 on_event=None, initial_mode=None):
        super().__init__(daemon=True, name=f"watcher-{game_id}")
        self.game_id = game_id
        self.game_folder = Path(game_folder)      # pasta do save no PC
        self.store_dir = Path(store_dir)          # store/<game_id>/
        self.backup_root = Path(backup_root)
        self.process_names = process_names
        self.include = include
        self.poll_s = poll_s
        self.log = log
        # on_event(game_id, event, detail): "game_opened" | "game_closed" |
        # "synced" {direction: PC|Celular|ambos|iguais, changed: int} |
        # "sync_error" {message} | "awaiting_initial" {} |
        # "initial_done" {source}. A UI usa isto para o estado do cartão.
        self.on_event = on_event or (lambda *a: None)
        # initial_mode() -> (estado, origem) do sync inicial, ver
        # recomp_sync/initial.py. Sem ele, comporta-se como "done".
        self.initial_mode = initial_mode or (lambda: ("done", None))
        self._stop = threading.Event()
        self.running = False  # estado atual conhecido do jogo

    def sync_game_to_store(self, why: str) -> None:
        self._sync(self.game_folder, self.store_dir, why, "jogo -> store")

    def sync_store_to_game(self, why: str) -> None:
        self._sync(self.store_dir, self.game_folder, why, "store -> jogo")

    def _sync(self, src: Path, dst: Path, why: str, label: str) -> None:
        self.log(f"[sync] {label} ({why})")
        plan = plan_sync(scan_folder(dst, self.include),
                         scan_folder(src, self.include))
        # plan_sync(local=dst, remote=src): "pull" = src -> dst.
        pulls = sum(1 for a in plan.actions if a.direction == "pull")
        pushes = sum(1 for a in plan.actions if a.direction == "push")
        changed = apply_plan_local(plan, dst, src, self.backup_root,
                                   self.game_id, log=self.log,
                                   include=self.include)
        if not changed:
            self.log("[sync] nada a fazer (saves iguais)")
        prune_backups(self.backup_root, self.game_id, keep=20)
        # Qual lado tinha o save mais recente (para a UI mostrar).
        if not plan.actions:
            direction = "iguais"
        elif pulls and not pushes:
            direction = "PC" if src == self.game_folder else "Celular"
        elif pushes and not pulls:
            direction = "Celular" if src == self.game_folder else "PC"
        else:
            direction = "ambos"
        self.on_event(self.game_id, "synced",
                      {"direction": direction, "changed": len(changed),
                       "why": why})

    def game_is_running(self) -> bool:
        """Estado atual conhecido (atualizado a cada poll)."""
        return self.running

    def poll_once(self) -> str | None:
        """Uma iteração. Devolve "started" / "stopped" / "awaiting" / None."""
        now = is_process_running(self.process_names)
        if now and not self.running:
            self.running = True
            # Gatilho CORRETO: ao ABRIR não se sincroniza nada. O save
            # certo já tem de estar na pasta (veio no fecho anterior
            # ou na descoberta na rede, via reconciler).
            self.log("[watcher] jogo ABRIU — sem sync (só sincroniza ao fechar)")
            self.on_event(self.game_id, "game_opened", {})
            return "started"
        if not now and self.running:
            self.running = False
            self.log("[watcher] jogo FECHOU — a enviar save")
            self.on_event(self.game_id, "game_closed", {})
            # Pequena espera: o jogo pode ainda estar a escrever o save.
            time.sleep(2)
            # Sync inicial: sem escolha, não se sincroniza nada — o
            # primeiro sync não pode decidir sozinho pelo mtime. Se a
            # origem escolhida for o celular, o PC também não empurra
            # o seu save para o store (seria sobrescrever o save que
            # vem do celular). Se a origem for o PC, o fecho executa
            # o sync inicial forçado (PC -> store, com backup).
            state, source = self.initial_mode()
            if state == "pending":
                self.log("[watcher] sync inicial por escolher — sem sync")
                self.on_event(self.game_id, "awaiting_initial", {})
                return "awaiting"
            if state == "awaiting" and source == "android":
                self.log("[watcher] sync inicial à espera do celular — sem sync")
                self.on_event(self.game_id, "awaiting_initial", {})
                return "awaiting"
            if state == "awaiting" and source == "pc":
                self._sync_initial_pc()
                return "stopped"
            self.sync_game_to_store("jogo fechou")
            return "stopped"
        return None

    def _sync_initial_pc(self) -> None:
        """Sync inicial forçado com origem no PC: PC -> store, com
        backup do store primeiro (o save que lá estiver, se houver,
        fica guardado). Depois marca o sync inicial como feito."""
        from .sync_core import force_copy_folder, prune_backups
        self.log("[sync] sync inicial (origem: PC) — PC -> store")
        changed = force_copy_folder(
            self.game_folder, self.store_dir, self.backup_root,
            self.game_id, include=self.include, log=self.log)
        prune_backups(self.backup_root, self.game_id, keep=20)
        self.on_event(self.game_id, "initial_done", {"source": "pc"})
        self.on_event(self.game_id, "synced",
                      {"direction": "PC", "changed": len(changed),
                       "why": "sync inicial"})

    def run(self):
        self.log(f"[watcher] a vigiar {self.process_names}")
        while not self._stop.is_set():
            try:
                self.poll_once()
            except Exception as exc:  # nunca matar o watcher por um sync
                self.log(f"[watcher] erro: {exc}")
                self.on_event(self.game_id, "sync_error", {"message": str(exc)})
            self._stop.wait(self.poll_s)

    def stop(self):
        self._stop.set()

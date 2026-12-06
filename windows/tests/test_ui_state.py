"""Testes da UI limpa: estado por jogo, direção do sync e backups.

A UI mostra por cartão: estado, último sync e qual lado está mais
recente — estes dados vêm dos eventos do watcher/reconciler
(`on_event`) e das funções de backup do sync_core.
Corre com: python -m pytest tests/ -v
"""
import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from recomp_sync import watcher as watcher_mod  # noqa: E402
from recomp_sync.reconciler import Reconciler  # noqa: E402
from recomp_sync.sync_core import (  # noqa: E402
    backup_folder, list_backups, restore_backup)
from recomp_sync.watcher import GameWatcher  # noqa: E402


def _write(folder: Path, rel: str, content: str):
    p = folder / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(content, encoding="utf-8")
    return p


def _mk(tmp: Path):
    game, store, bk = tmp / "game", tmp / "store", tmp / "bk"
    game.mkdir()
    store.mkdir()
    return game, store, bk


def test_watcher_emite_direcao_pc_ao_fechar(tmp_path):
    """Ao fechar com o save do PC mais recente, o evento diz direção PC."""
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "do-pc-novo")
    events = []
    gw = GameWatcher("windwaker-hd", game, store, bk, ["Wind Waker HD.exe"],
                     log=lambda *_: None,
                     on_event=lambda gid, ev, d: events.append((ev, d)))
    gw.running = True
    watcher_mod.is_process_running = lambda names: False
    assert gw.poll_once() == "stopped"
    synced = [d for ev, d in events if ev == "synced"]
    assert synced and synced[0]["direction"] == "PC"
    assert synced[0]["changed"] == 1


def test_reconciler_emite_direcao_celular_na_descoberta(tmp_path):
    """Na descoberta, com o save do celular mais recente, direção Celular."""
    game, store, bk = _mk(tmp_path)
    now = time.time()
    _write(game, "cking.sav", "do-pc-antigo")
    os.utime(game / "cking.sav", (now - 100, now - 100))
    _write(store, "cking.sav", "do-celular-mais-recente")
    os.utime(store / "cking.sav", (now, now))
    events = []
    r = Reconciler("windwaker-hd", game, store, bk,
                   game_is_running=lambda: False,
                   debounce_s=0, reconcile_s=10 ** 9, log=lambda *_: None,
                   on_event=lambda gid, ev, d: events.append((ev, d)))
    r.trigger_discovery()
    r.poll_once()
    synced = [d for ev, d in events if ev == "synced"]
    assert synced and synced[0]["direction"] == "Celular"


def test_list_backups_mais_recente_primeiro(tmp_path):
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "v1")
    backup_folder(game, bk, "windwaker-hd")
    time.sleep(1.1)
    _write(game, "cking.sav", "v2")
    backup_folder(game, bk, "windwaker-hd")
    items = list_backups(bk, "windwaker-hd")
    assert len(items) == 2
    assert items[0]["files"] == 1
    assert items[0]["date"] is not None
    assert items[0]["date"] >= items[1]["date"]


def test_restore_backup_guarda_o_atual_antes(tmp_path):
    """Restaurar não destrói nada: o save atual vai para backup primeiro."""
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "atual")
    bdir = backup_folder(game, bk, "windwaker-hd")
    _write(game, "cking.sav", "depois-do-backup")
    restored = restore_backup(bdir, game, bk, "windwaker-hd")
    assert restored == ["cking.sav"]
    assert (game / "cking.sav").read_text() == "atual"
    # O save "depois-do-backup" ficou guardado num backup novo.
    items = list_backups(bk, "windwaker-hd")
    assert len(items) == 2


def test_app_estado_do_jogo_muda_com_eventos(tmp_path):
    """O estado que os cartões mostram reage aos eventos do motor."""
    import app as app_mod
    cfg = tmp_path / "config.json"
    a = app_mod.App(config_path=cfg)
    a.on_game_event("windwaker-hd", "game_opened", {})
    assert a.game_state["windwaker-hd"]["status"] == "open"
    a.on_game_event("windwaker-hd", "game_closed", {})
    assert a.game_state["windwaker-hd"]["status"] == "syncing"
    a.on_game_event("windwaker-hd", "synced",
                    {"direction": "PC", "changed": 2})
    st = a.game_state["windwaker-hd"]
    assert st["status"] == "synced"
    assert st["direction"] == "PC"
    assert st["last_sync"] is not None
    a.on_game_event("windwaker-hd", "sync_error", {"message": "falha de rede"})
    assert a.game_state["windwaker-hd"]["status"] == "error"

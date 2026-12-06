"""Testes do sync inicial — escolha da origem do primeiro sync.

Regras (pedido do Harley, 2026-12-05):
- Sem escolha, os gatilhos automáticos NÃO sincronizam o jogo.
- Escolher PC copia o PC -> store (forçado); escolher celular copia
  o store -> PC (forçado, quando o save já lá estiver).
- O lado não escolhido leva backup com timestamp antes de ser
  substituído — nada se perde.
- Depois do sync inicial feito, volta a regra normal (mtime vence).
Corre com: python -m pytest tests/ -v
"""
import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from recomp_sync import initial as initial_mod  # noqa: E402
from recomp_sync import watcher as watcher_mod  # noqa: E402
from recomp_sync.initial import (  # noqa: E402
    STATE_AWAITING,
    STATE_DONE,
    STATE_PENDING,
    delete_marker,
    read_marker,
    status,
    write_marker,
)
from recomp_sync.reconciler import Reconciler  # noqa: E402
from recomp_sync.sync_core import backup_folder, force_copy_folder, list_backups  # noqa: E402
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


# -- estado do sync inicial --------------------------------------------

def test_sem_escolha_nem_marcador_e_pending():
    assert status({}, None) == (STATE_PENDING, None)
    assert status({"game_id": "x"}, None) == (STATE_PENDING, None)


def test_escolha_guardada_e_awaiting():
    assert status({"initial_source": "pc"}, None) == (STATE_AWAITING, "pc")
    assert status({}, {"done": False, "source": "android"}) == (
        STATE_AWAITING, "android")


def test_sync_inicial_feito_e_done():
    assert status({"initial_done": True, "initial_source": "pc"}, None) == (
        STATE_DONE, "pc")
    assert status({}, {"done": True, "source": "android"}) == (
        STATE_DONE, "android")


def test_jogo_que_ja_sincronizou_e_done_por_migracao():
    """Jogos antigos (com last_sync) nunca pedem o sync inicial."""
    assert status({"last_sync": "2026-12-05T10:00:00"}, None)[0] == STATE_DONE


def test_marcador_roundtrip(tmp_path):
    write_marker(tmp_path, "windwaker-hd", False, "pc")
    assert read_marker(tmp_path, "windwaker-hd") == {
        "done": False, "source": "pc"}
    write_marker(tmp_path, "windwaker-hd", True, "pc")
    assert read_marker(tmp_path, "windwaker-hd")["done"] is True
    delete_marker(tmp_path, "windwaker-hd")
    assert read_marker(tmp_path, "windwaker-hd") is None


# -- cópia forçada com backup ------------------------------------------

def test_force_copy_pc_para_store_com_backup_do_store(tmp_path):
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "save-do-pc")
    _write(store, "cking.sav", "save-antigo-do-store")
    changed = force_copy_folder(game, store, bk, "windwaker-hd",
                                log=lambda *_: None)
    assert changed == ["cking.sav"]
    assert (store / "cking.sav").read_text() == "save-do-pc"
    # O lado substituído (store) ficou em backup.
    assert list((bk / "windwaker-hd").rglob("cking.sav"))
    assert (list((bk / "windwaker-hd").rglob("cking.sav"))[0]
            .read_text() == "save-antigo-do-store")


def test_force_copy_origem_vazia_nao_copia_nada(tmp_path):
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "save-do-pc")
    assert force_copy_folder(store, game, bk, "windwaker-hd",
                             log=lambda *_: None) == []
    assert (game / "cking.sav").read_text() == "save-do-pc"


# -- gatilhos respeitam a escolha --------------------------------------

def test_fechar_o_jogo_sem_escolha_nao_sincroniza(tmp_path):
    """Gatilho 1 bloqueado: sem escolha do sync inicial, nada é copiado."""
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "do-pc")
    _write(store, "cking.sav", "do-celular")
    events = []
    gw = GameWatcher("windwaker-hd", game, store, bk, ["Wind Waker HD.exe"],
                     log=lambda *_: None,
                     on_event=lambda gid, ev, d: events.append(ev),
                     initial_mode=lambda: (STATE_PENDING, None))
    gw.running = True
    watcher_mod.is_process_running = lambda names: False
    assert gw.poll_once() == "awaiting"
    assert (store / "cking.sav").read_text() == "do-celular"
    assert "awaiting_initial" in events


def test_fechar_o_jogo_com_origem_pc_faz_sync_inicial(tmp_path):
    """Gatilho 1 com origem PC: o fecho executa o sync inicial forçado."""
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "do-pc-novo")
    _write(store, "cking.sav", "do-celular-antigo")
    events = []
    gw = GameWatcher("windwaker-hd", game, store, bk, ["Wind Waker HD.exe"],
                     log=lambda *_: None,
                     on_event=lambda gid, ev, d: events.append(ev),
                     initial_mode=lambda: (STATE_AWAITING, "pc"))
    gw.running = True
    watcher_mod.is_process_running = lambda names: False
    assert gw.poll_once() == "stopped"
    assert (store / "cking.sav").read_text() == "do-pc-novo"
    assert "initial_done" in events
    # Backup do store antigo existe.
    assert list((bk / "windwaker-hd").rglob("cking.sav"))


def test_fechar_o_jogo_com_origem_celular_nao_empurra_pc(tmp_path):
    """Origem celular: o fecho no PC NÃO pode empurrar o save do PC."""
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "do-pc")
    _write(store, "cking.sav", "do-celular")
    gw = GameWatcher("windwaker-hd", game, store, bk, ["Wind Waker HD.exe"],
                     log=lambda *_: None,
                     initial_mode=lambda: (STATE_AWAITING, "android"))
    gw.running = True
    watcher_mod.is_process_running = lambda names: False
    assert gw.poll_once() == "awaiting"
    assert (store / "cking.sav").read_text() == "do-celular"


def test_reconciler_sem_escolha_nao_sincroniza(tmp_path):
    """Gatilhos 2/3 bloqueados sem escolha."""
    game, store, bk = _mk(tmp_path)
    now = time.time()
    _write(game, "cking.sav", "do-pc-antigo")
    os.utime(game / "cking.sav", (now - 100, now - 100))
    _write(store, "cking.sav", "do-celular-mais-recente")
    os.utime(store / "cking.sav", (now, now))
    r = Reconciler("windwaker-hd", game, store, bk,
                   game_is_running=lambda: False,
                   debounce_s=0, reconcile_s=10 ** 9, log=lambda *_: None,
                   initial_mode=lambda: (STATE_PENDING, None))
    r.trigger_discovery()
    r.poll_once()
    assert (game / "cking.sav").read_text() == "do-pc-antigo"


def test_reconciler_origem_celular_puxa_store_para_pc(tmp_path):
    """Origem celular: na descoberta, o store (celular) vai para o PC,
    com backup do save do PC primeiro."""
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "do-pc-antigo")
    _write(store, "cking.sav", "do-celular")
    events = []
    r = Reconciler("windwaker-hd", game, store, bk,
                   game_is_running=lambda: False,
                   debounce_s=0, reconcile_s=10 ** 9, log=lambda *_: None,
                   on_event=lambda gid, ev, d: events.append(ev),
                   initial_mode=lambda: (STATE_AWAITING, "android"))
    r.trigger_discovery()
    r.poll_once()
    assert (game / "cking.sav").read_text() == "do-celular"
    assert "initial_done" in events
    backups = list((bk / "windwaker-hd").rglob("cking.sav"))
    assert backups and backups[0].read_text() == "do-pc-antigo"


def test_reconciler_origem_celular_sem_save_no_store_espera(tmp_path):
    """Origem celular mas o celular ainda não enviou nada: espera."""
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "do-pc")
    events = []
    r = Reconciler("windwaker-hd", game, store, bk,
                   game_is_running=lambda: False,
                   debounce_s=0, reconcile_s=10 ** 9, log=lambda *_: None,
                   on_event=lambda gid, ev, d: events.append(ev),
                   initial_mode=lambda: (STATE_AWAITING, "android"))
    r.trigger_discovery()
    r.poll_once()
    assert (game / "cking.sav").read_text() == "do-pc"
    assert "initial_done" not in events
    assert "awaiting_initial" in events


def test_depois_do_sync_inicial_volta_a_regra_normal(tmp_path):
    """Com o sync inicial feito, o reconciler volta ao mtime vence."""
    game, store, bk = _mk(tmp_path)
    now = time.time()
    _write(game, "cking.sav", "do-pc-antigo")
    os.utime(game / "cking.sav", (now - 100, now - 100))
    _write(store, "cking.sav", "do-celular-mais-recente")
    os.utime(store / "cking.sav", (now, now))
    r = Reconciler("windwaker-hd", game, store, bk,
                   game_is_running=lambda: False,
                   debounce_s=0, reconcile_s=10 ** 9, log=lambda *_: None,
                   initial_mode=lambda: (STATE_DONE, "pc"))
    r.trigger_discovery()
    r.poll_once()
    assert (game / "cking.sav").read_text() == "do-celular-mais-recente"


# -- nível App: escolher / recusar / refazer ---------------------------

def _app_with_game(tmp: Path):
    """App com o Wind Waker configurado numa pasta temporária.

    O save do Wind Waker fica em <pasta do jogo>/data/save/user —
    por isso os testes escrevem aí, não direto na pasta do jogo.
    """
    import json
    from app import App
    game = tmp / "game"
    (game / "data" / "save" / "user").mkdir(parents=True)
    cfg = {
        "games": [{"game_id": "windwaker-hd", "enabled": True,
                   "game_folder": str(game)}],
        "custom_games": [],
        "port": 8765,
        "token": "teste",
        "store_root": str(tmp / "store"),
        "backup_root": str(tmp / "bk"),
        "theme": "light",
    }
    (tmp / "config.json").write_text(json.dumps(cfg), encoding="utf-8")
    app = App(config_path=tmp / "config.json")
    return app, game


def test_app_sync_now_sem_escolha_recusa(tmp_path, monkeypatch):
    app, game = _app_with_game(tmp_path)
    _write(game / "data" / "save" / "user", "cking.sav", "do-pc")
    monkeypatch.setattr(watcher_mod, "is_process_running", lambda names: False)
    import app as app_mod
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    app.sync_now("windwaker-hd")
    assert app.initial_status("windwaker-hd")[0] == STATE_PENDING
    assert not (tmp_path / "store" / "windwaker-hd" / "cking.sav").exists()


def test_app_escolher_pc_faz_sync_inicial_e_marca_done(tmp_path, monkeypatch):
    app, game = _app_with_game(tmp_path)
    _write(game / "data" / "save" / "user", "cking.sav", "do-pc")
    import app as app_mod
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    assert app.choose_initial_sync("windwaker-hd", "pc") is True
    assert (tmp_path / "store" / "windwaker-hd" / "cking.sav").read_text() == "do-pc"
    assert app.initial_status("windwaker-hd") == (STATE_DONE, "pc")
    # Depois de feito, o sync manual normal volta a funcionar
    # (o App precisa dos serviços ligados, como na app real).
    app.start()
    try:
        app.sync_now("windwaker-hd")
        assert app.game_state["windwaker-hd"]["status"] == "synced"
    finally:
        app.stop()


def test_app_escolher_celular_sem_save_no_store_fica_a_espera(tmp_path, monkeypatch):
    app, game = _app_with_game(tmp_path)
    _write(game / "data" / "save" / "user", "cking.sav", "do-pc")
    import app as app_mod
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    assert app.choose_initial_sync("windwaker-hd", "android") is False
    assert app.initial_status("windwaker-hd") == (STATE_AWAITING, "android")
    assert (game / "data" / "save" / "user" / "cking.sav").read_text() == "do-pc"  # nada substituído


def test_app_escolher_celular_com_save_no_store_puxa_e_faz_backup(tmp_path, monkeypatch):
    app, game = _app_with_game(tmp_path)
    _write(game / "data" / "save" / "user", "cking.sav", "do-pc-antigo")
    store = tmp_path / "store" / "windwaker-hd"
    _write(store, "cking.sav", "do-celular")
    import app as app_mod
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    assert app.choose_initial_sync("windwaker-hd", "android") is True
    assert (game / "data" / "save" / "user" / "cking.sav").read_text() == "do-celular"
    backups = list((tmp_path / "bk" / "windwaker-hd").rglob("cking.sav"))
    assert backups and backups[0].read_text() == "do-pc-antigo"
    assert app.initial_status("windwaker-hd") == (STATE_DONE, "android")


def test_app_reset_volta_a_pedir_a_origem(tmp_path, monkeypatch):
    app, game = _app_with_game(tmp_path)
    _write(game / "data" / "save" / "user", "cking.sav", "do-pc")
    import app as app_mod
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    app.choose_initial_sync("windwaker-hd", "pc")
    assert app.initial_status("windwaker-hd")[0] == STATE_DONE
    app.reset_initial_sync("windwaker-hd")
    assert app.initial_status("windwaker-hd") == (STATE_PENDING, None)
    assert app.game_state["windwaker-hd"]["status"] == "awaiting_initial"

"""Testes da correção do impasse do sync inicial (2026-12-05).

O Harley escolheu a origem "celular" e os dois lados ficaram à espera
um do outro sem nenhum botão "Sincronizar agora": no PC o botão dizia
"Escolher origem do primeiro sync" (a escolha já estava feita) e no
celular "ESCOLHER ORIGEM" (idem). Pior: ao tocar no botão do celular
não aparecia nada no Registro — o toque não deixava rasto.

Correções aqui testadas (Windows; o Android é validado por compilação
+ aapt2, sem testes unitários nesse projeto):
1. O texto/estado do botão depende do estado E da origem escolhida
   (função pura `initial_button`): por escolher -> seletor; à espera
   com origem PC -> "Sincronizar agora (origem: PC)" e executa o sync
   inicial forçado; à espera com origem celular -> desativado e a
   dizer que a ação é no celular.
2. O diálogo do sync inicial não pode abrir atrás da janela principal
   (grab + -topmost breve) e o clique no botão PC é registado.
3. Quando o celular publica a escolha no servidor (POST /api/initial),
   o PC atualiza o cartão logo (callback on_marker), sem esperar pelo
   tick de 30 s do reconciler.
"""
import json
import os
import sys
import urllib.request
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as app_mod  # noqa: E402
from recomp_sync.initial import (  # noqa: E402
    STATE_AWAITING,
    STATE_DONE,
    STATE_PENDING,
)

NEEDS_DISPLAY = pytest.mark.skipif(
    not os.environ.get("DISPLAY"), reason="precisa de ecrã (Xvfb)")


def test_initial_button_por_escolher_abre_seletor():
    text, enabled = app_mod.initial_button(
        True, True, "never", STATE_PENDING, None)
    assert text == "Escolher origem do primeiro sync"
    assert enabled is True


def test_initial_button_a_espera_origem_pc_executa_sync():
    # A escolha já foi feita (origem PC): o botão NÃO reabre o seletor,
    # executa o sync inicial forçado PC -> store.
    text, enabled = app_mod.initial_button(
        True, True, "awaiting_initial", STATE_AWAITING, "pc")
    assert text == "Sincronizar agora (origem: PC)"
    assert enabled is True


def test_initial_button_a_espera_origem_celular_desativado_e_diz():
    # A ação é no celular: o botão fica desativado, mas DIZ isso —
    # um botão desativado sem explicação é, por si só, um bug.
    text, enabled = app_mod.initial_button(
        True, True, "awaiting_initial", STATE_AWAITING, "android")
    assert "celular" in text.lower()
    assert "aguardando" in text.lower()
    assert enabled is False


def test_initial_button_feito_volta_ao_normal():
    text, enabled = app_mod.initial_button(
        True, True, "synced", STATE_DONE, "android")
    assert text == "Sincronizar agora"
    assert enabled is True
    text, enabled = app_mod.initial_button(
        True, True, "open", STATE_DONE, "pc")
    assert text == "Sincronizar agora"
    assert enabled is False  # jogo aberto: sem sync (o cartão explica)


def test_initial_button_sem_pasta_desativado():
    text, enabled = app_mod.initial_button(
        True, False, "never", STATE_PENDING, None)
    assert enabled is False


def _app_with_game(tmp_path):
    game = tmp_path / "game"
    (game / "data" / "save" / "user").mkdir(parents=True)
    (game / "data" / "save" / "user" / "cking.sav").write_text(
        "do-pc", encoding="utf-8")
    cfg = {
        "games": [{"game_id": "windwaker-hd", "enabled": True,
                   "game_folder": str(game)}],
        "custom_games": [],
        "port": 0,  # porta efémera
        "token": "teste",
        "store_root": str(tmp_path / "store"),
        "backup_root": str(tmp_path / "bk"),
        "theme": "light",
    }
    (tmp_path / "config.json").write_text(json.dumps(cfg), encoding="utf-8")
    return app_mod.App(config_path=tmp_path / "config.json"), game


def _wait_server(app, timeout=5.0):
    import time
    deadline = time.time() + timeout
    while app.server.httpd is None and time.time() < deadline:
        time.sleep(0.05)
    assert app.server.httpd is not None, "o servidor não arrancou"
    return app.server.httpd.server_address[1]


def test_post_initial_do_celular_atualiza_cartao_do_pc(tmp_path):
    """O celular publica a escolha (origem celular) e o PC reage logo:
    o cartão passa a "Aguardando o celular" sem esperar 30 s."""
    app, _game = _app_with_game(tmp_path)
    app.start()
    try:
        port = _wait_server(app)
        before = app._ui_version
        req = urllib.request.Request(
            f"http://127.0.0.1:{port}/api/initial?game=windwaker-hd",
            data=json.dumps({"done": False, "source": "android"}).encode(),
            headers={"X-Sync-Token": "teste",
                     "Content-Type": "application/json"},
            method="POST")
        with urllib.request.urlopen(req, timeout=5) as resp:
            assert resp.status == 200
            assert json.loads(resp.read())["source"] == "android"
        assert app.initial_status("windwaker-hd") == (
            STATE_AWAITING, "android")
        # O callback on_marker disparou o evento -> a UI re-renderiza.
        assert app._ui_version > before
        assert app.game_state["windwaker-hd"]["status"] == "awaiting_initial"
        text, enabled = app_mod.initial_button(
            True, True, "awaiting_initial",
            *app.initial_status("windwaker-hd"))
        assert enabled is False and "celular" in text.lower()
    finally:
        app.stop()


def test_post_initial_done_marca_sync_inicial_feito(tmp_path):
    """O celular publica done=true e o PC marca o sync inicial feito."""
    app, _game = _app_with_game(tmp_path)
    app.start()
    try:
        port = _wait_server(app)
        req = urllib.request.Request(
            f"http://127.0.0.1:{port}/api/initial?game=windwaker-hd",
            data=json.dumps({"done": True, "source": "android"}).encode(),
            headers={"X-Sync-Token": "teste",
                     "Content-Type": "application/json"},
            method="POST")
        with urllib.request.urlopen(req, timeout=5) as resp:
            assert resp.status == 200
        assert app.initial_status("windwaker-hd") == (STATE_DONE, "android")
    finally:
        app.stop()


@NEEDS_DISPLAY
def test_dialogo_sync_inicial_abre_visivel_e_devolve_escolha():
    """O diálogo do sync inicial abre por cima da janela principal
    (não atrás dela) e o clique em "Começar pelo PC" devolve "pc".

    Usa o wait_window real: o clique é agendado com root.after, como
    aconteceria com um utilizador real.
    """
    import tkinter as tk

    root = tk.Tk()
    root.withdraw()
    seen = {}

    def click_pc():
        dlgs = [w for w in root.winfo_children()
                if w.winfo_class() == "Toplevel"]
        if not dlgs:
            root.after(100, click_pc)
            return
        dlg = dlgs[0]
        seen["dlg"] = dlg
        # Visível (não escondido atrás da janela principal).
        assert dlg.winfo_viewable()
        found = {}

        def walk(w):
            for ch in w.winfo_children():
                if ch.winfo_class() in ("Button", "TButton"):
                    found[ch.cget("text")] = ch
                walk(ch)

        walk(dlg)
        pc_btn = next(b for t, b in found.items()
                      if t.startswith("Começar pelo PC"))
        pc_btn.invoke()

    root.after(200, click_pc)
    try:
        choice = app_mod._initial_sync_dialog(root, "Wind Waker HD Recomp")
        assert choice == "pc"
        assert not seen["dlg"].winfo_exists()
        assert root.grab_current() is None
    finally:
        root.destroy()

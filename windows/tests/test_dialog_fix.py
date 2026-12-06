"""Testes das correções de 2026-12-05 (bugs reportados pelo Harley).

1. Salvar invisível no diálogo Adicionar/Editar jogo: o conteúdo pedia
   686 px de altura numa janela de 640 px, sem scroll — o rodapé com
   Salvar caía para fora. Agora o rodapé é fixo em baixo e só os campos
   rolam; o botão Salvar tem de estar sempre dentro da janela.
2. Alt-Tab: o diálogo era transient + grab — não aparecia no Alt-Tab e
   a janela principal ficava bloqueada com o diálogo escondido. Agora o
   diálogo é uma janela normal (sem transient) e o grab é libertado ao
   fechar (WM_DELETE_WINDOW / Escape).
3. Salvar sem reiniciar: antes, save_and_refresh só guardava e pedia
   "reinicie o app". Agora restart_game_services para e liga de novo
   watcher/reconciler com a pasta nova — sem sync ao (re)ligar.

Os testes de GUI saltam sem ecrã (DISPLAY) — correm com Xvfb.
Corre com: xvfb-run -a python -m pytest tests/test_dialog_fix.py -v
"""
import os
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as app_mod  # noqa: E402
from recomp_sync.profiles import get_game  # noqa: E402

NEEDS_DISPLAY = pytest.mark.skipif(
    not os.environ.get("DISPLAY"), reason="precisa de ecrã (Xvfb)")


def _write(folder: Path, rel: str, content: str):
    p = folder / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(content, encoding="utf-8")
    return p


def test_restart_aplica_pasta_nova_sem_reiniciar_e_sem_sync(tmp_path):
    """Mudar a pasta do jogo e salvar aplica logo, sem sync ao (re)ligar."""
    game1 = tmp_path / "jogo1" / "data" / "save" / "user"
    game2 = tmp_path / "jogo2" / "data" / "save" / "user"
    game1.mkdir(parents=True)
    game2.mkdir(parents=True)
    _write(game1, "cking.sav", "save-antigo")
    _write(game2, "cking.sav", "save-novo")
    cfg = tmp_path / "config.json"
    a = app_mod.App(config_path=cfg)
    a.cfg["port"] = 0  # servidor numa porta efémera, para o teste
    a.cfg["games"] = [{"game_id": "windwaker-hd", "enabled": True,
                       "game_folder": str(tmp_path / "jogo1")}]
    a.start()
    try:
        assert a.watchers["windwaker-hd"].game_folder == game1
        # Muda a pasta (como faz o diálogo Editar) e aplica.
        a.cfg["games"][0]["game_folder"] = str(tmp_path / "jogo2")
        a.restart_game_services("windwaker-hd")
        assert a.watchers["windwaker-hd"].game_folder == game2
        assert a.reconcilers["windwaker-hd"].game_folder == game2
        # Nada foi sincronizado ao (re)ligar: o store continua vazio.
        store = a.store_dir("windwaker-hd")
        assert not list(store.rglob("cking.sav"))
    finally:
        a.stop()


def test_restart_desliga_jogo_desativado(tmp_path):
    """Desativar o sync para os serviços do jogo (sem reiniciar)."""
    game = tmp_path / "jogo" / "data" / "save" / "user"
    game.mkdir(parents=True)
    a = app_mod.App(config_path=tmp_path / "config.json")
    a.cfg["port"] = 0
    a.cfg["games"] = [{"game_id": "windwaker-hd", "enabled": True,
                       "game_folder": str(tmp_path / "jogo")}]
    a.start()
    try:
        assert "windwaker-hd" in a.watchers
        a.cfg["games"][0]["enabled"] = False
        a.restart_game_services("windwaker-hd")
        assert "windwaker-hd" not in a.watchers
        assert "windwaker-hd" not in a.reconcilers
    finally:
        a.stop()


@NEEDS_DISPLAY
def test_dialogo_salvar_sempre_visivel():
    """O botão Salvar está dentro da janela do diálogo (não fora dela)."""
    import tkinter as tk

    root = tk.Tk()
    root.withdraw()
    # wait_window bloqueia; no teste, só atualiza e devolve logo.
    _orig_wait = tk.Toplevel.wait_window
    tk.Toplevel.wait_window = lambda self, w=None: self.update_idletasks()
    try:
        app_mod._game_dialog(root, "Editar jogo",
                             get_game("windwaker-hd"),
                             r"C:\Jogos\WindWakerHD")
        dlg = [w for w in root.winfo_children()
               if w.winfo_class() == "Toplevel"][0]
        dlg.update_idletasks()
        height = dlg.winfo_height()
        # Percorre todos os descendentes à procura dos botões do rodapé.
        found = {}

        def walk(w):
            for ch in w.winfo_children():
                if ch.winfo_class() in ("Button", "TButton"):
                    found[ch.cget("text")] = ch
                walk(ch)

        walk(dlg)
        assert "Salvar" in found and "Cancelar" in found
        btn = found["Salvar"]
        # Coordenadas absolutas no ecrã: tem de caber na janela.
        assert btn.winfo_rooty() + btn.winfo_height() <= \
            dlg.winfo_rooty() + height
        assert btn.winfo_height() > 0 and btn.winfo_width() > 0
    finally:
        tk.Toplevel.wait_window = _orig_wait
        root.destroy()


@NEEDS_DISPLAY
def test_dialogo_salvar_funciona_e_liberta_grab():
    """Clicar em Salvar devolve os dados e liberta o grab (Alt-Tab).

    Usa o wait_window real (bloqueante): o clique é agendado com
    root.after, como aconteceria com um utilizador real.
    """
    import tkinter as tk

    root = tk.Tk()
    root.withdraw()
    seen = {}

    def click_save():
        dlgs = [w for w in root.winfo_children()
                if w.winfo_class() == "Toplevel"]
        if not dlgs:
            root.after(100, click_save)
            return
        dlg = dlgs[0]
        seen["dlg"] = dlg
        # Não é transient: aparece no Alt-Tab / barra de tarefas.
        assert dlg.wm_transient() == ""
        # Modal (grab), mas libertado ao fechar.
        assert dlg.grab_current() == dlg
        found = {}

        def walk(w):
            for ch in w.winfo_children():
                if ch.winfo_class() in ("Button", "TButton"):
                    found[ch.cget("text")] = ch
                walk(ch)

        walk(dlg)
        found["Salvar"].invoke()

    root.after(200, click_save)
    try:
        data = app_mod._game_dialog(
            root, "Editar jogo", get_game("windwaker-hd"),
            r"C:\Jogos\WindWakerHD")
        assert data is not None
        assert data["name"].startswith("The Legend of Zelda")
        assert data["_game_folder"] == r"C:\Jogos\WindWakerHD"
        assert not seen["dlg"].winfo_exists()
        assert root.grab_current() is None
    finally:
        root.destroy()


@NEEDS_DISPLAY
def test_dialogo_escape_liberta_grab():
    """Fechar com Escape (ou o X) liberta o grab — a janela não fica presa."""
    import tkinter as tk

    root = tk.Tk()
    root.withdraw()
    _orig_wait = tk.Toplevel.wait_window
    tk.Toplevel.wait_window = lambda self, w=None: self.update_idletasks()
    try:
        app_mod._game_dialog(root, "Adicionar jogo", None)
        dlg = [w for w in root.winfo_children()
               if w.winfo_class() == "Toplevel"][0]
        assert dlg.grab_current() == dlg
        dlg.event_generate("<Escape>")
        root.update_idletasks()
        assert not dlg.winfo_exists()
        assert root.grab_current() is None
    finally:
        tk.Toplevel.wait_window = _orig_wait
        root.destroy()


@NEEDS_DISPLAY
def test_dialogo_salvar_sem_pasta_mostra_erro_e_nao_fecha():
    """Correção 1.1.1 (Salvar "não faz nada"): guardar sem a pasta do
    jogo deixava o jogo invisível na home (filtro 1.1.1) e o diálogo
    fechava sem nada acontecer. Agora o Salvar sem pasta mostra o
    erro no diálogo e não fecha."""
    import tkinter as tk

    root = tk.Tk()
    root.withdraw()
    seen = {}

    def click_save():
        dlgs = [w for w in root.winfo_children()
                if w.winfo_class() == "Toplevel"]
        if not dlgs:
            root.after(100, click_save)
            return
        dlg = dlgs[0]
        seen["dlg"] = dlg

        def walk(w):
            for ch in w.winfo_children():
                yield ch
                yield from walk(ch)

        # Preenche só o nome (primeiro Entry); a pasta fica vazia.
        entries = [w for w in walk(dlg) if w.winfo_class() == "Entry"]
        assert entries, "diálogo sem campos"
        entries[0].delete(0, "end")
        entries[0].insert(0, "Jogo Teste")
        buttons = {w.cget("text"): w for w in walk(dlg)
                   if w.winfo_class() in ("Button", "TButton")}
        buttons["Salvar"].invoke()
        # O diálogo continua aberto (não fechou) e o erro fala da pasta.
        root.after(200, check_error)

    def check_error():
        dlg = seen["dlg"]
        assert dlg.winfo_exists(), "o diálogo fechou sem pasta"
        texts = []

        def walk(w):
            for ch in w.winfo_children():
                if ch.winfo_class() in ("Label", "TLabel"):
                    try:
                        texts.append(ch.cget("text"))
                    except tk.TclError:
                        pass
                walk(ch)

        walk(dlg)
        assert any("pasta do jogo" in (t or "") for t in texts), texts
        dlg.destroy()

    root.after(200, click_save)
    try:
        data = app_mod._game_dialog(root, "Adicionar jogo", None)
        assert data is None, "guardou sem pasta do jogo"
    finally:
        root.destroy()

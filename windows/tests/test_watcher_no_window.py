"""O watcher não pode abrir janela de cmd no Windows.

Regressão do bug relatado pelo Harley em 2026-12-05: a janela de cmd
aparecia com muita frequência. Causa: `is_process_running` corria
`tasklist` via subprocess a cada poll (2 s) sem CREATE_NO_WINDOW,
e o Windows abria/piscava uma consola a cada chamada. O fix prefere
psutil (sem subprocess nenhum) e, no fallback tasklist, passa
CREATE_NO_WINDOW.
"""
import sys
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from recomp_sync.watcher import is_process_running


def test_windows_tasklist_uses_create_no_window(monkeypatch):
    """Sem psutil, o fallback tasklist tem de passar CREATE_NO_WINDOW."""
    monkeypatch.setattr(sys, "platform", "win32")
    # Simula psutil ausente.
    import builtins
    real_import = builtins.__import__

    def fake_import(name, *args, **kwargs):
        if name == "psutil":
            raise ImportError("sem psutil")
        return real_import(name, *args, **kwargs)

    monkeypatch.setattr(builtins, "__import__", fake_import)
    calls = {}

    def fake_run(cmd, **kwargs):
        calls.update(kwargs)
        m = mock.Mock()
        m.stdout = '"Wind Waker HD.exe","1234"\n'
        return m

    monkeypatch.setattr("subprocess.run", fake_run)
    assert is_process_running(["Wind Waker HD.exe"]) is True
    # CREATE_NO_WINDOW só existe no Windows; em Linux o atributo não
    # existe e o código não pode passar a flag — o teste só exige a
    # flag quando ela existe no subprocess deste Python.
    if hasattr(__import__("subprocess"), "CREATE_NO_WINDOW"):
        assert calls.get("creationflags") == __import__("subprocess").CREATE_NO_WINDOW


def test_windows_prefers_psutil_over_tasklist(monkeypatch):
    """Com psutil, nenhum subprocess (nenhuma janela) é lançado."""
    monkeypatch.setattr(sys, "platform", "win32")
    fake_psutil = mock.Mock()
    proc = mock.Mock()
    proc.info = {"name": "Wind Waker HD.exe"}
    fake_psutil.process_iter.return_value = [proc]
    monkeypatch.setitem(sys.modules, "psutil", fake_psutil)
    with mock.patch("subprocess.run") as run:
        assert is_process_running(["Wind Waker HD.exe"]) is True
        run.assert_not_called()

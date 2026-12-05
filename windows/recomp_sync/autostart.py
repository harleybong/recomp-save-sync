"""Iniciar com o Windows — chave Run do registo (HKCU).

Porquê a chave Run e não a pasta Arranque: é um valor só, criado e
apagado por código com a biblioteca padrão (winreg), sem precisar de
criar atalhos .lnk (que exigem COM). O comando lançado inclui
`--tray`, por isso o app arranca ESCONDIDO na bandeja, sem abrir a
janela ao iniciar sessão.

Só funciona no Windows; noutros sistemas as funções são no-ops que
devolvem False (o app não falha fora do Windows).
"""
from __future__ import annotations

import sys

APP_NAME = "RecompSaveSync"
_RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"


def is_windows() -> bool:
    return sys.platform.startswith("win")


def get_autostart() -> bool:
    """True se a entrada de arranque automático existe."""
    if not is_windows():
        return False
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, _RUN_KEY, 0,
                            winreg.KEY_READ) as key:
            winreg.QueryValueEx(key, APP_NAME)
            return True
    except OSError:
        return False
    except Exception:
        return False


def set_autostart(enable: bool, command: str) -> bool:
    """Cria (enable=True) ou apaga (enable=False) a entrada Run.
    Devolve True se correu bem. `command` é a linha de comando
    completa, ex.: '"C:\\...\\Recomp-Save-Sync.exe" --tray'."""
    if not is_windows():
        return False
    try:
        import winreg
        # CreateKeyEx abre a chave existente ou cria-a; KEY_WRITE é
        # mais permissivo que KEY_SET_VALUE sozinho em alguns runners.
        with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER, _RUN_KEY, 0,
                                winreg.KEY_WRITE) as key:
            if enable:
                winreg.SetValueEx(key, APP_NAME, 0, winreg.REG_SZ, command)
            else:
                try:
                    winreg.DeleteValue(key, APP_NAME)
                except FileNotFoundError:
                    pass
        return True
    except Exception:
        return False

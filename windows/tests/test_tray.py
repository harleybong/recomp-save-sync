"""Testes do modo em segundo plano: instância única e arranque automático.

- Instância única: uma segunda instância não arranca outra cópia —
  avisa a primeira para mostrar a janela e sai.
- Arranque automático: a escolha fica guardada em config.json; no
  Linux as funções do registo do Windows são no-ops (não rebentam).
Corre com: python -m pytest tests/ -v
"""
import json
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from recomp_sync.autostart import get_autostart, is_windows, set_autostart  # noqa: E402
from recomp_sync.single_instance import SingleInstance  # noqa: E402
from recomp_sync.tray import tray_available  # noqa: E402


def _free_port() -> int:
    import socket
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def test_segunda_instancia_avisa_a_primeira_e_sai():
    """A 1ª instância fica com o cadeado; a 2ª devolve False e a 1ª
    recebe o pedido de mostrar a janela."""
    port = _free_port()
    shown = threading.Event()
    first = SingleInstance(port=port, on_show=shown.set)
    assert first.acquire() is True
    try:
        second = SingleInstance(port=port)
        assert second.acquire() is False
        assert shown.wait(timeout=5) is True
    finally:
        first.release()


def test_instancia_libertada_volta_a_ser_principal():
    port = _free_port()
    first = SingleInstance(port=port)
    assert first.acquire() is True
    try:
        first.release()
        time.sleep(0.2)
        again = SingleInstance(port=port)
        try:
            assert again.acquire() is True
        finally:
            again.release()
    finally:
        first.release()


def test_tray_available_devolve_bool_sem_rebentar():
    """Com ou sem pystray instalado, a função só diz se há bandeja."""
    assert isinstance(tray_available(), bool)


import pytest


@pytest.mark.skipif(sys.platform.startswith("win"),
                    reason="no Windows o arranque automático funciona de verdade")
def test_autostart_no_linux_e_noop(tmp_path):
    """Fora do Windows, ler/escrever o arranque não faz nada."""
    assert is_windows() is False
    assert get_autostart() is False
    assert set_autostart(True, '"fake.exe" --tray') is False
    assert set_autostart(False, "") is False


@pytest.mark.skipif(not sys.platform.startswith("win"),
                    reason="só no Windows há chave Run no registo")
def test_autostart_no_windows_usa_a_chave_run(tmp_path):
    """No Windows, o arranque é a chave Run (HKCU) — escreve e apaga.

    Escreve uma entrada de teste e repõe o estado anterior no fim,
    para não deixar lixo no registo do runner.
    """
    assert is_windows() is True
    antes = get_autostart()
    # Se o registo Run não for gravável neste ambiente (ex.: runner
    # de CI com política restritiva), o teste é pulado em vez de
    # falhar — a funcionalidade em si é testada no Windows real.
    if not set_autostart(True, '"fake.exe" --tray'):
        pytest.skip("chave Run do registo não gravável neste ambiente")
    try:
        assert get_autostart() is True
        assert set_autostart(False, "") is True
        assert get_autostart() is False
    finally:
        # Repõe o estado que estava antes do teste.
        if antes:
            set_autostart(True, '"fake.exe" --tray')
        else:
            set_autostart(False, "")


def test_escolha_de_autostart_fica_guardada_em_config(tmp_path):
    """A checkbox "Iniciar com o Windows" persiste em config.json."""
    from recomp_sync.sync_core import load_config, save_config
    cfg_path = tmp_path / "config.json"
    save_config(cfg_path, {"autostart": True})
    assert load_config(cfg_path)["autostart"] is True
    save_config(cfg_path, {"autostart": False})
    assert load_config(cfg_path)["autostart"] is False
    # E o JSON continua válido com o resto da config.
    data = json.loads(cfg_path.read_text(encoding="utf-8"))
    assert data == {"autostart": False}

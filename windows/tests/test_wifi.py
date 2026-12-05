"""Testes da Wi-Fi permitida (lado Windows) — recomp_sync/wifi.py + App.

Regras:
- allowed_wifis vazio = qualquer rede (comportamento atual).
- Com redes permitidas, fora delas: a descoberta nem responde, o
  sync manual avisa e não corre, o sync diário fica pendente.
- SSID desconhecido (cabo, netsh falhou) = não bloqueia.
- O SSID lê-se com `netsh wlan show interfaces` (só stdlib, com
  CREATE_NO_WINDOW); o parse é testado com saídas reais em pt-BR e EN.
Corre com: python -m pytest tests/ -v
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as app_mod  # noqa: E402
from app import App  # noqa: E402
from recomp_sync.wifi import (  # noqa: E402
    current_ssid,
    normalize_allowed_wifis,
    parse_netsh_ssid,
    wifi_allowed,
)

NETSH_PT_CONECTADO = """
Há 1 interface no sistema:

    Nome                   : Wi-Fi
    Descrição              : Intel(R) Wireless-AC 9560
    GUID                   : 00000000-0000-0000-0000-000000000000
    Endereço físico        : aa:bb:cc:dd:ee:ff
    Estado                 : conectado
    SSID                   : CasaDoHarley
    BSSID                  : 11:22:33:44:55:66
    Tipo de rede           : Infraestrutura
"""

NETSH_EN_CONNECTED = """
There is 1 interface on the system:

    Name                   : Wi-Fi
    Description            : Intel(R) Wireless-AC 9560
    GUID                   : 00000000-0000-0000-0000-000000000000
    Physical address       : aa:bb:cc:dd:ee:ff
    State                  : connected
    SSID                   : HomeWifi
    BSSID                  : 11:22:33:44:55:66
    Network type           : Infrastructure
"""

NETSH_PT_DESLIGADO = """
Há 1 interface no sistema:

    Nome                   : Wi-Fi
    Descrição              : Intel(R) Wireless-AC 9560
    GUID                   : 00000000-0000-0000-0000-000000000000
    Endereço físico        : aa:bb:cc:dd:ee:ff
    Estado                 : desconectado
"""

NETSH_DUAS = """
Há 2 interfaces no sistema:

    Nome                   : Wi-Fi
    Estado                 : desconectado

    Nome                   : Wi-Fi 2
    Estado                 : conectado
    SSID                   : RedeDoQuarto
"""


# -- parse do netsh --------------------------------------------------------

def test_parse_netsh_pt_conectado():
    assert parse_netsh_ssid(NETSH_PT_CONECTADO) == "CasaDoHarley"


def test_parse_netsh_en_connected():
    assert parse_netsh_ssid(NETSH_EN_CONNECTED) == "HomeWifi"


def test_parse_netsh_desligado_sem_ssid():
    assert parse_netsh_ssid(NETSH_PT_DESLIGADO) is None


def test_parse_netsh_duas_interfaces_escolhe_a_ligada():
    assert parse_netsh_ssid(NETSH_DUAS) == "RedeDoQuarto"


def test_parse_netsh_vazio_ou_lixo():
    assert parse_netsh_ssid("") is None
    assert parse_netsh_ssid("nada aqui\nnem aqui\n") is None


def test_parse_netsh_ssid_com_espacos_e_acentos():
    text = "    Estado                 : conectado\n    SSID                   :  Minha Rede 5G  \n"
    assert parse_netsh_ssid(text) == "Minha Rede 5G"


# -- current_ssid (com run injetado; sem Windows) --------------------------

class _Proc:
    def __init__(self, stdout):
        self.stdout = stdout


def test_current_ssid_fora_do_windows_e_none(monkeypatch):
    import recomp_sync.wifi as wifi_mod
    monkeypatch.setattr(wifi_mod.sys, "platform", "linux")
    assert current_ssid() is None


def test_current_ssid_usa_o_run_injetado(monkeypatch):
    import recomp_sync.wifi as wifi_mod
    monkeypatch.setattr(wifi_mod.sys, "platform", "win32")
    seen = {}

    def _fake_run(cmd, **kwargs):
        seen["cmd"] = cmd
        seen["flags"] = kwargs.get("creationflags")
        return _Proc(NETSH_PT_CONECTADO.encode("utf-8"))

    assert current_ssid(run=_fake_run) == "CasaDoHarley"
    assert seen["cmd"][:3] == ["netsh", "wlan", "show"]
    # Sem janela de cmd a piscar (o bug do tasklist, ver watcher.py):
    # no Windows, passa CREATE_NO_WINDOW; noutros SO, não há flag.
    import subprocess
    assert seen["flags"] == getattr(subprocess, "CREATE_NO_WINDOW", None)


def test_current_ssid_falha_do_netsh_e_none(monkeypatch):
    import recomp_sync.wifi as wifi_mod
    monkeypatch.setattr(wifi_mod.sys, "platform", "win32")

    def _boom(cmd, **kwargs):
        raise FileNotFoundError("netsh em falta")

    assert current_ssid(run=_boom) is None


# -- decisão pura: wifi_allowed --------------------------------------------

def test_wifi_allowed_lista_vazia_e_qualquer_rede():
    assert wifi_allowed([], "QualquerRede") is True
    assert wifi_allowed([], None) is True
    assert wifi_allowed(None, "QualquerRede") is True


def test_wifi_allowed_rede_permitida_e_outra():
    assert wifi_allowed(["CasaDoHarley"], "CasaDoHarley") is True
    assert wifi_allowed(["CasaDoHarley"], "WifiDoVizinho") is False
    assert wifi_allowed(["Casa", "Trabalho"], "Trabalho") is True


def test_wifi_allowed_ssid_desconhecido_nao_bloqueia():
    # Cabo/Ethernet ou netsh falhou: não se pode bloquear um PC que
    # nem sequer tem SSID (ver wifi.py).
    assert wifi_allowed(["CasaDoHarley"], None) is True


def test_normalize_allowed_wifis_limpa_e_tira_duplicados():
    assert normalize_allowed_wifis([" Casa ", "", "Casa", "Trabalho "]) == [
        "Casa", "Trabalho"]
    assert normalize_allowed_wifis("Casa, Trabalho ,Casa") == [
        "Casa", "Trabalho"]
    assert normalize_allowed_wifis(None) == []


# -- App: gate central ------------------------------------------------------

def _app(tmp_path: Path, allowed=None) -> App:
    cfg = {
        "games": [{"game_id": "windwaker-hd", "enabled": True,
                   "game_folder": ""}],
        "custom_games": [],
        "port": 0,
        "token": "teste",
        "store_root": str(tmp_path / "store"),
        "backup_root": str(tmp_path / "bk"),
        "theme": "light",
        "allowed_wifis": allowed if allowed is not None else [],
    }
    (tmp_path / "config.json").write_text(json.dumps(cfg), encoding="utf-8")
    logs: list[str] = []
    app = App(config_path=tmp_path / "config.json")
    app.log = lambda msg: logs.append(msg)  # noqa: E731
    app._test_logs = logs  # noqa: SLF001
    return app


def test_app_wifi_ok_sem_lista_e_sempre_true(tmp_path, monkeypatch):
    app = _app(tmp_path)
    monkeypatch.setattr(app_mod, "current_ssid", lambda: "WifiDoVizinho")
    assert app.wifi_ok() is True


def test_app_wifi_ok_bloqueia_fora_da_rede_e_regista_uma_vez(
        tmp_path, monkeypatch):
    app = _app(tmp_path, allowed=["CasaDoHarley"])
    monkeypatch.setattr(app_mod, "current_ssid", lambda: "WifiDoVizinho")
    assert app.wifi_ok() is False
    assert app.wifi_ok() is False  # segunda verificação: sem log repetido
    blocked = [m for m in app._test_logs if "fora da Wi-Fi permitida" in m]
    assert len(blocked) == 1
    # De volta à rede permitida: regista a transição e liberta.
    monkeypatch.setattr(app_mod, "current_ssid", lambda: "CasaDoHarley")
    app._wifi_cache = None
    assert app.wifi_ok() is True
    assert any("de volta à Wi-Fi permitida" in m
               for m in app._test_logs)


def test_app_wifi_ok_ssid_desconhecido_nao_bloqueia(tmp_path, monkeypatch):
    app = _app(tmp_path, allowed=["CasaDoHarley"])
    monkeypatch.setattr(app_mod, "current_ssid", lambda: None)
    assert app.wifi_ok() is True


def test_app_current_ssid_cached_evita_chamar_o_netsh(tmp_path, monkeypatch):
    app = _app(tmp_path)
    calls = []
    monkeypatch.setattr(app_mod, "current_ssid",
                        lambda: calls.append("x") or "CasaDoHarley")
    assert app.current_ssid_cached() == "CasaDoHarley"
    assert app.current_ssid_cached() == "CasaDoHarley"
    assert len(calls) == 1  # segunda leitura veio da cache
    app._wifi_cache = None
    assert app.current_ssid_cached() == "CasaDoHarley"
    assert len(calls) == 2


def test_set_allowed_wifis_guarda_e_limpa(tmp_path):
    app = _app(tmp_path)
    assert app.set_allowed_wifis([" Casa ", "Trabalho"]) == [
        "Casa", "Trabalho"]
    assert app.cfg["allowed_wifis"] == ["Casa", "Trabalho"]
    assert app.set_allowed_wifis([]) == []
    assert app.cfg["allowed_wifis"] == []


def test_sync_manual_fora_da_wifi_avisa_e_nao_corre(tmp_path, monkeypatch):
    app2 = _app(tmp_path, allowed=["CasaDoHarley"])
    monkeypatch.setattr(app_mod, "current_ssid", lambda: "WifiDoVizinho")
    assert app2.sync_now() is False
    assert any("fora da Wi-Fi permitida" in m for m in app2._test_logs)


def test_descoberta_fora_da_wifi_nao_dispara_o_reconciler(
        tmp_path, monkeypatch):
    app = _app(tmp_path, allowed=["CasaDoHarley"])
    monkeypatch.setattr(app_mod, "current_ssid", lambda: "WifiDoVizinho")
    triggered = []
    app.reconcilers = {"windwaker-hd": type("R", (), {
        "trigger_discovery": lambda self: triggered.append("x")})()}
    app._on_discover("192.168.0.5")
    assert triggered == []  # bloqueado: nem o reconciler dispara
    assert app.phone_last_seen is None
    # Na rede permitida, dispara normalmente.
    monkeypatch.setattr(app_mod, "current_ssid", lambda: "CasaDoHarley")
    app._wifi_cache = None
    app._on_discover("192.168.0.5")
    assert triggered == ["x"]
    assert app.phone_last_seen[0] == "192.168.0.5"

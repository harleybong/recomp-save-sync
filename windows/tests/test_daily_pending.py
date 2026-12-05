"""Testes do sync diário perdido/pendente — recomp_sync/daily.py + App.

Regras (ver daily.py e App.run_daily_sync):
- Às 06:00, se algum jogo for saltado por motivo TRANSITÓRIO (jogo
  aberto, Wi-Fi fora da permitida) ou o celular nunca tiver sido
  visto na rede, o dia não se perde: fica "daily_sync_pending" e o
  sync dispara sozinho na próxima descoberta do celular (gatilho 3).
- Saltos permanentes (sync inicial por fazer, compatibilidade por
  confirmar) NÃO marcam pendente.
- O pendente resolve-se na descoberta (ou num sync manual completo)
  e não volta a disparar no mesmo dia (last_daily_sync fica marcado).
Corre com: python -m pytest tests/ -v
"""
import json
import sys
import time
from datetime import datetime
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as app_mod  # noqa: E402
from app import App  # noqa: E402
from recomp_sync.daily import is_daily_pending, set_daily_pending  # noqa: E402


def _app(tmp_path: Path, games=None) -> App:
    game = tmp_path / "game"
    (game / "data" / "save" / "user").mkdir(parents=True)
    cfg = {
        "games": games if games is not None else
        [{"game_id": "windwaker-hd", "enabled": True,
          "game_folder": str(game)}],
        "custom_games": [],
        "port": 0,
        "token": "teste",
        "store_root": str(tmp_path / "store"),
        "backup_root": str(tmp_path / "bk"),
        "theme": "light",
    }
    (tmp_path / "config.json").write_text(json.dumps(cfg), encoding="utf-8")
    logs: list[str] = []
    app = App(config_path=tmp_path / "config.json")
    app.log = lambda msg: logs.append(msg)  # noqa: E731
    app._test_logs = logs  # noqa: SLF001
    return app


def _set_initial_done(app: App, game_id: str = "windwaker-hd"):
    app._set_initial(game_id, "pc", done=True)


def test_helpers_pendente():
    cfg: dict = {}
    assert is_daily_pending(cfg) is False
    set_daily_pending(cfg, True)
    assert cfg["daily_sync_pending"] is True
    assert is_daily_pending(cfg) is True
    set_daily_pending(cfg, False)
    assert is_daily_pending(cfg) is False


def test_config_nova_traz_pendente_desligado(tmp_path):
    app = _app(tmp_path)
    assert app.cfg.get("daily_sync_pending") is False
    assert app.cfg.get("allowed_wifis") == []


def test_jogo_aberto_as_6_marca_pendente(tmp_path, monkeypatch):
    app = _app(tmp_path)
    _set_initial_done(app)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid) or True)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: True)
    app.run_daily_sync()
    assert calls == []  # jogo aberto: não sincronizou
    assert is_daily_pending(app.cfg) is True
    assert any("ficou pendente" in m for m in app._test_logs)
    # E o last_daily_sync fica marcado: o scheduler não volta a
    # disparar hoje — o pendente só resolve na descoberta.
    assert app.cfg["last_daily_sync"].startswith("20")


def test_pendente_dispara_na_descoberta_quando_o_jogo_fecha(
        tmp_path, monkeypatch):
    app = _app(tmp_path)
    _set_initial_done(app)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid) or True)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: True)
    app.run_daily_sync()
    assert is_daily_pending(app.cfg) is True
    # O jogo fechou e o celular apareceu na rede (gatilho 3).
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    app.reconcilers = {}
    app._on_discover("192.168.0.5")
    assert calls == ["windwaker-hd"]  # o sync diário correu agora
    assert is_daily_pending(app.cfg) is False
    assert any("pendente" in m and "celular voltou" in m
               for m in app._test_logs)


def test_pendente_continua_se_o_jogo_ainda_estiver_aberto(
        tmp_path, monkeypatch):
    app = _app(tmp_path)
    _set_initial_done(app)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid) or True)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: True)
    app.run_daily_sync()
    assert is_daily_pending(app.cfg) is True
    app.reconcilers = {}
    app._on_discover("192.168.0.5")  # jogo AINDA aberto
    assert calls == []
    assert is_daily_pending(app.cfg) is True  # continua pendente


def test_celular_nunca_visto_marca_pendente_mesmo_com_sync_local(
        tmp_path, monkeypatch):
    # O sync local correu (jogo fechado), mas o celular nunca foi
    # visto desde o arranque: o save dele ainda não está no store.
    app = _app(tmp_path)
    _set_initial_done(app)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid) or True)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    app.run_daily_sync()
    assert calls == ["windwaker-hd"]
    assert is_daily_pending(app.cfg) is True
    # Quando o celular aparece, o pendente dispara e resolve.
    app.reconcilers = {}
    app._on_discover("192.168.0.5")
    assert calls == ["windwaker-hd", "windwaker-hd"]
    assert is_daily_pending(app.cfg) is False


def test_celular_ja_visto_nao_marca_pendente(tmp_path, monkeypatch):
    app = _app(tmp_path)
    _set_initial_done(app)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid) or True)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    app.phone_last_seen = ("192.168.0.5", time.time())
    app.run_daily_sync()
    assert calls == ["windwaker-hd"]
    assert is_daily_pending(app.cfg) is False


def test_sync_inicial_por_fazer_nao_marca_pendente(tmp_path, monkeypatch):
    # Salto permanente: não se resolve sozinho, por isso não fica
    # pendente (o celular já foi visto, para isolar o motivo).
    app = _app(tmp_path)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid) or True)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    app.phone_last_seen = ("192.168.0.5", time.time())
    app.run_daily_sync()
    assert calls == []
    assert is_daily_pending(app.cfg) is False


def test_wifi_fora_da_permitida_marca_pendente(tmp_path, monkeypatch):
    app = _app(tmp_path)
    app.cfg["allowed_wifis"] = ["CasaDoHarley"]
    _set_initial_done(app)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid) or True)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    monkeypatch.setattr(app_mod, "current_ssid", lambda: "WifiDoVizinho")
    app.run_daily_sync()
    assert calls == []
    assert is_daily_pending(app.cfg) is True
    assert any("fora da Wi-Fi permitida" in m for m in app._test_logs)


def test_sync_manual_completo_resolve_o_pendente(tmp_path, monkeypatch):
    app = _app(tmp_path)
    _set_initial_done(app)
    set_daily_pending(app.cfg, True)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    # O sync manual precisa de um watcher (ou falha a arrancar os
    # serviços sem servidor): simula-se o watcher.
    watcher = type("W", (), {
        "sync_store_to_game": lambda self, why: None,
        "sync_game_to_store": lambda self, why: None})()
    app.watchers = {"windwaker-hd": watcher}
    assert app.sync_now() is True
    assert is_daily_pending(app.cfg) is False
    assert any("pendente resolvido pelo sync manual" in m
               for m in app._test_logs)


def test_run_pending_daily_sync_sem_pendente_nao_faz_nada(tmp_path):
    app = _app(tmp_path)
    assert app.run_pending_daily_sync() is True
    assert is_daily_pending(app.cfg) is False


def test_scheduler_nao_re_dispara_no_mesmo_dia(tmp_path, monkeypatch):
    # last_daily_sync marcado (mesmo com pendente): o scheduler só
    # volta a correr amanhã; o pendente resolve-se na descoberta.
    from datetime import datetime as _dt
    from recomp_sync.daily import DailySyncScheduler, should_run_daily
    app = _app(tmp_path)
    _set_initial_done(app)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: True)
    app.run_daily_sync()
    assert is_daily_pending(app.cfg) is True
    last = app.cfg["last_daily_sync"]
    assert should_run_daily(_dt.fromisoformat(last), _dt.now()) is False
    sched = DailySyncScheduler(app, log=app.log)
    assert sched.check_once(_dt.now()) is False

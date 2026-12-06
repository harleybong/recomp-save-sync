"""Testes do sync diário das 06:00 (versão 1.0) — recomp_sync/daily.py.

Regras:
- Uma vez por dia, às 06:00 (hora local do PC) ou no próximo arranque
  depois das 06:00, se o sync de hoje ainda não correu (PC desligado
  ou suspenso às 06:00). Antes das 06:00, nunca corre.
- Só jogos ativados com pasta, sync inicial feito, jogo fechado e
  compatibilidade do save verificada (ou já confirmada pelo utilizador).
- Sem popup às 6 da manhã: só fica no Registro ("Último sync diário:").
Corre com: python -m pytest tests/ -v
"""
import json
import sys
from datetime import datetime, timedelta
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as app_mod  # noqa: E402
from app import App  # noqa: E402
from recomp_sync.daily import DailySyncScheduler, should_run_daily  # noqa: E402


def _dt(day: int, hour: int, minute: int = 0) -> datetime:
    return datetime(2026, 12, 5 + day, hour, minute)


# -- decisão pura: should_run_daily -------------------------------------

def test_antes_das_6_nunca_corre():
    assert should_run_daily(None, _dt(0, 5, 59)) is False
    assert should_run_daily(_dt(-1, 6, 0), _dt(0, 0, 30)) is False
    assert should_run_daily(_dt(-1, 6, 0), _dt(0, 5, 0)) is False


def test_as_6_sem_ultimo_sync_corre():
    assert should_run_daily(None, _dt(0, 6, 0)) is True
    assert should_run_daily(None, _dt(0, 6, 1)) is True
    assert should_run_daily(None, _dt(0, 9, 30)) is True


def test_as_6_com_sync_de_ontem_corre_uma_vez():
    # PC desligado às 06:00: corre no arranque, uma vez.
    assert should_run_daily(_dt(-1, 6, 5), _dt(0, 8, 0)) is True
    assert should_run_daily(_dt(-1, 23, 59), _dt(0, 6, 0)) is True


def test_depois_das_6_ja_feito_hoje_nao_repete():
    assert should_run_daily(_dt(0, 6, 5), _dt(0, 6, 30)) is False
    assert should_run_daily(_dt(0, 6, 5), _dt(0, 23, 59)) is False
    assert should_run_daily(_dt(0, 7, 0), _dt(0, 7, 0)) is False


def test_ultimo_sync_no_futuro_nao_corre():
    # Relógio andou para trás (ou data inválida): não correr.
    assert should_run_daily(_dt(1, 6, 0), _dt(0, 8, 0)) is False


# -- scheduler + App ------------------------------------------------------

def _app(tmp_path: Path, games: list[dict] | None = None,
         custom_games: list[dict] | None = None) -> App:
    cfg = {
        "games": games if games is not None else
        [{"game_id": "windwaker-hd", "enabled": True, "game_folder": ""}],
        "custom_games": custom_games or [],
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


def test_config_nova_traz_daily_sync_ligado(tmp_path):
    app = _app(tmp_path)
    assert app.cfg.get("daily_sync_enabled") is True
    assert app.cfg.get("last_daily_sync") == ""
    assert app.cfg.get("compat_confirmed") == []


def test_scheduler_desligado_nao_faz_nada(tmp_path, monkeypatch):
    app = _app(tmp_path)
    app.cfg["daily_sync_enabled"] = False
    calls: list[str] = []
    monkeypatch.setattr(app, "run_daily_sync", lambda: calls.append("x"))
    sched = DailySyncScheduler(app, log=app.log)
    assert sched.check_once(_dt(0, 8, 0)) is False
    assert calls == []


def test_scheduler_corre_uma_vez_por_dia(tmp_path, monkeypatch):
    app = _app(tmp_path)
    calls: list[str] = []
    monkeypatch.setattr(app, "run_daily_sync", lambda: calls.append("x"))
    sched = DailySyncScheduler(app, log=app.log)
    assert sched.check_once(_dt(0, 6, 0)) is True
    assert calls == ["x"]
    # Segunda verificação no mesmo dia: já não corre (o scheduler
    # real leria last_daily_sync da config; aqui simula-se o registo).
    app.cfg["last_daily_sync"] = _dt(0, 6, 0).strftime("%Y-%m-%dT%H:%M:%S")
    assert sched.check_once(_dt(0, 6, 1)) is False
    assert calls == ["x"]


def _app_with_game(tmp_path: Path) -> tuple[App, Path]:
    game = tmp_path / "game"
    (game / "data" / "save" / "user").mkdir(parents=True)
    app = _app(tmp_path, games=[{
        "game_id": "windwaker-hd", "enabled": True,
        "game_folder": str(game)}])
    return app, game


def test_run_daily_sync_salta_sync_inicial_por_fazer(tmp_path, monkeypatch):
    app, _game = _app_with_game(tmp_path)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid))
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    app.run_daily_sync()
    assert calls == []  # sem escolha da origem, não sincroniza
    assert any("sync inicial por fazer" in m for m in app._test_logs)
    assert app.cfg["last_daily_sync"].startswith("20")
    assert any(m.startswith("Último sync diário: ")
               for m in app._test_logs)


def test_run_daily_sync_salta_jogo_aberto(tmp_path, monkeypatch):
    app, _game = _app_with_game(tmp_path)
    app._set_initial("windwaker-hd", "pc", done=True)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid))
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: True)
    app.run_daily_sync()
    assert calls == []
    assert any("o jogo está aberto" in m for m in app._test_logs)


def test_run_daily_sync_salta_compat_desconhecida(tmp_path, monkeypatch):
    game = tmp_path / "game"
    (game / "data" / "save").mkdir(parents=True)
    custom = [{
        "game_id": "jogo-desconhecido", "name": "Jogo Desconhecido",
        "pc_save_rel": "data/save",
        "android_save_path": "/storage/emulated/0/Android/data/com.x/files/save",
        "android_package": "com.x",
        "pc_process_names": ["Jogo.exe"],
        "include": ["*"], "enabled": True,
    }]
    app = _app(tmp_path,
               games=[{"game_id": "jogo-desconhecido", "enabled": True,
                       "game_folder": str(game)}],
               custom_games=custom)
    app._set_initial("jogo-desconhecido", "pc", done=True)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid))
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    app.run_daily_sync()
    assert calls == []  # compat "unknown" e sem confirmação: salta
    assert any("compatibilidade do save não verificada" in m
               for m in app._test_logs)
    # Depois de confirmar a compatibilidade uma vez, o sync diário passa.
    app.confirm_compat("jogo-desconhecido")
    app.run_daily_sync()
    assert calls == ["jogo-desconhecido"]


def test_run_daily_sync_sincroniza_jogo_verificado(tmp_path, monkeypatch):
    app, _game = _app_with_game(tmp_path)
    app._set_initial("windwaker-hd", "pc", done=True)
    calls: list[str] = []
    monkeypatch.setattr(app, "sync_now", lambda gid=None: calls.append(gid))
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    app.run_daily_sync()
    # Wind Waker é "compatible" na base: sincroniza sem confirmação.
    assert calls == ["windwaker-hd"]
    assert any(m.startswith("Último sync diário: ")
               for m in app._test_logs)

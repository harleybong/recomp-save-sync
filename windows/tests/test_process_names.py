"""Testes do aviso do nome do processo (lado Windows) — app.py.

Regras:
- O nome do processo tem de ser o EXATO do Gerenciador de Tarefas
  (ex.: wwhd.exe). Ao salvar o jogo (restart dos serviços), se
  nenhum dos nomes informados estiver a rodar, fica um aviso no
  Registro; o cartão mostra o aviso até o jogo ser visto a rodar
  uma vez (aí o nome fica confirmado e guardado na config).
Corre com: python -m pytest tests/ -v
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as app_mod  # noqa: E402
from app import App, process_warning_text  # noqa: E402
from recomp_sync.profiles import GameProfile, get_game  # noqa: E402


def _app(tmp_path: Path) -> App:
    game = tmp_path / "game"
    (game / "data" / "save" / "user").mkdir(parents=True)
    cfg = {
        "games": [{"game_id": "windwaker-hd", "enabled": True,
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


def test_process_warning_text_sem_confirmacao():
    profile = get_game("windwaker-hd")
    assert profile is not None
    text = process_warning_text(profile, process_seen=False)
    assert text is not None
    assert "wwhd.exe" in text
    assert "Gerenciador de Tarefas" in text


def test_process_warning_text_confirmado_ou_sem_nomes_e_none():
    profile = get_game("windwaker-hd")
    assert profile is not None
    assert process_warning_text(profile, process_seen=True) is None
    sem_nomes = GameProfile("x", "X", "data/save", "/android/save", "com.x")
    assert process_warning_text(sem_nomes, process_seen=False) is None


def test_check_process_names_avisa_quando_nada_e_detetado(
        tmp_path, monkeypatch):
    app = _app(tmp_path)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: False)
    assert app.check_process_names("windwaker-hd") is False
    assert any("não consegui confirmar o nome" in m
               for m in app._test_logs)
    assert any("wwhd.exe" in m for m in app._test_logs)
    # O cartão continua a avisar (o nome ainda não foi confirmado).
    assert app.game_state["windwaker-hd"]["process_seen"] is False


def test_check_process_names_confirma_quando_o_processo_existe(
        tmp_path, monkeypatch):
    app = _app(tmp_path)
    monkeypatch.setattr(app_mod, "is_process_running", lambda names: True)
    assert app.check_process_names("windwaker-hd") is True
    assert any("nome confirmado" in m for m in app._test_logs)
    assert app.game_state["windwaker-hd"]["process_seen"] is True
    # Guardado na config: depois de reiniciar, já não avisa.
    saved = json.loads((tmp_path / "config.json").read_text())
    assert saved["games"][0]["process_verified"] is True


def test_game_opened_marca_o_processo_como_visto(tmp_path):
    app = _app(tmp_path)
    assert app.game_state["windwaker-hd"]["process_seen"] is False
    app.on_game_event("windwaker-hd", "game_opened", {})
    assert app.game_state["windwaker-hd"]["process_seen"] is True
    saved = json.loads((tmp_path / "config.json").read_text())
    assert saved["games"][0]["process_verified"] is True
    # E o aviso do cartão desaparece.
    profile = get_game("windwaker-hd")
    assert profile is not None
    assert process_warning_text(profile, process_seen=True) is None


def test_check_process_names_sem_nomes_avisa(tmp_path):
    app = _app(tmp_path)
    app.cfg["custom_games"] = [{
        "game_id": "sem-processo", "name": "Sem Processo",
        "pc_save_rel": "data/save",
        "android_save_path": "/android/save",
        "android_package": "com.x",
        "pc_process_names": [],
    }]
    app.cfg["games"].append(
        {"game_id": "sem-processo", "enabled": True, "game_folder": ""})
    assert app.check_process_names("sem-processo") is False
    assert any("sem nomes de processo configurados" in m
               for m in app._test_logs)

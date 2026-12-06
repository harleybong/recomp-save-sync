"""Testes da home só com jogos instalados (1.1.1).

Regra (pedido do Harley): na tela inicial só aparecem os jogos
instalados — os não instalados não poluem a home, mas continuam
na biblioteca ("Escolher jogo") e no sync. Instalado, no Windows,
= pasta do jogo configurada e existente no disco (ou o executável
do jogo encontrado dentro dela).
Corre com: python -m pytest tests/ -v
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from app import App  # noqa: E402


def _app(tmp_path: Path, games: list[dict]) -> App:
    cfg = {
        "games": games,
        "custom_games": [],
        "port": 0,
        "token": "teste",
        "store_root": str(tmp_path / "store"),
        "backup_root": str(tmp_path / "bk"),
        "theme": "light",
    }
    (tmp_path / "config.json").write_text(json.dumps(cfg), encoding="utf-8")
    app = App(config_path=tmp_path / "config.json")
    app.log = lambda msg: None  # noqa: E731
    return app


def test_installed_entries_mostra_so_pasta_existente(tmp_path):
    """Pasta existente aparece; pasta em falta e pasta vazia, não."""
    instalada = tmp_path / "Wind Waker HD"
    instalada.mkdir()
    app = _app(tmp_path, [
        {"game_id": "windwaker-hd", "enabled": True,
         "game_folder": str(instalada)},
        {"game_id": "windwaker-hd", "enabled": True,
         "game_folder": str(tmp_path / "Jogo Apagado")},
        {"game_id": "windwaker-hd", "enabled": True, "game_folder": ""},
    ])
    assert [e["game_folder"] for e in app.installed_entries()] == [str(instalada)]


def test_is_installed_sem_pasta_e_falso(tmp_path):
    app = _app(tmp_path, [
        {"game_id": "windwaker-hd", "enabled": True, "game_folder": ""},
    ])
    (entry,) = app.game_entries()
    assert app.is_installed(entry) is False


def test_is_installed_pasta_apagada_e_falso(tmp_path):
    app = _app(tmp_path, [
        {"game_id": "windwaker-hd", "enabled": True,
         "game_folder": str(tmp_path / "nao-existe")},
    ])
    (entry,) = app.game_entries()
    assert app.is_installed(entry) is False


def test_is_installed_pasta_existente_e_verdadeiro(tmp_path):
    pasta = tmp_path / "Jogo"
    pasta.mkdir()
    app = _app(tmp_path, [
        {"game_id": "windwaker-hd", "enabled": True,
         "game_folder": str(pasta)},
    ])
    (entry,) = app.game_entries()
    assert app.is_installed(entry) is True


def test_game_entries_continua_com_todos_os_jogos(tmp_path):
    """O filtro é só da home: game_entries() não perde ninguém."""
    instalada = tmp_path / "Jogo"
    instalada.mkdir()
    app = _app(tmp_path, [
        {"game_id": "windwaker-hd", "enabled": True,
         "game_folder": str(instalada)},
        {"game_id": "windwaker-hd", "enabled": True,
         "game_folder": str(tmp_path / "Jogo Apagado")},
    ])
    assert len(app.game_entries()) == 2
    assert len(app.installed_entries()) == 1


def _app_custom(tmp_path: Path, games: list[dict],
                custom: list[dict]) -> App:
    cfg = {
        "games": games,
        "custom_games": custom,
        "port": 0,
        "token": "teste",
        "store_root": str(tmp_path / "store"),
        "backup_root": str(tmp_path / "bk"),
        "theme": "light",
    }
    (tmp_path / "config.json").write_text(json.dumps(cfg), encoding="utf-8")
    app = App(config_path=tmp_path / "config.json")
    app.log = lambda msg: None  # noqa: E731
    return app


def test_is_installed_save_existente_com_pasta_desatualizada(tmp_path):
    """Correção 1.1.1 (Wind Waker sumiu da home): um jogo que
    sincroniza é um jogo instalado — se a pasta do save resolvida
    existe, conta como instalado mesmo com a pasta do jogo na config
    vazia ou apagada."""
    save = tmp_path / "saves" / "user"
    save.mkdir(parents=True)
    custom = [{
        "game_id": "jogo-teste",
        "name": "Jogo Teste",
        "pc_save_rel": str(save),  # absoluto: resolve sem a pasta do jogo
        "android_save_path": "",
        "android_package": "",
        "pc_process_names": [],
        "enabled": True,
    }]
    app = _app_custom(tmp_path, [
        {"game_id": "jogo-teste", "enabled": True,
         "game_folder": str(tmp_path / "pasta-apagada")},
    ], custom)
    (entry,) = app.game_entries()
    assert app.is_installed(entry) is True
    assert len(app.installed_entries()) == 1


def test_is_installed_save_relativo_existente_com_pasta_vazia(
        tmp_path, monkeypatch):
    """Pasta do jogo vazia, mas o save existe no caminho relativo
    (mesma resolução que o sync usa): instalado."""
    (tmp_path / "data" / "save" / "user").mkdir(parents=True)
    monkeypatch.chdir(tmp_path)
    custom = [{
        "game_id": "jogo-teste",
        "name": "Jogo Teste",
        "pc_save_rel": "data/save/user",
        "android_save_path": "",
        "android_package": "",
        "pc_process_names": [],
        "enabled": True,
    }]
    app = _app_custom(tmp_path, [
        {"game_id": "jogo-teste", "enabled": True, "game_folder": ""},
    ], custom)
    (entry,) = app.game_entries()
    assert app.is_installed(entry) is True

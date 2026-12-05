"""Testes multi-jogo: perfis genéricos, include e migração de config."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from wwhd_sync.profiles import GameProfile, all_games, get_game  # noqa: E402
from wwhd_sync.sync_core import scan_folder  # noqa: E402


def test_windwaker_e_perfil_preconfigurado():
    g = get_game("windwaker-hd")
    assert g is not None
    assert g.android_package == "org.wwhdrecomp.app"
    assert g.pc_save_rel == "data/save/user"
    assert g.include == ["*"]


def test_pc_save_folder_relativa_e_absoluta(tmp_path):
    g = GameProfile("x", "X", "data/save/user", "/android/save", "com.x")
    assert g.pc_save_folder(tmp_path / "Jogo") == tmp_path / "Jogo" / "data" / "save" / "user"
    # Caminho absoluto: no Linux, "/jogos/..."; no Windows, "C:/Jogos/..."
    # (Path.is_absolute() depende do SO — o comportamento é o mesmo.)
    g2 = GameProfile("y", "Y", "/jogos/x/save", "/android/save", "com.y")
    assert g2.pc_save_folder(tmp_path) == Path("/jogos/x/save")


def test_include_filtra_arquivos(tmp_path):
    folder = tmp_path / "save"
    folder.mkdir()
    (folder / "cking.sav").write_text("a")
    (folder / "notas.txt").write_text("b")
    assert len(scan_folder(folder, ["*.sav"])) == 1
    assert len(scan_folder(folder, ["*"])) == 2
    assert len(scan_folder(folder, None)) == 2


def test_custom_game_substitui_e_adiciona():
    customs = [{
        "game_id": "outro",
        "name": "Outro",
        "pc_save_rel": "data/save",
        "android_save_path": "/storage/emulated/0/Android/data/com.outro/files/save",
        "android_package": "com.outro",
        "pc_process_names": ["Outro.exe"],
        "include": ["*.sav"],
        "enabled": True,
    }]
    games = all_games(customs)
    assert get_game("windwaker-hd", customs) is not None
    outro = get_game("outro", customs)
    assert outro is not None and outro.include == ["*.sav"]
    assert outro.pc_process_names == ["Outro.exe"]


def test_from_dict_tolerante_a_falta_de_campos():
    g = GameProfile.from_dict({"game_id": "minimo"})
    assert g.include == ["*"] and g.enabled is True
    assert g.pc_process_names == []

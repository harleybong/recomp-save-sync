"""Testes multi-jogo: perfis genéricos, include e migração de config."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from recomp_sync.profiles import GameProfile, all_games, get_game  # noqa: E402
from recomp_sync.sync_core import scan_folder  # noqa: E402


def test_windwaker_e_perfil_preconfigurado():
    g = get_game("windwaker-hd")
    assert g is not None
    assert g.android_package == "org.wwhdrecomp.app"
    assert g.pc_save_rel == "data/save/user"
    assert g.include == ["*"]
    # wwhd.exe é o executável REAL no PC do Harley — tem de estar
    # primeiro na lista (o watcher procura estes nomes no Windows).
    assert g.pc_process_names[0] == "wwhd.exe"
    assert "Wind Waker HD.exe" in g.pc_process_names


def test_pc_save_folder_relativa_e_absoluta(tmp_path):
    g = GameProfile("x", "X", "data/save/user", "/android/save", "com.x")
    assert g.pc_save_folder(tmp_path / "Jogo") == tmp_path / "Jogo" / "data" / "save" / "user"
    # Caminho absoluto: POSIX no Linux, com unidade no Windows.
    # (Um caminho enraizado "/jogos/..." é drive-relative no Windows,
    # por isso o teste usa a forma absoluta de cada SO.)
    abs_rel = "C:/jogos/x/save" if sys.platform.startswith("win") else "/jogos/x/save"
    g2 = GameProfile("y", "Y", abs_rel, "/android/save", "com.y")
    assert g2.pc_save_folder(tmp_path) == Path(abs_rel)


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

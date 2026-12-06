"""Testes da base de recomps e da compatibilidade do save (versão 1.0).

Regras (lista recolhida em 2026-12-05 em quiverlauncher.com e
recomphaven.com — NÃO inventar dados):
- recomp_sync/recomps.json tem 23 entradas; a primeira é o Wind Waker,
  verificado, com pacote/caminhos reais e save "compatible".
- Todas as outras têm pacote/caminhos/processos a null, verified false,
  save_compatibility "unknown" e a nota de compatibilidade por verificar,
  EXCETO o Breath of the Wild (1.1.0): pacote, processo do PC e pasta
  de save do PC conhecidos (Savage Wind Recomp / BOTWRecompAndroid),
  mas com o subdiretório exato do save no Android ainda por confirmar
  e save "unknown" — por isso verified continua false.
- compatibility_for(): Wind Waker -> ("compatible", nota); jogos da
  base sem verificar -> ("unknown", nota padrão); jogo desconhecido
  (nem base, nem perfil) -> ("unknown", nota padrão).
- compatibility_label(): texto e cor do rótulo por estado.
Corre com: python -m pytest tests/ -v
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from app import compatibility_label  # noqa: E402
from recomp_sync.profiles import (  # noqa: E402
    COMPAT_UNKNOWN_NOTE,
    compatibility_for,
    get_game,
    load_recomps,
)


def test_recomps_tem_23_entradas_e_windwaker_primeiro():
    entries = load_recomps()
    assert len(entries) == 23
    assert entries[0]["id"] == "windwaker-hd"
    assert entries[0]["verified"] is True
    assert len({e["id"] for e in entries}) == 23  # ids únicos


def test_windwaker_verificado_com_dados_reais():
    w = load_recomps()[0]
    assert w["name"].startswith("The Legend of Zelda: The Wind Waker HD Recomp")
    assert w["android_package"] == "org.wwhdrecomp.app"
    # Caminho real (0.1.6): files/save/user — NÃO files/data/save/user.
    assert w["android_save_path"] == (
        "/storage/emulated/0/Android/data/org.wwhdrecomp.app/files/save/user")
    assert w["pc_save_rel"] == "data/save/user"
    assert w["pc_process_names"] == ["wwhd.exe", "Wind Waker HD.exe",
                                     "WindWakerHD.exe"]
    assert w["source"] == "quiverlauncher.com"
    assert w["url"] == (
        "https://quiverlauncher.com/apps/the-legend-of-zelda-the-wind-waker"
        "-hd-tloz-tww-hd-recompiled-android")
    assert w["save_compatibility"] == "compatible"


def test_outros_por_confirmar_sem_dados_inventados():
    for e in load_recomps()[1:]:
        assert e["verified"] is False, e["id"]
        assert e["save_compatibility"] == "unknown", e["id"]
        if e["id"] == "breath-of-the-wild":
            # Exceção (1.1.0): pacote, processo e pasta de save do PC
            # conhecidos, mas o subdiretório exato do save no Android
            # ainda está por confirmar — verified continua false.
            assert e["android_package"] == "com.botwrecomp.android"
            assert e["pc_save_rel"] == "save"
            assert e["pc_process_names"] == ["savagewind.exe"]
            assert e["note"].startswith("a confirmar"), e["id"]
            assert "por confirmar" in e["compatibility_note"], e["id"]
            continue
        assert e["android_package"] is None, e["id"]
        assert e["android_save_path"] is None, e["id"]
        assert e["pc_save_rel"] is None, e["id"]
        assert e["pc_process_names"] is None, e["id"]
        assert e["note"].startswith("a confirmar"), e["id"]
        assert e["compatibility_note"] == COMPAT_UNKNOWN_NOTE, e["id"]


def test_botw_por_confirmar_com_dados_conhecidos():
    """Breath of the Wild (1.1.0): dados conhecidos sem inventar o
    subdiretório do save — o perfil nasce desativado até confirmar."""
    botw = next(e for e in load_recomps()
                if e["id"] == "breath-of-the-wild")
    assert botw["verified"] is False
    assert botw["save_compatibility"] == "unknown"
    assert botw["android_save_path"] == (
        "/storage/emulated/0/Android/data/com.botwrecomp.android/files")
    assert botw["url"] == "https://github.com/mamcjr/BOTWRecompAndroid"
    g = get_game("breath-of-the-wild")
    assert g is not None
    assert g.enabled is False  # desativado até confirmar o subdiretório
    assert g.pc_process_names == ["savagewind.exe"]
    assert g.pc_save_rel == "save"
    assert g.save_compatibility == "unknown"
    status, _ = compatibility_for("breath-of-the-wild")
    assert status == "unknown"


def test_recomps_tem_os_jogos_esperados():
    ids = {e["id"] for e in load_recomps()}
    for expected in (
            "breath-of-the-wild",
            "windwaker-hd-android-enhanced", "windwaker-hd-plus-android",
            "zelda64-recompiled-android", "banjo-recompiled-android",
            "goemon64recomp-android", "2ship2harkinian-android",
            "spaghettikart-android", "starship-android",
            "perfect-dark-android", "ctr-native-android",
            "lighthouse-android", "sma3-recomp-android",
            "sonic-r-android", "jillandroid", "silksong-android",
            "super-mario-bros-wonder-recomp", "daytona-usa-recomp",
            "phantom-hourglass-recomp", "pepsiman-recompiled",
            "fzero-gx-recomp", "dusklight-twilight-princess"):
        assert expected in ids, expected
    haven = [e for e in load_recomps()
             if e["source"].startswith("recomphaven.com")]
    assert len(haven) == 6  # Wonder, Daytona, Hourglass, Pepsiman, F-Zero, Dusklight
    wonder = next(e for e in haven if e["id"] == "super-mario-bros-wonder-recomp")
    assert wonder["url"] == "https://recomphaven.com/games/super-mario-bros-wonder/"


def test_load_recomps_ficheiro_em_falta_e_vazio(tmp_path):
    assert load_recomps(tmp_path / "nao-existe.json") == []
    bad = tmp_path / "mau.json"
    bad.write_text("{isto não é json", encoding="utf-8")
    assert load_recomps(bad) == []


def test_perfil_windwaker_consistente_com_a_base():
    g = get_game("windwaker-hd")
    assert g is not None
    assert g.android_save_path.endswith("files/save/user")
    assert "files/data/save/user" not in g.android_save_path
    assert g.save_compatibility == "compatible"


def test_compatibility_for():
    status, note = compatibility_for("windwaker-hd")
    assert status == "compatible"
    assert "primeiro sync" in note
    status, note = compatibility_for("silksong-android")
    assert status == "unknown"
    assert note == COMPAT_UNKNOWN_NOTE
    # Jogo que não está na base nem nos perfis: unknown, nota padrão.
    status, note = compatibility_for("jogo-que-nao-existe")
    assert (status, note) == ("unknown", COMPAT_UNKNOWN_NOTE)


def test_compatibility_for_perfil_personalizado():
    custom = [{
        "game_id": "meu-jogo", "name": "Meu Jogo",
        "pc_save_rel": "data/save",
        "android_save_path": "/android/save",
        "android_package": "com.x",
        "save_compatibility": "partial",
        "compatibility_note": "Só o slot 1 é igual nos dois lados.",
    }]
    assert compatibility_for("meu-jogo", custom) == (
        "partial", "Só o slot 1 é igual nos dois lados.")
    # Sem campos de compatibilidade: unknown + nota padrão.
    custom2 = [{"game_id": "outro", "name": "Outro"}]
    assert compatibility_for("outro", custom2) == (
        "unknown", COMPAT_UNKNOWN_NOTE)


def test_compatibility_label():
    text, color = compatibility_label("compatible")
    assert text == "✓ Save compatível PC ↔ Android"
    assert color == "ok"
    text, color = compatibility_label("partial", "Só o slot 1.")
    assert text == "Compatibilidade parcial: Só o slot 1."
    assert color == "warn"
    text, color = compatibility_label("unknown", COMPAT_UNKNOWN_NOTE)
    assert text == "⚠ Compatibilidade não verificada"
    assert color == "warn"
    # Estado inválido: tratado como unknown.
    assert compatibility_label("inventado")[0].startswith("⚠")

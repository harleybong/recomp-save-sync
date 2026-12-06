"""Testes do redesign 1.1: estado efetivo do cartão, textos de estado
traduzidos, idioma/tema por omissão e persistência da escolha de idioma.

Corre com: python -m pytest tests/ -v
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as app_mod  # noqa: E402
from app import App  # noqa: E402


def test_status_text_pt_e_en():
    assert app_mod.status_text("synced", "pt") == "Sincronizado"
    assert app_mod.status_text("synced", "en") == "Synced"
    assert app_mod.status_text("open", "en") == "Game open"
    assert app_mod.status_text("wifi_blocked", "pt") == "Fora da Wi-Fi"
    assert app_mod.status_text("wifi_blocked", "en") == "Outside allowed Wi-Fi"
    # Estado desconhecido: cai para "Nunca sincronizado", nunca rebenta.
    assert app_mod.status_text("inventado", "pt") == "Nunca sincronizado"


def test_status_color_key():
    assert app_mod.status_color_key("synced") == "ok"
    assert app_mod.status_color_key("error") == "error"
    assert app_mod.status_color_key("open") == "warn"
    assert app_mod.status_color_key("wifi_blocked") == "warn"


def test_effective_card_status_wifi_blocked():
    # Fora da Wi-Fi permitida, o cartão mostra "Fora da Wi-Fi" em vez
    # do estado do jogo…
    assert app_mod.effective_card_status("synced", True) == "wifi_blocked"
    assert app_mod.effective_card_status("never", True) == "wifi_blocked"
    assert app_mod.effective_card_status("pending", True) == "wifi_blocked"
    assert app_mod.effective_card_status("awaiting_initial", True) == "wifi_blocked"
    assert app_mod.effective_card_status("disabled", True) == "wifi_blocked"
    # …exceto quando a informação do jogo é mais urgente.
    assert app_mod.effective_card_status("open", True) == "open"
    assert app_mod.effective_card_status("syncing", True) == "syncing"
    assert app_mod.effective_card_status("error", True) == "error"
    # Na Wi-Fi permitida, o estado do jogo passa tal como está.
    assert app_mod.effective_card_status("synced", False) == "synced"
    assert app_mod.effective_card_status("open", False) == "open"


def test_direction_text_pt_e_en():
    assert app_mod.direction_text("PC", "pt") == "Mais recente: PC"
    assert app_mod.direction_text("PC", "en") == "Newest: PC"
    assert app_mod.direction_text("Celular", "en") == "Newest: phone"
    assert app_mod.direction_text("ambos", "en") == "Changes on both sides"
    assert app_mod.direction_text("iguais", "pt") == "Saves iguais"
    assert app_mod.direction_text(None, "pt") == ""
    assert app_mod.direction_text("inventada", "pt") == ""


def test_fmt_last_sync_pt_e_en():
    from datetime import datetime, timedelta

    now = datetime.now()
    assert app_mod._fmt_last_sync(None, "pt") == "Ainda não sincronizado"
    assert app_mod._fmt_last_sync(None, "en") == "Not synced yet"
    assert app_mod._fmt_last_sync(now, "pt").startswith("Último sync: hoje, ")
    assert app_mod._fmt_last_sync(now, "en").startswith("Last sync: today, ")
    yesterday = now - timedelta(days=1)
    assert "ontem" in app_mod._fmt_last_sync(yesterday, "pt")
    assert "yesterday" in app_mod._fmt_last_sync(yesterday, "en")


def test_initial_button_traduzido_en():
    from recomp_sync.initial import STATE_DONE, STATE_PENDING

    text, enabled = app_mod.initial_button(
        True, True, "never", STATE_PENDING, None, lang="en")
    assert text == "Choose first-sync source"
    assert enabled is True
    text, enabled = app_mod.initial_button(
        True, True, "synced", STATE_DONE, "android", lang="en")
    assert text == "Sync now"
    # Por omissão continua português (compat com os testes antigos).
    text, _ = app_mod.initial_button(True, True, "never", STATE_PENDING, None)
    assert text == "Escolher origem do primeiro sync"


def test_compatibility_label_traduzido_en():
    text, color = app_mod.compatibility_label("compatible", lang="en")
    assert text == "✓ Save compatible PC ↔ Android"
    assert color == "ok"
    text, color = app_mod.compatibility_label("unknown", lang="en")
    assert text == "⚠ Compatibility not verified"
    assert color == "warn"


def test_tema_por_omissao_e_escuro(tmp_path):
    """1.1: instalações novas arrancam com o tema escuro."""
    cfg = tmp_path / "config.json"
    a = App(config_path=cfg)
    assert a.cfg["theme"] == "dark"
    # A escolha guardada continua a valer (não se impõe o escuro a
    # quem já escolheu o claro).
    a.cfg["theme"] = "light"
    a.save()
    b = App(config_path=cfg)
    assert b.cfg["theme"] == "light"


def test_idioma_por_omissao_e_auto_e_persiste(tmp_path):
    cfg = tmp_path / "config.json"
    a = App(config_path=cfg)
    assert a.cfg["language"] == "auto"
    assert a.tr.lang in ("pt", "en")
    assert a.set_language("en") == "en"
    assert a.tr.lang == "en"
    # Persistido no config.json e lido no arranque seguinte.
    saved = json.loads(cfg.read_text(encoding="utf-8"))
    assert saved["language"] == "en"
    b = App(config_path=cfg)
    assert b.cfg["language"] == "en"
    assert b.tr.lang == "en"
    assert b.set_language("pt") == "pt"
    assert b.tr.t("btn.settings") == "Configurações"


def test_paleta_escura_tem_todas_as_chaves():
    for name, palette in app_mod.THEMES.items():
        for key in ("bg", "surface", "text", "secondary", "border",
                    "accent", "accent_fg", "ok", "warn", "error", "muted"):
            assert key in palette, (name, key)

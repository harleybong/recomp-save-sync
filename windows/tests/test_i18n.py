"""Testes do i18n (versão 1.1): deteção do idioma do sistema, resolução
da escolha guardada e tradução PT/EN das strings principais da UI.

Corre com: python -m pytest tests/ -v
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from recomp_sync.i18n import (  # noqa: E402
    AUTO,
    DEFAULT_LANGUAGE,
    STRINGS,
    Translator,
    available_languages,
    detect_system_language,
    get_translator,
    resolve_language,
)


def test_resolve_language_auto_segue_o_sistema(monkeypatch):
    monkeypatch.setattr("recomp_sync.i18n.locale.getlocale",
                        lambda: ("en_US", "UTF-8"))
    assert resolve_language("auto") == "en"
    assert resolve_language("") == "en"
    assert resolve_language(None) == "en"


def test_resolve_language_pt_por_omissao_quando_o_sistema_e_outro(monkeypatch):
    # Sistema em alemão/francês/espanhol -> português (padrão).
    monkeypatch.setattr("recomp_sync.i18n.locale.getlocale",
                        lambda: ("de_DE", "UTF-8"))
    assert resolve_language("auto") == "pt"
    monkeypatch.setattr("recomp_sync.i18n.locale.getlocale",
                        lambda: ("es_ES", "UTF-8"))
    assert resolve_language("auto") == "pt"


def test_resolve_language_escolha_manual_ganha_do_sistema(monkeypatch):
    monkeypatch.setattr("recomp_sync.i18n.locale.getlocale",
                        lambda: ("en_US", "UTF-8"))
    assert resolve_language("pt") == "pt"
    monkeypatch.setattr("recomp_sync.i18n.locale.getlocale",
                        lambda: ("pt_BR", "UTF-8"))
    assert resolve_language("en") == "en"


def test_resolve_language_valor_desconhecido_cai_para_portugues():
    assert resolve_language("fr") == "pt"
    assert resolve_language("xx") == "pt"
    assert resolve_language(123) == "pt"


def test_detect_system_language_sem_locale_cai_para_portugues(monkeypatch):
    monkeypatch.setattr("recomp_sync.i18n.locale.getlocale",
                        lambda: (None, None))
    for var in ("LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"):
        monkeypatch.delenv(var, raising=False)
    assert detect_system_language() == "pt"


def test_translator_traduz_e_faz_fallback_para_portugues():
    tr = Translator("en")
    assert tr.lang == "en"
    assert tr.t("btn.settings") == "Settings"
    assert tr.t("status.synced") == "Synced"
    assert tr.t("card.sync_now") == "Sync now"
    # Chave em falta: devolve a chave, nunca rebenta.
    assert tr.t("chave.que.nao.existe") == "chave.que.nao.existe"


def test_translator_pt_e_o_padrao():
    tr = Translator()
    assert tr.lang in ("pt", "en")  # "auto": segue o sistema desta máquina
    assert Translator("pt").t("btn.settings") == "Configurações"


def test_translator_interpolacao():
    tr = Translator("en")
    assert tr.t("conn.server", ip="192.168.0.5", port=8765) == (
        "●  Server running — 192.168.0.5:8765")
    tr_pt = Translator("pt")
    assert tr_pt.t("update.up_to_date", version="1.0.2") == (
        "Você já tem a versão mais recente (1.0.2).")


def test_translator_set_language():
    tr = Translator("pt")
    assert tr.set_language("en") == "en"
    assert tr.t("btn.settings") == "Settings"
    assert tr.set_language("auto") in ("pt", "en")
    # Valor desconhecido: a língua efetiva cai para português.
    assert tr.set_language("fr") == "pt"


def test_todas_as_chaves_pt_tem_traducao_en():
    """Nenhuma string principal da UI fica sem tradução em inglês."""
    missing = [k for k, v in STRINGS.items() if "en" not in v or not v["en"]]
    assert missing == []


def test_todas_as_chaves_en_tem_texto_pt():
    missing = [k for k, v in STRINGS.items() if "pt" not in v or not v["pt"]]
    assert missing == []


def test_available_languages_tem_pt_e_en():
    langs = dict(available_languages())
    assert set(langs) == {"pt", "en"}
    assert langs["pt"] == "Português"


def test_detect_system_language_ignora_langid_ingles_no_windows(monkeypatch):
    """Regressão (build 1.1.0, 2ª tentativa): num Windows em inglês, um
    locale sem suporte (ou ausente) cai para português — o LANGID da UI
    do Windows não pode sobrepor a regra documentada ("noutro idioma,
    cai para português"). No runner do CI (windows-latest, en-US) isto
    falhava: devolvia "en" em vez de "pt"."""
    import ctypes
    import types

    class _FakeKernel32:
        def GetUserDefaultUILanguage(self):
            return 0x0409  # en-US

    monkeypatch.setattr(sys, "platform", "win32")
    monkeypatch.setattr(ctypes, "windll",
                        types.SimpleNamespace(kernel32=_FakeKernel32()),
                        raising=False)
    for var in ("LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"):
        monkeypatch.delenv(var, raising=False)
    monkeypatch.setattr("recomp_sync.i18n.locale.getlocale",
                        lambda: ("de_DE", "UTF-8"))
    assert detect_system_language() == "pt"
    monkeypatch.setattr("recomp_sync.i18n.locale.getlocale",
                        lambda: (None, None))
    assert detect_system_language() == "pt"


def test_get_translator_respeita_a_config():
    assert get_translator("pt").lang == "pt"
    assert get_translator("en").lang == "en"
    assert get_translator(AUTO).lang in ("pt", "en")
    assert DEFAULT_LANGUAGE == "pt"

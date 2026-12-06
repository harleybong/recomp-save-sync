"""Testes do updater (versão 1.1): comparação de versões, escolha do
asset do Setup.exe e verificação/download sem rede real (opener mock).

Corre com: python -m pytest tests/ -v
"""
import io
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from recomp_sync.updater import (  # noqa: E402
    API_LATEST_URL,
    UpdateError,
    check_for_update,
    download_update,
    find_setup_asset,
    is_newer,
    launch_installer,
    parse_version,
)

RELEASE = {
    "tag_name": "v1.1.0",
    "name": "Recomp Save Sync 1.1.0",
    "html_url": "https://github.com/harleybong/recomp-save-sync/releases/tag/v1.1.0",
    "body": "Nova interface escura e mais idiomas.",
    "published_at": "2026-12-12T10:00:00Z",
    "assets": [
        {"name": "Recomp-Save-Sync-Setup-1.1.0.exe",
         "browser_download_url": "https://example.invalid/setup-1.1.0.exe",
         "size": 12345},
        {"name": "recomp-save-sync-android-1.1.0.apk",
         "browser_download_url": "https://example.invalid/app.apk"},
    ],
}


class _Resp:
    """Resposta falsa com .read() e .headers (context manager)."""

    def __init__(self, data: bytes, content_length=None):
        self._buf = io.BytesIO(data)
        self.headers = {}
        if content_length is not None:
            self.headers["Content-Length"] = str(content_length)

    def read(self, n=-1):
        return self._buf.read(n)

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


def _json_opener(payload, seen=None):
    def opener(url, timeout):
        if seen is not None:
            seen.append(url)
        return _Resp(json.dumps(payload).encode("utf-8"))
    return opener


def test_parse_version():
    assert parse_version("v1.1.0") == (1, 1, 0)
    assert parse_version("1.0.2") == (1, 0, 2)
    assert parse_version("v1.1.0-beta") == (1, 1, 0)
    assert parse_version("2") == (2,)
    assert parse_version("") == ()
    assert parse_version(None) == ()
    assert parse_version("sem-versao") == ()


def test_is_newer():
    assert is_newer("v1.1.0", "1.0.2") is True
    assert is_newer("1.0.2", "1.0.2") is False
    assert is_newer("1.0.1", "1.0.2") is False
    assert is_newer("v2.0.0", "1.9.9") is True
    assert is_newer("1.10.0", "1.9.0") is True  # não é comparação de texto
    assert is_newer("1.1", "1.0.2") is True
    assert is_newer("sem-versao", "1.0.2") is False
    assert is_newer("1.1.0", "sem-versao") is False
    assert is_newer((1, 1, 0), (1, 0, 2)) is True


def test_find_setup_asset_prefere_o_setup_oficial():
    asset = find_setup_asset(RELEASE)
    assert asset is not None
    assert asset["name"] == "Recomp-Save-Sync-Setup-1.1.0.exe"


def test_find_setup_asset_cai_para_qualquer_exe():
    release = {"assets": [{"name": "Outro-Setup.exe",
                           "browser_download_url": "https://example.invalid/x.exe"}]}
    assert find_setup_asset(release)["name"] == "Outro-Setup.exe"


def test_find_setup_asset_sem_exe_e_none():
    assert find_setup_asset({"assets": [
        {"name": "app.apk", "browser_download_url": "https://example.invalid/a"}]}) is None
    assert find_setup_asset({"assets": []}) is None
    assert find_setup_asset({}) is None


def test_check_for_update_encontra_versao_nova():
    seen = []
    info = check_for_update("1.0.2", opener=_json_opener(RELEASE, seen))
    assert seen == [API_LATEST_URL]
    assert info is not None
    assert info.version == "1.1.0"
    assert info.tag == "v1.1.0"
    assert info.asset_name == "Recomp-Save-Sync-Setup-1.1.0.exe"
    assert info.download_url == "https://example.invalid/setup-1.1.0.exe"
    assert "interface escura" in info.notes


def test_check_for_update_na_mesma_versao_e_none():
    assert check_for_update("1.1.0", opener=_json_opener(RELEASE)) is None
    assert check_for_update("1.2.0", opener=_json_opener(RELEASE)) is None


def test_check_for_update_sem_asset_windows_lanca_erro():
    release = {**RELEASE, "assets": [
        {"name": "app.apk", "browser_download_url": "https://example.invalid/a"}]}
    try:
        check_for_update("1.0.2", opener=_json_opener(release))
    except UpdateError as exc:
        assert "1.1.0" in str(exc)
    else:
        raise AssertionError("devia lançar UpdateError")


def test_check_for_update_erro_de_rede_lanca_update_error():
    def failing_opener(url, timeout):
        import urllib.error
        raise urllib.error.URLError("sem rede")

    try:
        check_for_update("1.0.2", opener=failing_opener)
    except UpdateError as exc:
        assert "GitHub" in str(exc)
    else:
        raise AssertionError("devia lançar UpdateError")


def test_check_for_update_resposta_invalida_lanca_update_error():
    def bad_opener(url, timeout):
        return _Resp(b"isto nao e json")

    try:
        check_for_update("1.0.2", opener=bad_opener)
    except UpdateError:
        pass
    else:
        raise AssertionError("devia lançar UpdateError")


def test_download_update_grava_bytes_e_renomeia_part(tmp_path):
    data = b"fake-setup-bytes" * 100
    progress = []

    def opener(url, timeout):
        assert url == "https://example.invalid/setup-1.1.0.exe"
        return _Resp(data, content_length=len(data))

    path = download_update(
        "https://example.invalid/setup-1.1.0.exe",
        dest_dir=tmp_path, filename="Recomp-Save-Sync-Setup-1.1.0.exe",
        opener=opener,
        progress_cb=lambda done, total: progress.append((done, total)))
    assert path == tmp_path / "Recomp-Save-Sync-Setup-1.1.0.exe"
    assert path.read_bytes() == data
    # O .part não fica para trás.
    assert not (tmp_path / "Recomp-Save-Sync-Setup-1.1.0.exe.part").exists()
    assert progress and progress[-1] == (len(data), len(data))


def test_download_update_falha_de_rede_limpa_o_part(tmp_path):
    def failing_opener(url, timeout):
        import urllib.error
        raise urllib.error.URLError("caiu a meio")

    try:
        download_update("https://example.invalid/x.exe", dest_dir=tmp_path,
                        filename="x.exe", opener=failing_opener)
    except UpdateError:
        pass
    else:
        raise AssertionError("devia lançar UpdateError")
    assert not (tmp_path / "x.exe.part").exists()
    assert not (tmp_path / "x.exe").exists()


def test_launch_installer_ficheiro_em_falta_e_false(tmp_path):
    assert launch_installer(tmp_path / "nao-existe.exe") is False


def test_launch_installer_lanca_sem_bloquear(tmp_path, monkeypatch):
    # No Linux não há os.startfile: o Popen é mockado para não
    # executar nada de verdade.
    fake = tmp_path / "Setup.exe"
    fake.write_bytes(b"MZ")
    called = {}

    def fake_popen(cmd, **kwargs):
        called["cmd"] = cmd
        return None

    monkeypatch.setattr("recomp_sync.updater.subprocess.Popen", fake_popen)
    monkeypatch.setattr("recomp_sync.updater.sys.platform", "linux")
    assert launch_installer(fake) is True
    assert called["cmd"] == [str(fake)]

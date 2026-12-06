"""Testes estáticos do instalador Inno Setup (versão 1.1).

O Setup.exe é gerado pelo GitHub Actions (não se compila o
instalador nesta VM Linux), por isso estes testes leem o .iss como
texto e verificam as garantias do instalador somente-atualização e
da preservação dos dados — se alguém mexer no script e partir uma
garantia, o teste falha antes do build.

Corre com: python -m pytest tests/ -v
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

ISS = Path(__file__).resolve().parent.parent / "installer" / "Recomp-Save-Sync.iss"


def _read() -> str:
    return ISS.read_text(encoding="utf-8")


def _section(text: str, name: str) -> str:
    m = re.search(rf"^\[{re.escape(name)}\]\s*$", text, re.M | re.I)
    assert m, f"secção [{name}] em falta no .iss"
    start = m.end()
    nxt = re.search(r"^\[[A-Za-z]+\]\s*$", text[start:], re.M)
    end = start + nxt.start() if nxt else len(text)
    return text[start:end]


def test_iss_existe_e_tem_appid_fixo():
    text = _read()
    # O MESMO AppId desde a 1.0: é ele que faz o Windows reconhecer a
    # instalação anterior como atualização (nunca mudar o GUID).
    assert "AppId={{EC050B95-FD92-4BE0-9AF8-AEC28832A100}" in text


def test_update_only_deteta_instalacao_existente():
    text = _read()
    # Deteção registo + pasta (ver [Code] no .iss).
    assert "IsUpdateMode" in text
    assert "UninstallKey" in text
    assert "DisplayVersion" in text
    assert "InstallLocation" in text
    assert "FileExists(InstalledDir" in text


def test_update_only_salta_paginas_de_instalacao_nova():
    text = _read()
    assert "ShouldSkipPage" in text
    assert "wpSelectDir" in text
    assert "wpSelectTasks" in text
    assert "wpSelectProgramGroup" in text
    # A pasta anterior é sempre reutilizada.
    assert re.search(r"^UsePreviousAppDir=yes\s*$", text, re.M)


def test_update_only_recusa_downgrade():
    text = _read()
    assert "CompareVersions" in text
    assert "mais recente" in text
    # A recusa é um abort do setup (InitializeSetup devolve False).
    assert "Result := False" in text


def test_update_only_fecha_o_app_em_execucao():
    text = _read()
    # Mutex de instância única do app (tem de ser o mesmo nome do
    # código — ver recomp_sync/single_instance.py).
    from recomp_sync.single_instance import MUTEX_NAME

    assert f"AppMutex={MUTEX_NAME}" in text
    assert re.search(r"^CloseApplications=yes\s*$", text, re.M)


def test_instalador_nunca_toca_nos_dados_do_utilizador():
    text = _read()
    files = _section(text, "Files")
    # Só as entradas (linhas sem ';' — os comentários da secção
    # explicam o que NÃO se inclui e mencionam store/config).
    entries = "\n".join(
        line for line in files.splitlines()
        if line.strip() and not line.lstrip().startswith(";"))
    # [Files] só instala .exe, README e o EXEMPLO de config — nunca
    # o config.json real, o store/ ou os backups.
    assert "config.example.json" in entries
    assert "config.json" not in entries.replace("config.example.json", "")
    assert "store" not in entries.lower()
    assert "save-backups" not in entries.lower()
    # Sem [UninstallDelete]: a desinstalação não apaga dados.
    assert not re.search(r"^\[UninstallDelete\]", text, re.M | re.I)
    # [InstallDelete] só remove o .exe antigo (ignorar comentários).
    delete = _section(text, "InstallDelete")
    delete_entries = "\n".join(
        line for line in delete.splitlines()
        if line.strip() and not line.lstrip().startswith(";"))
    assert "Recomp-Save-Sync.exe" in delete_entries or "{#MyAppExeName}" in delete_entries
    assert "config" not in delete_entries.lower()
    assert "store" not in delete_entries.lower()


def test_backup_da_config_antes_de_instalar():
    text = _read()
    assert "BackupConfig" in text
    assert "config.json.bak." in text
    assert "CurStepChanged" in text
    assert "ssInstall" in text


def test_versao_do_iss_e_a_do_app():
    import app as app_mod

    text = _read()
    m = re.search(r'^#define MyAppVersion "([^"]+)"', text, re.M)
    assert m, "MyAppVersion em falta no .iss"
    # O bump para 1.1.0 é do coordenador; aqui só se verifica que o
    # .iss e o app não divergiram sem querer.
    assert m.group(1) == app_mod.APP_VERSION
    assert f"OutputBaseFilename=Recomp-Save-Sync-Setup-{m.group(1)}" in text

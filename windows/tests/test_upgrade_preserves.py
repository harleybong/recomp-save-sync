"""Testes da preservação de dados na atualização (versões 1.0 / 1.0.1).

Regra (pedido do Harley): atualizar o app NÃO pode apagar nada dele —
config.json (token, jogos, pastas, sync diário, arranque automático),
store/ (saves sincronizados + marcadores do sync inicial em
store/.initial/) e save-backups/ têm de sobreviver a uma reinstalação
por cima e à desinstalação. O instalador (installer/Recomp-Save-Sync.iss):
- [Files] só instala .exe, README e config.example.json (nunca o
  config.json real);
- [InstallDelete] só remove o .exe antigo — nunca config/store/backups;
- [Code] faz backup do config.json (no AppData, 1.0.1) para
  config.json.bak.<data-hora> antes de instalar;
- NÃO há [UninstallDelete]: o desinstalador só remove o que instalou.
Os testes simulam a atualização e a desinstalação ao nível dos
ficheiros (o Inno Setup não corre nesta VM Linux) e verificam o .iss
declarado. Também testam o "Exportar backup" (build_backup_zip).
Corre com: python -m pytest tests/ -v
"""
import hashlib
import json
import re
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from app import APP_VERSION, build_backup_zip  # noqa: E402

WINDOWS_DIR = Path(__file__).resolve().parent.parent
ISS = WINDOWS_DIR / "installer" / "Recomp-Save-Sync.iss"
PS1 = WINDOWS_DIR / "build-installer.ps1"
BAT = WINDOWS_DIR / "build-installer.bat"


def _sha(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def _sections(text: str) -> dict[str, str]:
    """{nome: corpo} das secções [X] de um script Inno Setup."""
    out: dict[str, list[str]] = {}
    current = None
    for line in text.splitlines():
        m = re.match(r"^\[(\w+)\]\s*$", line.strip())
        if m:
            current = m.group(1)
            out[current] = []
        elif current is not None:
            out[current].append(line)
    return {k: "\n".join(v) for k, v in out.items()}


def _snapshot(root: Path) -> dict[str, str]:
    return {str(p.relative_to(root)): _sha(p)
            for p in sorted(root.rglob("*")) if p.is_file()}


# -- o .iss declarado ------------------------------------------------------

def test_iss_files_nunca_instala_por_cima_do_config_real():
    sections = _sections(ISS.read_text(encoding="utf-8"))
    files = sections.get("Files", "")
    # Só o exemplo é instalado — nunca um ficheiro chamado config.json.
    assert "config.example.json" in files
    assert 'DestName: "config.json"' not in files
    # Só as linhas Source: contam (os comentários da secção falam de
    # store/backups para explicar que NÃO são tocados).
    sources = [ln for ln in files.splitlines()
               if ln.strip().startswith("Source:")]
    assert sources, "secção [Files] sem entradas Source:"
    joined = "\n".join(sources).lower()
    assert "config.json" not in joined.replace("config.example.json", "")
    assert "store" not in joined
    assert "save-backups" not in joined


def test_iss_installdelete_so_o_exe_antigo():
    text = ISS.read_text(encoding="utf-8")
    sections = _sections(text)
    assert "InstallDelete" in sections, "falta [InstallDelete] no .iss"
    # Só as entradas contam (os comentários da secção explicam que
    # config/store/backups NÃO são apagados — e dizem-no por extenso).
    entries = [ln for ln in sections["InstallDelete"].splitlines()
               if ln.strip().lower().startswith("type:")]
    assert entries, "secção [InstallDelete] sem entradas"
    delete = "\n".join(entries).lower()
    # A entrada usa o define {#MyAppExeName} (= Recomp-Save-Sync.exe).
    assert "{#myappexename}" in delete or "recomp-save-sync.exe" in delete
    assert '#define myappexename "recomp-save-sync.exe"' in text.lower()
    assert "config" not in delete
    assert "store" not in delete
    assert "backup" not in delete


def test_iss_sem_uninstalldelete_e_com_backup_da_config():
    text = ISS.read_text(encoding="utf-8")
    sections = _sections(text)
    assert "UninstallDelete" not in sections, (
        "o desinstalador não pode apagar ficheiros de dados")
    code = sections.get("Code", "")
    assert "BackupConfig" in code
    assert "config.json.bak." in code
    assert "ssInstall" in code
    assert "FileCopy" in code
    # 1.0.1: o backup é do config do AppData, não da pasta de instalação.
    assert "userappdata" in code
    assert "{app}\\config.json" not in code


# -- simulação da atualização ----------------------------------------------

def _fake_install(tmp_path: Path) -> tuple[Path, Path]:
    r"""Instalação existente (versão antiga já instalada).

    1.0.1: os dados vivem em %APPDATA%\Recomp Save Sync (``data_dir``)
    e a pasta de instalação só tem o .exe e o README — é esse o modelo
    que o instalador tem de preservar."""
    app_dir = tmp_path / "Recomp Save Sync"
    app_dir.mkdir(parents=True)
    data_dir = tmp_path / "AppData" / "Recomp Save Sync"
    (data_dir / "store" / "windwaker-hd").mkdir(parents=True)
    (data_dir / "store" / ".initial").mkdir(parents=True)
    (data_dir / "save-backups" / "windwaker-hd" / "2026-12-05_060000").mkdir(parents=True)
    (app_dir / "Recomp-Save-Sync.exe").write_bytes(b"EXE-ANTIGO-0.1.6")
    (app_dir / "README.md").write_text("readme antigo", encoding="utf-8")
    config = {"token": "segredo-do-harley", "daily_sync_enabled": True,
              "autostart": True,
              "games": [{"game_id": "windwaker-hd", "enabled": True,
                         "game_folder": "C:/Jogos/WindWakerHD"}],
              "port": 8765}
    (data_dir / "config.json").write_text(
        json.dumps(config, ensure_ascii=False), encoding="utf-8")
    (data_dir / "store" / "windwaker-hd" / "cking.sav").write_bytes(b"SAVE-PC")
    (data_dir / "store" / ".initial" / "windwaker-hd.json").write_text(
        json.dumps({"done": True, "source": "android"}), encoding="utf-8")
    (data_dir / "save-backups" / "windwaker-hd" / "2026-12-05_060000"
     / "cking.sav").write_bytes(b"SAVE-ANTIGO")
    return app_dir, data_dir


def _simulate_installer(app_dir: Path, data_dir: Path):
    """Os passos do .iss, por ordem: backup da config (no AppData,
    1.0.1), apagar só o .exe antigo, instalar os ficheiros novos
    ([Files]). O instalador nunca toca no AppData."""
    config = data_dir / "config.json"
    if config.is_file():
        stamp = "2026-12-05_180000"  # GetDateTimeString('yyyy-mm-dd_hhnnss')
        backup = data_dir / f"config.json.bak.{stamp}"
        backup.write_bytes(config.read_bytes())
    (app_dir / "Recomp-Save-Sync.exe").unlink()
    (app_dir / "Recomp-Save-Sync.exe").write_bytes(b"EXE-NOVO-1.0.1")
    (app_dir / "README.md").write_text("readme novo 1.0.1", encoding="utf-8")
    (app_dir / "config.example.json").write_text("{}", encoding="utf-8")


def test_atualizacao_por_cima_preserva_tudo(tmp_path):
    app_dir, data_dir = _fake_install(tmp_path)
    before_app = _snapshot(app_dir)
    before_data = _snapshot(data_dir)
    _simulate_installer(app_dir, data_dir)
    after_app = _snapshot(app_dir)
    after_data = _snapshot(data_dir)
    # Na instalação, só o .exe e o README mudam (ficheiros do instalador).
    for rel, digest in before_app.items():
        if rel in ("Recomp-Save-Sync.exe", "README.md"):
            continue
        assert after_app.get(rel) == digest, f"{rel} mudou na atualização"
    # No AppData, NADA do que existia muda byte a byte — o instalador
    # nem sequer lá mexe (só acrescenta o .bak de precaução).
    for rel, digest in before_data.items():
        assert after_data.get(rel) == digest, f"{rel} mudou na atualização"
    # O .exe novo ficou e o exemplo foi instalado; a config real não.
    assert (app_dir / "Recomp-Save-Sync.exe").read_bytes() == b"EXE-NOVO-1.0.1"
    assert (app_dir / "config.example.json").read_text() == "{}"
    assert json.loads((data_dir / "config.json").read_text())["token"] == \
        "segredo-do-harley"
    # Marcador do sync inicial e backups intactos.
    assert json.loads((data_dir / "store" / ".initial"
                       / "windwaker-hd.json").read_text())["done"] is True
    assert (data_dir / "save-backups" / "windwaker-hd" / "2026-12-05_060000"
            / "cking.sav").read_bytes() == b"SAVE-ANTIGO"
    # Backup de precaução da config (no AppData), com o conteúdo antigo.
    bak = list(data_dir.glob("config.json.bak.*"))
    assert len(bak) == 1
    assert bak[0].read_bytes() == (data_dir / "config.json").read_bytes()


def test_desinstalacao_preserva_tudo(tmp_path):
    app_dir, data_dir = _fake_install(tmp_path)
    _simulate_installer(app_dir, data_dir)  # primeiro atualiza (gera o .bak)
    before = _snapshot(data_dir)
    # O desinstalador remove SÓ o que o instalador instalou (na pasta
    # de instalação); os dados no AppData ficam todos.
    installed = ["Recomp-Save-Sync.exe", "README.md",
                 "config.example.json", "unins000.exe", "unins000.dat"]
    for name in installed:
        (app_dir / name).unlink(missing_ok=True)
    after = _snapshot(data_dir)
    assert after == before, "o desinstalador apagou dados do AppData"
    assert (data_dir / "config.json").exists()
    assert (data_dir / "store" / "windwaker-hd" / "cking.sav").exists()
    assert list(data_dir.glob("config.json.bak.*"))


# -- os scripts de build não apagam nada ------------------------------------

def test_build_scripts_nao_tem_comandos_de_apagar():
    ps1 = PS1.read_text(encoding="utf-8")
    code_lines = [ln for ln in ps1.splitlines()
                  if ln.strip() and not ln.strip().startswith("#")]
    assert not any("Remove-Item" in ln for ln in code_lines), \
        "build-installer.ps1 não pode apagar ficheiros"
    assert not any(re.search(r"\bdel\b|\brmdir\b", ln, re.I)
                   for ln in code_lines)
    bat = BAT.read_text(encoding="utf-8")
    bat_lines = [ln for ln in bat.splitlines()
                 if ln.strip() and not ln.strip().upper().startswith("REM")]
    assert not any(re.search(r"\bdel\b|\brmdir\b", ln, re.I)
                   for ln in bat_lines)
    # O build só fala da pasta de código-fonte; a pasta de instalação
    # (onde vivem config/store/backups) não é referenciada para escrita.
    assert "Program Files" not in ps1 or "autopf" not in ps1


# -- Exportar backup ---------------------------------------------------------

def _store_com_save(tmp_path: Path):
    store = tmp_path / "store"
    (store / "windwaker-hd").mkdir(parents=True)
    (store / ".initial").mkdir(parents=True)
    (store / "windwaker-hd" / "cking.sav").write_bytes(b"SAVE-PC")
    (store / ".initial" / "windwaker-hd.json").write_text(
        json.dumps({"done": True, "source": "android"}), encoding="utf-8")
    config = {"token": "segredo-do-harley", "daily_sync_enabled": True}
    cfg_path = tmp_path / "config.json"
    cfg_path.write_text(json.dumps(config), encoding="utf-8")
    return cfg_path, store, config


def test_exportar_backup_zip(tmp_path):
    cfg_path, store, config = _store_com_save(tmp_path)
    before = _snapshot(tmp_path)
    zip_path, index = build_backup_zip(cfg_path, store, tmp_path / "Downloads")
    assert zip_path.is_file()
    assert zip_path.parent.name == "Downloads"
    assert zip_path.name.startswith("Recomp-Save-Sync-backup-")
    with zipfile.ZipFile(zip_path) as zf:
        names = zf.namelist()
        assert "config.json" in names
        assert "store-index.json" in names
        assert "store/.initial/windwaker-hd.json" in names
        assert json.loads(zf.read("config.json")) == config
        idx = json.loads(zf.read("store-index.json"))
        assert idx["version"] == APP_VERSION
        files = idx["games"]["windwaker-hd"]["files"]
        assert [f["rel"] for f in files] == ["cking.sav"]
        assert files[0]["sha256"] == hashlib.sha256(b"SAVE-PC").hexdigest()
        assert idx["games"]["windwaker-hd"]["initial"] == {
            "done": True, "source": "android"}
        assert json.loads(zf.read("store/.initial/windwaker-hd.json")) == {
            "done": True, "source": "android"}
    # Exportar não altera nada na origem.
    assert _snapshot(tmp_path) == {**before,
        str(zip_path.relative_to(tmp_path)): _sha(zip_path)}


def test_exportar_backup_zip_store_vazio_e_config_em_falta(tmp_path):
    zip_path, index = build_backup_zip(tmp_path / "config.json",
                                       tmp_path / "store",
                                       tmp_path / "Downloads")
    assert zip_path.is_file()
    assert index["games"] == {}
    with zipfile.ZipFile(zip_path) as zf:
        assert json.loads(zf.read("config.json")) == {}
        assert json.loads(zf.read("store-index.json"))["games"] == {}

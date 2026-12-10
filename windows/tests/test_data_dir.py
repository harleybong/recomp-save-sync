"""Testes do diretório de dados gravável (versão 1.0.1).

BUG 1.0.1 (crash real no PC): o app guardava config.json,
store/ e save-backups/ na pasta de instalação (C:\\Program Files\\),
que um utilizador normal não pode escrever — o primeiro save_config
rebentava com PermissionError e o PyInstaller mostrava "Failed to
execute script 'app'". A partir da 1.0.1 os dados vivem em
%APPDATA%\\Recomp Save Sync (ver recomp_sync/paths.py) e a 1.0.0
migra os dados antigos automaticamente.

Corre com: python -m pytest tests/ -v
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as app_mod  # noqa: E402
from recomp_sync import paths as paths_mod  # noqa: E402


# -- data_dir() ------------------------------------------------------------

def test_data_dir_windows_e_appdata(monkeypatch):
    monkeypatch.setattr(paths_mod.platform, "system", lambda: "Windows")
    monkeypatch.setenv("APPDATA", r"C:\Users\Utilizador\AppData\Roaming")
    # Comparado com a mesma construção (numa VM Linux o Path usa "/"
    # como separador — o que importa é APPDATA + nome da pasta).
    assert paths_mod.data_dir() == Path(
        r"C:\Users\Utilizador\AppData\Roaming") / "Recomp Save Sync"


def test_data_dir_windows_sem_appdata_cai_no_roaming(monkeypatch):
    monkeypatch.setattr(paths_mod.platform, "system", lambda: "Windows")
    monkeypatch.delenv("APPDATA", raising=False)
    monkeypatch.setattr(paths_mod.Path, "home",
                        classmethod(lambda cls: Path("/home/utilizador")))
    assert paths_mod.data_dir() == Path(
        "/home/utilizador/AppData/Roaming/Recomp Save Sync")


def test_data_dir_linux_e_xdg(monkeypatch, tmp_path):
    monkeypatch.setattr(paths_mod.platform, "system", lambda: "Linux")
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / ".config"))
    assert paths_mod.data_dir() == tmp_path / ".config" / "recomp-save-sync"
    monkeypatch.delenv("XDG_CONFIG_HOME", raising=False)
    monkeypatch.setattr(paths_mod.Path, "home",
                        classmethod(lambda cls: Path("/home/utilizador")))
    assert paths_mod.data_dir() == Path("/home/utilizador/.config/recomp-save-sync")


def test_data_dir_macos(monkeypatch):
    monkeypatch.setattr(paths_mod.platform, "system", lambda: "Darwin")
    monkeypatch.setattr(paths_mod.Path, "home",
                        classmethod(lambda cls: Path("/Users/utilizador")))
    assert paths_mod.data_dir() == Path(
        "/Users/utilizador/Library/Application Support/Recomp Save Sync")


# -- migração ---------------------------------------------------------------

def _legado(install: Path) -> dict:
    (install / "store" / "windwaker-hd").mkdir(parents=True)
    (install / "store" / ".initial").mkdir(parents=True)
    (install / "save-backups" / "windwaker-hd" / "2026-12-05_060000").mkdir(parents=True)
    cfg = {"token": "segredo-de-teste", "daily_sync_enabled": True,
           "store_root": str(install / "store"),
           "backup_root": str(install / "save-backups"),
           "games": [{"game_id": "windwaker-hd", "enabled": True,
                      "game_folder": "C:/Jogos/WindWakerHD"}],
           "port": 8765}
    (install / "config.json").write_text(
        json.dumps(cfg, ensure_ascii=False), encoding="utf-8")
    (install / "store" / "windwaker-hd" / "cking.sav").write_bytes(b"SAVE-PC")
    (install / "store" / ".initial" / "windwaker-hd.json").write_text(
        json.dumps({"done": True, "source": "android"}), encoding="utf-8")
    (install / "save-backups" / "windwaker-hd" / "2026-12-05_060000"
     / "cking.sav").write_bytes(b"SAVE-ANTIGO")
    return cfg


def test_migracao_copia_sem_apagar_originais(tmp_path):
    install = tmp_path / "Recomp Save Sync"
    data = tmp_path / "AppData" / "Recomp Save Sync"
    _legado(install)
    migrated = paths_mod.migrate_legacy_data(install, data)
    assert sorted(migrated) == ["config.json", "save-backups", "store"]
    # Tudo copiado byte a byte…
    assert json.loads((data / "config.json").read_text())["token"] == \
        "segredo-de-teste"
    assert (data / "store" / "windwaker-hd" / "cking.sav").read_bytes() == b"SAVE-PC"
    assert json.loads((data / "store" / ".initial"
                       / "windwaker-hd.json").read_text())["done"] is True
    assert (data / "save-backups" / "windwaker-hd" / "2026-12-05_060000"
            / "cking.sav").read_bytes() == b"SAVE-ANTIGO"
    # …e os originais continuam lá, intactos.
    assert (install / "config.json").is_file()
    assert (install / "store" / "windwaker-hd" / "cking.sav").read_bytes() == b"SAVE-PC"


def test_migracao_nao_sobrescreve_o_que_ja_existe_no_appdata(tmp_path):
    install = tmp_path / "Recomp Save Sync"
    data = tmp_path / "AppData" / "Recomp Save Sync"
    _legado(install)
    (data / "store" / "windwaker-hd").mkdir(parents=True)
    (data / "store" / "windwaker-hd" / "cking.sav").write_bytes(b"SAVE-NOVO")
    (data / "config.json").write_text(json.dumps({"token": "token-novo"}),
                                       encoding="utf-8")
    paths_mod.migrate_legacy_data(install, data)
    # O AppData é a fonte de verdade depois da migração: o que já
    # lá estava não é substituído pelo velho.
    assert (data / "store" / "windwaker-hd" / "cking.sav").read_bytes() == b"SAVE-NOVO"
    assert json.loads((data / "config.json").read_text())["token"] == "token-novo"
    # Mas o que faltava (marcador, backup) foi copiado.
    assert (data / "store" / ".initial" / "windwaker-hd.json").is_file()
    assert (data / "save-backups" / "windwaker-hd" / "2026-12-05_060000"
            / "cking.sav").read_bytes() == b"SAVE-ANTIGO"


def test_migracao_sem_dados_antigos_nao_faz_nada(tmp_path):
    assert paths_mod.migrate_legacy_data(
        tmp_path / "vazio", tmp_path / "AppData") == []


def test_remap_caminhos_antigos_da_config(tmp_path):
    install = tmp_path / "Recomp Save Sync"
    data = tmp_path / "AppData" / "Recomp Save Sync"
    cfg = {"store_root": str(install / "store"),
           "backup_root": str(install / "save-backups")}
    paths_mod.remap_legacy_paths(cfg, install, data)
    assert cfg["store_root"] == str(data / "store")
    assert cfg["backup_root"] == str(data / "save-backups")
    # Caminhos que já não apontam para a instalação ficam como estão.
    cfg2 = {"store_root": str(data / "store"), "backup_root": ""}
    paths_mod.remap_legacy_paths(cfg2, install, data)
    assert cfg2["store_root"] == str(data / "store")
    assert cfg2["backup_root"] == str(data / "save-backups")


def test_remap_caminhos_relativos_vai_para_o_data_dir(tmp_path):
    # BUG (caminhos relativos): o config.example.json que o instalador
    # deixa em Program Files traz "store_root": "store" (relativo).
    # Um caminho relativo resolve-se contra o diretório de trabalho do
    # processo — lançado pelo atalho do Menu Iniciar, é a pasta de
    # instalação (Program Files, sem escrita) — por isso o store e os
    # backups iam parar fora do AppData. Agora vão para o data_dir.
    install = tmp_path / "Recomp Save Sync"
    data = tmp_path / "AppData" / "Recomp Save Sync"
    cfg = {"store_root": "store", "backup_root": "save-backups"}
    paths_mod.remap_legacy_paths(cfg, install, data)
    assert cfg["store_root"] == str(data / "store")
    assert cfg["backup_root"] == str(data / "save-backups")
    # Relativo com subpasta também é reescrito (nunca fica relativo).
    cfg2 = {"store_root": "dados/store", "backup_root": "./save-backups"}
    paths_mod.remap_legacy_paths(cfg2, install, data)
    assert cfg2["store_root"] == str(data / "store")
    assert cfg2["backup_root"] == str(data / "save-backups")
    # Absoluto fora da instalação continua intacto.
    fora = tmp_path / "outro" / "store"
    cfg3 = {"store_root": str(fora), "backup_root": str(fora)}
    paths_mod.remap_legacy_paths(cfg3, install, data)
    assert cfg3["store_root"] == str(fora)


def test_app_com_caminhos_relativos_usa_o_data_dir(monkeypatch, tmp_path):
    # A config com "store"/"save-backups" relativos (ex.: copiada do
    # config.example.json) fica com os caminhos no AppData ao arrancar.
    install = tmp_path / "Recomp Save Sync"
    data = tmp_path / "AppData" / "Recomp Save Sync"
    monkeypatch.setattr(app_mod, "APP_DIR", install)
    monkeypatch.setattr(app_mod, "DATA_DIR", data)
    cfg = {"games": [{"game_id": "windwaker-hd", "enabled": True,
                      "game_folder": "C:/Jogos/WindWakerHD"}],
           "custom_games": [], "port": 8765, "token": "teste",
           "store_root": "store", "backup_root": "save-backups"}
    (data).mkdir(parents=True)
    (data / "config.json").write_text(json.dumps(cfg), encoding="utf-8")
    app = app_mod.App(config_path=data / "config.json")
    assert app.cfg["store_root"] == str(data / "store")
    assert app.cfg["backup_root"] == str(data / "save-backups")
    assert not Path(app.cfg["store_root"]).is_relative_to(install)


def test_app_regista_o_diretorio_de_dados_ao_arrancar(tmp_path):
    # A primeira linha do Registro diz onde vivem os dados — é a
    # forma de confirmar que estão no AppData e não na instalação.
    app = app_mod.App(config_path=tmp_path / "config.json")
    lines = list(app.log_q.queue)
    assert any(m.startswith("[app] dados em ") for m in lines)
    assert any(str(app_mod.DATA_DIR) in m for m in lines)


# -- App: config/store/backups no AppData + save() defensivo ----------------

def test_app_usa_data_dir_e_migra_config_antiga(monkeypatch, tmp_path):
    install = tmp_path / "Recomp Save Sync"
    data = tmp_path / "AppData" / "Recomp Save Sync"
    _legado(install)
    monkeypatch.setattr(app_mod, "APP_DIR", install)
    monkeypatch.setattr(app_mod, "DATA_DIR", data)
    app = app_mod.App(config_path=data / "config.json")
    # O token, os jogos e a pasta do jogo sobreviveram à migração.
    assert app.cfg["token"] == "segredo-de-teste"
    assert app.cfg["games"][0]["game_folder"] == "C:/Jogos/WindWakerHD"
    assert app.cfg["daily_sync_enabled"] is True
    # E os caminhos de store/backup já não apontam para Program Files.
    assert app.cfg["store_root"] == str(data / "store")
    assert app.cfg["backup_root"] == str(data / "save-backups")
    assert "Recomp Save Sync" not in app.cfg["store_root"] or \
        str(data) in app.cfg["store_root"]
    # O marcador do sync inicial continua legível no novo local.
    assert app.initial_status("windwaker-hd")[0] == "done"


def test_app_save_nao_rebenta_com_permissionerror(monkeypatch, tmp_path):
    app = app_mod.App(config_path=tmp_path / "config.json")
    assert app.cfg["token"]  # token gerado e gravado sem erro

    def _boom(path, cfg):
        raise PermissionError("[Errno 13] Permission denied: 'config.json'")

    monkeypatch.setattr(app_mod, "save_config", _boom)
    app.cfg["theme"] = "dark"
    app.save()  # não pode lançar — é o crash (1.0.1)
    assert app.save_error.startswith(
        "Não consegui gravar a configuração em ")
    assert "verifique as permissões" in app.save_error
    assert any("Não consegui gravar a configuração" in m
               for m in list(app.log_q.queue))
    # O app continua vivo e utilizável depois do erro.
    assert app.cfg["theme"] == "dark"


def test_config_path_por_defeito_e_no_data_dir():
    # CONFIG_PATH (o default do App) já não vive ao lado do .exe.
    assert app_mod.CONFIG_PATH == app_mod.DATA_DIR / "config.json"
    assert app_mod.DATA_DIR.name in ("Recomp Save Sync", "recomp-save-sync")
    assert app_mod.DEFAULT_CONFIG["store_root"].startswith(
        str(app_mod.DATA_DIR))

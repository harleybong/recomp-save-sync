"""Onde vivem os dados graváveis do app — versão 1.0.1.

BUG 1.0.1 (crash real no PC do Harley): o app guardava config.json,
store/ e save-backups/ na pasta de instalação
(``C:\\Program Files\\Recomp Save Sync``), que um utilizador normal
(sem administrador) NÃO pode escrever — o primeiro ``save_config``
rebentava com ``PermissionError: [Errno 13] Permission denied`` e o
PyInstaller mostrava "Failed to execute script 'app'".

A partir da 1.0.1 os dados graváveis vivem no diretório de dados do
utilizador, que é sempre gravável:

  - Windows: ``%APPDATA%\\Recomp Save Sync``
    (ex.: ``C:\\Users\\Harley\\AppData\\Roaming\\Recomp Save Sync``)
  - macOS:   ``~/Library/Application Support/Recomp Save Sync``
  - Linux:   ``$XDG_CONFIG_HOME/recomp-save-sync`` ou
             ``~/.config/recomp-save-sync``

A pasta de instalação (Program Files) passa a ser só de leitura:
``.exe`` + README + ``config.example.json``. O instalador nunca toca
no AppData (ver ``installer/Recomp-Save-Sync.iss``).

Migração: na primeira execução depois da correção, os dados antigos
(config.json, store/, save-backups/) que estejam na pasta de
instalação são COPIADOS para o novo local — os originais NÃO são
apagados e nada do que já exista no AppData é sobrescrito (o AppData
é a fonte de verdade depois da migração). O token, os jogos, as
pastas, o sync diário e os marcadores do sync inicial
(``store/.initial/``) são preservados.
"""
from __future__ import annotations

import os
import platform
import shutil
from pathlib import Path

APP_DATA_DIR_NAME = "Recomp Save Sync"
APP_DATA_DIR_NAME_LINUX = "recomp-save-sync"
CONFIG_FILENAME = "config.json"
LEGACY_ITEMS = ("config.json", "store", "save-backups")


def data_dir() -> Path:
    """Pasta gravável dos dados do utilizador (ver docstring do módulo)."""
    system = platform.system()
    if system == "Windows":
        appdata = os.environ.get("APPDATA")
        if appdata:
            return Path(appdata) / APP_DATA_DIR_NAME
        # APPDATA em falta (raro): o Roaming do utilizador atual.
        return Path.home() / "AppData" / "Roaming" / APP_DATA_DIR_NAME
    if system == "Darwin":
        return (Path.home() / "Library" / "Application Support"
                / APP_DATA_DIR_NAME)
    xdg = os.environ.get("XDG_CONFIG_HOME")
    if xdg:
        return Path(xdg) / APP_DATA_DIR_NAME_LINUX
    return Path.home() / ".config" / APP_DATA_DIR_NAME_LINUX


def _is_under(path: Path, parent: Path) -> bool:
    """True se ``path`` estiver dentro de ``parent`` (case-insensitive
    no Windows, onde ``C:\\Program Files`` e ``c:\\program files``
    são a mesma pasta)."""
    try:
        if os.name == "nt":
            return (os.path.normcase(str(path)).startswith(
                os.path.normcase(str(parent)).rstrip("\\") + "\\")
                or os.path.normcase(str(path)) ==
                os.path.normcase(str(parent)))
        return path.is_relative_to(parent)
    except (ValueError, TypeError):
        return False


def remap_legacy_paths(cfg: dict, app_dir: Path, new_dir: Path) -> dict:
    """Reescreve ``store_root``/``backup_root`` de uma config antiga
    para o novo diretório de dados. Devolve a config (o mesmo dict).

    Três casos, todos para ``DATA_DIR/<sub>``:
    1. em falta/vazio — fica o default do novo local;
    2. RELATIVO (ex.: "store" / "save-backups", como no
       config.example.json que o instalador deixa em Program Files):
       um caminho relativo resolve-se contra o diretório de trabalho
       do processo — lançado pelo atalho do Menu Iniciar, é a pasta
       de instalação (Program Files, sem escrita) — por isso NÃO
       pode ficar relativo: aponta para o novo local. Era o buraco
       que faltava: só caminhos ABSOLUTOS debaixo de ``app_dir``
       eram reescritos, e um relativo escapava e punha o store fora
       do AppData;
    3. absoluto debaixo da pasta de instalação (ex.: o config.json
       do Harley, com ``store_root`` em ``C:\\Program Files\\...``)
       — a migração 1.0.0 -> 1.0.1.
    Caminhos absolutos fora da instalação ficam como estão.
    """
    for key, sub in (("store_root", "store"),
                     ("backup_root", "save-backups")):
        value = cfg.get(key)
        if not value:
            cfg[key] = str(new_dir / sub)
            continue
        try:
            p = Path(str(value))
        except (TypeError, ValueError):
            cfg[key] = str(new_dir / sub)
            continue
        if not p.is_absolute():
            # Relativo: nunca resolver contra o CWD (que é a pasta de
            # instalação quando o app arranca pelo atalho).
            cfg[key] = str(new_dir / sub)
        elif _is_under(p, Path(app_dir)):
            cfg[key] = str(new_dir / sub)
    return cfg


def _copy_missing(src: Path, dst: Path, log) -> list[str]:
    """Copia ``src`` (ficheiro ou pasta) para ``dst``, só os ficheiros
    que ainda não existam no destino. Devolve os caminhos relativos
    copiados. Nunca apaga nada."""
    copied: list[str] = []
    if src.is_file():
        if not dst.exists():
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)
            copied.append(src.name)
        return copied
    if src.is_dir():
        for item in sorted(src.rglob("*")):
            if not item.is_file():
                continue
            rel = item.relative_to(src)
            target = dst / rel
            if target.exists():
                continue
            try:
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(item, target)
                copied.append(rel.as_posix())
            except OSError as exc:
                if log:
                    log(f"[migração] não consegui copiar {item}: {exc}")
    return copied


def migrate_legacy_data(app_dir: Path, new_dir: Path,
                        log=None) -> list[str]:
    """Migra os dados da instalação antiga (1.0.0 e anteriores) para
    o novo diretório de dados. Ver docstring do módulo. Devolve a
    lista de itens migrados (ex.: ``["config.json", "store/..."]``);
    lista vazia se não havia nada para migrar. Nunca apaga os
    originais nem sobrescreve ficheiros que já existam no destino."""
    app_dir, new_dir = Path(app_dir), Path(new_dir)
    if app_dir == new_dir:
        return []
    migrated: list[str] = []
    for name in LEGACY_ITEMS:
        src = app_dir / name
        if not src.exists():
            continue
        try:
            copied = _copy_missing(src, new_dir / name, log)
        except OSError as exc:
            if log:
                log(f"[migração] não consegui migrar {src}: {exc}")
            continue
        if copied:
            migrated.append(name)
            if log:
                log(f"[migração] {name}: {len(copied)} arquivo(s) "
                    f"copiado(s) de {src} para {new_dir / name} "
                    f"(o original foi mantido).")
    return migrated

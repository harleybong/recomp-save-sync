"""Atualização automática — Windows, versão 1.1.

Verifica novas versões nas releases do próprio repo
(harleybong/recomp-save-sync) pela API pública do GitHub — sem
credencial, sem token. A UI oferece "Verificar atualizações" (manual)
e avisa quando há versão nova; ao confirmar, baixa o Setup.exe da
release e executa-o — o instalador pede a confirmação do utilizador
e trata da atualização (a pasta de dados em %APPDATA% é preservada).

Sem rede nos testes: `check_for_update`/`download_update` aceitam um
`opener` injetável (por omissão, `urllib.request.urlopen`).
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path

REPO = "harleybong/recomp-save-sync"
API_LATEST_URL = f"https://api.github.com/repos/{REPO}/releases/latest"
USER_AGENT = "Recomp-Save-Sync-Updater"

# Nome do instalador gerado pelo Inno Setup (ver
# windows/installer/Recomp-Save-Sync.iss: OutputBaseFilename):
# Recomp-Save-Sync-Setup-<versão>.exe
SETUP_NAME_RE = re.compile(r"recomp-save-sync-setup-.*\.exe$", re.IGNORECASE)
EXE_NAME_RE = re.compile(r"\.exe$", re.IGNORECASE)


class UpdateError(Exception):
    """Falha ao verificar/baixar a atualização (rede, API, formato)."""


@dataclass
class UpdateInfo:
    version: str          # ex.: "1.1.0" (sem o "v" da tag)
    tag: str              # ex.: "v1.1.0"
    name: str             # título da release
    html_url: str         # página da release no GitHub
    download_url: str     # browser_download_url do Setup.exe
    asset_name: str       # nome do ficheiro do Setup.exe
    notes: str = ""       # corpo da release (changelog)
    published_at: str = ""


def parse_version(text) -> tuple[int, ...]:
    """'v1.1.0' -> (1, 1, 0); '1.0.2' -> (1, 0, 2); inválido -> ().

    Só a parte numérica conta: 'v1.1.0-beta' -> (1, 1, 0). Componentes
    em falta valem 0 na comparação (ver is_newer).
    """
    if text is None:
        return ()
    m = re.search(r"(\d+(?:\.\d+)*)", str(text))
    if not m:
        return ()
    try:
        return tuple(int(p) for p in m.group(1).split("."))
    except ValueError:
        return ()


def _padded(version: tuple[int, ...], length: int) -> tuple[int, ...]:
    return tuple(list(version) + [0] * (length - len(version)))


def is_newer(latest, current) -> bool:
    """True se `latest` for uma versão mais recente que `current`.

    Aceita strings ("v1.1.0") ou tuplos. Versão inválida nunca é
    "mais recente" — não se oferece uma atualização que não se sabe
    comparar.
    """
    latest_v = latest if isinstance(latest, tuple) else parse_version(latest)
    current_v = current if isinstance(current, tuple) else parse_version(current)
    if not latest_v or not current_v:
        return False
    n = max(len(latest_v), len(current_v))
    return _padded(latest_v, n) > _padded(current_v, n)


def find_setup_asset(release: dict) -> dict | None:
    """O asset do instalador Windows de uma release (dict da API).

    1. Nome do Setup oficial (Recomp-Save-Sync-Setup-*.exe).
    2. Se não houver, qualquer asset .exe (a release pode ter mudado
       o nome do ficheiro).
    3. Sem .exe nenhum -> None (a UI avisa que não há instalador).
    """
    assets = release.get("assets") or []
    for asset in assets:
        name = asset.get("name") or ""
        if SETUP_NAME_RE.search(name):
            return asset
    for asset in assets:
        name = asset.get("name") or ""
        if EXE_NAME_RE.search(name):
            return asset
    return None


def _default_opener(url: str, timeout: float):
    req = urllib.request.Request(
        url, headers={"User-Agent": USER_AGENT,
                      "Accept": "application/vnd.github+json"})
    return urllib.request.urlopen(req, timeout=timeout)


def check_for_update(current_version: str, opener=None,
                     timeout: float = 15.0) -> UpdateInfo | None:
    """Devolve a atualização disponível, ou None se já se está na
    versão mais recente.

    Lança UpdateError se a verificação falhar (sem rede, API em baixo,
    resposta inválida, release sem instalador Windows) — a UI distingue
    "não há atualização" (None) de "não consegui verificar" (exceção).
    `opener` é uma função `opener(url, timeout) -> resposta` com
    `.read()` (e `.headers.get("Content-Length")`, opcional) — é o
    ponto de injeção dos testes, para não haver rede real.
    """
    open_url = opener or _default_opener
    try:
        with open_url(API_LATEST_URL, timeout) as resp:
            payload = json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as exc:
        raise UpdateError(f"GitHub respondeu HTTP {exc.code}") from exc
    except urllib.error.URLError as exc:
        raise UpdateError(f"sem ligação ao GitHub: {exc.reason}") from exc
    except (OSError, ValueError, UnicodeDecodeError) as exc:
        raise UpdateError(f"não consegui ler a resposta do GitHub: {exc}") from exc
    tag = payload.get("tag_name") or ""
    version = ".".join(str(p) for p in parse_version(tag)) or tag
    if not is_newer(tag, current_version):
        return None
    asset = find_setup_asset(payload)
    if asset is None:
        raise UpdateError(
            f"a versão {version} não traz instalador Windows (.exe)")
    return UpdateInfo(
        version=version,
        tag=tag,
        name=payload.get("name") or tag,
        html_url=payload.get("html_url") or "",
        download_url=asset.get("browser_download_url") or "",
        asset_name=asset.get("name") or f"Recomp-Save-Sync-Setup-{version}.exe",
        notes=payload.get("body") or "",
        published_at=payload.get("published_at") or "",
    )


def default_download_dir() -> Path:
    """Pasta de Downloads do utilizador; sem ela, a pasta temporária."""
    downloads = Path.home() / "Downloads"
    if downloads.is_dir():
        return downloads
    import tempfile

    return Path(tempfile.gettempdir())


def download_update(url: str, dest_dir: Path | None = None,
                    filename: str | None = None, opener=None,
                    progress_cb=None, timeout: float = 120.0) -> Path:
    """Baixa o instalador para `dest_dir` (Downloads por omissão).

    Escreve primeiro para `<nome>.part` e só no fim renomeia — um
    download a meio nunca passa por instalador completo. `progress_cb`
    recebe (bytes_baixados, total_ou_None). Devolve o caminho final.
    Lança UpdateError em falha de rede/escrita.
    """
    dest_dir = Path(dest_dir) if dest_dir else default_download_dir()
    dest_dir.mkdir(parents=True, exist_ok=True)
    name = filename or url.rsplit("/", 1)[-1] or "Recomp-Save-Sync-Setup.exe"
    final = dest_dir / name
    tmp = dest_dir / (name + ".part")
    open_url = opener or _default_opener
    try:
        with open_url(url, timeout) as resp:
            total = None
            try:
                length = resp.headers.get("Content-Length")
                total = int(length) if length else None
            except Exception:  # noqa: BLE001 — sem total, segue sem ele
                total = None
            downloaded = 0
            with open(tmp, "wb") as f:
                while True:
                    chunk = resp.read(1024 * 256)
                    if not chunk:
                        break
                    f.write(chunk)
                    downloaded += len(chunk)
                    if progress_cb is not None:
                        progress_cb(downloaded, total)
    except UpdateError:
        raise
    except (urllib.error.URLError, OSError) as exc:
        try:
            tmp.unlink(missing_ok=True)
        except OSError:
            pass
        raise UpdateError(f"não consegui baixar o instalador: {exc}") from exc
    os.replace(tmp, final)
    return final


def launch_installer(path: Path | str) -> bool:
    """Executa o Setup.exe — o instalador pede a confirmação ao
    utilizador (nada é instalado em silêncio).

    No Windows usa os.startfile (abre como duplo clique); noutros
    sistemas, executa-o diretamente. Devolve True se lançou, False se
    o ficheiro não existir.
    """
    path = Path(path)
    if not path.is_file():
        return False
    try:
        if sys.platform == "win32":
            os.startfile(str(path))  # noqa: S606 — ficheiro escolhido pelo utilizador
        else:
            subprocess.Popen([str(path)],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        return True
    except OSError:
        return False


__all__ = [
    "API_LATEST_URL",
    "REPO",
    "UpdateError",
    "UpdateInfo",
    "check_for_update",
    "default_download_dir",
    "download_update",
    "find_setup_asset",
    "is_newer",
    "launch_installer",
    "parse_version",
]

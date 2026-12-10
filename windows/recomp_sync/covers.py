"""Capas dos jogos no Windows (1.1.8).

Espelha o `RecompaCatalog` do Android: a capa vem do `art.cover`
do `index.json` do Recompa (SteamGridDB). O Windows não tinha
catálogo nenhum — este módulo é a única peça que fala com o
Recompa aqui.

Uso (sempre numa thread em segundo plano — há rede aqui):
  - `cover_url_for_package(pkg)` / `cover_url_for_name(name)`
    devolvem a URL da capa ou None.
  - `thumbnail_for_package(pkg, size=144)` devolve uma
    `PIL.Image` quadrada já redimensionada (cache em disco), ou
    None sem capa/rede. A UI mostra a inicial do jogo nesse caso.

Nada aqui levanta exceção: sem rede ou sem capa, devolve vazio e
a UI segue com a inicial. O catálogo em cache vale 24 h.
"""

from __future__ import annotations

import hashlib
import json
import re
import threading
import urllib.request
from pathlib import Path

from recomp_sync.paths import data_dir

CATALOG_URLS = (
    "https://recompa.app/index.json",
    "https://files.recompa.app/index.json",
    "https://recompa-web.recompa.workers.dev/files/index.json",
)
CACHE_MAX_AGE_S = 24 * 60 * 60
_TIMEOUT_S = 30

_lock = threading.Lock()


def _catalog_path() -> Path:
    return data_dir() / "catalog" / "index.json"


def _covers_dir() -> Path:
    return data_dir() / "covers"


def _norm(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "", text.lower())


def _download(url: str) -> str | None:
    req = urllib.request.Request(
        url, headers={"User-Agent": "Recomp-Save-Sync (Windows)"})
    try:
        with urllib.request.urlopen(req, timeout=_TIMEOUT_S) as resp:
            if resp.status != 200:
                return None
            return resp.read().decode("utf-8", "replace")
    except Exception:
        return None


def _parse(text: str) -> dict[str, str]:
    """Pacote Android -> URL da capa; e nome normalizado -> capa."""
    by_package: dict[str, str] = {}
    by_name: dict[str, str] = {}
    try:
        root = json.loads(text)
    except Exception:
        return {}
    for port in root.get("ports", []):
        if not isinstance(port, dict):
            continue
        art = port.get("art") or {}
        cover = (art.get("cover") or "").strip()
        if not cover:
            continue
        for fork in port.get("forks", []) or []:
            pkg = (fork.get("package") or "").strip()
            if pkg:
                by_package[pkg] = cover
        for key in (port.get("name", ""), port.get("game", "")):
            norm = _norm(key)
            if norm and norm not in by_name:
                by_name[norm] = cover
    return {"package": by_package, "name": by_name}


def _load_maps() -> dict:
    """Lê o catálogo: cache fresco, rede, cache velho — por esta
    ordem. Nunca levanta exceção."""
    cache = _catalog_path()
    try:
        if cache.exists():
            import time
            if time.time() - cache.stat().st_mtime < CACHE_MAX_AGE_S:
                maps = _parse(cache.read_text(encoding="utf-8"))
                if maps.get("package") or maps.get("name"):
                    return maps
    except Exception:
        pass
    for url in CATALOG_URLS:
        text = _download(url)
        if not text:
            continue
        maps = _parse(text)
        if not maps.get("package") and not maps.get("name"):
            continue
        try:
            cache.parent.mkdir(parents=True, exist_ok=True)
            cache.write_text(text, encoding="utf-8")
        except Exception:
            pass
        return maps
    try:
        if cache.exists():
            return _parse(cache.read_text(encoding="utf-8"))
    except Exception:
        pass
    return {"package": {}, "name": {}}


def cover_url_for_package(package: str) -> str | None:
    if not package:
        return None
    with _lock:
        return _load_maps()["package"].get(package)


def cover_url_for_name(name: str) -> str | None:
    if not name:
        return None
    with _lock:
        return _load_maps()["name"].get(_norm(name))


def _thumbnail_for_url(url: str, key: str, size: int):
    """Baixa/redimensiona a capa de `url` (cache por `key`) e
    devolve uma PIL.Image quadrada, ou None. Nunca levanta."""
    try:
        from PIL import Image
    except Exception:
        return None
    cached = _covers_dir() / f"{key}.png"
    try:
        if cached.exists():
            return Image.open(cached)
    except Exception:
        pass
    data = None
    try:
        req = urllib.request.Request(
            url, headers={"User-Agent": "Recomp-Save-Sync (Windows)"})
        with urllib.request.urlopen(req, timeout=_TIMEOUT_S) as resp:
            if resp.status == 200:
                data = resp.read()
    except Exception:
        return None
    if not data:
        return None
    try:
        import io
        img = Image.open(io.BytesIO(data)).convert("RGB")
        img.thumbnail((size, size), Image.LANCZOS)
        # Fundo da superfície para não deformar capas não quadradas.
        thumb = Image.new("RGB", (size, size), (27, 27, 31))
        thumb.paste(img, ((size - img.width) // 2,
                          (size - img.height) // 2))
        _covers_dir().mkdir(parents=True, exist_ok=True)
        thumb.save(cached, format="PNG")
        return thumb
    except Exception:
        return None


def thumbnail_for_package(package: str, size: int = 144):
    """Capa redimensionada (PIL.Image) para o cartão do jogo, com
    cache em disco por pacote. None sem capa, sem rede ou sem
    Pillow. Chamar fora da thread da UI."""
    url = cover_url_for_package(package)
    if not url:
        return None
    key = hashlib.sha256(package.encode("utf-8")).hexdigest()[:16]
    return _thumbnail_for_url(url, key, size)


def thumbnail_for_name(name: str, size: int = 144):
    """Como thumbnail_for_package, mas pela pesquisa por nome —
    para jogos sem pacote Android (não verificados)."""
    url = cover_url_for_name(name)
    if not url:
        return None
    key = hashlib.sha256(("name:" + name).encode("utf-8")).hexdigest()[:16]
    return _thumbnail_for_url(url, key, size)

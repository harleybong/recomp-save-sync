"""Sync inicial — escolha da origem do primeiro sync (2026-12-05).

Pedido do Harley: escolher, inicialmente, de qual aparelho vem o save
— PC (Windows) ou celular (Android) — em vez de o primeiro sync
decidir sozinho pelo mtime mais recente.

Modelo (partilhado pelos dois lados; o store do PC é o cofre central):
- Estado por jogo: "pending" (ainda não escolheu), "awaiting"
  (escolheu a origem, à espera que o lado de origem execute) ou
  "done" (sync inicial feito). Depois de "done", os syncs voltam à
  regra normal: mais recente por mtime vence.
- A escolha é guardada em dois sítios: na config do jogo
  (`initial_source` / `initial_done`, em config.json) e num marcador
  no store (`store/.initial/<game_id>.json`), que é a fonte de
  verdade entre os dois aparelhos — o servidor expõe-no em
  GET/POST /api/initial. Assim, escolher num lado dispensa escolher
  no outro: o outro lado lê o marcador e segue a escolha.
- Jogos que já sincronizaram alguma vez (last_sync) são "done" por
  migração — nunca lhes é pedido o sync inicial.
- Segurança: o lado que NÃO foi escolhido leva backup com timestamp
  antes de ser sobrescrito, como em qualquer sync. Nada é apagado
  sem backup.
"""
from __future__ import annotations

import json
from pathlib import Path

STATE_PENDING = "pending"
STATE_AWAITING = "awaiting"
STATE_DONE = "done"

SOURCE_PC = "pc"
SOURCE_ANDROID = "android"
SOURCES = (SOURCE_PC, SOURCE_ANDROID)


def marker_path(store_root: Path, game_id: str) -> Path:
    return Path(store_root) / ".initial" / f"{game_id}.json"


def read_marker(store_root: Path, game_id: str) -> dict | None:
    """Marcador do store, ou None se nunca houve sync inicial."""
    p = marker_path(store_root, game_id)
    if not p.is_file():
        return None
    try:
        data = json.loads(p.read_text(encoding="utf-8"))
        return data if isinstance(data, dict) else None
    except (ValueError, OSError):
        return None


def write_marker(store_root: Path, game_id: str,
                 done: bool, source: str | None) -> dict:
    """Grava o marcador (done/source) e devolve-o."""
    data = {"done": bool(done), "source": source}
    p = marker_path(store_root, game_id)
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
    return data


def delete_marker(store_root: Path, game_id: str) -> None:
    try:
        marker_path(store_root, game_id).unlink(missing_ok=True)
    except OSError:
        pass


def status(entry: dict | None, marker: dict | None) -> tuple[str, str | None]:
    """Estado do sync inicial de um jogo.

    entry: item de "games" da config (pode ter initial_source,
    initial_done, last_sync). marker: o marcador do store.
    Devolve (estado, origem) — origem é "pc"/"android"/None.
    """
    entry = entry or {}
    # Já sincronizou alguma vez -> done (migração de jogos antigos).
    if entry.get("initial_done") or entry.get("last_sync"):
        return STATE_DONE, entry.get("initial_source")
    if marker and marker.get("done"):
        return STATE_DONE, marker.get("source")
    if entry.get("initial_source") in SOURCES:
        return STATE_AWAITING, entry["initial_source"]
    if marker and marker.get("source") in SOURCES:
        return STATE_AWAITING, marker["source"]
    return STATE_PENDING, None

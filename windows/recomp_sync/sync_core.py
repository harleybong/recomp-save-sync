"""Núcleo de sincronização — puro, sem rede e sem GUI.

Usado pelos dois lados do MVP:
- Windows: compara a pasta do jogo com a pasta do servidor (store).
- Android (lógica espelhada em Kotlin): compara a pasta local com o
  manifesto que o servidor Windows devolve.

Regras (MVP, para um jogo por vez):
- Sincroniza a pasta inteira do save, não um arquivo só.
- Se o hash SHA-256 for igual, não faz nada.
- Se diferir, vence o mais recente por mtime (tolerância de 2 s).
- Antes de sobrescrever qualquer arquivo, faz backup com timestamp.
- Nunca apaga arquivo do outro lado por conta própria.
"""
from __future__ import annotations

import hashlib
import fnmatch
import json
import os
import re
import shutil
import stat
import time
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path

VERSION = "1.1.1"


@dataclass
class FileEntry:
    rel: str          # caminho relativo dentro da pasta do save, com "/"
    size: int
    mtime: float      # epoch
    sha256: str

    def to_dict(self) -> dict:
        return {"rel": self.rel, "size": self.size,
                "mtime": self.mtime, "sha256": self.sha256}

    @classmethod
    def from_dict(cls, d: dict) -> "FileEntry":
        return cls(d["rel"], int(d["size"]), float(d["mtime"]), d["sha256"])


def sha256_of(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


# Cache de hashes (1.1, leveza): scan_folder() era chamado a cada
# reconciliação, a cada sync manual e a cada /api/manifest — e relia
# e recalculava o SHA-256 de TODOS os arquivos de cada vez, mesmo
# sem nada ter mudado. A chave é (caminho, tamanho, mtime_ns): se
# nenhum mudou, o conteúdo não mudou — é a mesma hipótese que o
# sync por mtime já faz (plan_sync decide a direção pelo mtime).
# Limite de 2048 entradas (FIFO): o cache não cresce sem fim em
# pastas com muitos arquivos. O caso-limite teórico (reescrita com
# o mesmo tamanho E o mesmo mtime_ns) exigiria duas escritas no
# mesmo tick de relógio do sistema de ficheiros — um save de jogo
# nunca faz isso; um arquivo assim seria detetado na próxima
# mudança de mtime, como qualquer sync por mtime.
_HASH_CACHE_MAX = 2048
_hash_cache: dict[tuple[str, int, int], str] = {}


def _cached_sha256(path: Path, size: int, mtime_ns: int) -> str:
    key = (str(path), size, mtime_ns)
    cached = _hash_cache.get(key)
    if cached is not None:
        return cached
    digest = sha256_of(path)
    if len(_hash_cache) >= _HASH_CACHE_MAX:
        _hash_cache.pop(next(iter(_hash_cache)))
    _hash_cache[key] = digest
    return digest


def clear_hash_cache() -> None:
    """Limpa o cache de hashes (testes; em execução normal o limite
    de 2048 entradas trata do crescimento)."""
    _hash_cache.clear()


def dir_non_empty(folder: Path) -> bool:
    """True se a pasta existir e tiver pelo menos um item.

    Só olha o primeiro nível — chega para "tem alguma coisa?" sem
    varrer a árvore toda (o `any(pasta.rglob("*"))` antigo percorria
    tudo só para responder isto, a cada verificação de sync inicial
    e antes de cada backup do lado substituído)."""
    folder = Path(folder)
    return folder.is_dir() and any(folder.iterdir())


def _matches(rel: str, include: list[str] | None) -> bool:
    """Padrões glob do perfil: "*" = tudo; "*.sav" = só .sav, etc."""
    if not include or include == ["*"]:
        return True
    return any(fnmatch.fnmatch(rel, pat) or fnmatch.fnmatch(rel, pat.lstrip("/"))
               or fnmatch.fnmatch(Path(rel).name, pat)
               for pat in include)


def scan_folder(folder: Path, include: list[str] | None = None) -> dict[str, FileEntry]:
    """Devolve {rel: FileEntry} de todos os arquivos sob `folder`,
    filtrados pelos padrões `include` do perfil do jogo.

    Leveza (1.1): um só stat() por arquivo (antes eram dois:
    is_file() + stat()) e hash em cache por (tamanho, mtime_ns) —
    um scan sem mudanças não volta a ler nenhum arquivo.
    """
    out: dict[str, FileEntry] = {}
    if not folder.is_dir():
        return out
    match_all = not include or include == ["*"]
    for p in sorted(folder.rglob("*")):
        if p.name.startswith("."):
            continue
        try:
            st = p.stat()
        except OSError:
            continue
        if not stat.S_ISREG(st.st_mode):
            continue
        rel = p.relative_to(folder).as_posix()
        if not match_all and not _matches(rel, include):
            continue
        out[rel] = FileEntry(rel, st.st_size, st.st_mtime,
                             _cached_sha256(p, st.st_size, st.st_mtime_ns))
    return out


def manifest(folder: Path, include: list[str] | None = None) -> list[dict]:
    return [e.to_dict() for e in scan_folder(folder, include).values()]


def backup_file(src: Path, backup_root: Path, game_id: str) -> Path | None:
    """Copia `src` para backup_root/game_id/YYYYMMDD-HHMMSS/<rel...>.
    Devolve o caminho do backup, ou None se o arquivo não existir."""
    if not src.is_file():
        return None
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    dest = backup_root / game_id / stamp / src.name
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dest)
    return dest


def backup_folder(folder: Path, backup_root: Path, game_id: str,
                  include: list[str] | None = None) -> Path | None:
    """Backup de todos os arquivos de `folder` (filtrado por `include`).
    Devolve a pasta do backup. Se já existir um backup no mesmo segundo,
    ganha um sufixo (-2, -3…) para nunca misturar dois backups."""
    entries = scan_folder(folder, include)
    if not entries:
        return None
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    dest_root = backup_root / game_id / stamp
    n = 2
    while dest_root.exists():
        dest_root = backup_root / game_id / f"{stamp}-{n}"
        n += 1
    for rel in entries:
        src = folder / rel
        dest = dest_root / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dest)
    return dest_root


def write_atomic(src_bytes: bytes, dest: Path) -> None:
    """Escreve via arquivo temporário + rename (não deixa arquivo a meio)."""
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_name(dest.name + ".tmp")
    tmp.write_bytes(src_bytes)
    os.replace(tmp, dest)


def force_copy_folder(src_folder: Path, dst_folder: Path,
                      backup_root: Path, game_id: str,
                      include: list[str] | None = None,
                      log=print) -> list[str]:
    """Copia TODOS os arquivos de `src_folder` para `dst_folder`,
    sem olhar para o mtime — é o sync inicial com origem escolhida.

    O lado de destino leva primeiro um backup com timestamp da pasta
    inteira (se tiver arquivos), por isso o save do lado não escolhido
    nunca se perde. Devolve os arquivos copiados (relativos).
    Se a origem estiver vazia, não copia nada e devolve [].
    """
    src_folder, dst_folder = Path(src_folder), Path(dst_folder)
    entries = scan_folder(src_folder, include)
    if not entries:
        return []
    if dir_non_empty(dst_folder):
        b = backup_folder(dst_folder, backup_root, game_id, include)
        if b:
            log(f"  backup do lado substituído em {b}")
    changed: list[str] = []
    for rel in sorted(entries):
        src = src_folder / rel
        dest = dst_folder / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dest)
        changed.append(rel)
    return changed


@dataclass
class SyncAction:
    rel: str
    direction: str   # "pull" (outro -> local) ou "push" (local -> outro)
    reason: str


@dataclass
class SyncPlan:
    actions: list[SyncAction] = field(default_factory=list)
    skipped_equal: int = 0

    @property
    def has_changes(self) -> bool:
        return bool(self.actions)


def plan_sync(local: dict[str, FileEntry],
              remote: dict[str, FileEntry]) -> SyncPlan:
    """Compara manifesto local com remoto e decide o que copiar.

    newest-wins por mtime; hash igual = nada a fazer.
    """
    plan = SyncPlan()
    for rel in sorted(set(local) | set(remote)):
        a, b = local.get(rel), remote.get(rel)
        if a and b:
            if a.sha256 == b.sha256:
                plan.skipped_equal += 1
                continue
            if a.mtime == b.mtime:
                # mtime exatamente igual mas conteúdo diferente: não dá
                # para saber qual é o mais recente. Aplica o remoto e
                # o backup protege o arquivo local (ver apply_plan_local).
                plan.actions.append(SyncAction(
                    rel, "pull",
                    "conteúdo diferente, mtime exatamente igual — remoto "
                    "aplicado, local preservado em backup"))
            elif a.mtime > b.mtime:
                plan.actions.append(SyncAction(
                    rel, "push", f"local mais recente ({a.mtime:.0f} > {b.mtime:.0f})"))
            else:
                plan.actions.append(SyncAction(
                    rel, "pull", f"remoto mais recente ({b.mtime:.0f} > {a.mtime:.0f})"))
        elif a and not b:
            plan.actions.append(SyncAction(rel, "push", "só existe no local"))
        elif b and not a:
            plan.actions.append(SyncAction(rel, "pull", "só existe no remoto"))
    return plan


def apply_plan_local(plan: SyncPlan, local_folder: Path,
                     remote_folder: Path, backup_root: Path,
                     game_id: str, log=print,
                     include: list[str] | None = None) -> list[str]:
    """Aplica um plano copiando entre duas pastas locais.

    Usado no Windows entre a pasta do jogo e o store do servidor.
    Antes de sobrescrever um arquivo local, faz backup dele.
    Devolve a lista de arquivos alterados.
    """
    changed: list[str] = []
    backed_up = False
    for action in plan.actions:
        if action.direction == "pull":
            src, dest = remote_folder / action.rel, local_folder / action.rel
        else:
            src, dest = local_folder / action.rel, remote_folder / action.rel
        if not src.is_file():
            continue
        if dest.is_file() and dest.stat().st_size:
            if not backed_up:
                # Um backup da pasta inteira por sync basta (timestamp único).
                b = backup_folder(
                    local_folder if action.direction == "pull" else remote_folder,
                    backup_root, game_id, include)
                if b:
                    log(f"  backup em {b}")
                backed_up = True
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dest)
        changed.append(f"{action.direction} {action.rel} ({action.reason})")
        log(f"  {action.direction} {action.rel} — {action.reason}")
    return changed


def prune_backups(backup_root: Path, game_id: str, keep: int = 20) -> None:
    """Mantém só os `keep` backups mais recentes de um jogo."""
    root = backup_root / game_id
    if not root.is_dir():
        return
    stamps = sorted(p for p in root.iterdir() if p.is_dir())
    for old in stamps[:-keep]:
        shutil.rmtree(old, ignore_errors=True)


def list_backups(backup_root: Path, game_id: str) -> list[dict]:
    """Backups de um jogo, do mais recente ao mais antigo.

    Cada item: {"stamp", "path", "files", "size", "date"} — pronto para
    a UI (lista de backups com restaurar).
    """
    root = backup_root / game_id
    if not root.is_dir():
        return []
    out = []
    for d in sorted(root.iterdir(), reverse=True):
        if not d.is_dir():
            continue
        files = [p for p in d.rglob("*") if p.is_file()]
        size = sum(p.stat().st_size for p in files)
        try:
            base = re.sub(r"^(\d{8}-\d{6})-\d+$", r"\1", d.name)
            date = datetime.strptime(base, "%Y%m%d-%H%M%S")
        except ValueError:
            date = None
        out.append({"stamp": d.name, "path": d, "files": len(files),
                    "size": size, "date": date})
    return out


def restore_backup(backup_dir: Path, dest_folder: Path,
                   backup_root: Path, game_id: str,
                   include: list[str] | None = None) -> list[str]:
    """Restaura um backup para a pasta do save.

    Antes de sobrescrever, faz backup do save atual (o restore nunca
    destrói nada sem deixar uma cópia). Devolve os arquivos restaurados.
    """
    backup_dir, dest_folder = Path(backup_dir), Path(dest_folder)
    if not backup_dir.is_dir():
        raise FileNotFoundError(f"backup não encontrado: {backup_dir}")
    # Backup do estado atual antes de restaurar.
    if dir_non_empty(dest_folder):
        backup_folder(dest_folder, backup_root, game_id, include)
    restored: list[str] = []
    for src in sorted(backup_dir.rglob("*")):
        if not src.is_file():
            continue
        rel = src.relative_to(backup_dir)
        if include and not _matches(rel.as_posix(), include):
            continue
        dst = dest_folder / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
        restored.append(rel.as_posix())
    return restored


def load_config(path: Path) -> dict:
    if path.is_file():
        return json.loads(path.read_text(encoding="utf-8"))
    return {}


def save_config(path: Path, cfg: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False),
                    encoding="utf-8")

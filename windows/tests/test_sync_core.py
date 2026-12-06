"""Testes do núcleo de sync (sem rede, sem jogo). Corre com: python -m pytest tests/ -v
ou: python -m unittest discover -s tests -v
"""
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from recomp_sync.sync_core import (  # noqa: E402
    apply_plan_local, backup_folder, plan_sync, scan_folder, sha256_of,
)


def _write(folder: Path, rel: str, content: str, mtime: float | None = None):
    p = folder / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(content, encoding="utf-8")
    if mtime is not None:
        import os
        os.utime(p, (mtime, mtime))
    return p


def test_hash_e_iguais_nao_fazem_nada():
    with tempfile.TemporaryDirectory() as d:
        a, b = Path(d) / "a", Path(d) / "b"
        _write(a, "cking.sav", "save1")
        _write(b, "cking.sav", "save1")
        plan = plan_sync(scan_folder(a), scan_folder(b))
        assert not plan.has_changes and plan.skipped_equal == 1


def test_mais_recente_vence():
    with tempfile.TemporaryDirectory() as d:
        a, b = Path(d) / "a", Path(d) / "b"
        now = time.time()
        _write(a, "cking.sav", "velho", now - 100)
        _write(b, "cking.sav", "novo", now)
        plan = plan_sync(scan_folder(a), scan_folder(b))
        assert len(plan.actions) == 1
        assert plan.actions[0].direction == "pull"  # remoto (b) -> local (a)


def test_backup_antes_de_sobrescrever():
    with tempfile.TemporaryDirectory() as d:
        a, b, bk = Path(d) / "a", Path(d) / "b", Path(d) / "backups"
        now = time.time()
        _write(a, "cking.sav", "velho", now - 100)
        _write(b, "cking.sav", "novo", now)
        plan = plan_sync(scan_folder(a), scan_folder(b))
        changed = apply_plan_local(plan, a, b, bk, "windwaker-hd", log=lambda *_: None)
        assert changed
        assert (a / "cking.sav").read_text() == "novo"
        backups = list((bk / "windwaker-hd").rglob("cking.sav"))
        assert backups and backups[0].read_text() == "velho"


def test_arquivo_so_num_lado_e_copiado():
    with tempfile.TemporaryDirectory() as d:
        a, b = Path(d) / "a", Path(d) / "b"
        _write(a, "cking_miiverse.sav", "x")
        plan = plan_sync(scan_folder(a), scan_folder(b))
        assert plan.actions[0].direction == "push"


def test_scan_pasta_inteira():
    with tempfile.TemporaryDirectory() as d:
        a = Path(d) / "a"
        _write(a, "cking.sav", "1")
        _write(a, "cking_pic_order0.sav", "2")
        assert len(scan_folder(a)) == 2
        assert sha256_of(a / "cking.sav")

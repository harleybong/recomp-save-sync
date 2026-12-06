"""Testes da passada de leveza 1.1: cache de hash, stat único,
dir_non_empty, cache do IP local e teto da fila de log.

Corre com: python -m pytest tests/ -v
"""
import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import app as app_mod  # noqa: E402
from app import App  # noqa: E402
from recomp_sync import discovery as discovery_mod  # noqa: E402
from recomp_sync.reconciler import _fingerprint  # noqa: E402
from recomp_sync.sync_core import (  # noqa: E402
    _matches,
    clear_hash_cache,
    dir_non_empty,
    scan_folder,
)


def _write(folder: Path, rel: str, content: str):
    p = folder / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(content, encoding="utf-8")
    return p


def test_scan_folder_cache_evita_reler_arquivos_sem_mudanca(tmp_path, monkeypatch):
    """Segundo scan sem mudanças não volta a calcular nenhum hash."""
    clear_hash_cache()
    _write(tmp_path, "a.sav", "conteudo-a")
    _write(tmp_path, "b.sav", "conteudo-b")
    calls = {"n": 0}
    import recomp_sync.sync_core as core

    real_sha = core.sha256_of

    def counting(path):
        calls["n"] += 1
        return real_sha(path)

    monkeypatch.setattr(core, "sha256_of", counting)
    first = scan_folder(tmp_path)
    assert calls["n"] == 2
    second = scan_folder(tmp_path)
    assert second == first
    assert calls["n"] == 2  # nada relido: tudo veio do cache


def test_scan_folder_deteta_mudanca_de_conteudo(tmp_path):
    """Conteúdo alterado (mtime muda) -> hash novo, nunca o do cache."""
    clear_hash_cache()
    p = _write(tmp_path, "a.sav", "v1")
    before = scan_folder(tmp_path)["a.sav"].sha256
    now = time.time()
    p.write_text("v2-conteudo-diferente", encoding="utf-8")
    os.utime(p, (now + 10, now + 10))
    after = scan_folder(tmp_path)["a.sav"].sha256
    assert after != before


def test_scan_folder_cache_limitado_nao_cresce_sem_fim(tmp_path):
    clear_hash_cache()
    for i in range(30):
        _write(tmp_path, f"f{i}.sav", f"conteudo-{i}")
    scan_folder(tmp_path)
    import recomp_sync.sync_core as core

    assert len(core._hash_cache) == 30
    # O limite é 2048; com 30 arquivos o cache fica inteiro.
    assert len(core._hash_cache) <= core._HASH_CACHE_MAX


def test_matches_asterisco_e_atalho():
    assert _matches("qualquer/coisa.sav", ["*"]) is True
    assert _matches("x.sav", None) is True
    assert _matches("x.sav", ["*.sav"]) is True
    assert _matches("x.txt", ["*.sav"]) is False


def test_dir_non_empty(tmp_path):
    empty = tmp_path / "vazia"
    empty.mkdir()
    assert dir_non_empty(empty) is False
    assert dir_non_empty(tmp_path / "nao-existe") is False
    _write(tmp_path, "f.sav", "x")
    assert dir_non_empty(tmp_path) is True
    sub = tmp_path / "sub"
    sub.mkdir()
    assert dir_non_empty(sub) is False
    (sub / "dentro").mkdir()
    assert dir_non_empty(sub) is True  # subpasta vazia já conta


def test_fingerprint_inclui_arquivos_ocultos_como_antes(tmp_path):
    """O fingerprint inclui arquivos ocultos (comportamento antigo
    preservado — só o scan_folder do sync é que os ignora)."""
    _write(tmp_path, ".oculto.sav", "x")
    _write(tmp_path, "visivel.sav", "y")
    fp = _fingerprint(tmp_path)
    assert ".oculto.sav" in fp
    assert "visivel.sav" in fp
    # E o scan_folder continua a ignorá-los.
    assert ".oculto.sav" not in scan_folder(tmp_path)
    assert "visivel.sav" in scan_folder(tmp_path)


def test_local_ip_cache_60s(monkeypatch):
    """Segunda chamada dentro de 60 s não abre socket nenhum."""
    now = time.monotonic()
    monkeypatch.setattr(discovery_mod, "_local_ip_cache",
                        ("9.9.9.9", now))
    assert discovery_mod.local_ip() == "9.9.9.9"
    # Cache expirado (>60 s): volta a calcular (IP real, não o falso).
    monkeypatch.setattr(discovery_mod, "_local_ip_cache",
                        ("9.9.9.9", now - 120))
    assert discovery_mod.local_ip() != "9.9.9.9"


def test_log_q_tem_teto_500_linhas(tmp_path):
    """Semanas de execução sem abrir o Registro não enchem a memória."""
    cfg = tmp_path / "config.json"
    a = App(config_path=cfg)
    for i in range(600):
        a.log(f"linha {i}")
    assert a.log_q.qsize() <= 500
    lines = list(a.log_q.queue)
    assert lines[-1] == "linha 599"
    assert lines[0] != "linha 0"  # as mais antigas foram descartadas

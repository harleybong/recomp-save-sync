"""Testes dos 3 gatilhos (correção do Harley, 2026-12-05).

Regra de ouro: NUNCA sincronizar com o jogo aberto/rodando, e NUNCA
sincronizar ao abrir o app ou o jogo. Corre com: python -m pytest tests/ -v
"""
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from recomp_sync import watcher as watcher_mod  # noqa: E402
from recomp_sync.reconciler import Reconciler  # noqa: E402
from recomp_sync.watcher import GameWatcher  # noqa: E402


def _write(folder: Path, rel: str, content: str):
    p = folder / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(content, encoding="utf-8")
    return p


def _mk(tmp: Path):
    game, store, bk = tmp / "game", tmp / "store", tmp / "bk"
    game.mkdir()
    store.mkdir()
    return game, store, bk


def test_abrir_o_jogo_nao_sincroniza(tmp_path):
    """Gatilho corrigido: ao ABRIR, nada é copiado."""
    game, store, bk = _mk(tmp_path)
    _write(store, "cking.sav", "do-celular-mais-recente")
    _write(game, "cking.sav", "do-pc-antigo")
    gw = GameWatcher("windwaker-hd", game, store, bk, ["Wind Waker HD.exe"],
                     log=lambda *_: None)
    watcher_mod.is_process_running = lambda names: True
    assert gw.poll_once() == "started"
    # O save do PC NÃO foi sobrescrito na abertura.
    assert (game / "cking.sav").read_text() == "do-pc-antigo"


def test_fechar_o_jogo_sincroniza(tmp_path):
    """Gatilho 1: ao FECHAR, pasta do jogo -> store."""
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "do-pc-novo")
    gw = GameWatcher("windwaker-hd", game, store, bk, ["Wind Waker HD.exe"],
                     log=lambda *_: None)
    gw.running = True  # simula que o jogo estava rodando
    watcher_mod.is_process_running = lambda names: False
    assert gw.poll_once() == "stopped"
    assert (store / "cking.sav").read_text() == "do-pc-novo"


def test_arquivo_alterado_dispara_sync_com_jogo_fechado(tmp_path):
    """Gatilho 2: mudança na pasta do save + debounce + jogo fechado."""
    game, store, bk = _mk(tmp_path)
    _write(game, "cking.sav", "v1")
    r = Reconciler("windwaker-hd", game, store, bk,
                   game_is_running=lambda: False,
                   debounce_s=0, reconcile_s=10 ** 9, log=lambda *_: None)
    # Conteúdo com TAMANHO diferente de "v1": o reconciler deteta a
    # mudança por (tamanho, mtime) — se o novo conteúdo tivesse o
    # mesmo tamanho e caísse no mesmo tick de mtime (acontece no
    # Windows, onde a granularidade do mtime é maior), a impressão
    # digital não mudava e o sync nunca disparava. O tamanho
    # diferente garante a deteção em qualquer SO.
    _write(game, "cking.sav", "v2-conteudo-novo")
    r.poll_once()  # detecta a mudança, inicia o debounce
    assert not (store / "cking.sav").exists()  # ainda não copiou
    r.poll_once()  # estável -> sincroniza
    assert (store / "cking.sav").read_text() == "v2-conteudo-novo"


def test_reconciler_adiado_com_jogo_aberto(tmp_path):
    """Regra de ouro: com o jogo rodando, nada é copiado."""
    game, store, bk = _mk(tmp_path)
    _write(store, "cking.sav", "do-celular")
    _write(game, "cking.sav", "do-pc")
    r = Reconciler("windwaker-hd", game, store, bk,
                   game_is_running=lambda: True,
                   debounce_s=0, reconcile_s=10 ** 9, log=lambda *_: None)
    r.trigger_discovery()
    r.poll_once()
    assert (game / "cking.sav").read_text() == "do-pc"
    assert (store / "cking.sav").read_text() == "do-celular"


def test_descoberta_na_rede_reconcilia_com_jogo_fechado(tmp_path):
    """Gatilho 3: PC descoberto na rede -> store -> pasta do jogo."""
    game, store, bk = _mk(tmp_path)
    import os
    now = time.time()
    _write(game, "cking.sav", "do-pc-antigo")
    os.utime(game / "cking.sav", (now - 100, now - 100))
    _write(store, "cking.sav", "do-celular-mais-recente")
    os.utime(store / "cking.sav", (now, now))
    r = Reconciler("windwaker-hd", game, store, bk,
                   game_is_running=lambda: False,
                   debounce_s=0, reconcile_s=10 ** 9, log=lambda *_: None)
    r.trigger_discovery()
    r.poll_once()
    assert (game / "cking.sav").read_text() == "do-celular-mais-recente"
    # E o backup do save antigo existe.
    assert list((bk / "windwaker-hd").rglob("cking.sav"))

"""Testes de desempenho (lado Windows) — reconciler.py.

Regras:
- O tick periódico do reconciler espaça quando nada muda (30 s ->
  60 s -> 120 s -> 240 s, teto de 300 s); qualquer mudança ou uma
  descoberta na rede repõe os 30 s.
- "nada a fazer" só se regista na primeira vez e na mudança de
  estado (de "houve sync" para "nada a fazer") — não a cada tick.
- O aviso de sync adiado (jogo aberto / sync inicial por fazer)
  também só se regista uma vez por estado, não a cada poll de 5 s.
Corre com: python -m pytest tests/ -v
"""
import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from recomp_sync.reconciler import Reconciler  # noqa: E402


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


def _reconciler(tmp, logs, **kw):
    game, store, bk = _mk(tmp)
    kw.setdefault("game_is_running", lambda: False)
    kw.setdefault("debounce_s", 0)
    kw.setdefault("reconcile_s", 30.0)
    kw.setdefault("log", logs.append)
    return Reconciler("windwaker-hd", game, store, bk, **kw), game, store, bk


def test_intervalo_adaptativo_dobra_quando_nada_muda(tmp_path):
    logs: list[str] = []
    r, _game, _store, _bk = _reconciler(tmp_path, logs)
    assert r._reconcile_interval() == 30.0
    # Três reconciliações sem alterações: 30 -> 60 -> 120 -> 240.
    for expected in (60.0, 120.0, 240.0):
        r._sync_both_ways("verificação periódica")
        assert r._reconcile_interval() == expected
    # Teto de 300 s (não 480 s).
    r._sync_both_ways("verificação periódica")
    assert r._reconcile_interval() == 300.0
    r._sync_both_ways("verificação periódica")
    assert r._reconcile_interval() == 300.0


def test_mudanca_repoe_o_intervalo_base(tmp_path):
    logs: list[str] = []
    r, game, _store, _bk = _reconciler(tmp_path, logs)
    r._sync_both_ways("verificação periódica")
    r._sync_both_ways("verificação periódica")
    assert r._reconcile_interval() == 120.0
    _write(game, "cking.sav", "novo-save")
    r.poll_once()  # deteta a mudança
    r.poll_once()  # estável -> sincroniza (houve alterações)
    assert r._reconcile_interval() == 30.0


def test_descoberta_repoe_o_intervalo_base(tmp_path):
    logs: list[str] = []
    r, _game, _store, _bk = _reconciler(tmp_path, logs)
    r._sync_both_ways("verificação periódica")
    assert r._reconcile_interval() == 60.0
    r.trigger_discovery()
    assert r._reconcile_interval() == 30.0


def test_tick_periodico_respeita_o_intervalo_adaptativo(tmp_path):
    logs: list[str] = []
    r, _game, _store, _bk = _reconciler(tmp_path, logs)
    # Forçar o tick a estar "vencido": com nada a mudar, o segundo
    # tick só acontece depois do intervalo adaptado (60 s).
    r._last_reconcile = time.time() - 31
    r.poll_once()  # reconcilia (nada a fazer) -> intervalo passa a 60 s
    assert r._reconcile_interval() == 60.0
    assert r._idle_reconciles == 1
    r._last_reconcile = time.time() - 31
    r.poll_once()  # 31 s depois do último: ainda dentro dos 60 s
    assert r._idle_reconciles == 1  # o tick não disparou
    r._last_reconcile = time.time() - 61
    r.poll_once()  # 61 s: o tick vence e reconcilia outra vez
    assert r._idle_reconciles == 2
    assert r._reconcile_interval() == 120.0


def test_nada_a_fazer_so_se_regista_uma_vez(tmp_path):
    logs: list[str] = []
    r, _game, _store, _bk = _reconciler(tmp_path, logs)
    r._sync_both_ways("verificação periódica")
    r._sync_both_ways("verificação periódica")
    r._sync_both_ways("verificação periódica")
    assert len([m for m in logs if "nada a fazer" in m]) == 1


def test_nada_a_fazer_volta_a_registar_depois_de_um_sync(tmp_path):
    logs: list[str] = []
    r, game, _store, _bk = _reconciler(tmp_path, logs)
    r._sync_both_ways("verificação periódica")
    assert len([m for m in logs if "nada a fazer" in m]) == 1
    _write(game, "cking.sav", "novo-save")
    r.poll_once()
    r.poll_once()  # sincroniza (houve alterações)
    assert any("sincronizado" in m for m in logs)
    r._sync_both_ways("verificação periódica")  # outra vez nada a fazer
    assert len([m for m in logs if "nada a fazer" in m]) == 2


def test_sync_adiado_com_jogo_aberto_so_se_regista_uma_vez(tmp_path):
    logs: list[str] = []
    r, _game, _store, _bk = _reconciler(
        tmp_path, logs, game_is_running=lambda: True)
    r._sync_both_ways("verificação periódica")
    r._sync_both_ways("verificação periódica")
    r._sync_both_ways("verificação periódica")
    assert len([m for m in logs if "sync adiado" in m]) == 1


def test_sync_inicial_por_fazer_so_se_regista_uma_vez(tmp_path):
    logs: list[str] = []
    r, _game, _store, _bk = _reconciler(
        tmp_path, logs, initial_mode=lambda: ("pending", None))
    r._sync_both_ways("verificação periódica")
    r._sync_both_ways("verificação periódica")
    assert len([m for m in logs if "sync inicial por escolher" in m]) == 1

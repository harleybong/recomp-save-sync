"""Upload do celular no sync inicial (origem android) — 0.1.6.

Causa raiz (2026-12-05): o caminho Android do Wind Waker estava
errado (".../files/data/save/user" em vez de ".../files/save/user"),
por isso o celular enviava 0 arquivos e nada chegava ao PC. Estes
testes travam (1) o caminho corrigido no perfil padrão e (2) a linha
de log do servidor quando o upload inicial do celular chega ao store
— antes, um upload perdido no caminho era invisível no log do PC.
"""

import json
import sys
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from recomp_sync.initial import write_marker  # noqa: E402
from recomp_sync.profiles import DEFAULT_GAMES  # noqa: E402
from recomp_sync.server import SyncServer  # noqa: E402


def test_default_windwaker_android_path_has_no_data_segment():
    game = next(g for g in DEFAULT_GAMES if g.game_id == "windwaker-hd")
    assert game.android_save_path == (
        "/storage/emulated/0/Android/data/org.wwhdrecomp.app/files/save/user"
    )
    assert "/files/data/" not in game.android_save_path
    # O caminho do PC continua com data/ — só o Android estava errado.
    assert game.pc_save_rel == "data/save/user"


def _post_upload(port, game="windwaker-hd", data=b"save-bytes"):
    """POST /api/upload com Connection: close — sem keep-alive, a
    thread do pedido no servidor termina logo após responder, em
    vez de ficar pendurada à espera do próximo pedido (isso
    abortava a suite sob Xvfb no GC)."""
    req = urllib.request.Request(
        f"http://127.0.0.1:{port}/api/upload?game={game}&file=cking.sav",
        data=data, method="POST",
        headers={"Content-Type": "application/octet-stream",
                 "Connection": "close"},
    )
    with urllib.request.urlopen(req, timeout=10) as resp:
        return resp.status, json.loads(resp.read())


def _wait_httpd(server, timeout_s=5.0):
    import time
    deadline = time.time() + timeout_s
    while server.httpd is None and time.time() < deadline:
        time.sleep(0.05)
    assert server.httpd is not None, "servidor não arrancou"
    return server.httpd.server_address[1]


def test_upload_from_awaiting_android_phone_is_logged(tmp_path):
    store = tmp_path / "store"
    logs: list[str] = []
    server = SyncServer(store, token="", games=["windwaker-hd"],
                        log=logs.append)
    write_marker(store, "windwaker-hd", done=False, source="android")
    server.start_thread(host="127.0.0.1", port=0)
    try:
        port = _wait_httpd(server)
        status, body = _post_upload(port)
        assert status == 200
        assert body["ok"] is True
        assert (store / "windwaker-hd" / "cking.sav").read_bytes() == b"save-bytes"
        assert any("upload inicial do celular recebido" in line
                   for line in logs), logs
    finally:
        server.httpd.shutdown()
        server.httpd.server_close()


def test_upload_without_awaiting_android_marker_logs_no_initial_line(tmp_path):
    store = tmp_path / "store"
    logs: list[str] = []
    server = SyncServer(store, token="", games=["windwaker-hd"],
                        log=logs.append)
    server.start_thread(host="127.0.0.1", port=0)
    try:
        port = _wait_httpd(server)
        status, _body = _post_upload(port)
        assert status == 200
        assert not any("upload inicial do celular" in line for line in logs)
    finally:
        server.httpd.shutdown()
        server.httpd.server_close()

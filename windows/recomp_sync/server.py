"""Servidor HTTP do sync — só rede local, sem dependências.

O servidor é o "cofre" central: guarda a cópia mais recente de cada
save em `store/<game_id>/` e um histórico de versões em
`store/<game_id>/.versions/`. Ele NÃO toca na pasta do jogo diretamente;
quem copia entre a pasta do jogo e o store é o watcher / sync manual
(ver sync_core.apply_plan_local).

Endpoints (JSON, exceto download que devolve bytes):
  GET  /api/ping                          -> {"ok": true, "app": ..., "games": [...]}
  GET  /api/manifest?game=<id>            -> {"files": [FileEntry...]}
  GET  /api/download?game=<id>&file=<rel> -> bytes do arquivo
  POST /api/upload?game=<id>&file=<rel>   -> body = bytes; guarda versão antiga
  GET  /api/versions?game=<id>            -> lista de versões guardadas
  GET  /api/restore?game=<id>&version=<ts>&file=<rel> -> bytes de uma versão
  GET  /api/initial?game=<id> -> {"done": bool, "source": "pc"|"android"|null}
       Estado do sync inicial (ver recomp_sync/initial.py): o marcador
       vive em store/.initial/<id>.json e é a fonte de verdade entre
       PC e celular — escolher num lado dispensa escolher no outro.
  POST /api/initial?game=<id> -> body JSON {"done": bool, "source": ...}
       Grava o marcador do sync inicial. Sem "source", apaga o marcador
       (refazer o sync inicial).

Autenticação: se `token` estiver configurado, o cliente tem de mandar
o header `X-Sync-Token: <token>`. Sem token configurado, aceita qualquer
pedido da rede local (MVP; configure um token — ver config.example.json).
"""
from __future__ import annotations

import json
import shutil
import threading
import time
from datetime import datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

from .initial import delete_marker, read_marker, write_marker
from .sync_core import VERSION, manifest, scan_folder, write_atomic

PORT = 8765


def _safe_rel(rel: str) -> str | None:
    """Rejeita `..` e caminhos absolutos — nunca sair da pasta do jogo."""
    if not rel or rel.startswith(("/", "\\")) or ".." in Path(rel).parts:
        return None
    return rel.replace("\\", "/")


class SyncServer:
    def __init__(self, store_root: Path, token: str = "",
                 games: list[str] | None = None, log=print,
                 on_marker=None):
        self.store_root = Path(store_root)
        self.token = token
        self.games = games or []
        self.log = log
        # on_marker(game_id): chamado quando o celular publica/apaga
        # a escolha do sync inicial (POST /api/initial) — a UI do PC
        # atualiza o cartão logo, sem esperar pelo tick de 30 s do
        # reconciler.
        self.on_marker = on_marker
        self.httpd: ThreadingHTTPServer | None = None

    def game_dir(self, game_id: str) -> Path:
        return self.store_root / game_id

    def _check_auth(self, handler: BaseHTTPRequestHandler) -> bool:
        if not self.token:
            return True
        return handler.headers.get("X-Sync-Token") == self.token

    def make_handler(self):
        server = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, fmt, *args):  # silencia o log padrão
                server.log(f"[http] {self.address_string()} {fmt % args}")

            def _send_json(self, code: int, obj: dict):
                body = json.dumps(obj, ensure_ascii=False).encode("utf-8")
                self.send_response(code)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def _send_bytes(self, code: int, data: bytes,
                            ctype="application/octet-stream"):
                self.send_response(code)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def _params(self):
                return parse_qs(urlparse(self.path).query)

            def do_GET(self):
                if not server._check_auth(self):
                    return self._send_json(401, {"error": "token inválido"})
                parsed = urlparse(self.path)
                params = self._params()
                game = (params.get("game") or [""])[0]
                if parsed.path == "/api/ping":
                    return self._send_json(200, {
                        "ok": True, "app": "recomp-save-sync", "version": VERSION,
                        "games": server.games,
                        "time": time.time(),
                    })
                if game not in server.games:
                    return self._send_json(404, {"error": "jogo desconhecido"})
                if parsed.path == "/api/initial":
                    m = read_marker(server.store_root, game)
                    if m is None:
                        return self._send_json(200, {"done": False, "source": None})
                    return self._send_json(200, {
                        "done": bool(m.get("done")),
                        "source": m.get("source"),
                    })
                gdir = server.game_dir(game)
                if parsed.path == "/api/manifest":
                    return self._send_json(200, {"files": manifest(gdir)})
                if parsed.path == "/api/download":
                    rel = _safe_rel((params.get("file") or [""])[0])
                    if rel is None:
                        return self._send_json(400, {"error": "file inválido"})
                    f = gdir / rel
                    if not f.is_file():
                        return self._send_json(404, {"error": "arquivo não encontrado"})
                    return self._send_bytes(200, f.read_bytes())
                if parsed.path == "/api/versions":
                    vdir = gdir / ".versions"
                    versions = sorted(
                        (p.name for p in vdir.iterdir() if p.is_dir()),
                        reverse=True) if vdir.is_dir() else []
                    return self._send_json(200, {"versions": versions})
                if parsed.path == "/api/restore":
                    rel = _safe_rel((params.get("file") or [""])[0])
                    ver = (params.get("version") or [""])[0]
                    if rel is None or not ver:
                        return self._send_json(400, {"error": "parâmetros inválidos"})
                    f = gdir / ".versions" / ver / rel
                    if not f.is_file():
                        return self._send_json(404, {"error": "versão não encontrada"})
                    return self._send_bytes(200, f.read_bytes())
                return self._send_json(404, {"error": "rota desconhecida"})

            def do_POST(self):
                if not server._check_auth(self):
                    return self._send_json(401, {"error": "token inválido"})
                parsed = urlparse(self.path)
                params = self._params()
                game = (params.get("game") or [""])[0]
                if game not in server.games:
                    return self._send_json(404, {"error": "jogo desconhecido"})
                if parsed.path == "/api/initial":
                    length = int(self.headers.get("Content-Length") or 0)
                    raw = self.rfile.read(length) if length else b"{}"
                    try:
                        body = json.loads(raw.decode("utf-8") or "{}")
                    except ValueError:
                        return self._send_json(400, {"error": "JSON inválido"})
                    source = body.get("source")
                    if source is None:
                        delete_marker(server.store_root, game)
                        if server.on_marker is not None:
                            server.on_marker(game)
                        return self._send_json(200, {"ok": True, "done": False,
                                                     "source": None})
                    if source not in ("pc", "android"):
                        return self._send_json(400, {"error": "source inválido"})
                    m = write_marker(server.store_root, game,
                                     bool(body.get("done")), source)
                    if server.on_marker is not None:
                        server.on_marker(game)
                    return self._send_json(200, {"ok": True, "done": m["done"],
                                                 "source": m["source"]})
                if parsed.path != "/api/upload":
                    return self._send_json(404, {"error": "rota/jogo desconhecido"})
                rel = _safe_rel((params.get("file") or [""])[0])
                if rel is None:
                    return self._send_json(400, {"error": "file inválido"})
                length = int(self.headers.get("Content-Length") or 0)
                data = self.rfile.read(length) if length else b""
                gdir = server.game_dir(game)
                dest = gdir / rel
                if dest.is_file():
                    # Guarda a versão antiga antes de sobrescrever.
                    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
                    vdest = gdir / ".versions" / stamp / rel
                    vdest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(dest, vdest)
                write_atomic(data, dest)
                server.log(f"[http] upload {game}/{rel} ({len(data)} bytes)")
                # Sync inicial com origem no celular: o upload do
                # celular chegou ao store — o reconciler copia para
                # a pasta do jogo no próximo tick e marca o sync
                # inicial como feito. Sem esta linha, um upload
                # perdido no caminho era invisível no log do PC.
                m = read_marker(server.store_root, game)
                if (m is not None and m.get("source") == "android"
                        and not m.get("done")):
                    server.log(f"[http] upload inicial do celular "
                               f"recebido ({game}/{rel}) — o reconciler "
                               f"copia para a pasta do jogo")
                return self._send_json(200, {"ok": True, "rel": rel,
                                             "size": len(data)})

        return Handler

    def serve_forever(self, host: str = "0.0.0.0", port: int = PORT):
        self.httpd = ThreadingHTTPServer((host, port), self.make_handler())
        self.log(f"[server] a ouvir em {host}:{port} (store: {self.store_root})")
        self.httpd.serve_forever()

    def start_thread(self, host: str = "0.0.0.0", port: int = PORT) -> threading.Thread:
        t = threading.Thread(target=self.serve_forever, args=(host, port),
                             daemon=True, name="recomp-server")
        t.start()
        return t

    def stop(self):
        if self.httpd:
            self.httpd.shutdown()
            # Fechar o socket de escuta: sem isto, as threads de
            # pedido HTTP/1.1 (keep-alive) ficavam penduradas e o
            # processo abortava no GC em testes sob Xvfb.
            self.httpd.server_close()
            self.httpd = None

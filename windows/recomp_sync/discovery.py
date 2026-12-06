"""Descoberta na rede local (UDP broadcast).

O PC responde a broadcasts; o celular encontra o PC sem digitar IP.
Protocolo (UDP, porta 8766):
  celular -> broadcast "RECOMP-SAVE-SYNC-DISCOVER"
  PC      -> unicast JSON {"app":"recomp-save-sync","host":<ip>,"port":8765,
                          "device":<nome-do-pc>,"games":[...]}
Com fallback manual: o app Android também aceita digitar o IP do PC.
"""
from __future__ import annotations

import json
import socket
import threading
import time

DISCOVERY_PORT = 8766
DISCOVER_MSG = b"RECOMP-SAVE-SYNC-DISCOVER"

# Cache do IP local (1.1, leveza): local_ip() abria um socket UDP a
# CADA chamada — e é chamada a cada resposta de descoberta e a cada
# render da UI. O IP local muda pouco; 60 s chegam (uma mudança de
# rede é apanhada na próxima descoberta/render).
_LOCAL_IP_TTL_S = 60.0
_local_ip_cache: tuple[str, float] | None = None


def local_ip() -> str:
    """IP da interface usada para sair à rede local (sem enviar nada)."""
    global _local_ip_cache
    now = time.monotonic()
    if _local_ip_cache is not None:
        ip, when = _local_ip_cache
        if now - when < _LOCAL_IP_TTL_S:
            return ip
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        s.connect(("8.8.8.8", 80))
        ip = s.getsockname()[0]
    except OSError:
        ip = "127.0.0.1"
    finally:
        s.close()
    _local_ip_cache = (ip, now)
    return ip


class DiscoveryResponder(threading.Thread):
    """Ouve broadcasts e responde com os dados do servidor. Roda no PC.

    `on_discover`: chamado quando um celular descobre o PC — é o
    gatilho 3 (aparelhos se reconheceram na rede): o app chama o
    reconciler para comparar os saves, SÓ com o jogo fechado.

    `wifi_ok`: opcional, callable -> bool (ver App.wifi_ok). Fora da
    Wi-Fi permitida o PC NEM RESPONDE ao broadcast: o celular não
    encontra o PC e nenhum sync de rede acontece. O bloqueio é
    registado uma só vez por mudança de estado, não a cada broadcast
    (um celular a transmitir em loop enchia o Registro).
    """

    def __init__(self, port: int = 8765, games: list[str] | None = None,
                 device: str | None = None, log=print,
                 on_discover=None, wifi_ok=None):
        super().__init__(daemon=True, name="recomp-discovery")
        self.port = port
        self.games = games or []
        self.device = device or socket.gethostname()
        self.log = log
        self.on_discover = on_discover
        self.wifi_ok = wifi_ok
        self._stop = threading.Event()
        self._wifi_blocked_logged = False

    def run(self):
        sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        sock.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
        sock.bind(("", DISCOVERY_PORT))
        sock.settimeout(1.0)
        self.log(f"[discovery] a ouvir UDP {DISCOVERY_PORT}")
        while not self._stop.is_set():
            try:
                data, addr = sock.recvfrom(1024)
            except socket.timeout:
                continue
            except OSError:
                break
            if data.strip() == DISCOVER_MSG:
                if self.wifi_ok is not None and not self.wifi_ok():
                    # Fora da Wi-Fi permitida: não responder (nem
                    # chamar on_discover). Só se regista a mudança
                    # de estado — ver docstring da classe.
                    if not self._wifi_blocked_logged:
                        self._wifi_blocked_logged = True
                        self.log("[discovery] fora da Wi-Fi permitida — "
                                 "a ignorar broadcasts até voltar à rede "
                                 "permitida")
                    continue
                if self._wifi_blocked_logged:
                    self._wifi_blocked_logged = False
                    self.log("[discovery] de volta à Wi-Fi permitida")
                payload = json.dumps({
                    "app": "recomp-save-sync", "host": local_ip(),
                    "port": self.port, "device": self.device,
                    "games": self.games,
                }).encode("utf-8")
                sock.sendto(payload, addr)
                self.log(f"[discovery] respondido a {addr[0]}")
                if self.on_discover:
                    try:
                        self.on_discover(addr[0])
                    except Exception as exc:
                        self.log(f"[discovery] erro no callback: {exc}")

    def stop(self):
        self._stop.set()


def discover(timeout: float = 3.0) -> list[dict]:
    """Procura PCs com recomp-save-sync na rede local. Devolve lista de infos."""
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    sock.settimeout(timeout)
    found: list[dict] = []
    try:
        sock.sendto(DISCOVER_MSG, ("<broadcast>", DISCOVERY_PORT))
        while True:
            try:
                data, _addr = sock.recvfrom(4096)
                info = json.loads(data.decode("utf-8"))
                if info.get("app") == "recomp-save-sync" and info not in found:
                    found.append(info)
            except socket.timeout:
                break
            except (json.JSONDecodeError, UnicodeDecodeError):
                continue
    finally:
        sock.close()
    return found

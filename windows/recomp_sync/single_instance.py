"""Instância única — lançar o app de novo abre a janela existente.

Porquê: o app vive em segundo plano (bandeja do sistema). Se o
utilizador clicar no atalho do Menu Iniciar com o app já a correr,
não pode arrancar uma segunda cópia (dois servidores na mesma porta,
dois watchers) — tem de trazer a janela que já existe para a frente.

Como: no Windows, um mutex nomeado do Win32 (CreateMutex) diz se já
há uma instância; noutros sistemas, um socket em 127.0.0.1. A
instância principal também escuta nesse socket: a segunda instância
liga-se, manda "show" e sai logo. Só biblioteca padrão.
"""
from __future__ import annotations

import socket
import sys
import threading

DEFAULT_PORT = 18765
MUTEX_NAME = "RecompSaveSyncSingleInstance"


class SingleInstance:
    """Garante uma só instância. `acquire()` devolve True se esta é a
    primeira (principal) ou False se já havia outra (que foi avisada
    para mostrar a janela). `on_show` é chamado na principal quando
    outra instância pede para mostrar a janela."""

    def __init__(self, port: int = DEFAULT_PORT, on_show=None):
        self.port = port
        self.on_show = on_show
        self._sock: socket.socket | None = None
        self._mutex = None
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None

    # -- mutex do Windows -------------------------------------------------
    def _win_mutex_taken(self) -> bool | None:
        """True se já há outra instância (mutex existe), False se esta
        fica com o mutex, None se não é Windows / falhou."""
        if not sys.platform.startswith("win"):
            return None
        try:
            import ctypes
            kernel32 = ctypes.windll.kernel32
            handle = kernel32.CreateMutexW(None, False, MUTEX_NAME)
            if not handle:
                return None
            self._mutex = handle
            # 183 = ERROR_ALREADY_EXISTS: outra instância já o criou.
            return kernel32.GetLastError() == 183
        except Exception:
            return None

    # -- socket de notificação (127.0.0.1, só local) ----------------------
    def _listen(self) -> None:
        while not self._stop.is_set():
            try:
                assert self._sock is not None
                self._sock.settimeout(0.5)
                conn, _ = self._sock.accept()
            except socket.timeout:
                continue
            except OSError:
                break
            with conn:
                try:
                    conn.recv(64)
                except OSError:
                    pass
            if self.on_show:
                try:
                    self.on_show()
                except Exception:
                    pass

    def _start_listener(self) -> None:
        try:
            sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            sock.bind(("127.0.0.1", self.port))
            sock.listen(1)
            self._sock = sock
            self._thread = threading.Thread(target=self._listen,
                                            daemon=True, name="single-instance")
            self._thread.start()
        except OSError:
            self._sock = None

    def _notify_existing(self) -> None:
        try:
            with socket.create_connection(("127.0.0.1", self.port),
                                         timeout=2) as conn:
                conn.sendall(b"show\n")
        except OSError:
            pass

    def acquire(self) -> bool:
        """True = esta é a principal; False = já havia outra (avisada)."""
        taken = self._win_mutex_taken()
        if taken:
            # `_win_mutex_taken()` abriu um handle para o mutex que já
            # existe — se não o fecharmos aqui, o mutex fica preso a
            # ESTA instância (que não é a principal e nunca chama
            # release()) e qualquer acquire() seguinte no mesmo
            # processo vê o mutex como ocupado para sempre. No app
            # real o processo morre e o SO fecha o handle, mas nos
            # testes (e em qualquer uso repetido no mesmo processo)
            # o vazamento quebra o próximo acquire.
            if self._mutex is not None:
                try:
                    import ctypes
                    ctypes.windll.kernel32.CloseHandle(self._mutex)
                except Exception:
                    pass
                self._mutex = None
            self._notify_existing()
            return False
        if taken is None:
            # Sem mutex (Linux/macOS): o socket é o cadeado.
            try:
                sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                sock.bind(("127.0.0.1", self.port))
                sock.listen(1)
            except OSError:
                self._notify_existing()
                return False
            self._sock = sock
            self._thread = threading.Thread(target=self._listen,
                                            daemon=True, name="single-instance")
            self._thread.start()
            return True
        # Windows, mutex nosso: escuta o socket para o "show".
        self._start_listener()
        return True

    def release(self) -> None:
        self._stop.set()
        if self._sock is not None:
            # shutdown() desbloqueia o accept() da thread ouvinte —
            # só close() não chega no Linux (o accept fica bloqueado
            # e a porta continua ocupada, impedindo um novo acquire).
            try:
                self._sock.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            try:
                self._sock.close()
            except OSError:
                pass
            self._sock = None
        if self._mutex is not None:
            try:
                import ctypes
                ctypes.windll.kernel32.CloseHandle(self._mutex)
            except Exception:
                pass
            self._mutex = None

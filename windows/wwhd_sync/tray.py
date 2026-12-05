"""Ícone da bandeja do sistema (tray) — pystray, dependência OPCIONAL.

O app NÃO falha sem o pystray: `tray_available()` devolve False e o
app cai para o modo sem bandeja — fechar/minimizar esconde a janela
e clicar no atalho (instância única) volta a mostrá-la. Com o
pystray instalado (o build-installer instala-o), há um ícone na
bandeja com o menu: Abrir / Sincronizar agora / Sair.

O ícone é desenhado com o Pillow em código (quadrado azul com uma
seta circular branca) — não precisa de nenhum ficheiro de imagem.
"""
from __future__ import annotations

import threading


def tray_available() -> bool:
    """True se dá para mostrar a bandeja (pystray + Pillow presentes)."""
    try:
        import pystray  # noqa: F401
        import PIL.Image  # noqa: F401
        return True
    except Exception:
        return False


def make_icon_image(size: int = 64):
    """Imagem do ícone: quadrado azul com seta circular branca."""
    from PIL import Image, ImageDraw
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    draw.rounded_rectangle([2, 2, size - 2, size - 2], radius=14,
                           fill=(37, 99, 235, 255))
    cx = cy = size // 2
    r = size // 4
    # Arco da seta circular + ponta.
    draw.arc([cx - r, cy - r, cx + r, cy + r], start=40, end=320,
             fill=(255, 255, 255, 255), width=max(4, size // 12))
    tip_x, tip_y = cx + int(r * 0.85), cy - int(r * 0.55)
    draw.polygon([(tip_x, tip_y - size // 8), (tip_x + size // 6, tip_y),
                  (tip_x, tip_y + size // 8)], fill=(255, 255, 255, 255))
    return img


class TrayController:
    """Controla o ícone da bandeja numa thread própria (pystray).

    on_open/on_sync/on_quit são chamados na thread do pystray — quem
    os passa deve encaminhar para a thread da UI (ex.: root.after)."""

    def __init__(self, on_open, on_sync, on_quit):
        self._on_open = on_open
        self._on_sync = on_sync
        self._on_quit = on_quit
        self._icon = None
        self._thread: threading.Thread | None = None

    def start(self) -> bool:
        if not tray_available() or self._icon is not None:
            return False
        try:
            import pystray
            menu = pystray.Menu(
                pystray.MenuItem("Abrir", lambda *_: self._on_open()),
                pystray.MenuItem("Sincronizar agora",
                                 lambda *_: self._on_sync()),
                pystray.MenuItem("Sair", lambda *_: self._on_quit()),
            )
            self._icon = pystray.Icon(
                "Recomp Save Sync", make_icon_image(),
                "Recomp Save Sync", menu)
            # run_detached() corre o loop do ícone noutra thread.
            self._icon.run_detached()
            return True
        except Exception:
            self._icon = None
            return False

    def stop(self) -> None:
        icon, self._icon = self._icon, None
        if icon is not None:
            try:
                icon.stop()
            except Exception:
                pass

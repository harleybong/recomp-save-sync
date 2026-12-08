"""Capa do jogo nos cartões do Windows (1.1.8, igual ao Android).

Separado de `app.py` de propósito: o `app.py` tem ~131 KB e não
passa pelo conector GitHub, por isso a edição dele pelo navegador
tem de ser mínima. A UI só chama `add_cover()` — duas linhas.

Uso (em `render_all()`, entre a barra colorida e o `inner`):
    from recomp_sync.card_cover import add_cover
    add_cover(card, profile, gid, root, p)
"""

from __future__ import annotations

import threading


def add_cover(card, profile, gid, root, palette):
    """Caixa 72x72 à esquerda do cartão: inicial do jogo primeiro,
    capa do Recompa em segundo plano quando chega. Sem capa ou sem
    rede, fica a inicial — nunca falha."""
    import tkinter as tk

    p = palette
    cover_box = tk.Frame(card, bg=p["surface"], width=72, height=72)
    cover_box.pack(side="left", padx=(14, 0), pady=14)
    cover_box.pack_propagate(False)
    cover_lbl = tk.Label(cover_box, text=profile.name[:1].upper(),
                         bg=p["border"], fg=p["secondary"],
                         font=("Segoe UI", 28, "bold"))
    cover_lbl.pack(fill="both", expand=True)

    def _load_cover():
        try:
            from recomp_sync.covers import (
                thumbnail_for_name, thumbnail_for_package)
            from PIL import ImageTk
            img = None
            if profile.android_package:
                img = thumbnail_for_package(profile.android_package)
            if img is None:
                img = thumbnail_for_name(profile.name)
            if img is None:
                return
            photo = ImageTk.PhotoImage(img)

            def _apply():
                if not cover_lbl.winfo_exists():
                    return
                # Guardar a referência: sem ela o Tkinter recolhe
                # a imagem e o cartão fica vazio.
                covers = getattr(root, "_cover_images", None)
                if covers is None:
                    covers = root._cover_images = {}
                covers[gid] = photo
                cover_lbl.configure(image=photo, text="")
            root.after(0, _apply)
        except Exception:
            return

    threading.Thread(target=_load_cover, daemon=True).start()

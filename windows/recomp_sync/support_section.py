"""Seção "Apoie o projeto" (1.1.10): botão do Ko-fi no fim da janela
principal do Windows, igual ao Android.

Separado de `app.py` de propósito: o `app.py` é grande demais para
passar pelo conector GitHub, por isso a edição dele pelo navegador
tem de ser mínima. A UI só chama `add_support_section()`.

Uso (em `render_all()`, no fim, depois dos cartões):
    from recomp_sync.support_section import add_support_section
    add_support_section(cards_frame, p, tr)
"""

from __future__ import annotations

import webbrowser

KOFI_URL = "https://ko-fi.com/harleynascimento"


def add_support_section(parent, palette, tr):
    """Cartão no fim da janela: título, texto, botão vermelho que abre
    o Ko-fi no navegador e o endereço abaixo. Nunca falha: se algo
    correr mal, não mostra nada."""
    import tkinter as tk

    try:
        p = palette
        card = tk.Frame(parent, bg=p["surface"],
                        highlightbackground=p["border"],
                        highlightthickness=1)
        card.pack(fill="x", padx=10, pady=7)
        inner = tk.Frame(card, bg=p["surface"])
        inner.pack(fill="x", padx=18, pady=14)
        tk.Label(inner, text="☕  " + tr.t("support.title"),
                 bg=p["surface"], fg=p["text"],
                 font=("Segoe UI", 15, "bold")).pack(anchor="w")
        tk.Label(inner, text=tr.t("support.text"),
                 bg=p["surface"], fg=p["secondary"],
                 font=("Segoe UI", 11), wraplength=400,
                 justify="left").pack(anchor="w", pady=(6, 0))
        tk.Button(inner, text=tr.t("support.button"),
                  command=lambda: webbrowser.open(KOFI_URL),
                  bg="#FF5E5B", fg="#FFFFFF", relief="flat",
                  font=("Segoe UI", 11, "bold"),
                  padx=14, pady=9).pack(fill="x", pady=(12, 0))
        tk.Label(inner, text="ko-fi.com/harleynascimento",
                 bg=p["surface"], fg=p["muted"],
                 font=("Segoe UI", 10)).pack(pady=(8, 0))
    except Exception:
        return

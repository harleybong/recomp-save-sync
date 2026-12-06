"""Perfis de jogo — genéricos desde o início.

O app NÃO é só para o Wind Waker: serve para qualquer jogo recompilado
que tenha versão de PC e de Android com save compatível entre as duas.
Cada jogo é um perfil configurável pelo usuário:

  - nome do jogo
  - pasta/arquivos de save no PC (caminho relativo à pasta do jogo,
    ou absoluto — ex.: ``data/save/user``)
  - pasta/arquivos de save no Android (caminho absoluto, via Shizuku)
  - nome do processo/executável no Windows (para detectar abrir/fechar)
  - nome do pacote Android (para detectar abrir/fechar)
  - quais arquivos sincronizar (padrões glob, ex.: ``*`` = pasta inteira,
    ou ``*.sav`` / ``profile*.jkr``)
  - ativado/desativado (sync por jogo)

O Wind Waker HD Recomp vem como perfil pré-configurado de exemplo.
Outros jogos são adicionados pelo usuário (UI ou config.json, chave
``custom_games``) — a lógica de sync é a mesma para todos, só muda o perfil.
"""
from __future__ import annotations

import json
import sys
from dataclasses import dataclass, field
from pathlib import Path


@dataclass
class GameProfile:
    game_id: str
    name: str
    # Caminho do save no PC, relativo à pasta do jogo ou absoluto.
    pc_save_rel: str
    # Caminho ABSOLUTO do save no Android (via Shizuku).
    android_save_path: str
    # Pacote Android do jogo (para detectar abrir/fechar via UsageStats).
    android_package: str
    # Nomes de processo do jogo no Windows (para o watcher).
    pc_process_names: list[str] = field(default_factory=list)
    # Padrões glob dos arquivos a sincronizar ("*" = pasta inteira).
    include: list[str] = field(default_factory=lambda: ["*"])
    # Sync ativado para este jogo?
    enabled: bool = True
    # Compatibilidade do formato do save entre PC e Android:
    # "compatible" (verificado) | "partial" | "unknown" (não verificado).
    # Ver recomp_sync/recomps.json e compatibility_for() — só o Wind
    # Waker está verificado; os outros jogos da base são "unknown" e
    # a UI avisa antes do primeiro sync.
    save_compatibility: str = "unknown"
    compatibility_note: str = ""

    def pc_save_folder(self, game_folder: str | Path) -> Path:
        """Resolve a pasta do save no PC (relativa ou absoluta).

        Nota: `Path.is_absolute()` não chega no Windows — um caminho
        enraizado como "/jogos/x/save" é *drive-relative* (sem letra
        de unidade) e `is_absolute()` devolve False, por isso
        `Path(pasta) / p` colava a unidade da pasta do jogo
        ("C:/jogos/x/save"). `p.anchor` é verdadeiro para qualquer
        caminho enraizado ou com unidade, nos dois sistemas.
        """
        p = Path(self.pc_save_rel)
        if p.anchor:
            return p
        return Path(game_folder) / p

    def to_dict(self) -> dict:
        return {
            "game_id": self.game_id,
            "name": self.name,
            "pc_save_rel": self.pc_save_rel,
            "android_save_path": self.android_save_path,
            "android_package": self.android_package,
            "pc_process_names": self.pc_process_names,
            "include": self.include,
            "enabled": self.enabled,
            "save_compatibility": self.save_compatibility,
            "compatibility_note": self.compatibility_note,
        }

    @classmethod
    def from_dict(cls, d: dict) -> "GameProfile":
        return cls(
            game_id=d["game_id"],
            name=d.get("name", d["game_id"]),
            pc_save_rel=d.get("pc_save_rel", ""),
            android_save_path=d.get("android_save_path", ""),
            android_package=d.get("android_package", ""),
            pc_process_names=list(d.get("pc_process_names", [])),
            include=list(d.get("include", ["*"]) or ["*"]),
            enabled=bool(d.get("enabled", True)),
            save_compatibility=d.get("save_compatibility", "unknown")
            or "unknown",
            compatibility_note=d.get("compatibility_note", "") or "",
        )


# ---------------------------------------------------------------------------
# Perfis pré-configurados (exemplos). O primeiro é o jogo do Harley;
# os demais são modelos — ajuste os caminhos reais antes de ativar.
# ---------------------------------------------------------------------------
DEFAULT_GAMES: list[GameProfile] = [
    GameProfile(
        game_id="windwaker-hd",
        name="The Legend of Zelda: The Wind Waker HD Recomp",
        pc_save_rel="data/save/user",
        android_save_path=(
            "/storage/emulated/0/Android/data/org.wwhdrecomp.app/"
            "files/save/user"
        ),
        # CORREÇÃO (2026-12-05, 0.1.6): era "files/data/save/user"
        # (copiado do PC). No port Android do GreenNaugahyde não há
        # o segmento "data/": o save real está em "files/save/user"
        # (41 arquivos confirmados pelo Harley via USB).
        android_package="org.wwhdrecomp.app",
        # wwhd.exe é o executável REAL no PC do Harley (2026-12-05) —
        # tem de estar primeiro: é o nome que o watcher procura no
        # Gerenciador de Tarefas. Os outros são palpites antigos
        # (nomes prováveis do .exe) e ficam como alternativa.
        pc_process_names=[
            "wwhd.exe",
            "Wind Waker HD.exe",
            "WindWakerHD.exe",
            "wind-waker-hd.exe",
        ],
        include=["*"],
        # Save verificado como compatível PC <-> Android no primeiro
        # sync (2026-12-05): mesmos arquivos (cking/cking_pic_*) em
        # files/save/user (Android) e data/save/user (PC).
        save_compatibility="compatible",
        compatibility_note=(
            "Verificado no primeiro sync (2026-12-05): os mesmos "
            "arquivos de save (cking/cking_pic_*) em files/save/user "
            "no Android e em data/save/user no PC."
        ),
    ),
    GameProfile(
        game_id="breath-of-the-wild",
        name="The Legend of Zelda: Breath of the Wild "
             "(Savage Wind Recomp)",
        # PC: Savage Wind Recomp (Revivedx/SavageWindRecomp) —
        # savagewind.exe, saves na pasta "save/" ao lado do exe.
        pc_save_rel="save",
        # Android: BOTWRecompAndroid (mamcjr/BOTWRecompAndroid).
        # ATENÇÃO: o subdiretório exato do save dentro de files/
        # ainda NÃO foi confirmado no aparelho — por isso o perfil
        # nasce DESATIVADO (enabled=False). Não ative sem confirmar
        # o subdiretório: sincronizar files/ inteiro copiaria os
        # dados do jogo (~16 GB). Jogo na versão 1.9.0 nos dois
        # lados; compatibilidade do save PC <-> Android ainda não
        # testada — primeiro teste com backup.
        android_save_path=(
            "/storage/emulated/0/Android/data/com.botwrecomp.android/"
            "files"
        ),
        android_package="com.botwrecomp.android",
        pc_process_names=[
            "savagewind.exe",
        ],
        include=["*"],
        enabled=False,
        save_compatibility="unknown",
        compatibility_note=(
            "Compatibilidade do save não verificada — primeiro teste "
            "com backup. Subdiretório exato do save dentro de files/ "
            "a confirmar no aparelho."
        ),
    ),
    # EXEMPLO de segundo jogo — NÃO ative sem preencher os caminhos reais.
    # (Modelo genérico: outro port recompilado com save compatível PC/Android.
    #  Preencha pc_save_rel, android_save_path, android_package e
    #  pc_process_names com os valores reais desse jogo e mude enabled
    #  para true — ou crie o perfil pela UI, sem editar código.)
    # GameProfile(
    #     game_id="outro-recomp",
    #     name="Outro Jogo Recompilado (exemplo)",
    #     pc_save_rel="data/save",
    #     android_save_path=(
    #         "/storage/emulated/0/Android/data/com.exemplo.jogo/"
    #         "files/save"
    #     ),
    #     android_package="com.exemplo.jogo",
    #     pc_process_names=["OutroJogo.exe"],
    #     include=["*"],
    #     enabled=False,
    # ),
]


def all_games(custom_games: list[dict] | None = None) -> list[GameProfile]:
    """Perfis pré-configurados + personalizados (do config.json / UI).

    Um perfil personalizado com o mesmo game_id substitui o pré-configurado.
    """
    games = {g.game_id: g for g in DEFAULT_GAMES}
    for d in custom_games or []:
        try:
            g = GameProfile.from_dict(d)
        except (KeyError, TypeError, AttributeError):
            continue
        games[g.game_id] = g
    return list(games.values())


def get_game(game_id: str,
             custom_games: list[dict] | None = None) -> GameProfile | None:
    for g in all_games(custom_games):
        if g.game_id == game_id:
            return g
    return None


# ---------------------------------------------------------------------------
# Base de recomps — recomp_sync/recomps.json (versão 1.0).
#
# Lista de jogos recompilados com versão de PC e de Android, recolhida
# em 2026-12-05 em quiverlauncher.com e recomphaven.com. É uma base de
# CONSULTA (a janela "Base de recomps" mostra-a): só o Wind Waker está
# verificado — pacote Android, caminho do save e compatibilidade do
# save confirmados pelo Harley. Todos os outros têm android_package /
# android_save_path / pc_save_rel / pc_process_names a null, verified
# false e save_compatibility "unknown": NÃO inventar valores; quando
# alguém confirmar os dados reais de um jogo, preenche-se a entrada
# (e, se o save for compatível, muda-se save_compatibility).
# ---------------------------------------------------------------------------
COMPAT_COMPATIBLE = "compatible"
COMPAT_PARTIAL = "partial"
COMPAT_UNKNOWN = "unknown"

COMPAT_UNKNOWN_NOTE = (
    "Compatibilidade do save não verificada — não sincronizar sem "
    "confirmar o formato do save"
)


def _recomps_path() -> Path:
    """recomps.json ao lado deste módulo — no .exe PyInstaller, os
    dados vão em _MEIPASS/recomp_sync (ver Recomp-Save-Sync.spec)."""
    meipass = getattr(sys, "_MEIPASS", None)
    if meipass:
        p = Path(meipass) / "recomp_sync" / "recomps.json"
        if p.is_file():
            return p
    return Path(__file__).resolve().parent / "recomps.json"


def load_recomps(path: Path | None = None) -> list[dict]:
    """Lê a base de recomps (lista de dicts). Ficheiro em falta ou
    inválido -> lista vazia (a UI mostra "base indisponível")."""
    p = Path(path) if path is not None else _recomps_path()
    try:
        data = json.loads(p.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return []
    if not isinstance(data, list):
        return []
    return [e for e in data if isinstance(e, dict) and e.get("id")]


def compatibility_for(game_id: str,
                      custom_games: list[dict] | None = None) -> tuple[str, str]:
    """(estado, nota) da compatibilidade do save de um jogo.

    Fonte de verdade: recomps.json, quando o jogo lá está (o Wind
    Waker vem de lá como "compatible"). Senão, o perfil (jogos
    personalizados guardam save_compatibility/compatibility_note no
    config.json). Sem nada: ("unknown", COMPAT_UNKNOWN_NOTE).
    """
    for entry in load_recomps():
        if entry.get("id") == game_id:
            status = entry.get("save_compatibility") or COMPAT_UNKNOWN
            if status not in (COMPAT_COMPATIBLE, COMPAT_PARTIAL,
                              COMPAT_UNKNOWN):
                status = COMPAT_UNKNOWN
            note = entry.get("compatibility_note") or ""
            if status == COMPAT_UNKNOWN and not note:
                note = COMPAT_UNKNOWN_NOTE
            return status, note
    profile = get_game(game_id, custom_games)
    if profile is not None:
        status = profile.save_compatibility or COMPAT_UNKNOWN
        if status not in (COMPAT_COMPATIBLE, COMPAT_PARTIAL,
                          COMPAT_UNKNOWN):
            status = COMPAT_UNKNOWN
        note = profile.compatibility_note or ""
        if status == COMPAT_UNKNOWN and not note:
            note = COMPAT_UNKNOWN_NOTE
        return status, note
    return COMPAT_UNKNOWN, COMPAT_UNKNOWN_NOTE

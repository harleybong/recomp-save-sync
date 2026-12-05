"""Wi-Fi permitida — só sincronizar na(s) rede(s) escolhida(s).

O utilizador pode limitar o sync a uma ou mais redes Wi-Fi (ex.: só
a Wi-Fi de casa). Regras (ver app.py):

- ``allowed_wifis`` vazio = qualquer rede (comportamento de sempre).
- Com redes permitidas configuradas, a app lê o SSID atual no
  Windows com ``netsh wlan show interfaces`` (só biblioteca padrão,
  subprocess com CREATE_NO_WINDOW para não piscar nenhuma janela de
  cmd — o mesmo cuidado do watcher com o tasklist) e bloqueia:
  descoberta na rede (o PC nem responde ao broadcast do celular),
  sync manual (aviso, não corre) e sync diário (fica pendente — ver
  recomp_sync/daily.py). O sync local jogo <-> store (watcher ao
  fechar, reconciler por mudança de arquivo) NÃO é bloqueado: é só
  cópia dentro do PC; o celular só recebe o save quando voltar à
  rede permitida.
- Sem SSID legível (Ethernet/cabo, ou o netsh falhou): NÃO bloqueia
  — um PC ligado por cabo não tem SSID e não pode ficar sem sync.
  O caso fica no Registro ("Wi-Fi desconhecida").

A leitura do SSID é cara (~100 ms de netsh) e o estado muda pouco,
por isso a app guarda o valor em cache (ver App.current_ssid_cached).
"""
from __future__ import annotations

import re
import subprocess
import sys

# "SSID : MinhaRede" (pt-BR) ou "SSID : MyNetwork" (EN) — o nome da
# chave é igual nas duas línguas; o estado é que muda ("Estado" /
# "State"). Há uma linha "SSID :" por interface; a que interessa é a
# da interface ligada ("conectado" / "connected").
_SSID_RE = re.compile(r"^\s*SSID\s*:\s*(.+?)\s*$", re.MULTILINE)
_STATE_RE = re.compile(r"^\s*(?:Estado|State)\s*:\s*(.+?)\s*$",
                       re.MULTILINE | re.IGNORECASE)
_CONNECTED = ("conectado", "connected")


def parse_netsh_ssid(text: str) -> str | None:
    """SSID da interface Wi-Fi ligada, a partir do texto do
    ``netsh wlan show interfaces``. None se nenhuma interface
    estiver ligada (ou se não houver SSID nenhum no texto).

    Função pura (testável sem Windows): o netsh em pt-BR escreve
    "Estado : conectado" e "SSID : <nome>"; em inglês, "State :
    connected". Sem informação de estado, usa-se o primeiro SSID
    encontrado (só há um, em geral)."""
    if not text:
        return None
    # O netsh separa as interfaces por linhas em branco.
    blocks = re.split(r"\n\s*\n", text)
    fallback: str | None = None
    for block in blocks:
        ssid_m = _SSID_RE.search(block)
        if not ssid_m:
            continue
        ssid = ssid_m.group(1).strip()
        if not ssid:
            continue
        if fallback is None:
            fallback = ssid
        state_m = _STATE_RE.search(block)
        if state_m and state_m.group(1).strip().lower() in _CONNECTED:
            return ssid
    return fallback


def current_ssid(run=None) -> str | None:
    """SSID da Wi-Fi atual no Windows, ou None (sem Wi-Fi, cabo,
    netsh em falta/falhou, ou outro SO). Sem dependências novas.

    ``run`` é injetável nos testes (a função real é subprocess.run).
    A saída do netsh vem na codepage da consola (cp850/cp1252 em
    pt-BR), por isso tenta-se utf-8, depois cp850 e cp1252.
    """
    if not sys.platform.startswith("win"):
        return None
    _run = run or subprocess.run
    try:
        kwargs: dict = {}
        if hasattr(subprocess, "CREATE_NO_WINDOW"):
            # Sem isto, o Windows pisca uma janela de cmd a cada
            # leitura (o mesmo bug do tasklist, ver watcher.py).
            kwargs["creationflags"] = subprocess.CREATE_NO_WINDOW
        proc = _run(["netsh", "wlan", "show", "interfaces"],
                    capture_output=True, timeout=10, **kwargs)
    except (subprocess.SubprocessError, OSError, FileNotFoundError):
        return None
    raw = proc.stdout
    if isinstance(raw, str):
        return parse_netsh_ssid(raw)
    text = None
    for enc in ("utf-8", "cp850", "cp1252"):
        try:
            text = raw.decode(enc)
            break
        except UnicodeDecodeError:
            continue
    if text is None:
        text = raw.decode("utf-8", "replace")
    return parse_netsh_ssid(text)


def normalize_allowed_wifis(value) -> list[str]:
    """Limpa a lista de SSIDs permitidos: tira espaços, vazios e
    duplicados (a comparação é exata — SSIDs distinguem maiúsculas
    de minúsculas). Aceita lista ou string separada por vírgulas."""
    if isinstance(value, str):
        items = value.split(",")
    elif value:
        items = [str(v) for v in value]
    else:
        return []
    out: list[str] = []
    for item in items:
        ssid = item.strip()
        if ssid and ssid not in out:
            out.append(ssid)
    return out


def wifi_allowed(allowed_wifis, current: str | None) -> bool:
    """True se o sync pode correr nesta rede.

    - Lista vazia = qualquer rede (comportamento atual).
    - SSID atual desconhecido (None: cabo, netsh falhou) = permite —
      ver o docstring do módulo: sem SSID não se pode bloquear um
      PC ligado por cabo.
    """
    allowed = normalize_allowed_wifis(allowed_wifis)
    if not allowed:
        return True
    if current is None:
        return True
    return current in allowed

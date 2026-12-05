"""Sync diário das 06:00 (versão 1.0).

Um thread dentro do app verifica, a cada minuto, a hora local do PC
e corre um sync normal de todos os jogos ativados às 06:00 — sem
janela, sem popup às 6 da manhã (só fica no Registro). Se o PC
estiver desligado ou suspenso às 06:00, o sync corre uma vez no
próximo arranque (ou ao acordar), desde que o sync diário de hoje
ainda não tenha sido feito.

Fuso horário: usa a HORA LOCAL do PC — o PC do Harley está em
America/Sao_Paulo, por isso as 06:00 são as 06:00 dele. Não há
conversão de fuso horário: se o relógio do PC mudar de fuso, a hora
do sync muda com ele. Ver README.md.

Sync diário perdido: se às 06:00 o sync não puder correr
para todos os jogos (jogo aberto, Wi-Fi fora da permitida, ou o
celular nunca visto na rede), o dia NÃO se perde: fica marcado
"daily_sync_pending" e o sync dispara sozinho na próxima descoberta
bem-sucedida do celular (gatilho 3) — ver is_daily_pending() /
set_daily_pending() e App._on_discover em app.py. Antes, o
run_daily_sync() marcava "last_daily_sync" mesmo sem sincronizar
nada, e um 06:00 com o jogo aberto perdia-se o dia inteiro.

Regras do sync diário (o mesmo sync normal, sem exceções novas):
- só jogos ativados e com pasta configurada;
- salta jogos com o sync inicial por fazer (nunca sincroniza sem a
  escolha da origem) e jogos com o jogo aberto;
- salta jogos de compatibilidade de save não verificada, salvo se o
  utilizador já confirmou a compatibilidade desse jogo uma vez;
- se o celular estiver fora de alcance, não há nada a fazer do lado
  do PC (o sync é local, jogo <-> store) — fica só no Registro, sem
  popup.

Ativar/desativar: checkbox "Sync diário às 06:00" no cabeçalho da
janela, guardado em config.json ("daily_sync_enabled", por defeito
ligado). O último sync diário fica em "last_daily_sync" e é registado
no log como "Último sync diário: <data/hora>".
"""
from __future__ import annotations

import threading
from datetime import datetime

DAILY_HOUR = 6  # 06:00, hora local do PC (America/Sao_Paulo no PC do Harley)
DAILY_MINUTE = 0


def _parse_dt(value):
    if not value:
        return None
    try:
        return datetime.fromisoformat(value)
    except (ValueError, TypeError):
        return None


# -- sync diário pendente --------------------------------------------------
# Se o sync das 06:00 não correu (jogo aberto, Wi-Fi fora da permitida,
# ou o celular nunca foi visto na rede desde o arranque), fica
# "pendente" em config.json ("daily_sync_pending": true) e dispara
# sozinho na próxima descoberta bem-sucedida do celular (gatilho 3 —
# ver App._on_discover em app.py), com a regra normal (mais recente
# por mtime, backup antes de sobrescrever). Sem isto, um 06:00 perdido
# por jogo aberto perdia-se o dia inteiro: run_daily_sync() marcava
# "last_daily_sync" mesmo sem sincronizar nada.
#
# O pendente NÃO é um segundo sync diário: quando dispara, corre o
# mesmo run_daily_sync() e limpa o marcador se já não houver nada
# por fazer. Se voltar a falhar (jogo ainda aberto), continua pendente
# para a próxima descoberta.

def is_daily_pending(cfg: dict) -> bool:
    """True se há um sync diário por fazer (ver acima)."""
    return bool(cfg.get("daily_sync_pending"))


def set_daily_pending(cfg: dict, pending: bool) -> None:
    """Marca/desmarca o sync diário pendente na config (em memória;
    quem chama grava com App.save())."""
    cfg["daily_sync_pending"] = bool(pending)


def should_run_daily(last_run, now: datetime) -> bool:
    """Função pura (testável): já é hora do sync diário?

    last_run: datetime do último sync diário (ou None, se nunca houve).
    now: "agora", hora local do PC.
    Devolve True quando já passaram as 06:00 de hoje E o último sync
    diário não foi hoje — isto é, corre uma vez por dia, às 06:00 ou
    no próximo arranque depois das 06:00 se o PC estava desligado.
    Antes das 06:00, nunca corre (mesmo que o sync de ontem tenha
    ficado por fazer — espera pelas 06:00 de hoje).
    """
    if now.hour < DAILY_HOUR or (
            now.hour == DAILY_HOUR and now.minute < DAILY_MINUTE):
        return False
    if last_run is None:
        return True
    if last_run > now:
        # Relógio andou para trás (ou data inválida): não correr.
        return False
    return last_run.date() != now.date()


class DailySyncScheduler(threading.Thread):
    """Thread do sync diário: verifica a cada minuto e dispara o sync.

    app: a instância App (lê app.cfg["daily_sync_enabled"] a cada
    verificação, por isso desligar o checkbox tem efeito imediato, e
    chama app.run_daily_sync() quando chega a hora). A primeira
    verificação é imediata ao arrancar — é assim que um 06:00 perdido
    (PC desligado/suspenso) corre no próximo arranque.
    """

    def __init__(self, app, check_interval_s: float = 60.0, log=print):
        super().__init__(daemon=True, name="daily-sync")
        self.app = app
        self.check_interval_s = check_interval_s
        self.log = log
        self._stop = threading.Event()

    def check_once(self, now: datetime | None = None) -> bool:
        """Uma verificação: True se o sync diário correu agora."""
        if not self.app.cfg.get("daily_sync_enabled", True):
            return False
        now = now or datetime.now()
        last = _parse_dt(self.app.cfg.get("last_daily_sync"))
        if should_run_daily(last, now):
            self.app.run_daily_sync()
            return True
        return False

    def run(self):
        self.log("[sync diário] ativo: sync todos os dias às 06:00 "
                 "(hora local do PC)")
        while not self._stop.is_set():
            try:
                self.check_once()
            except Exception as exc:  # noqa: BLE001 — nunca derrubar o app
                self.log(f"[sync diário] erro: {exc}")
            self._stop.wait(self.check_interval_s)

    def stop(self):
        self._stop.set()

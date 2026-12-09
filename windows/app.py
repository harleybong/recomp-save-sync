"""App Windows: servidor LAN + watcher + reconciler + UI — MULTI-JOGO.

Serve para qualquer jogo recompilado com versão de PC e de Android e
save compatível entre as duas. O Wind Waker HD Recomp é só o primeiro
perfil pré-configurado; outros jogos são adicionados pela UI ou pelo
`config.json` (chave ``custom_games``). A lógica de sync é a mesma para
todos os jogos — só muda o perfil (ver ``recomp_sync/profiles.py``).

Gatilhos de sync (correção do Harley, 2026-12-05) — NUNCA sincronizar
com o jogo aberto/rodando, e NUNCA sincronizar ao abrir o app ou o jogo:
  1. Jogo FECHOU (watcher) ............ pasta do jogo -> store
  2. Arquivo novo/alterado no save ... reconciler, com debounce de 5 s
                                        e só com o jogo fechado
  3. Aparelhos se reconheceram ....... reconciler, ao receber o broadcast
     na rede (descoberta) ............ de descoberta do celular, e a cada
                                        30 s, só com o jogo fechado
  Manual: botão "Sincronizar agora" — recusado se o jogo estiver aberto.

Sync diário (1.0): todos os dias às 06:00, hora local do PC
(America/Sao_Paulo no PC do Harley), um sync normal de todos os jogos
ativados — ver `recomp_sync/daily.py`. Se o PC estiver desligado às
06:00, corre no próximo arranque. Checkbox "Sync diário às 06:00" no
cabeçalho; sem popup às 6 da manhã, só fica no Registro. Se às 06:00
o sync não puder correr (jogo aberto, Wi-Fi fora da permitida, ou o
celular nunca visto), fica pendente e dispara sozinho na próxima
descoberta do celular na rede (gatilho 3).

Wi-Fi permitida: em Ligação dá para limitar o sync a uma ou mais
redes Wi-Fi (SSIDs em config.json, "allowed_wifis"; vazio = qualquer
rede — ver `recomp_sync/wifi.py`). Fora da rede permitida, o PC nem
responde à descoberta, o sync manual avisa e não corre, e o sync
diário fica pendente. O sync local jogo <-> store não é bloqueado.

Nome do processo: o campo "Processos no Windows" no diálogo do jogo
tem de ser o nome EXATO do Gerenciador de Tarefas (ex.: wwhd.exe) —
é o que diz ao app quando o jogo abre/fecha. Ao salvar, o app avisa
no Registro se nenhum nome for detetado, e o cartão do jogo mostra
o aviso até o jogo ser visto a rodar uma vez.

Base de recomps (1.0): `recomp_sync/recomps.json` — 22 jogos
recompilados (PC + Android) recolhidos em quiverlauncher.com e
recomphaven.com; só o Wind Waker está verificado. Cada cartão mostra
a compatibilidade do save (compatível / parcial / não verificada) e
a janela "Base de recomps" lista todos; jogos não verificados pedem
confirmação no primeiro sync (e o sync diário salta-os até lá).

Uso:
  python app.py                 # abre a janela (Tkinter)
  python app.py --cli           # só consola (útil para testar/servidor)
  python app.py --cli --sync-now
  python app.py --discover      # procura servidores na rede (teste)

A janela mostra: lista de jogos, estado do servidor e log.
"""
from __future__ import annotations

import argparse
import json
import queue
import re
import secrets
import sys
import threading
import time
import zipfile
from datetime import datetime
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from recomp_sync.daily import (
    DailySyncScheduler,
    is_daily_pending,
    set_daily_pending,
)
from recomp_sync.discovery import DiscoveryResponder, discover, local_ip
from recomp_sync.i18n import AUTO, Translator, get_translator
from recomp_sync.updater import (
    UpdateError,
    UpdateInfo,
    check_for_update,
    download_update,
    launch_installer,
)
from recomp_sync.initial import (
    STATE_AWAITING,
    STATE_DONE,
    STATE_PENDING,
    delete_marker,
    read_marker,
    status as initial_status_of,
    write_marker,
)
from recomp_sync.paths import (
    CONFIG_FILENAME,
    data_dir,
    migrate_legacy_data,
    remap_legacy_paths,
)
from recomp_sync.profiles import (
    COMPAT_COMPATIBLE,
    COMPAT_PARTIAL,
    COMPAT_UNKNOWN,
    GameProfile,
    all_games,
    compatibility_for,
    get_game,
    load_recomps,
)
from recomp_sync.reconciler import Reconciler
from recomp_sync.server import PORT, SyncServer
from recomp_sync.sync_core import (
    dir_non_empty,
    force_copy_folder,
    list_backups,
    load_config,
    manifest,
    prune_backups,
    restore_backup,
    save_config,
)
from recomp_sync.watcher import GameWatcher, is_process_running
from recomp_sync.wifi import current_ssid, normalize_allowed_wifis, wifi_allowed

APP_VERSION = "1.1.10"


def _app_dir() -> Path:
    """Pasta de INSTALAÇÃO do app: pasta do .exe quando empacotado
    (PyInstaller), pasta do app.py quando rodado como script.

    Com --onefile o __file__ aponta para a pasta temporária _MEIPASS,
    que é apagada ao sair.

    ATENÇÃO (1.0.1): esta pasta é SÓ DE LEITURA — em Program Files um
    utilizador normal não pode escrever nela (foi o crash do Harley:
    ``PermissionError: config.json`` em ``C:\\Program Files\\``).
    Os dados graváveis (config.json, store/, save-backups/) vivem em
    DATA_DIR (ver recomp_sync/paths.py), nunca aqui.
    """
    if getattr(sys, "frozen", False):
        return Path(sys.executable).resolve().parent
    return Path(__file__).resolve().parent


APP_DIR = _app_dir()
# Dados graváveis do utilizador — %APPDATA%\\Recomp Save Sync no
# Windows (ver recomp_sync/paths.py). Nunca em Program Files.
DATA_DIR = data_dir()
CONFIG_PATH = DATA_DIR / CONFIG_FILENAME
DEFAULT_CONFIG = {
    # Um item por jogo: pasta do jogo no PC + sync ativado ou não.
    "games": [
        {"game_id": "windwaker-hd", "enabled": True, "game_folder": ""},
    ],
    # Perfis personalizados (criados pela UI). Ver profiles.py.
    "custom_games": [],
    "port": PORT,
    "token": "",         # gerado na primeira execução se ficar vazio
    "store_root": str(DATA_DIR / "store"),
    "backup_root": str(DATA_DIR / "save-backups"),
    # Tema escuro por omissão (1.1, painel inspirado no OpenStreamMS);
    # "light" ou "dark" — a UI lembra a escolha.
    "theme": "dark",
    # Idioma da UI (1.1, ver recomp_sync/i18n.py): "auto" = seguir o
    # idioma do sistema (português se o sistema não for pt/en),
    # "pt" ou "en" para escolha manual.
    "language": AUTO,
    # Sync diário das 06:00 (hora local do PC) — ver recomp_sync/daily.py.
    "daily_sync_enabled": True,
    "last_daily_sync": "",   # ISO local da última execução do sync diário
    # Sync diário por fazer (06:00 perdido — jogo aberto, Wi-Fi fora
    # da permitida, celular nunca visto): dispara sozinho na próxima
    # descoberta do celular na rede. Ver recomp_sync/daily.py.
    "daily_sync_pending": False,
    # Wi-Fi permitida (lista de SSIDs): vazia = qualquer rede. Com
    # redes configuradas, fora delas o sync de rede pausa (ver
    # recomp_sync/wifi.py). A rede atual pode ser adicionada na UI.
    "allowed_wifis": [],
    # Jogos cuja compatibilidade de save (não verificada) o utilizador
    # já confirmou uma vez — o aviso do primeiro sync não volta a
    # aparecer para eles. Ver compatibility_for() em profiles.py.
    "compat_confirmed": [],
}


def _parse_dt(value):
    if not value:
        return None
    try:
        return datetime.fromisoformat(value)
    except ValueError:
        return None


def _slug(name: str) -> str:
    s = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
    return s or "jogo"


def _migrate_config(cfg: dict) -> dict:
    """Config antiga (um só jogo) -> formato multi-jogo."""
    if "games" not in cfg and ("game_id" in cfg or "game_folder" in cfg):
        cfg["games"] = [{
            "game_id": cfg.pop("game_id", "windwaker-hd"),
            "enabled": True,
            "game_folder": cfg.pop("game_folder", ""),
        }]
    cfg.setdefault("games", list(DEFAULT_CONFIG["games"]))
    cfg.setdefault("custom_games", [])
    cfg.setdefault("allowed_wifis", [])
    cfg.setdefault("daily_sync_pending", False)
    cfg.setdefault("theme", "dark")
    cfg.setdefault("language", AUTO)
    return cfg


class App:
    def __init__(self, config_path: Path = CONFIG_PATH):
        self.config_path = config_path
        self.log_q: queue.Queue[str] = queue.Queue()
        self.save_error: str = ""
        # Migração 1.0.1: dados antigos na pasta de instalação (Program
        # Files) são copiados para %APPDATA% antes de ler a config —
        # o token, os jogos e os marcadores do sync inicial do Harley
        # têm de sobreviver à atualização (ver recomp_sync/paths.py).
        # O log_q já existe, por isso a migração pode registar-se.
        try:
            migrated = migrate_legacy_data(APP_DIR, DATA_DIR,
                                           log=self.log)
        except Exception as exc:  # noqa: BLE001 — nunca travar o arranque
            self.log(f"[migração] não foi possível migrar os dados "
                     f"antigos: {exc}")
            migrated = []
        if migrated:
            self.log("[migração] dados antigos copiados para "
                     f"{DATA_DIR} (originais mantidos em {APP_DIR}).")
        # Onde vivem os dados, sempre no Registro ao arrancar — é a
        # forma de confirmar que a config/store/backups estão em
        # %APPDATA% e não na pasta de instalação (ver paths.py).
        self.log(f"[app] dados em {DATA_DIR} (config, store, backups)")
        self.cfg = _migrate_config({**DEFAULT_CONFIG, **load_config(config_path)})
        # Uma config migrada ainda pode apontar store/backup para a
        # pasta de instalação antiga (Program Files, sem escrita) —
        # reescreve esses caminhos para o novo diretório de dados.
        remap_legacy_paths(self.cfg, APP_DIR, DATA_DIR)
        if not self.cfg.get("token"):
            self.cfg["token"] = secrets.token_hex(16)
            self.save()
        # Idioma da UI (1.1, ver recomp_sync/i18n.py): "auto" na config
        # = seguir o idioma do sistema; português se o sistema não
        # for pt/en. O Translator muda in-place (ver set_language).
        self.tr: Translator = get_translator(
            self.cfg.get("language", AUTO))
        self.server: SyncServer | None = None
        self.watchers: dict[str, GameWatcher] = {}
        self.reconcilers: dict[str, Reconciler] = {}
        self.discovery: DiscoveryResponder | None = None
        self.daily_scheduler: DailySyncScheduler | None = None
        # Estado por jogo, para os cartões da UI (ver run_gui):
        #   status: never|pending|syncing|synced|open|error|disabled
        #   last_sync: datetime | None; direction: PC|Celular|ambos|iguais
        #   message: texto curto de contexto (ex. erro).
        self.game_state: dict[str, dict] = {}
        self._ui_version = 0  # incrementado a cada mudança de estado
        # Último celular visto na rede (ip, epoch) — gatilho 3.
        self.phone_last_seen: tuple[str, float] | None = None
        # Wi-Fi permitida (ver recomp_sync/wifi.py): cache do SSID
        # atual (ssid, epoch) — ler o netsh a cada verificação era
        # ~100 ms por chamada; o SSID muda pouco, 60 s chegam.
        self._wifi_cache: tuple[str | None, float] | None = None
        self._wifi_was_blocked = False  # para só registar transições
        # Sincronizações (manual, diária, diária pendente) correm em
        # threads diferentes (UI, scheduler, descoberta) — o cadeado
        # impede duas ao mesmo tempo. RLock porque run_daily_sync()
        # chama sync_now() na mesma thread.
        self._sync_lock = threading.RLock()
        for e in self.game_entries():
            self._init_state(e["game_id"])

    def _init_state(self, game_id: str):
        entry = next((g for g in self.cfg.get("games", [])
                      if g["game_id"] == game_id), {})
        last = entry.get("last_sync")
        state, _source = self.initial_status(game_id)
        self.game_state[game_id] = {
            "status": ("synced" if last else
                       "awaiting_initial" if state != STATE_DONE else "never"),
            "last_sync": _parse_dt(last),
            "direction": entry.get("last_direction"),
            "message": "",
            # Já se viu um dos processos do jogo a rodar? Enquanto
            # não, o cartão avisa que o nome pode estar errado (ver
            # check_process_names / process_warning_text).
            "process_seen": bool(entry.get("process_verified")),
        }

    def on_game_event(self, game_id: str, event: str, detail: dict):
        """Recebe eventos do watcher/reconciler e atualiza o estado do jogo."""
        st = self.game_state.setdefault(
            game_id, {"status": "never", "last_sync": None,
                      "direction": None, "message": ""})
        now = datetime.now()
        if event == "game_opened":
            st["status"] = "open"
            st["message"] = "O jogo está aberto — o sync espera ele fechar."
            # Um dos processos configurados foi mesmo detetado a
            # rodar: o nome está certo. Guarda-se na config (não se
            # volta a avisar) e no estado do cartão.
            if not st.get("process_seen"):
                st["process_seen"] = True
                for g in self.cfg.get("games", []):
                    if g["game_id"] == game_id:
                        g["process_verified"] = True
                self.save()
        elif event == "syncing_started":
            st["status"] = "syncing"
            st["message"] = "A sincronizar…"
        elif event == "game_closed":
            st["status"] = "syncing"
            st["message"] = "Jogo fechado — a enviar o save…"
        elif event == "synced":
            st["status"] = "synced"
            st["last_sync"] = now
            st["direction"] = detail.get("direction")
            st["message"] = ""
            self._persist_sync(game_id, now, detail.get("direction"))
        elif event == "deferred":
            if st["status"] != "open":
                st["status"] = "pending"
            st["message"] = "Jogo aberto — sync adiado para quando fechar."
        elif event == "awaiting_initial":
            # Sync inicial por escolher (ou à espera do lado de origem):
            # os gatilhos automáticos não sincronizam este jogo.
            if st["status"] not in ("open", "syncing"):
                st["status"] = "awaiting_initial"
            _state, source = self.initial_status(game_id)
            st["message"] = (
                "Escolha de qual aparelho vem o save do primeiro sync."
                if source is None else
                "Aguardando o save do "
                f"{'PC' if source == 'pc' else 'celular'} para o primeiro sync.")
        elif event == "initial_done":
            # O sync inicial forçado terminou (watcher/reconciler): a
            # escolha fica guardada na config e no marcador do store.
            self._set_initial(game_id, detail.get("source"), done=True)
            st["status"] = "synced"
            st["message"] = ""
        elif event == "sync_error":
            st["status"] = "error"
            st["message"] = detail.get("message", "Erro ao sincronizar.")
        self._ui_version += 1

    def _persist_sync(self, game_id: str, when, direction: str | None):
        for g in self.cfg.get("games", []):
            if g["game_id"] == game_id:
                g["last_sync"] = when.strftime("%Y-%m-%dT%H:%M:%S")
                g["last_direction"] = direction
        self.save()

    # -- Wi-Fi permitida (ver recomp_sync/wifi.py) ----------------------
    def current_ssid_cached(self, max_age_s: float = 60.0) -> str | None:
        """SSID da Wi-Fi atual, com cache de 60 s (o netsh demora
        ~100 ms; o SSID não muda a cada segundo)."""
        now = time.time()
        if self._wifi_cache is not None:
            ssid, when = self._wifi_cache
            if now - when < max_age_s:
                return ssid
        ssid = current_ssid()
        self._wifi_cache = (ssid, now)
        return ssid

    def wifi_ok(self) -> bool:
        """True se o sync de rede pode correr nesta Wi-Fi.

        Gate central: lista vazia = qualquer rede; SSID desconhecido
        (cabo) = permite (ver wifi.py). Só regista as transições
        (entrar/sair da rede permitida), não cada verificação — esta
        função é chamada a cada broadcast de descoberta.
        """
        allowed = normalize_allowed_wifis(self.cfg.get("allowed_wifis"))
        if not allowed:
            return True
        ssid = self.current_ssid_cached()
        ok = wifi_allowed(allowed, ssid)
        if ok:
            if self._wifi_was_blocked:
                self._wifi_was_blocked = False
                self.log("[wifi] de volta à Wi-Fi permitida "
                         f"({ssid or 'desconhecida'}) — sync retomado")
                self._ui_version += 1
        else:
            if not self._wifi_was_blocked:
                self._wifi_was_blocked = True
                self.log("[wifi] fora da Wi-Fi permitida "
                         f"(atual: {ssid or 'desconhecida'}; "
                         f"permitida: {', '.join(allowed)}) — sync em pausa")
                self._ui_version += 1
        return ok

    def set_allowed_wifis(self, wifis) -> list[str]:
        """Guarda a lista de Wi-Fi permitidas (vazia = qualquer rede)."""
        allowed = normalize_allowed_wifis(wifis)
        self.cfg["allowed_wifis"] = allowed
        self.save()
        self._wifi_was_blocked = False  # reavaliar na próxima verificação
        self._ui_version += 1
        if allowed:
            self.log(f"[wifi] sync só na(s) Wi-Fi: {', '.join(allowed)}")
        else:
            self.log("[wifi] sync em qualquer rede")
        return allowed

    # -- nome do processo do jogo (ver profiles.py) ---------------------
    def check_process_names(self, game_id: str) -> bool:
        """Confirma os nomes de processo de um jogo no arranque dos
        serviços (ao salvar na UI) e regista o resultado.

        True se um dos nomes está a rodar agora (nome confirmado —
        marca o jogo como verificado); False se nenhum foi detetado
        (aviso no Registro + aviso no cartão até o jogo ser visto a
        rodar uma vez — ver process_warning_text). Não correr com o
        jogo fechado NÃO é um erro: o aviso só diz que o nome ainda
        não foi confirmado — confira-o no Gerenciador de Tarefas.
        """
        entry = next((e for e in self.game_entries()
                      if e["game_id"] == game_id), None)
        if entry is None:
            return False
        profile = entry["profile"]
        names = list(profile.pc_process_names or [])
        if not names:
            self.log(f"[app] AVISO ({profile.name}): sem nomes de "
                     f"processo configurados — o app não sabe quando o "
                     f"jogo abre/fecha. Preencha o nome exato do "
                     f"Gerenciador de Tarefas (ex.: wwhd.exe).")
            return False
        if is_process_running(names):
            st = self.game_state.setdefault(
                game_id, {"status": "never", "last_sync": None,
                          "direction": None, "message": "",
                          "process_seen": False})
            if not st.get("process_seen"):
                st["process_seen"] = True
                for g in self.cfg.get("games", []):
                    if g["game_id"] == game_id:
                        g["process_verified"] = True
                self.save()
            self.log(f"[app] processo detetado ({profile.name}): "
                     f"{', '.join(names)} — nome confirmado")
            return True
        self.log(f"[app] AVISO ({profile.name}): nenhum processo de "
                 f"{', '.join(names)} está a rodar agora — não consegui "
                 f"confirmar o nome. Se o jogo estiver aberto, confira "
                 f"o nome exato no Gerenciador de Tarefas; sem o nome "
                 f"certo, o sync ao fechar não dispara.")
        return False

    # -- sync diário pendente (ver recomp_sync/daily.py) -----------------
    def run_pending_daily_sync(self) -> bool:
        """Corre o sync diário pendente, se houver e a rede permitir.

        Chamado quando o celular é descoberto na rede (gatilho 3).
        Devolve True se correu (e limpou o pendente) ou se não havia
        nada pendente; False se continua pendente (rede/jogo).
        """
        if not is_daily_pending(self.cfg):
            return True
        if not self.wifi_ok():
            self.log("[sync diário] pendente, mas fora da Wi-Fi "
                     "permitida — continua pendente")
            return False
        self.log("[sync diário] pendente — o celular voltou à rede, "
                 "a sincronizar agora")
        self.run_daily_sync()
        return not is_daily_pending(self.cfg)

    def _on_discover(self, ip: str):
        # Fora da Wi-Fi permitida, o DiscoveryResponder já nem
        # responde ao broadcast — esta é a segunda barreira (ex.: se
        # o responder foi criado sem o gate): nada de reconciler nem
        # de sync diário pendente.
        if not self.wifi_ok():
            return
        self.phone_last_seen = (ip, time.time())
        self._ui_version += 1
        for r in self.reconcilers.values():
            r.trigger_discovery()
        # Sync diário das 06:00 perdido (PC/celular desligados, jogo
        # aberto, Wi-Fi errada): dispara agora que os dois se
        # reencontraram na rede — ver run_pending_daily_sync.
        if is_daily_pending(self.cfg):
            self.run_pending_daily_sync()

    def compatibility_of(self, game_id: str) -> tuple[str, str]:
        """(estado, nota) da compatibilidade do save — ver profiles.py."""
        return compatibility_for(game_id, self.cfg.get("custom_games", []))

    def is_compat_confirmed(self, game_id: str) -> bool:
        return game_id in (self.cfg.get("compat_confirmed") or [])

    def confirm_compat(self, game_id: str) -> None:
        """Regista que o utilizador confirmou a compatibilidade do
        save deste jogo (o aviso do primeiro sync não volta a aparecer)."""
        confirmed = self.cfg.setdefault("compat_confirmed", [])
        if game_id not in confirmed:
            confirmed.append(game_id)
        self.save()

    def set_language(self, code) -> str:
        """Guarda a escolha de idioma ("auto" | "pt" | "en") e aplica-a.

        A língua efetiva fica em ``self.tr.lang`` — a UI re-renderiza
        com ela (ver run_gui). Devolve a língua efetiva.
        """
        self.cfg["language"] = code if code is not None else AUTO
        effective = self.tr.set_language(self.cfg["language"])
        self.save()
        return effective

    def save(self):
        """Grava a config. NUNCA rebenta com o app por falha de
        escrita (1.0.1): se a pasta não for gravável (ex.: Program
        Files numa instalação antiga), regista o erro no Registro e
        guarda-o em ``save_error`` em vez de lançar PermissionError
        — o crash do Harley era exatamente este ``save()`` sem rede.
        """
        try:
            save_config(self.config_path, self.cfg)
        except OSError as exc:
            self.save_error = (
                f"Não consegui gravar a configuração em "
                f"{self.config_path} — verifique as permissões: {exc}")
            try:
                self.log(f"[config] {self.save_error}")
            except Exception:  # noqa: BLE001 — o log também pode falhar
                pass

    # -- sync inicial (escolha da origem do primeiro sync) ------------
    def initial_status(self, game_id: str) -> tuple[str, str | None]:
        """(estado, origem) do sync inicial: "pending" | "awaiting" |
        "done", origem "pc" | "android" | None. Ver recomp_sync/initial.py."""
        entry = next((g for g in self.cfg.get("games", [])
                      if g["game_id"] == game_id), {})
        marker = read_marker(Path(self.cfg["store_root"]), game_id)
        return initial_status_of(entry, marker)

    def _set_initial(self, game_id: str, source: str | None,
                     done: bool) -> None:
        """Guarda a escolha do sync inicial na config E no marcador
        do store (fonte de verdade entre PC e celular)."""
        for g in self.cfg.get("games", []):
            if g["game_id"] == game_id:
                g["initial_source"] = source
                g["initial_done"] = bool(done)
        if source is None:
            delete_marker(Path(self.cfg["store_root"]), game_id)
        else:
            write_marker(Path(self.cfg["store_root"]), game_id, done, source)
        self.save()

    def choose_initial_sync(self, game_id: str, source: str) -> bool:
        """Executa o sync inicial com a origem escolhida ("pc"|"android").

        - Origem PC: copia o save do PC para o store (forçado, com
          backup do store primeiro) e marca o sync inicial como feito.
        - Origem celular: se o store já tiver o save do celular,
          copia-o para o PC (forçado, com backup do PC primeiro) e
          marca como feito; senão, regista a escolha e fica à espera
          de o celular enviar o save (o reconciler completa quando
          ele chegar, ou o celular marca o marcador como feito).
        Recusado se o jogo estiver aberto. Devolve True se o sync
        inicial ficou concluído, False se ficou a aguardar o celular.
        """
        entry = next((e for e in self.enabled_entries()
                      if e["game_id"] == game_id), None)
        if entry is None:
            self.log("[sync inicial] jogo sem pasta configurada")
            return False
        profile = entry["profile"]
        if is_process_running(profile.pc_process_names):
            self.log(f"[sync inicial] RECUSADO ({profile.name}): o jogo "
                     f"está aberto — feche o jogo primeiro")
            self.on_game_event(game_id, "game_opened", {})
            return False
        self._set_initial(game_id, source, done=False)
        self.on_game_event(game_id, "awaiting_initial", {})
        save_folder = self.save_folder(entry)
        store_dir = self.store_dir(game_id)
        backup_root = Path(self.cfg["backup_root"])
        if source == "pc":
            self.log(f"[sync inicial] origem: PC — {profile.name}")
            changed = force_copy_folder(
                save_folder, store_dir, backup_root, game_id,
                include=profile.include, log=self.log)
            prune_backups(backup_root, game_id, keep=20)
            self._set_initial(game_id, source, done=True)
            self.on_game_event(game_id, "initial_done", {"source": source})
            self.on_game_event(game_id, "synced",
                               {"direction": "PC", "changed": len(changed),
                                "why": "sync inicial"})
            return True
        # Origem celular.
        self.log(f"[sync inicial] origem: celular — {profile.name}")
        if dir_non_empty(store_dir):
            changed = force_copy_folder(
                store_dir, save_folder, backup_root, game_id,
                include=profile.include, log=self.log)
            prune_backups(backup_root, game_id, keep=20)
            self._set_initial(game_id, source, done=True)
            self.on_game_event(game_id, "initial_done", {"source": source})
            self.on_game_event(game_id, "synced",
                               {"direction": "Celular",
                                "changed": len(changed),
                                "why": "sync inicial"})
            return True
        self.log("[sync inicial] à espera de o celular enviar o save")
        return False

    def reset_initial_sync(self, game_id: str) -> None:
        """Apaga a escolha do sync inicial (config + marcador) para
        o jogo voltar a pedir a origem do primeiro sync. Não apaga
        nenhum save — só a escolha (e o registo do último sync, para
        o jogo voltar a ser tratado como "nunca sincronizado")."""
        self._set_initial(game_id, None, done=False)
        for g in self.cfg.get("games", []):
            if g["game_id"] == game_id:
                g.pop("initial_source", None)
                g["initial_done"] = False
                g.pop("last_sync", None)
                g.pop("last_direction", None)
        self.save()
        self._init_state(game_id)
        self._ui_version += 1
        self.log(f"[sync inicial] escolha apagada ({game_id}) — "
                 f"o primeiro sync volta a pedir a origem")

    def log(self, msg: str):
        print(msg, flush=True)
        self.log_q.put(msg)
        # Teto do Registro em memória (1.1, leveza): a janela de
        # Registro só é lida quando está aberta; sem teto, semanas de
        # execução enchiam a memória com linhas que ninguém lê (a
        # fila crescia sem fim). Descarta as mais antigas; a janela
        # mostra sempre as últimas 300 linhas.
        while self.log_q.qsize() > 300:
            try:
                self.log_q.get_nowait()
            except queue.Empty:
                break

    # -- perfis / jogos -------------------------------------------------
    def profiles(self) -> list[GameProfile]:
        return all_games(self.cfg.get("custom_games", []))

    def game_entries(self) -> list[dict]:
        """Config de cada jogo (pasta + ativado), com o perfil resolvido."""
        out = []
        for entry in self.cfg.get("games", []):
            profile = get_game(entry["game_id"], self.cfg.get("custom_games", []))
            if profile:
                out.append({**entry, "profile": profile})
        return out

    def enabled_entries(self) -> list[dict]:
        return [e for e in self.game_entries()
                if e.get("enabled", True) and e["profile"].enabled
                and e.get("game_folder")]

    def is_installed(self, entry: dict) -> bool:
        """O jogo está instalado neste PC? (Home, 1.1.1.)

        Instalado = pasta do jogo configurada e existente no disco,
        o executável do jogo dentro dela, ou a pasta do save resolvida
        existente e acessível — um jogo que sincroniza é um jogo
        instalado, mesmo que a pasta do jogo na config esteja vazia
        ou desatualizada (correção 1.1.1: o Wind Waker sumiu da home
        apesar de sincronizar). Nunca lança exceção: na dúvida, conta
        como não instalado e o cartão não aparece na home (o jogo
        continua na biblioteca)."""
        folder = (entry.get("game_folder") or "").strip()
        profile = entry.get("profile")
        if folder:
            folder_path = Path(folder)
            try:
                if folder_path.is_dir():
                    return True
                for exe in (profile.pc_process_names if profile else []):
                    if (folder_path / exe).is_file():
                        return True
            except Exception:  # noqa: BLE001 — caminho inválido, etc.
                pass
        # Pasta do save resolvida (ver pc_save_folder): se o save
        # existe e é acessível, o jogo está instalado — é a pasta que
        # o sync realmente usa. Cobre pc_save_rel absoluto com a
        # pasta do jogo vazia ou desatualizada na config.
        try:
            if profile is not None:
                if profile.pc_save_folder(folder).is_dir():
                    return True
        except Exception:  # noqa: BLE001 — caminho inválido, etc.
            pass
        return False

    def installed_entries(self) -> list[dict]:
        """Entradas da home (1.1.1): só os jogos instalados.

        Os não instalados não aparecem na tela inicial (para não
        poluir a home) mas continuam na biblioteca ("Escolher jogo")
        e no sync — isto só filtra o que a home mostra."""
        return [e for e in self.game_entries() if self.is_installed(e)]

    def store_dir(self, game_id: str) -> Path:
        return Path(self.cfg["store_root"]) / game_id

    def save_folder(self, entry: dict) -> Path:
        return entry["profile"].pc_save_folder(entry["game_folder"])

    def _start_game_services(self, entry: dict):
        """Liga watcher + reconciler de UM jogo (pasta já configurada).

        Extraído de start() para que salvar na UI (Adicionar/Editar jogo)
        aplique a pasta nova SEM reiniciar o app: basta parar os serviços
        antigos e chamar isto de novo com a config atualizada.
        """
        profile, gid = entry["profile"], entry["game_id"]
        save_folder = self.save_folder(entry)
        watcher = GameWatcher(
            gid, save_folder, self.store_dir(gid),
            Path(self.cfg["backup_root"]), profile.pc_process_names,
            log=self.log, include=profile.include,
            on_event=self.on_game_event,
            initial_mode=lambda gid=gid: self.initial_status(gid))
        watcher.start()
        self.watchers[gid] = watcher
        reconciler = Reconciler(
            gid, save_folder, self.store_dir(gid),
            Path(self.cfg["backup_root"]),
            game_is_running=lambda p=profile: is_process_running(p.pc_process_names),
            log=self.log, include=profile.include,
            on_event=self.on_game_event,
            initial_mode=lambda gid=gid: self.initial_status(gid))
        reconciler.start()
        self.reconcilers[gid] = reconciler
        self.log(f"[app] {profile.name}: a vigiar {save_folder}")

    def stop_game_services(self, game_id: str):
        """Para watcher + reconciler de um jogo (se existirem)."""
        for table in (self.watchers, self.reconcilers):
            svc = table.pop(game_id, None)
            if svc is not None:
                svc.stop()

    def restart_game_services(self, game_id: str):
        """Aplica a config atual de um jogo SEM reiniciar o app.

        Para os serviços antigos (pasta/processos antigos) e liga novos
        com a pasta e os processos da config atual — se o jogo estiver
        ativado e com pasta configurada. Se não estiver, fica só parado.
        Não sincroniza nada ao (re)ligar: o watcher só age quando o jogo
        fecha e o reconciler tira a foto inicial da pasta ao arrancar,
        por isso não há sync na abertura do app nem do jogo.
        """
        self._init_state(game_id)
        self.stop_game_services(game_id)
        if self.server is not None:
            self.server.games = [e["game_id"] for e in self.game_entries()]
        if self.discovery is not None:
            self.discovery.games = [e["game_id"] for e in self.enabled_entries()]
        entry = next((e for e in self.enabled_entries()
                      if e["game_id"] == game_id), None)
        if entry is None or self.server is None:
            return
        self._start_game_services(entry)
        # Ao salvar na UI, confirmar o nome do processo (aviso no
        # Registro se nenhum estiver a rodar — ver check_process_names).
        self.check_process_names(game_id)

    def restart_all_game_services(self):
        """Aplica a config de TODOS os jogos (chamado ao salvar na UI)."""
        for entry in self.game_entries():
            self.restart_game_services(entry["game_id"])

    # -- ciclo de vida --------------------------------------------------
    def start(self):
        enabled = self.enabled_entries()
        game_ids = [e["game_id"] for e in enabled]
        self.server = SyncServer(
            Path(self.cfg["store_root"]), token=self.cfg["token"],
            games=game_ids or [e["game_id"] for e in self.game_entries()],
            log=self.log,
            on_marker=self._on_marker_change)
        self.server.start_thread(port=int(self.cfg["port"]))
        for entry in enabled:
            self._start_game_services(entry)
        if not enabled:
            self.log("[app] AVISO: nenhum jogo com pasta configurada — "
                     "só o servidor está ativo. Adicione a pasta na UI.")
        # Gatilho 3: quando o celular descobre o PC, reconcilia os saves
        # (só com o jogo fechado — o reconciler verifica isso). Fora da
        # Wi-Fi permitida o PC nem responde ao broadcast (ver wifi_ok).
        self.discovery = DiscoveryResponder(
            port=int(self.cfg["port"]), games=game_ids,
            log=self.log, on_discover=self._on_discover,
            wifi_ok=self.wifi_ok)
        self.discovery.start()
        # Sync diário das 06:00 (hora local do PC): thread própria que
        # verifica a cada minuto; se as 06:00 de hoje já passaram e o
        # sync diário ainda não correu hoje, corre no arranque.
        self.daily_scheduler = DailySyncScheduler(self, log=self.log)
        self.daily_scheduler.start()
        self.log(f"[app] IP local: {local_ip()}:{self.cfg['port']}  "
                 f"token: {self.cfg['token']}")

    def _on_marker_change(self, game_id: str) -> None:
        """O celular publicou/apagou a escolha do sync inicial: a UI
        do PC atualiza o cartão logo (sem esperar pelo tick de 30 s)."""
        state, source = self.initial_status(game_id)
        if state == STATE_DONE:
            self.on_game_event(game_id, "initial_done",
                               {"source": source})
        else:
            self.on_game_event(game_id, "awaiting_initial", {})

    def sync_now(self, game_id: str | None = None) -> bool:
        """Sync manual — recusado (por jogo) se o jogo estiver aberto,
        e recusado sem sincronizar se o sync inicial ainda não foi
        escolhido (a UI abre o seletor de origem nesses casos).
        Fora da Wi-Fi permitida, mostra o aviso e não corre nada.

        Devolve True se todos os jogos pedidos sincronizaram (ou
        tentaram) sem recusa; False se algum foi recusado — é assim
        que o sync diário pendente sabe se um sync manual já o
        resolveu. Corre sob _sync_lock (ver __init__).
        """
        with self._sync_lock:
            return self._sync_now_locked(game_id)

    def _sync_now_locked(self, game_id: str | None = None) -> bool:
        if not self.wifi_ok():
            self.log("[sync] RECUSADO: fora da Wi-Fi permitida — o "
                     "sync manual não corre nesta rede. Volte à Wi-Fi "
                     "permitida ou limpe a lista em Ligação.")
            return False
        targets = [e for e in self.enabled_entries()
                   if game_id is None or e["game_id"] == game_id]
        if not targets:
            self.log("[app] sem jogo configurado — não há nada para sincronizar")
            return False
        refused = False
        for entry in targets:
            profile = entry["profile"]
            gid = entry["game_id"]
            state, _source = self.initial_status(gid)
            if state != STATE_DONE:
                self.log(f"[sync] RECUSADO ({profile.name}): escolha "
                         f"primeiro a origem do sync inicial")
                self.on_game_event(gid, "awaiting_initial", {})
                refused = True
                continue
            if is_process_running(profile.pc_process_names):
                self.log(f"[sync] RECUSADO ({profile.name}): o jogo está "
                         f"aberto — feche o jogo e a sincronização acontece "
                         f"sozinha, ou tente de novo depois de fechar")
                self.on_game_event(gid, "game_opened", {})
                refused = True
                continue
            compat, _note = self.compatibility_of(gid)
            if compat == COMPAT_UNKNOWN and not self.is_compat_confirmed(gid):
                # Aviso (só no Registro — a confirmação em si é um
                # diálogo da UI, em do_sync; aqui, via CLI/bandeja/
                # sync diário, não há popup). O sync continua: quem
                # chamou sync_now já decidiu sincronizar.
                self.log(f"[sync] AVISO ({profile.name}): compatibilidade "
                         f"do save não verificada — confirme o formato "
                         f"do save antes de sincronizar (ver Base de "
                         f"recomps)")
            self.on_game_event(gid, "syncing_started", {})
            self.game_state[gid]["status"] = "syncing"
            self.game_state[gid]["message"] = "A sincronizar…"
            self._ui_version += 1
            self.log(f"[sync] manual ({profile.name}): a comparar jogo <-> store")
            try:
                watcher = self.watchers.get(gid)
                if watcher is None:
                    # Pasta configurada depois do arranque sem restart:
                    # liga os serviços agora em vez de falhar.
                    self.restart_game_services(gid)
                    watcher = self.watchers.get(gid)
                if watcher is None:
                    raise RuntimeError("serviços do jogo não arrancaram")
                watcher.sync_store_to_game("manual")
                watcher.sync_game_to_store("manual")
            except Exception as exc:  # noqa: BLE001 — mostrar o erro no cartão
                self.on_game_event(gid, "sync_error", {"message": str(exc)})
                refused = True
        # Um sync manual completo (todos os jogos) resolve um sync
        # diário pendente: já não há nada por fazer às 06:00.
        if game_id is None and not refused and is_daily_pending(self.cfg):
            set_daily_pending(self.cfg, False)
            self.save()
            self.log("[sync diário] pendente resolvido pelo sync manual")
        return not refused

    def stop(self):
        if self.daily_scheduler is not None:
            self.daily_scheduler.stop()
        for w in self.watchers.values():
            w.stop()
        for r in self.reconcilers.values():
            r.stop()
        if self.discovery:
            self.discovery.stop()
        if self.server:
            self.server.stop()

    def run_daily_sync(self):
        """Sync diário das 06:00 — um sync normal por jogo ativado.

        Chamado pela thread do DailySyncScheduler (nunca mostra popup:
        às 6 da manhã, só fica no Registro). Salta jogos sem pasta, com
        o sync inicial por fazer, com o jogo aberto e com a
        compatibilidade do save não verificada (salvo se o utilizador
        já a confirmou uma vez). O sync em si é local (jogo <-> store),
        por isso o celular fora de alcance não bloqueia nada — o save
        dele chega ao store quando ele voltar à rede e o reconciler
        trata do resto. No fim, regista "Último sync diário: ...".

        Sync perdido: se algum jogo for saltado por motivo
        TRANSITÓRIO (jogo aberto, Wi-Fi fora da permitida) ou se o
        celular nunca foi visto na rede desde o arranque, o dia NÃO
        se perde — fica "daily_sync_pending" e dispara sozinho na
        próxima descoberta do celular (ver run_pending_daily_sync).
        Saltos permanentes (sync inicial por fazer, compatibilidade
        por confirmar) NÃO marcam pendente: não se resolvem sozinhos.
        Fora da Wi-Fi permitida, nem se tenta: fica tudo pendente.
        """
        with self._sync_lock:
            self._run_daily_sync_locked()

    def _run_daily_sync_locked(self):
        if not self.wifi_ok():
            self.log("[sync diário] 06:00 — fora da Wi-Fi permitida, "
                     "fica pendente para a próxima descoberta do celular")
            set_daily_pending(self.cfg, True)
            self.cfg["last_daily_sync"] = datetime.now().strftime(
                "%Y-%m-%dT%H:%M:%S")
            self.save()
            return
        self.log("[sync diário] 06:00 — a sincronizar os jogos ativados")
        transient_skip = False
        for entry in self.enabled_entries():
            profile = entry["profile"]
            gid = entry["game_id"]
            state, _source = self.initial_status(gid)
            if state != STATE_DONE:
                self.log(f"[sync diário] a saltar ({profile.name}): "
                         f"sync inicial por fazer")
                continue
            if is_process_running(profile.pc_process_names):
                self.log(f"[sync diário] a saltar ({profile.name}): "
                         f"o jogo está aberto")
                transient_skip = True
                continue
            compat, _note = self.compatibility_of(gid)
            if compat == COMPAT_UNKNOWN and not self.is_compat_confirmed(gid):
                self.log(f"[sync diário] a saltar ({profile.name}): "
                         f"compatibilidade do save não verificada")
                continue
            if not self.sync_now(gid):
                # Recusado à última hora (ex.: o jogo abriu entre a
                # verificação e o sync): motivo transitório, fica
                # pendente para a próxima descoberta.
                transient_skip = True
        # O celular nunca foi visto desde o arranque: o save dele
        # ainda não está no store — o sync local correu, mas o dia
        # só fica completo quando ele aparecer (a descoberta dispara
        # o resto). Com o celular já visto, o store já tem o save
        # dele e não há nada pendente.
        phone_never_seen = self.phone_last_seen is None
        pending = transient_skip or (
            phone_never_seen and bool(self.enabled_entries()))
        if pending:
            set_daily_pending(self.cfg, True)
            self.log("[sync diário] ficou pendente — dispara sozinho "
                     "quando o celular for descoberto na rede")
        else:
            if is_daily_pending(self.cfg):
                self.log("[sync diário] pendente resolvido")
            set_daily_pending(self.cfg, False)
        now = datetime.now()
        self.cfg["last_daily_sync"] = now.strftime("%Y-%m-%dT%H:%M:%S")
        self.save()
        self.log(f"Último sync diário: {now.strftime('%d/%m/%Y %H:%M')}")


def run_cli(app: App, sync_now: bool = False):
    app.start()
    if sync_now:
        app.sync_now()
    print("A correr. Ctrl+C para sair.", flush=True)
    try:
        while True:
            try:
                print(app.log_q.get(timeout=1), flush=True)
            except queue.Empty:
                pass
    except KeyboardInterrupt:
        app.stop()

"""UI limpa (Tkinter) — cartões por jogo, sem logs na tela principal.

Identidade visual partilhada com o Android (ver `android/.../colors.xml`):
  fundo claro #F6F6F4 · superfície #FFFFFF · texto #1A1A1C
  secundário #71717A · borda #E7E7E4 · acento #2563EB
  verde #16A34A (sincronizado) · âmbar #D97706 (a sincronizar/pendente)
  vermelho #DC2626 (só erro). Tema escuro com os mesmos papéis.
Só o essencial em cada cartão: nome, estado, último sync, Sync Now.
O registro técnico vive numa janela secundária ("Registro").

1.1 — painel estilo dashboard (inspirado no OpenStreamMS v2.3.2):
o tema escuro passou a ser o padrão; cada cartão tem uma barra
lateral colorida pelo estado (verde/âmbar/vermelho) e uma pílula de
estado bem visível; a ligação (servidor, celular, Wi-Fi, sync diário)
vive num painel próprio no topo. As strings principais passam pelo
i18n (ver recomp_sync/i18n.py) — português por omissão.
"""

# ---------------------------------------------------------------- paleta
THEMES = {
    "light": {
        "bg": "#F6F6F4", "surface": "#FFFFFF", "text": "#1A1A1C",
        "secondary": "#71717A", "border": "#E7E7E4", "accent": "#2563EB",
        "accent_fg": "#FFFFFF", "ok": "#16A34A", "warn": "#D97706",
        "error": "#DC2626", "muted": "#9C9C9E",
    },
    "dark": {
        # Dashboard escuro: fundo quase preto, cartões um tom acima,
        # acento azul vivo e indicadores com contraste alto.
        "bg": "#0F0F11", "surface": "#1B1B1F", "text": "#F4F4F5",
        "secondary": "#A1A1AA", "border": "#2C2C31", "accent": "#60A5FA",
        "accent_fg": "#0F0F11", "ok": "#4ADE80", "warn": "#FBBF24",
        "error": "#F87171", "muted": "#71717A",
    },
}

# status -> (chave i18n do texto, cor). O texto traduzido vem de
# status_text(); a chave "wifi_blocked" é o estado efetivo do cartão
# quando o sync de rede está em pausa (ver effective_card_status).
STATUS_META = {
    "synced": ("status.synced", "ok"),
    "syncing": ("status.syncing", "warn"),
    "open": ("status.open", "warn"),
    "pending": ("status.pending", "warn"),
    "never": ("status.never", "muted"),
    "awaiting_initial": ("status.awaiting_initial", "warn"),
    "error": ("status.error", "error"),
    "disabled": ("status.disabled", "muted"),
    "wifi_blocked": ("status.wifi_blocked", "warn"),
}


def status_text(status: str, lang: str = "pt") -> str:
    """Texto traduzido do estado de um cartão (função pura)."""
    key, _color = STATUS_META.get(status, STATUS_META["never"])
    return Translator(lang).t(key)


def status_color_key(status: str) -> str:
    """Chave de cor (em THEMES) do estado de um cartão (função pura)."""
    _key, color = STATUS_META.get(status, STATUS_META["never"])
    return color


def effective_card_status(status: str, wifi_blocked: bool) -> str:
    """Estado que o cartão MOSTRA (função pura, testável sem GUI).

    Fora da Wi-Fi permitida o sync de rede está em pausa seja qual
    for o estado do jogo — o cartão mostra "Fora da Wi-Fi" em vez do
    estado do jogo, exceto quando o jogo está aberto, a sincronizar
    ou em erro (aí a informação do jogo é mais urgente e o aviso da
    Wi-Fi aparece na linha própria do cartão).
    """
    if wifi_blocked and status not in ("open", "syncing", "error"):
        return "wifi_blocked"
    return status


DIRECTION_TEXT = {
    "PC": "Mais recente: PC",
    "Celular": "Mais recente: celular",
    "ambos": "Novidades nos dois lados",
    "iguais": "Saves iguais",
}


def direction_text(direction: str | None, lang: str = "pt") -> str:
    """Texto traduzido da direção do último sync (função pura)."""
    key = {"PC": "dir.pc", "Celular": "dir.phone",
           "ambos": "dir.both", "iguais": "dir.same"}.get(direction or "")
    if key is None:
        return ""
    return Translator(lang).t(key)


def initial_button(enabled: bool, configured: bool, status: str,
                   initial_state: str,
                   initial_source: str | None,
                   lang: str = "pt") -> tuple[str, bool]:
    """Texto e estado do botão do cartão por estado do sync inicial.

    Função pura (testável sem GUI) — a regra que o Harley viu falhar:
    - por escolher ("pending"): "Escolher origem do primeiro sync";
    - à espera, origem PC: "Sincronizar agora (origem: PC)" — executa
      o sync inicial forçado, não reabre o seletor;
    - à espera, origem celular: "Aguardando o celular enviar o
      save…" DESATIVADO — a ação é no celular, e o cartão diz isso;
    - feito: o botão normal "Sincronizar agora" / "A sincronizar…".
    Um botão desativado sem explicação é, por si só, um bug: o motivo
    fica sempre no cartão (ver render_all).
    `lang` traduz o texto (1.1); por omissão, português — é o que os
    testes existentes verificam.
    """
    tr = Translator(lang)
    if initial_state != STATE_DONE:
        if initial_state == STATE_PENDING:
            return (tr.t("card.choose_initial"),
                    bool(enabled and configured))
        if initial_source == "pc":
            return (tr.t("card.sync_initial_pc"),
                    bool(enabled and configured
                         and status not in ("syncing", "open")))
        return (tr.t("card.waiting_phone"), False)
    if status == "syncing":
        return (tr.t("card.syncing"), False)
    return (tr.t("card.sync_now"),
            bool(enabled and configured and status not in ("open",)))


def process_warning_text(profile: GameProfile,
                         process_seen: bool,
                         lang: str = "pt") -> str | None:
    """Aviso do cartão quando o nome do processo ainda não foi
    confirmado (função pura, testável sem GUI).

    Enquanto nenhum dos nomes de processo configurados foi visto a
    rodar, o app não sabe se o nome está certo — e com o nome errado
    o sync ao fechar nunca dispara. Devolve o texto do aviso ou None
    (nome já confirmado, ou jogo sem processos configurados — nesse
    caso o aviso é outro, ver check_process_names).
    """
    names = list(profile.pc_process_names or [])
    if not names or process_seen:
        return None
    shown = ", ".join(names)
    return Translator(lang).t("proc.warn", names=shown)


def compatibility_label(status: str, note: str = "",
                        lang: str = "pt") -> tuple[str, str]:
    """Texto e cor do indicador de compatibilidade do save.

    Função pura (testável sem GUI):
    - "compatible": "✓ Save compatível PC ↔ Android" (verde);
    - "partial": "Compatibilidade parcial: <nota>" (âmbar);
    - "unknown": "⚠ Compatibilidade não verificada" (âmbar) — a nota
      completa ("não sincronizar sem confirmar…") fica na linha
      seguinte do cartão, não no rótulo.
    Devolve (texto, chave de cor em THEMES: "ok" | "warn").
    """
    tr = Translator(lang)
    if status == COMPAT_COMPATIBLE:
        return (tr.t("compat.ok"), "ok")
    if status == COMPAT_PARTIAL:
        return (tr.t("compat.partial", note=note) if note else
                tr.t("compat.partial_short"), "warn")
    return (tr.t("compat.unknown"), "warn")


def _fmt_last_sync(when: datetime | None, lang: str = "pt") -> str:
    tr = Translator(lang)
    if when is None:
        return tr.t("card.last_sync_never")
    today = datetime.now().date()
    day = when.date()
    hour = when.strftime("%H:%M")
    if day == today:
        return tr.t("card.last_sync_today", hour=hour)
    if (today - day).days == 1:
        return tr.t("card.last_sync_yesterday", hour=hour)
    return tr.t("card.last_sync_date", date=when.strftime("%d/%m"),
                hour=hour)


def _fmt_size(n: int) -> str:
    for unit in ("B", "KB", "MB"):
        if n < 1024:
            return f"{n:.0f} {unit}"
        n /= 1024
    return f"{n:.1f} GB"


# ------------------------------------------- diálogo do sync inicial
def _initial_sync_dialog(parent, profile_name: str,
                         log=print, lang: str = "pt") -> str | None:
    """Escolha da origem do primeiro sync — devolve "pc" | "android" | None.

    Pergunta explícita, antes de qualquer sync: de qual aparelho vem o
    save que vale? O save do outro lado NÃO se perde: fica guardado
    num backup com timestamp antes de ser substituído. Depois desta
    escolha, os syncs voltam à regra normal (mais recente por mtime).

    Correção (2026-12-05, botão "morto" reportado pelo Harley): o
    diálogo usa grab_set + wait_window; se o grab falhar ou o diálogo
    abrir atrás da janela principal, o utilizador não vê nada e a
    janela principal fica bloqueada — parece que o botão não fez
    nada. Por isso o grab é opcional (falhar não derruba o diálogo),
    o diálogo é levantado com -topmost breve, e a abertura/fecho são
    registados no Registro.
    """
    import tkinter as tk
    from tkinter import ttk

    tr = Translator(lang)
    result: dict[str, str | None] = {"choice": None}
    dlg = tk.Toplevel(parent)
    dlg.title(tr.t("initial.title", name=profile_name))
    dlg.geometry("480x470")
    dlg.minsize(440, 420)
    try:
        dlg.grab_set()
    except tk.TclError as exc:
        log(f"[ui] diálogo sync inicial: grab falhou ({exc}) — sem modal")
    # Levantar o diálogo por cima da janela principal: sem isto ele
    # pode abrir atrás dela (e com o grab, a janela principal fica
    # bloqueada) — o utilizador vê o botão "não fazer nada".
    try:
        dlg.attributes("-topmost", True)
        dlg.after(400, lambda: dlg.attributes("-topmost", False)
                  if dlg.winfo_exists() else None)
    except tk.TclError:
        pass
    dlg.deiconify()
    dlg.lift()
    dlg.focus_force()
    log(f"[ui] diálogo do sync inicial aberto ({profile_name})")
    try:
        parent._open_dialog = dlg  # noqa: SLF001
    except Exception:  # noqa: BLE001
        pass

    def _close():
        try:
            dlg.grab_release()
        except tk.TclError:
            pass
        try:
            parent._open_dialog = None  # noqa: SLF001
        except Exception:  # noqa: BLE001
            pass
        log(f"[ui] diálogo do sync inicial fechado "
            f"(escolha: {result['choice']})")
        dlg.destroy()

    dlg.protocol("WM_DELETE_WINDOW", _close)
    dlg.bind("<Escape>", lambda _e: _close())

    body = ttk.Frame(dlg, padding=20)
    body.pack(fill="both", expand=True)
    ttk.Label(body, text=tr.t("initial.heading"),
              font=("Segoe UI", 14, "bold"), wraplength=420,
              justify="left").pack(anchor="w")
    ttk.Label(body,
              text=tr.t("initial.body"),
              font=("Segoe UI", 11), wraplength=420,
              justify="left").pack(anchor="w", pady=(8, 16))

    def _choose(source: str):
        result["choice"] = source
        _close()

    ttk.Button(body, text=tr.t("initial.from_pc"),
               command=lambda: _choose("pc"),
               style="Accent.TButton").pack(fill="x", pady=(0, 10))
    ttk.Button(body, text=tr.t("initial.from_android"),
               command=lambda: _choose("android")).pack(fill="x", pady=(0, 10))
    ttk.Button(body, text=tr.t("initial.cancel"),
               command=_close).pack(fill="x", pady=(6, 0))
    ttk.Label(body,
              text=tr.t("initial.footer"),
              font=("Segoe UI", 10), wraplength=420,
              justify="left").pack(anchor="w", pady=(14, 0))
    dlg.wait_window()
    return result["choice"]


# ------------------------------------------------------- diálogo do jogo
def _game_dialog(parent, title: str, profile: GameProfile | None,
                game_folder: str = "", lang: str = "pt") -> dict | None:
    """Adicionar/editar um perfil — secções Jogo / PC / Android.

    Correções (2026-12-05, bugs reportados pelo Harley):
    1. Salvar invisível: o diálogo tinha 520x640 fixos e o conteúdo pedia
       686 px de altura, sem scroll — o rodapé com Cancelar/Salvar caía
       para fora da janela. Agora o rodapé é empacotado PRIMEIRO, fixo em
       baixo, e só a área dos campos rola (Canvas+Scrollbar). O botão
       Salvar está sempre visível, em qualquer tamanho de ecrã.
    2. Alt-Tab: o diálogo era `transient(parent)` + `grab_set()`. Uma
       janela transient NÃO aparece no Alt-Tab nem na barra de tarefas
       do Windows: ao dar Alt-Tab com o diálogo aberto, só se voltava
       para a janela principal — bloqueada pelo grab — e o diálogo ficava
       escondido atrás das outras janelas, com o app a parecer morto.
       Agora o diálogo é uma janela normal (sem `transient`), por isso
       tem a sua própria entrada no Alt-Tab/barra de tarefas, e o grab é
       libertado corretamente ao fechar (WM_DELETE_WINDOW). A janela
       principal, ao recuperar o foco, levanta o diálogo se ele existir.
    """
    import tkinter as tk
    from tkinter import filedialog, ttk

    tr = Translator(lang)
    result: dict | None = None
    dlg = tk.Toplevel(parent)
    dlg.title(title)
    dlg.geometry("540x620")
    dlg.minsize(480, 420)
    # Sem transient (ver docstring): o diálogo aparece no Alt-Tab.
    # O grab mantém o comportamento modal, mas é sempre libertado.
    # Se o grab falhar, o diálogo continua sem modal em vez de o
    # botão parecer "morto" (ver _initial_sync_dialog).
    try:
        dlg.grab_set()
    except tk.TclError:
        pass
    try:
        dlg.attributes("-topmost", True)
        dlg.after(400, lambda: dlg.attributes("-topmost", False)
                  if dlg.winfo_exists() else None)
    except tk.TclError:
        pass
    dlg.deiconify()
    dlg.lift()
    dlg.focus_force()
    # A janela principal sabe que há um diálogo aberto (para o levantar
    # quando recuperar o foco — ver run_gui).
    try:
        parent._open_dialog = dlg  # noqa: SLF001
    except Exception:  # noqa: BLE001 — parent sem atributo, ignora
        pass

    def _close():
        try:
            dlg.grab_release()
        except tk.TclError:
            pass
        try:
            parent._open_dialog = None  # noqa: SLF001
        except Exception:  # noqa: BLE001
            pass
        dlg.destroy()

    dlg.protocol("WM_DELETE_WINDOW", _close)
    dlg.bind("<Escape>", lambda _e: _close())

    # -- rodapé FIXO em baixo (empacotado primeiro, nunca some) --------
    footer = ttk.Frame(dlg, padding=(16, 10, 16, 14))
    footer.pack(side="bottom", fill="x")
    err_var = tk.StringVar(value="")
    err_lbl = ttk.Label(footer, textvariable=err_var, foreground="#DC2626",
                        font=("Segoe UI", 10), wraplength=300)
    err_lbl.pack(side="left", anchor="w")

    def on_ok():
        nonlocal result
        name = fields["name"].get().strip()
        if not name:
            err_var.set(tr.t("game.name_required"))
            return
        # Pasta do jogo obrigatória (correção 1.1.1): guardar sem pasta
        # deixava o jogo invisível na home (o filtro 1.1.1 esconde
        # jogos sem pasta) e o utilizador via o diálogo fechar sem nada
        # acontecer. O erro aparece no diálogo em vez de falhar em
        # silêncio.
        if not fields["game_folder"].get().strip():
            err_var.set(tr.t("game.folder_required"))
            return
        gid = fields["game_id"].get().strip() or _slug(name)
        result = {
            "game_id": gid,
            "name": name or gid,
            "pc_save_rel": fields["pc_save_rel"].get().strip(),
            "android_save_path": fields["android_save_path"].get().strip(),
            "android_package": fields["android_package"].get().strip(),
            "pc_process_names": [s.strip() for s in
                                 fields["pc_process_names"].get().split(",")
                                 if s.strip()],
            "include": [s.strip() for s in fields["include"].get().split(",")
                        if s.strip()] or ["*"],
            "enabled": True,
            "_game_folder": fields["game_folder"].get().strip(),
        }
        _close()

    ttk.Button(footer, text=tr.t("game.cancel"),
               command=_close).pack(side="right", padx=(8, 0))
    btn_save = ttk.Button(footer, text=tr.t("game.save"), command=on_ok,
                          style="Accent.TButton")
    btn_save.pack(side="right")
    dlg.bind("<Control-Return>", lambda _e: on_ok())

    # -- área dos campos, com scroll -------------------------------------
    canvas = tk.Canvas(dlg, highlightthickness=0)
    scrollbar = ttk.Scrollbar(dlg, orient="vertical", command=canvas.yview)
    canvas.configure(yscrollcommand=scrollbar.set)
    scrollbar.pack(side="right", fill="y")
    canvas.pack(side="left", fill="both", expand=True)
    body = ttk.Frame(canvas, padding=16)
    _win = canvas.create_window((0, 0), window=body, anchor="nw")
    body.bind("<Configure>", lambda _e: canvas.configure(
        scrollregion=canvas.bbox("all")))
    canvas.bind("<Configure>", lambda e: canvas.itemconfig(
        _win, width=max(e.width - 4, 200)))

    def _on_wheel(event):
        # Windows: event.delta / 120; Linux: Button-4/5.
        if getattr(event, "delta", 0):
            canvas.yview_scroll(-event.delta // 120, "units")
        elif event.num == 4:
            canvas.yview_scroll(-1, "units")
        elif event.num == 5:
            canvas.yview_scroll(1, "units")

    canvas.bind_all("<MouseWheel>", _on_wheel)
    canvas.bind_all("<Button-4>", _on_wheel)
    canvas.bind_all("<Button-5>", _on_wheel)

    fields: dict[str, tk.StringVar] = {}

    def section(text: str):
        ttk.Label(body, text=text, font=("", 11, "bold")).pack(
            anchor="w", pady=(10, 3))

    def add_row(label: str, key: str, value: str = ""):
        ttk.Label(body, text=label).pack(anchor="w", pady=(4, 1))
        var = tk.StringVar(value=value)
        ttk.Entry(body, textvariable=var).pack(fill="x")
        fields[key] = var

    def add_hint(text: str):
        # Explicação pequena por baixo de um campo (ex.: o nome do
        # processo tem de ser EXATO — é o que decide se o sync ao
        # fechar dispara ou não).
        ttk.Label(body, text=text, font=("Segoe UI", 9),
                  foreground="#71717A", wraplength=460,
                  justify="left").pack(anchor="w", pady=(1, 2))

    p = profile
    section(tr.t("game.section_game"))
    add_row(tr.t("game.name"), "name", p.name if p else "")
    add_row(tr.t("game.id"), "game_id",
            p.game_id if p else "")

    section(tr.t("game.section_pc"))
    add_row(tr.t("game.folder"), "game_folder", game_folder)
    add_row(tr.t("game.pc_save_rel"),
            "pc_save_rel", p.pc_save_rel if p else "data/save/user")
    add_row(tr.t("game.pc_process_names"),
            "pc_process_names",
            ", ".join(p.pc_process_names) if p else "")
    add_hint(tr.t("game.pc_process_hint"))
    add_row(tr.t("game.include"),
            "include", ", ".join(p.include) if p else "*")

    def choose_folder():
        d = filedialog.askdirectory(title=tr.t("game.choose_folder"))
        if d:
            fields["game_folder"].set(d)

    ttk.Button(body, text=tr.t("game.choose_folder"),
               command=choose_folder).pack(anchor="w", pady=(6, 0))

    section(tr.t("game.section_android"))
    add_row(tr.t("game.android_save_path"),
            "android_save_path", p.android_save_path if p else "")
    add_row(tr.t("game.android_package"), "android_package",
            p.android_package if p else "")

    dlg.wait_window()
    canvas.unbind_all("<MouseWheel>")
    canvas.unbind_all("<Button-4>")
    canvas.unbind_all("<Button-5>")
    return result


# ------------------------------------------------------------ janela de log
def _open_log_window(parent, app: App, palette: dict, lang: str = "pt"):
    import tkinter as tk
    from tkinter import scrolledtext

    win = tk.Toplevel(parent)
    win.title(Translator(lang).t("log.title"))
    win.geometry("620x420")
    box = scrolledtext.ScrolledText(win, font=("Consolas", 10))
    box.pack(fill="both", expand=True, padx=12, pady=12)

    def drain():
        if not win.winfo_exists():
            return
        while True:
            try:
                box.insert("end", app.log_q.get_nowait() + "\n")
                box.see("end")
            except queue.Empty:
                break
        win.after(300, drain)

    drain()


# -------------------------------------------------------- janela de backups
def _open_recomps_window(parent, palette: dict, lang: str = "pt"):
    """Base de recomps — só leitura (recomp_sync/recomps.json).

    Lista todos os jogos recompilados conhecidos (PC + Android),
    com o estado de verificação e a compatibilidade do save. Só o
    Wind Waker está verificado; os outros são "a confirmar" — pacote,
    caminho do save e compatibilidade por confirmar. Não inventar
    dados: quando alguém confirmar os dados reais de um jogo, a
    entrada é preenchida em recomps.json.
    """
    import tkinter as tk
    from tkinter import scrolledtext

    tr = Translator(lang)
    win = tk.Toplevel(parent)
    win.title(tr.t("recomps.title"))
    win.geometry("620x460")
    box = scrolledtext.ScrolledText(win, font=("Segoe UI", 11), wrap="word")
    box.pack(fill="both", expand=True, padx=12, pady=12)
    entries = load_recomps()
    if not entries:
        box.insert("end", tr.t("recomps.unavailable"))
    else:
        verified = [e for e in entries if e.get("verified")]
        pending = [e for e in entries if not e.get("verified")]
        box.insert("end", tr.t("recomps.header", verified=len(verified),
                               pending=len(pending)))
        for e in entries:
            status = (tr.t("recomps.verified") if e.get("verified")
                      else tr.t("recomps.pending"))
            compat, _note = (e.get("save_compatibility") or COMPAT_UNKNOWN,
                             e.get("compatibility_note") or "")
            compat_text, _color = compatibility_label(compat, _note, lang)
            box.insert("end", f"• {e.get('name', e.get('id'))}\n")
            box.insert("end", f"  {status} · {compat_text}\n")
            if e.get("verified"):
                box.insert("end",
                           f"  {tr.t('recomps.android_package', value=e.get('android_package'))}\n"
                           f"  {tr.t('recomps.android_save', value=e.get('android_save_path'))}\n"
                           f"  {tr.t('recomps.pc_save', value=e.get('pc_save_rel'))}\n")
            if _note:
                box.insert("end", f"  {_note}\n")
            box.insert("end", f"  {tr.t('recomps.source', source=e.get('source'), url=e.get('url'))}\n\n")
    box.configure(state="disabled")


# -------------------------------------------------------- janela de backups
def build_backup_zip(config_path, store_root, dest_dir,
                     app_version: str = APP_VERSION):
    """Exporta config.json + índice do store para um zip (versão 1.0).

    O botão "Exportar backup" ("Fazer backup das configurações")
    guarda num zip em Downloads: config.json, o índice do store
    (store-index.json: por jogo, ficheiros com tamanho, mtime e
    SHA-256) e os marcadores do sync inicial (store/.initial/*.json).
    Os ficheiros de save em si NÃO vão no zip — ficam em store/, que
    o instalador e o desinstalador preservam (ver "Atualizar sem
    perder nada" no README). O índice serve para confirmar o que
    estava no store, e os marcadores repõem o estado do sync inicial
    ao restaurar a config. Devolve (caminho do zip, índice). Não
    altera nada na origem.
    """
    config_path = Path(config_path)
    store_root = Path(store_root)
    dest_dir = Path(dest_dir)
    dest_dir.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
    zip_path = dest_dir / f"Recomp-Save-Sync-backup-{stamp}.zip"
    if config_path.is_file():
        config_data = json.loads(config_path.read_text(encoding="utf-8"))
    else:
        config_data = {}
    index = {
        "app": "Recomp Save Sync",
        "version": app_version,
        "exported_at": datetime.now().strftime("%Y-%m-%dT%H:%M:%S"),
        "games": {},
    }
    markers: dict[str, bytes] = {}
    if store_root.is_dir():
        for game_dir in sorted(p for p in store_root.iterdir()
                               if p.is_dir() and p.name != ".initial"):
            index["games"][game_dir.name] = {
                "files": manifest(game_dir),
                "initial": read_marker(store_root, game_dir.name),
            }
        initial_dir = store_root / ".initial"
        if initial_dir.is_dir():
            for m in sorted(initial_dir.glob("*.json")):
                markers[m.name] = m.read_bytes()
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("config.json", json.dumps(
            config_data, ensure_ascii=False, indent=2, sort_keys=True))
        zf.writestr("store-index.json", json.dumps(
            index, ensure_ascii=False, indent=2, sort_keys=True))
        for name, data in markers.items():
            zf.writestr(f"store/.initial/{name}", data)
    return zip_path, index


def _export_backup_gui(parent, app: App, palette: dict, lang: str = "pt"):
    """"Exportar backup": um clique (ver build_backup_zip). Mostra o
    caminho do zip e regista no Registro; nunca altera a config nem
    o store. O Downloads é a pasta de Downloads do utilizador; se não
    existir, cai para a pasta do app."""
    from tkinter import messagebox

    tr = Translator(lang)
    downloads = Path.home() / "Downloads"
    dest = downloads if downloads.is_dir() else DATA_DIR
    try:
        zip_path, index = build_backup_zip(
            app.config_path, Path(app.cfg["store_root"]), dest)
    except Exception as exc:  # noqa: BLE001 — mostrar o erro
        app.log(f"[backup] ERRO ao exportar: {exc}")
        messagebox.showerror(tr.t("export.failed_title"),
                             tr.t("confirm.export_failed_body", error=str(exc)))
        return
    n_files = sum(len(g["files"]) for g in index["games"].values())
    app.log(f"[backup] configurações exportadas: {zip_path} "
            f"({len(index['games'])} jogo(s), {n_files} arquivo(s) no índice)")
    messagebox.showinfo(
        tr.t("export.done_title"),
        tr.t("confirm.export_body", path=str(zip_path)))


# -------------------------------------------------------- janela de backups
def _open_backups_window(parent, app: App, entry: dict, palette: dict,
                         lang: str = "pt"):
    import tkinter as tk
    from tkinter import messagebox, ttk

    tr = Translator(lang)
    profile = entry["profile"]
    gid = entry["game_id"]
    win = tk.Toplevel(parent)
    win.title(tr.t("backups.title", name=profile.name))
    win.geometry("520x420")

    body = ttk.Frame(win, padding=16)
    body.pack(fill="both", expand=True)
    ttk.Label(
        body,
        text=tr.t("backups.intro"),
        wraplength=480).pack(anchor="w", pady=(0, 10))

    box = tk.Listbox(body, height=12)
    box.pack(fill="both", expand=True)

    def refresh():
        box.delete(0, "end")
        items = list_backups(Path(app.cfg["backup_root"]), gid)
        if not items:
            box.insert("end", tr.t("backups.empty"))
            return
        for it in items:
            when = (it["date"].strftime("%d/%m/%Y %H:%M")
                    if it["date"] else it["stamp"])
            box.insert("end", f"{when}  ·  {it['files']} arquivo(s)  ·  "
                              f"{_fmt_size(it['size'])}")
        win._items = items  # noqa: SLF001 — lista para o restaurar

    def restore():
        sel = box.curselection()
        items = getattr(win, "_items", [])
        if not sel or not items:
            return
        it = items[sel[0]]
        if not messagebox.askyesno(
                tr.t("backups.restore_title"),
                tr.t("confirm.restore_body",
                     when=it['date'].strftime('%d/%m/%Y %H:%M') if it['date'] else it['stamp'])):
            return
        try:
            restored = restore_backup(
                it["path"], app.save_folder(entry),
                Path(app.cfg["backup_root"]), gid,
                include=profile.include)
            app.log(f"[backup] restaurado ({profile.name}): {len(restored)} arquivo(s)")
            messagebox.showinfo(tr.t("backups.restored"),
                                tr.t("confirm.restored_body", count=len(restored)))
            refresh()
        except Exception as exc:  # noqa: BLE001 — mostrar o erro
            messagebox.showerror(tr.t("backups.restore_failed"), str(exc))

    ttk.Button(body, text=tr.t("backups.restore"),
               command=restore).pack(pady=(10, 0))
    refresh()


# ------------------------------------------------------- diálogo da Wi-Fi
def _wifi_dialog(parent, app: App, palette: dict, lang: str = "pt"):
    """Escolher a(s) Wi-Fi permitida(s) para sincronizar.

    Lista vazia = qualquer rede (comportamento atual). Com redes
    configuradas, fora delas o sync de rede pausa (descoberta, sync
    manual e sync diário — ver recomp_sync/wifi.py). O botão "Usar a
    Wi-Fi atual" preenche com o SSID a que o PC está ligado agora.
    """
    import tkinter as tk
    from tkinter import ttk

    from recomp_sync.wifi import normalize_allowed_wifis

    tr = Translator(lang)
    dlg = tk.Toplevel(parent)
    dlg.title(tr.t("wifi.title"))
    dlg.geometry("480x360")
    dlg.minsize(440, 300)
    try:
        dlg.grab_set()
    except tk.TclError:
        pass
    try:
        dlg.attributes("-topmost", True)
        dlg.after(400, lambda: dlg.attributes("-topmost", False)
                  if dlg.winfo_exists() else None)
    except tk.TclError:
        pass
    dlg.deiconify()
    dlg.lift()
    dlg.focus_force()
    try:
        parent._open_dialog = dlg  # noqa: SLF001
    except Exception:  # noqa: BLE001
        pass

    def _close():
        try:
            dlg.grab_release()
        except tk.TclError:
            pass
        try:
            parent._open_dialog = None  # noqa: SLF001
        except Exception:  # noqa: BLE001
            pass
        dlg.destroy()

    dlg.protocol("WM_DELETE_WINDOW", _close)
    dlg.bind("<Escape>", lambda _e: _close())

    body = ttk.Frame(dlg, padding=20)
    body.pack(fill="both", expand=True)
    ttk.Label(body, text=tr.t("wifi.heading"),
              font=("Segoe UI", 14, "bold"), wraplength=420,
              justify="left").pack(anchor="w")
    ttk.Label(body,
              text=tr.t("wifi.body"),
              font=("Segoe UI", 11), wraplength=420,
              justify="left").pack(anchor="w", pady=(8, 12))
    current = app.current_ssid_cached()
    ttk.Label(body,
              text=(tr.t("wifi.current", ssid=current) if current else
                    tr.t("wifi.current_unknown")),
              font=("Segoe UI", 11), wraplength=420,
              justify="left").pack(anchor="w", pady=(0, 8))
    ttk.Label(body, text=tr.t("wifi.entry_label"),
              font=("Segoe UI", 11)).pack(anchor="w")
    var = tk.StringVar(value=", ".join(
        normalize_allowed_wifis(app.cfg.get("allowed_wifis"))))
    ttk.Entry(body, textvariable=var).pack(fill="x", pady=(4, 10))

    def _use_current():
        if current:
            var.set(current)
        else:
            var.set(var.get())

    ttk.Button(body, text=tr.t("wifi.use_current"),
               command=_use_current).pack(fill="x", pady=(0, 10))

    footer = ttk.Frame(body)
    footer.pack(fill="x", pady=(6, 0))

    def _save():
        allowed = app.set_allowed_wifis(var.get())
        app.log("[wifi] redes permitidas guardadas: "
                f"{', '.join(allowed) if allowed else 'qualquer rede'}")
        _close()

    ttk.Button(footer, text=tr.t("wifi.cancel"),
               command=_close).pack(side="right", padx=(8, 0))
    ttk.Button(footer, text=tr.t("wifi.save"), command=_save,
               style="Accent.TButton").pack(side="right")
    dlg.wait_window()


# ------------------------------------------------------ diálogo de config
def _settings_dialog(parent, app: App, palette: dict, tr: Translator,
                     on_apply, on_check_updates):
    """Configurações (1.1): idioma, tema, arranque automático, sync diário.

    O idioma e o tema aplicam-se logo ao guardar (a janela principal
    re-renderiza — ver on_apply em run_gui). "Verificar atualizações"
    abre a verificação manual sem fechar este diálogo.
    """
    import tkinter as tk
    from tkinter import ttk

    from recomp_sync.i18n import AUTO, available_languages

    dlg = tk.Toplevel(parent)
    dlg.title(tr.t("settings.title"))
    dlg.geometry("460x430")
    dlg.minsize(420, 380)
    try:
        dlg.grab_set()
    except tk.TclError:
        pass
    try:
        dlg.attributes("-topmost", True)
        dlg.after(400, lambda: dlg.attributes("-topmost", False)
                  if dlg.winfo_exists() else None)
    except tk.TclError:
        pass
    dlg.deiconify()
    dlg.lift()
    dlg.focus_force()
    try:
        parent._open_dialog = dlg  # noqa: SLF001
    except Exception:  # noqa: BLE001
        pass

    def _close():
        try:
            dlg.grab_release()
        except tk.TclError:
            pass
        try:
            parent._open_dialog = None  # noqa: SLF001
        except Exception:  # noqa: BLE001
            pass
        dlg.destroy()

    dlg.protocol("WM_DELETE_WINDOW", _close)
    dlg.bind("<Escape>", lambda _e: _close())

    body = ttk.Frame(dlg, padding=20)
    body.pack(fill="both", expand=True)

    ttk.Label(body, text=tr.t("settings.language"),
              font=("Segoe UI", 11, "bold")).pack(anchor="w")
    lang_names = {AUTO: tr.t("settings.language_auto")}
    lang_names.update(dict(available_languages()))
    lang_display = [lang_names[AUTO]] + [lang_names[c]
                                         for c, _n in available_languages()]
    lang_codes = [AUTO] + [c for c, _n in available_languages()]
    current_code = str(app.cfg.get("language", AUTO))
    lang_var = tk.StringVar(value=lang_names.get(
        current_code, lang_names[AUTO]))
    ttk.Combobox(body, textvariable=lang_var, values=lang_display,
                 state="readonly").pack(fill="x", pady=(4, 14))

    ttk.Label(body, text=tr.t("settings.theme"),
              font=("Segoe UI", 11, "bold")).pack(anchor="w")
    theme_names = {"dark": tr.t("settings.theme_dark"),
                   "light": tr.t("settings.theme_light")}
    theme_var = tk.StringVar(value=theme_names.get(
        app.cfg.get("theme", "dark"), theme_names["dark"]))
    ttk.Combobox(body, textvariable=theme_var,
                 values=[theme_names["dark"], theme_names["light"]],
                 state="readonly").pack(fill="x", pady=(4, 14))

    autostart_var = tk.BooleanVar(value=bool(app.cfg.get("autostart", False)))
    ttk.Checkbutton(body, text=tr.t("settings.autostart"),
                    variable=autostart_var).pack(anchor="w", pady=(2, 2))
    daily_var = tk.BooleanVar(value=bool(app.cfg.get("daily_sync_enabled", True)))
    ttk.Checkbutton(body, text=tr.t("settings.daily"),
                    variable=daily_var).pack(anchor="w", pady=(2, 2))

    ttk.Button(body, text=tr.t("btn.check_updates"),
               command=on_check_updates).pack(fill="x", pady=(16, 0))

    footer = ttk.Frame(body)
    footer.pack(fill="x", pady=(16, 0))

    def _save():
        code = lang_codes[lang_display.index(lang_var.get())]
        theme = ("dark" if theme_var.get() == theme_names["dark"]
                 else "light")
        on_apply(code, theme, autostart_var.get(), daily_var.get())
        _close()

    ttk.Button(footer, text=tr.t("settings.cancel"),
               command=_close).pack(side="right", padx=(8, 0))
    ttk.Button(footer, text=tr.t("settings.save"), command=_save,
               style="Accent.TButton").pack(side="right")
    dlg.wait_window()


# ------------------------------------------------------ diálogo de update
def _update_dialog(parent, app: App, palette: dict, tr: Translator,
                   info: UpdateInfo | None, error: str | None):
    """Resultado da verificação de atualizações (1.1, ver updater.py).

    - error: não consegui verificar (sem rede, GitHub em baixo…).
    - info None: já se está na versão mais recente.
    - info: versão nova — mostra as novidades e "Baixar e instalar"
      (baixa o Setup.exe para Downloads e executa-o; o instalador pede
      a confirmação do utilizador).
    """
    import tkinter as tk
    from tkinter import messagebox, scrolledtext, ttk

    dlg = tk.Toplevel(parent)
    dlg.title(tr.t("update.title"))
    dlg.geometry("520x480")
    dlg.minsize(460, 380)
    try:
        dlg.grab_set()
    except tk.TclError:
        pass
    try:
        dlg.attributes("-topmost", True)
        dlg.after(400, lambda: dlg.attributes("-topmost", False)
                  if dlg.winfo_exists() else None)
    except tk.TclError:
        pass
    dlg.deiconify()
    dlg.lift()
    dlg.focus_force()
    try:
        parent._open_dialog = dlg  # noqa: SLF001
    except Exception:  # noqa: BLE001
        pass

    def _close():
        try:
            dlg.grab_release()
        except tk.TclError:
            pass
        try:
            parent._open_dialog = None  # noqa: SLF001
        except Exception:  # noqa: BLE001
            pass
        dlg.destroy()

    dlg.protocol("WM_DELETE_WINDOW", _close)
    dlg.bind("<Escape>", lambda _e: _close())

    body = ttk.Frame(dlg, padding=20)
    body.pack(fill="both", expand=True)
    if error:
        ttk.Label(body, text=tr.t("update.failed", error=error),
                  font=("Segoe UI", 12), wraplength=460,
                  justify="left").pack(anchor="w")
    elif info is None:
        ttk.Label(body,
                  text=tr.t("update.up_to_date", version=APP_VERSION),
                  font=("Segoe UI", 12), wraplength=460,
                  justify="left").pack(anchor="w")
    else:
        ttk.Label(body,
                  text=tr.t("update.available", version=info.version),
                  font=("Segoe UI", 14, "bold"), wraplength=460,
                  justify="left").pack(anchor="w")
        ttk.Label(body,
                  text=tr.t("update.current", version=APP_VERSION),
                  font=("Segoe UI", 11), wraplength=460,
                  justify="left").pack(anchor="w", pady=(4, 12))
        if info.notes:
            ttk.Label(body, text=tr.t("update.notes"),
                      font=("Segoe UI", 11, "bold")).pack(anchor="w")
            notes = scrolledtext.ScrolledText(body, height=10,
                                              font=("Segoe UI", 11),
                                              wrap="word")
            notes.pack(fill="both", expand=True, pady=(4, 0))
            notes.insert("end", info.notes[:2000])
            notes.configure(state="disabled")
    lbl_status = ttk.Label(body, text="", wraplength=460, justify="left")
    lbl_status.pack(anchor="w", pady=(10, 0))

    footer = ttk.Frame(body)
    footer.pack(fill="x", pady=(14, 0))

    def _download_and_install():
        btn_install.configure(state="disabled")
        lbl_status.configure(
            text=tr.t("update.downloading", name=info.asset_name))

        def _work():
            try:
                path = download_update(
                    info.download_url, filename=info.asset_name,
                    progress_cb=lambda done, total: dlg.after(
                        0, lambda: lbl_status.configure(
                            text=tr.t("update.downloading",
                                      name=info.asset_name))))
            except UpdateError as exc:
                dlg.after(0, lambda: (
                    lbl_status.configure(
                        text=tr.t("update.failed", error=str(exc))),
                    btn_install.configure(state="normal")))
                return
            except Exception as exc:  # noqa: BLE001 — mostrar o erro
                dlg.after(0, lambda: (
                    lbl_status.configure(
                        text=tr.t("update.failed", error=str(exc))),
                    btn_install.configure(state="normal")))
                return

            def _done():
                app.log(f"[update] instalador baixado: {path}")
                lbl_status.configure(
                    text=tr.t("update.downloaded", path=str(path)))
                if launch_installer(path):
                    app.log("[update] instalador aberto — a aguardar "
                            "a confirmação do utilizador")
                    messagebox.showinfo(
                        tr.t("update.title"),
                        tr.t("update.installer_open"))
                    _close()
                else:
                    lbl_status.configure(
                        text=tr.t("update.failed",
                                  error=str(path)))
                    btn_install.configure(state="normal")

            dlg.after(0, _done)

        threading.Thread(target=_work, daemon=True).start()

    ttk.Button(footer, text=tr.t("update.later"),
               command=_close).pack(side="right", padx=(8, 0))
    if info is not None and not error:
        btn_install = ttk.Button(footer, text=tr.t("update.download_install"),
                                 command=_download_and_install,
                                 style="Accent.TButton")
        btn_install.pack(side="right")
    dlg.wait_window()


# ------------------------------------------------------------------ a UI
def run_gui(app: App, single=None, start_hidden: bool = False):
    """Janela principal. Com start_hidden=True (arranque automático /
    --tray), arranca escondida na bandeja, com o servidor e os
    watchers a correr em segundo plano — sem abrir a janela ao login.
    Fechar (X) ou minimizar esconde a janela na bandeja em vez de
    sair; só "Sair" (bandeja ou cabeçalho) termina o app."""
    import tkinter as tk
    from tkinter import messagebox, ttk

    from recomp_sync.autostart import (
        is_windows,
        set_autostart,
    )
    from recomp_sync.tray import TrayController, tray_available

    def _autostart_command() -> str:
        if getattr(sys, "frozen", False):
            return f'"{sys.executable}" --tray'
        return f'"{sys.executable}" "{Path(__file__).resolve()}" --tray'

    app.start()
    root = tk.Tk()
    root.title(f"Recomp Save Sync {APP_VERSION}")
    root.geometry("620x780")
    root.minsize(520, 560)

    theme_name = app.cfg.get("theme", "dark")
    palette = THEMES[theme_name]
    # Tradutor da UI (1.1): muda in-place com app.set_language().
    tr = app.tr
    # Última atualização conhecida (ver _run_update_check): None = sem
    # versão nova conhecida; "checking" evita duas verificações ao
    # mesmo tempo (o arranque automático e o botão manual).
    update_state: dict = {"info": None, "checked": False,
                          "checking": False}

    style = ttk.Style(root)
    try:
        style.theme_use("clam")
    except tk.TclError:
        pass

    def apply_style():
        p = palette
        style.configure("TFrame", background=p["bg"])
        style.configure("TLabel", background=p["bg"], foreground=p["text"],
                        font=("Segoe UI", 11))
        style.configure("Title.TLabel", font=("Segoe UI", 20, "bold"))
        style.configure("Sub.TLabel", foreground=p["secondary"],
                        font=("Segoe UI", 11))
        # Painel de ligação (dashboard): superfície dos cartões.
        style.configure("Panel.TFrame", background=p["surface"])
        style.configure("Panel.TLabel", background=p["surface"],
                        foreground=p["text"], font=("Segoe UI", 11))
        style.configure("PanelSub.TLabel", background=p["surface"],
                        foreground=p["secondary"], font=("Segoe UI", 11))
        style.configure("TButton", font=("Segoe UI", 11), padding=8)
        style.configure("Accent.TButton", background=p["accent"],
                        foreground=p["accent_fg"], font=("Segoe UI", 11, "bold"))
        style.map("Accent.TButton",
                  background=[("disabled", p["border"]), ("active", p["accent"])])
        style.map("TButton", background=[("active", p["border"])])
        root.configure(background=p["bg"])

    apply_style()
    root._open_dialog = None  # diálogo Adicionar/Editar aberto (ou None)

    # -- segundo plano / bandeja -----------------------------------------
    # Fechar ou minimizar NÃO sai do app: esconde a janela e o servidor,
    # o watcher e o reconciler continuam a correr. Só "Sair" termina.
    # Sem pystray, não há ícone na bandeja, mas esconder continua a
    # funcionar — clicar no atalho volta a mostrar a janela (a
    # instância única traz a janela existente para a frente).
    _quitting = {"flag": False}
    _tray_holder: dict = {"tray": None}

    def show_window():
        try:
            if root.winfo_exists():
                root.deiconify()
                root.lift()
                root.focus_force()
        except tk.TclError:
            pass

    def hide_window():
        if _quitting["flag"]:
            return
        try:
            root.withdraw()
        except tk.TclError:
            pass

    def quit_app():
        if _quitting["flag"]:
            return
        _quitting["flag"] = True
        tray = _tray_holder.get("tray")
        if tray is not None:
            tray.stop()
        if single is not None:
            try:
                single.release()
            except Exception:  # noqa: BLE001
                pass
        app.stop()
        try:
            root.destroy()
        except tk.TclError:
            pass

    def _tray_sync():
        # Se algum jogo ainda espera a escolha do sync inicial, abrir
        # a janela (o seletor) em vez de sincronizar às cegas.
        pending = any(app.initial_status(e["game_id"])[0] != STATE_DONE
                      for e in app.game_entries())
        if pending:
            show_window()
            return
        threading.Thread(target=app.sync_now, daemon=True).start()

    _tray = TrayController(
        on_open=lambda: root.after(0, show_window),
        on_sync=lambda: root.after(0, _tray_sync),
        on_quit=lambda: root.after(0, quit_app),
    )
    _tray_holder["tray"] = _tray
    _tray_on = _tray.start()
    if _tray_on:
        app.log("[app] ícone na bandeja do sistema ativo")
    elif not tray_available():
        app.log("[app] sem bandeja (instale o pystray para o ícone) — "
                "fechar esconde a janela; o atalho volta a abri-la")

    # Reaplica o arranque automático se a config o pede (ex.: o .exe
    # mudou de pasta depois da instalação).
    if app.cfg.get("autostart") and is_windows():
        set_autostart(True, _autostart_command())

    def _on_unmap(event):
        # Minimizar esconde na bandeja em vez de ir para a barra de
        # tarefas. O withdraw() inicial (start_hidden) também gera
        # Unmap, mas aí o estado já não é "iconic", por isso não entra.
        if event.widget is not root or _quitting["flag"]:
            return
        try:
            if root.state() == "iconic":
                root.after(10, hide_window)
        except tk.TclError:
            pass

    root.bind("<Unmap>", _on_unmap)

    # Se o utilizador der Alt-Tab para fora e voltar, a janela principal
    # recupera o foco — e se houver um diálogo modal aberto, é ele que
    # tem de vir para a frente (o diálogo já não é transient, por isso
    # também tem a sua própria entrada no Alt-Tab; isto é a rede de
    # segurança para o caso de ele ficar atrás de outra janela).
    def _on_root_focus(event):
        if event.widget is not root:
            return
        if root.state() == "iconic":
            root.deiconify()
        dlg = getattr(root, "_open_dialog", None)
        if dlg is not None and dlg.winfo_exists():
            root.after(30, lambda: (dlg.deiconify(), dlg.lift(),
                                    dlg.focus_force())
                       if dlg.winfo_exists() else None)
        else:
            root.lift()

    root.bind("<FocusIn>", _on_root_focus)

    # -- cabeçalho (dashboard) ------------------------------------------
    # Título + subtítulo são reconfigurados no render_all (é o que faz
    # a troca de idioma aplicar-se logo, sem reiniciar o app).
    header = ttk.Frame(root, padding=(22, 18, 22, 4))
    header.pack(fill="x")
    lbl_title = ttk.Label(header, text="Recomp Save Sync",
                          style="Title.TLabel")
    lbl_title.pack(anchor="w")
    lbl_subtitle = ttk.Label(header, text="", style="Sub.TLabel")
    lbl_subtitle.pack(anchor="w", pady=(3, 0))

    header_btns = ttk.Frame(header)
    header_btns.pack(anchor="w", pady=(12, 0))
    btn_log = ttk.Button(
        header_btns, text="",
        command=lambda: _open_log_window(root, app, palette, tr.lang))
    btn_log.pack(side="left", padx=(0, 8))
    btn_recomps = ttk.Button(
        header_btns, text="",
        command=lambda: _open_recomps_window(root, palette, tr.lang))
    btn_recomps.pack(side="left", padx=(0, 8))
    btn_export = ttk.Button(
        header_btns, text="",
        command=lambda: _export_backup_gui(root, app, palette, tr.lang))
    btn_export.pack(side="left", padx=(0, 8))
    btn_settings = ttk.Button(header_btns, text="")
    btn_settings.pack(side="left")

    header_btns2 = ttk.Frame(header)
    header_btns2.pack(anchor="w", pady=(8, 0))
    btn_updates = ttk.Button(header_btns2, text="")
    btn_updates.pack(side="left", padx=(0, 8))
    btn_theme = ttk.Button(header_btns2, text="")
    btn_theme.pack(side="left", padx=(0, 8))
    # "Sair" é o único botão que termina o app (fechar esconde na
    # bandeja); fica no cabeçalho para estar sempre visível.
    btn_quit = ttk.Button(header_btns2, text="", command=quit_app)
    btn_quit.pack(side="left")

    def toggle_theme():
        nonlocal theme_name, palette
        theme_name = "dark" if theme_name == "light" else "light"
        palette = THEMES[theme_name]
        app.cfg["theme"] = theme_name
        app.save()
        apply_style()
        render_all()

    btn_theme.configure(command=toggle_theme)

    def _apply_settings(language, theme, autostart, daily):
        """Guardar do diálogo de Configurações (ver _settings_dialog).

        Aplica idioma + tema logo (a janela re-renderiza), guarda o
        arranque automático e o sync diário. O arranque automático
        usa o comando de arranque atual (ver _autostart_command).
        """
        nonlocal theme_name, palette
        app.set_language(language)
        if theme != theme_name:
            theme_name = theme
            palette = THEMES[theme_name]
            app.cfg["theme"] = theme_name
            app.save()
            apply_style()
        app.cfg["autostart"] = autostart
        app.cfg["daily_sync_enabled"] = daily
        app.save()
        if is_windows():
            if set_autostart(autostart, _autostart_command()):
                app.log(f"[app] arranque automático "
                        f"{'ligado' if autostart else 'desligado'}")
            else:
                flash_status(tr.t("msg.autostart_failed"))
                render_all()
                return
        else:
            flash_status(tr.t("msg.autostart_windows_only"))
        app.log(f"[app] sync diário às 06:00 "
                f"{'ligado' if daily else 'desligado'}")
        render_all()
        flash_status(tr.t("msg.settings_saved"))

    def _open_settings():
        _settings_dialog(root, app, palette, tr, _apply_settings,
                         lambda: _run_update_check(manual=True))

    btn_settings.configure(command=_open_settings)

    # -- atualizações (1.1, ver recomp_sync/updater.py) ------------------
    def _run_update_check(manual: bool):
        """Verifica a versão mais recente nas releases do GitHub.

        Corre numa thread (nunca bloqueia a UI): sem rede, só fica no
        Registro. Manual: abre sempre o diálogo com o resultado;
        automática (ao arrancar): só muda o botão para "Atualização
        disponível" quando há versão nova.
        """
        if update_state["checking"]:
            return
        update_state["checking"] = True
        if manual:
            flash_status(tr.t("update.checking"))

        def _work():
            try:
                info = check_for_update(APP_VERSION)
                err = None
            except UpdateError as exc:
                info, err = None, str(exc)
            except Exception as exc:  # noqa: BLE001 — nunca rebentar a UI
                info, err = None, str(exc)

            def _done():
                update_state["checking"] = False
                update_state["checked"] = True
                if info is not None:
                    update_state["info"] = info
                    app.log(f"[update] nova versão disponível: "
                            f"{info.version} ({info.html_url})")
                elif err:
                    app.log(f"[update] não consegui verificar "
                            f"atualizações: {err}")
                if manual:
                    _update_dialog(root, app, palette, tr, info, err)
                render_all()

            root.after(0, _done)

        threading.Thread(target=_work, daemon=True).start()

    btn_updates.configure(command=lambda: _run_update_check(manual=True))

    # -- painel de ligação (dashboard) ----------------------------------
    # Servidor, celular, sync diário e Wi-Fi num cartão próprio, com
    # borda — é o "estado da ligação" do painel. Os rótulos são
    # reconfigurados no render_all (troca de idioma).
    conn_wrap = tk.Frame(root, bg=palette["border"])
    conn_wrap.pack(fill="x", padx=22, pady=(10, 2))
    conn_frame = ttk.Frame(conn_wrap, padding=(16, 10, 16, 10),
                           style="Panel.TFrame")
    conn_frame.pack(fill="x", padx=1, pady=1)
    lbl_server = ttk.Label(conn_frame, text="", style="Panel.TLabel",
                           wraplength=540)
    lbl_server.pack(anchor="w")
    lbl_phone = ttk.Label(conn_frame, text="", style="PanelSub.TLabel",
                          wraplength=540)
    lbl_phone.pack(anchor="w", pady=(2, 0))
    lbl_daily = ttk.Label(conn_frame, text="", style="PanelSub.TLabel",
                          wraplength=540)
    lbl_daily.pack(anchor="w", pady=(2, 0))
    # Wi-Fi permitida (ver recomp_sync/wifi.py): estado atual + atalhos.
    lbl_wifi = ttk.Label(conn_frame, text="", style="PanelSub.TLabel",
                         wraplength=540)
    lbl_wifi.pack(anchor="w", pady=(2, 0))
    wifi_row = ttk.Frame(conn_frame, style="Panel.TFrame")
    wifi_row.pack(anchor="w", pady=(4, 0))

    def _refresh_wifi_label():
        allowed = normalize_allowed_wifis(app.cfg.get("allowed_wifis"))
        ssid = app.current_ssid_cached()
        if not allowed:
            lbl_wifi.configure(
                text=(tr.t("wifi.any", ssid=ssid) if ssid else
                      tr.t("wifi.unknown_any")),
                foreground=palette["secondary"])
        elif ssid and ssid in allowed:
            lbl_wifi.configure(
                text=tr.t("wifi.ok", ssid=ssid),
                foreground=palette["ok"])
        elif ssid:
            lbl_wifi.configure(
                text=tr.t("wifi.blocked", ssid=ssid),
                foreground=palette["warn"])
        else:
            lbl_wifi.configure(
                text=tr.t("wifi.unknown_allowed"),
                foreground=palette["secondary"])

    def _wifi_only_here():
        ssid = app.current_ssid_cached()
        if not ssid:
            flash_status(tr.t("msg.wifi_read_fail"))
            app.log("[wifi] não consegui ler o SSID atual")
            return
        app.set_allowed_wifis([ssid])
        flash_status(tr.t("msg.wifi_only_here", ssid=ssid))
        render_all()

    def _wifi_any():
        app.set_allowed_wifis([])
        flash_status(tr.t("msg.wifi_any"))
        render_all()

    def _wifi_edit():
        _wifi_dialog(root, app, palette, tr.lang)
        render_all()

    btn_wifi_here = ttk.Button(wifi_row, text="",
                               command=_wifi_only_here)
    btn_wifi_here.pack(side="left", padx=(0, 6))
    btn_wifi_any = ttk.Button(wifi_row, text="", command=_wifi_any)
    btn_wifi_any.pack(side="left", padx=(0, 6))
    btn_wifi_edit = ttk.Button(wifi_row, text="", command=_wifi_edit)
    btn_wifi_edit.pack(side="left")
    # Confirmação curta após salvar (some sozinha ao fim de 4 s).
    lbl_status = ttk.Label(conn_frame, text="", style="PanelSub.TLabel",
                           wraplength=540)
    lbl_status.pack(anchor="w", pady=(2, 0))
    _status_after = {"id": None}

    def flash_status(msg: str):
        lbl_status.configure(text=msg, foreground=palette["ok"])
        if _status_after["id"] is not None:
            try:
                root.after_cancel(_status_after["id"])
            except tk.TclError:
                pass
        _status_after["id"] = root.after(
            4000, lambda: lbl_status.configure(text=""))

    # -- rodapé (empacotado ANTES da área de cartões, em baixo) --------
    footer = ttk.Frame(root, padding=(22, 6, 22, 18))
    footer.pack(side="bottom", fill="x")

    def save_and_refresh(game_id: str | None = None, note: str = ""):
        """Guarda a config e APLICA-A logo — sem reiniciar o app.

        Antes, isto só guardava e pedia "reinicie o app para aplicar
        mudanças de jogos/pastas". Agora os serviços (watcher/reconciler)
        do jogo são parados e ligados de novo com a pasta e os processos
        novos, e o cartão atualiza na hora. Se a aplicação da config
        falhar, o erro fica no Registro — mas a tela redesenha-se e a
        confirmação aparece na mesma (correção 1.1.1: o Salvar nunca
        pode parecer não ter feito nada).
        """
        app.save()
        try:
            if game_id:
                app.restart_game_services(game_id)
            else:
                app.restart_all_game_services()
        except Exception as exc:  # noqa: BLE001 — nunca esconder o Salvar
            app.log(f"[app] erro ao aplicar a config: {exc}")
        render_all()
        if note:
            flash_status(note)
            app.log(f"[app] {note}")

    def add_game():
        data = _game_dialog(root, tr.t("game.add_title"), None,
                            lang=tr.lang)
        if not data:
            return
        folder = data.pop("_game_folder")
        app.cfg.setdefault("custom_games", []).append(data)
        app.cfg.setdefault("games", []).append(
            {"game_id": data["game_id"], "enabled": True, "game_folder": folder})
        save_and_refresh(data["game_id"],
                         tr.t("msg.game_saved", name=data["name"]))

    btn_add = ttk.Button(footer, text="", command=add_game,
                         style="Accent.TButton")
    btn_add.pack(fill="x")

    # -- cartões dos jogos (com scroll) ----------------------------------
    middle = ttk.Frame(root)
    middle.pack(fill="both", expand=True)
    canvas = tk.Canvas(middle, background=palette["bg"],
                       highlightthickness=0)
    scrollbar = ttk.Scrollbar(middle, orient="vertical", command=canvas.yview)
    canvas.configure(yscrollcommand=scrollbar.set)
    scrollbar.pack(side="right", fill="y", pady=8)
    canvas.pack(side="left", fill="both", expand=True, padx=(12, 0), pady=8)
    cards_frame = ttk.Frame(canvas)
    _win_id = canvas.create_window((0, 0), window=cards_frame, anchor="nw")
    cards_frame.bind("<Configure>", lambda e: canvas.configure(
        scrollregion=canvas.bbox("all")))
    canvas.bind("<Configure>", lambda e: canvas.itemconfig(
        _win_id, width=max(e.width - 8, 200)))

    # -- cartões ----------------------------------------------------------
    def render_all():
        nonlocal palette
        p = palette
        from recomp_sync.support_section import add_support_section
        canvas.configure(background=p["bg"])
        for child in cards_frame.winfo_children():
            child.destroy()
        # Textos estáticos (reconfigurados a cada render — é o que faz
        # a troca de idioma e de tema aplicar-se logo, sem reiniciar).
        lbl_title.configure(text="Recomp Save Sync")
        lbl_subtitle.configure(text=tr.t("app.subtitle"))
        btn_log.configure(text=tr.t("btn.log"))
        btn_recomps.configure(text=tr.t("btn.recomps"))
        btn_export.configure(text=tr.t("btn.export_backup"))
        btn_settings.configure(text=tr.t("btn.settings"))
        btn_theme.configure(
            text=(tr.t("btn.theme_dark") if theme_name == "light"
                  else tr.t("btn.theme_light")))
        btn_quit.configure(text=tr.t("btn.quit"))
        if update_state.get("info") is not None:
            btn_updates.configure(
                text=tr.t("btn.update_available",
                          version=update_state["info"].version),
                style="Accent.TButton")
        else:
            btn_updates.configure(text=tr.t("btn.check_updates"),
                                  style="TButton")
        btn_add.configure(text=tr.t("btn.add_game"))
        btn_wifi_here.configure(text=tr.t("btn.wifi_only_here"))
        btn_wifi_any.configure(text=tr.t("btn.wifi_any"))
        btn_wifi_edit.configure(text=tr.t("btn.wifi_edit"))
        conn_wrap.configure(background=p["border"])
        # Ligação: servidor + celular.
        lbl_server.configure(
            text=tr.t("conn.server", ip=local_ip(), port=app.cfg["port"]),
            foreground=p["ok"])
        if app.phone_last_seen:
            ip, when = app.phone_last_seen
            ago = int(time.time() - when)
            if ago >= 60:
                lbl_phone.configure(
                    text=tr.t("conn.phone_ago", ip=ip, mins=ago // 60))
            else:
                lbl_phone.configure(text=tr.t("conn.phone_now", ip=ip))
        else:
            lbl_phone.configure(text=tr.t("conn.no_phone"))
        last_daily = _parse_dt(app.cfg.get("last_daily_sync"))
        if last_daily is not None:
            lbl_daily.configure(
                text=tr.t("conn.daily_last",
                          when=last_daily.strftime("%d/%m/%Y %H:%M")))
        elif app.cfg.get("daily_sync_enabled", True):
            lbl_daily.configure(text=tr.t("conn.daily_on_never"))
        else:
            lbl_daily.configure(text=tr.t("conn.daily_off"))
        if is_daily_pending(app.cfg):
            lbl_daily.configure(
                text=lbl_daily.cget("text") + tr.t("conn.daily_pending"))
        # Wi-Fi permitida: o estado atual fica sempre visível na
        # linha de ligação (ver _refresh_wifi_label).
        _refresh_wifi_label()
        # Home (1.1.1): só os jogos instalados — os não instalados
        # ficam só na biblioteca ("Escolher jogo"), para a home não
        # ficar poluída. Ver App.installed_entries.
        entries = app.installed_entries()
        if not entries:
            card = tk.Frame(cards_frame, bg=p["surface"],
                            highlightbackground=p["border"],
                            highlightthickness=1)
            card.pack(fill="x", padx=10, pady=10)
            inner = tk.Frame(card, bg=p["surface"])
            inner.pack(fill="x", padx=20, pady=20)
            tk.Label(inner, text=tr.t("card.no_games_title"),
                     font=("Segoe UI", 16, "bold"), bg=p["surface"],
                     fg=p["text"]).pack(anchor="w")
            tk.Label(inner,
                     text=tr.t("card.no_games_body"),
                     font=("Segoe UI", 11), bg=p["surface"], fg=p["secondary"],
                     wraplength=440, justify="left").pack(anchor="w", pady=(8, 14))
            tk.Button(inner, text=tr.t("btn.add_first_game"), command=add_game,
                      bg=p["accent"], fg=p["accent_fg"], relief="flat",
                      font=("Segoe UI", 11, "bold"), padx=14, pady=9).pack(anchor="w")
            add_support_section(cards_frame, p, tr)
            return
        # Fora da Wi-Fi permitida, o sync de rede está em pausa — o
        # cartão mostra-o no estado (ver effective_card_status) e numa
        # linha própria (ver o laço abaixo). O gate é o mesmo do sync
        # (app.wifi_ok, com cache de 60 s do SSID).
        wifi_blocked = not app.wifi_ok()
        for entry in entries:
            profile = entry["profile"]
            gid = entry["game_id"]
            st = app.game_state.get(gid, {"status": "never", "last_sync": None,
                                          "direction": None, "message": ""})
            enabled = entry.get("enabled", True) and profile.enabled
            configured = bool(entry.get("game_folder"))
            status = st["status"]
            if not enabled:
                status = "disabled"
            elif not configured:
                status = "never"
            shown_status = effective_card_status(status, wifi_blocked)
            label = status_text(shown_status, tr.lang)
            color = p[status_color_key(shown_status)]

            card = tk.Frame(cards_frame, bg=p["surface"],
                            highlightbackground=p["border"],
                            highlightthickness=1)
            card.pack(fill="x", padx=10, pady=7)
            # Barra lateral colorida pelo estado — o sinal visual do
            # painel: verde = sincronizado, âmbar = pendente/aberto,
            # vermelho = erro. Sem ela, o estado era só texto.
            tk.Frame(card, bg=color, width=4).pack(side="left", fill="y")
            from recomp_sync.card_cover import add_cover
            add_cover(card, profile, gid, root, p)
            inner = tk.Frame(card, bg=p["surface"])
            inner.pack(side="left", fill="both", expand=True,
                       padx=18, pady=14)

            top = tk.Frame(inner, bg=p["surface"])
            top.pack(fill="x")
            # Estado como pílula (ponto + texto colorido sobre a
            # superfície do cartão) — legível nos dois temas.
            pill = tk.Frame(top, bg=p["surface"],
                            highlightbackground=color, highlightthickness=1,
                            padx=9, pady=3)
            pill.pack(side="left")
            tk.Label(pill, text=f"●  {label}", fg=color, bg=p["surface"],
                     font=("Segoe UI", 10, "bold")).pack(side="left")

            state, _initial_source = app.initial_status(gid)
            awaiting_initial = state != STATE_DONE

            def open_initial_chooser(gid=gid):
                # Registar o toque PRIMEIRO: se o diálogo falhar, o
                # Registro mostra que o botão foi tocado (o bug do
                # botão "morto" era invisível porque nada era registado).
                app.log(f"[ui] botão tocado ({profile.name}): abrir o "
                        f"seletor da origem do primeiro sync")
                try:
                    choice = _initial_sync_dialog(root, profile.name,
                                                  log=app.log, lang=tr.lang)
                except Exception as exc:  # noqa: BLE001 — o toque tem
                    # sempre de dar feedback, nunca falhar em silêncio
                    app.log(f"[ui] ERRO ao abrir o seletor: {exc}")
                    flash_status(tr.t("msg.open_selector_failed"))
                    return
                if not choice:
                    app.log("[ui] seletor do sync inicial cancelado")
                    return
                def _run():
                    done = app.choose_initial_sync(gid, choice)
                    root.after(0, lambda: flash_status(
                        tr.t("msg.first_sync_done_pc") if done and choice == "pc"
                        else tr.t("msg.first_sync_done_phone") if done
                        else tr.t("msg.first_sync_waiting")))
                    root.after(0, render_all)
                threading.Thread(target=_run, daemon=True).start()

            def reset_initial(gid=gid, name=profile.name):
                if not messagebox.askyesno(
                        tr.t("confirm.reset_initial_title"),
                        tr.t("confirm.reset_initial_body", name=name)):
                    return
                app.reset_initial_sync(gid)
                open_initial_chooser(gid)

            def do_sync(gid=gid):
                # Registar o toque PRIMEIRO (ver open_initial_chooser).
                app.log(f"[ui] botão tocado ({profile.name}): sincronizar")
                if not app.wifi_ok():
                    app.log("[ui] sincronização recusada: fora da Wi-Fi "
                            "permitida")
                    flash_status(tr.t("msg.wifi_blocked_sync"))
                    return
                try:
                    st2, src2 = app.initial_status(gid)
                except Exception as exc:  # noqa: BLE001
                    app.log(f"[ui] ERRO ao ler o estado do sync inicial: {exc}")
                    flash_status(tr.t("msg.state_read_failed"))
                    return
                # Compatibilidade do save não verificada: avisar e pedir
                # confirmação no PRIMEIRO sync (depois fica guardado em
                # compat_confirmed e não volta a perguntar). Não se
                # pergunta quando a ação é no celular (à espera do save
                # dele — aqui não há sync nenhum).
                compat_status, compat_note = app.compatibility_of(gid)
                if (compat_status == COMPAT_UNKNOWN
                        and not app.is_compat_confirmed(gid)
                        and not (st2 == STATE_AWAITING and src2 == "android")):
                    app.log(f"[ui] compatibilidade do save não verificada "
                            f"({profile.name}) — a pedir confirmação")
                    if not messagebox.askyesno(
                            tr.t("confirm.compat_title"),
                            tr.t("confirm.compat_body", name=profile.name,
                                 note=compat_note)):
                        app.log("[ui] sync cancelado: compatibilidade "
                                "não confirmada")
                        return
                    app.confirm_compat(gid)
                if st2 == STATE_PENDING:
                    # Ainda sem escolha: o botão abre o seletor.
                    open_initial_chooser(gid)
                    return
                if st2 == STATE_AWAITING and src2 == "pc":
                    # A escolha já foi feita (origem: PC): o botão
                    # executa o sync inicial forçado, não reabre o
                    # seletor.
                    app.log(f"[ui] sync inicial (origem: PC) — {profile.name}")
                    def _run_pc():
                        done = app.choose_initial_sync(gid, "pc")
                        root.after(0, lambda: flash_status(
                            tr.t("msg.first_sync_done_pc")
                            if done else
                            tr.t("msg.close_game_first")))
                        root.after(0, render_all)
                    threading.Thread(target=_run_pc, daemon=True).start()
                    return
                if st2 == STATE_AWAITING and src2 == "android":
                    # A ação é no celular: aqui só se espera por ele.
                    app.log("[ui] sync inicial à espera do celular — "
                            "a ação é no celular, não aqui")
                    flash_status(tr.t("msg.waiting_phone"))
                    return
                if not enabled or not configured:
                    app.log("[ui] sincronização recusada: jogo sem pasta "
                            "ou desativado")
                    flash_status(tr.t("msg.no_folder_sync"))
                    return
                if status == "open":
                    app.log("[ui] sincronização recusada: o jogo está aberto")
                    flash_status(tr.t("msg.game_open_sync"))
                    return
                if status == "syncing":
                    app.log("[ui] sincronização já em curso — toque ignorado")
                    return
                threading.Thread(target=app.sync_now,
                                 kwargs={"game_id": gid}, daemon=True).start()

            btn_text, btn_enabled = initial_button(
                enabled, configured, status, state, _initial_source,
                lang=tr.lang)
            btn = tk.Button(top, text=btn_text,
                            command=do_sync,
                            bg=p["accent"] if btn_enabled else p["border"],
                            fg=p["accent_fg"] if btn_enabled else p["muted"],
                            relief="flat", font=("Segoe UI", 11, "bold"),
                            padx=14, pady=8,
                            state="normal" if btn_enabled else "disabled")
            btn.pack(side="right")

            tk.Label(inner, text=profile.name, bg=p["surface"], fg=p["text"],
                     font=("Segoe UI", 15, "bold"), wraplength=400,
                     justify="left").pack(anchor="w", pady=(10, 2))
            if wifi_blocked:
                tk.Label(inner, text=tr.t("card.wifi_paused"),
                         bg=p["surface"], fg=p["warn"],
                         font=("Segoe UI", 11), wraplength=400,
                         justify="left").pack(anchor="w", pady=(2, 0))
            last = _fmt_last_sync(st.get("last_sync"), tr.lang)
            direction = direction_text(st.get("direction"), tr.lang)
            sub = last + (f"  ·  {direction}" if direction and st.get("last_sync") else "")
            tk.Label(inner, text=sub, bg=p["surface"], fg=p["secondary"],
                     font=("Segoe UI", 11), wraplength=400,
                     justify="left").pack(anchor="w")
            # Compatibilidade do save PC <-> Android (versão 1.0):
            # verde se verificado, âmbar se parcial ou não verificado.
            compat_status, compat_note = app.compatibility_of(gid)
            compat_text, compat_color_key = compatibility_label(
                compat_status, compat_note, tr.lang)
            tk.Label(inner, text=compat_text, bg=p["surface"],
                     fg=p[compat_color_key],
                     font=("Segoe UI", 11), wraplength=400,
                     justify="left").pack(anchor="w")
            if compat_status == COMPAT_UNKNOWN and compat_note:
                tk.Label(inner, text=compat_note, bg=p["surface"],
                         fg=p["warn"], font=("Segoe UI", 10), wraplength=400,
                         justify="left").pack(anchor="w", pady=(2, 0))
            # Nome do processo ainda por confirmar (ver
            # check_process_names / process_warning_text): sem o nome
            # certo, o sync ao fechar nunca dispara.
            proc_warn = process_warning_text(
                profile, bool(st.get("process_seen")), tr.lang)
            if proc_warn:
                tk.Label(inner, text=proc_warn, bg=p["surface"],
                         fg=p["warn"], font=("Segoe UI", 11), wraplength=400,
                         justify="left").pack(anchor="w", pady=(2, 0))
            if st.get("message"):
                tk.Label(inner, text=st["message"], bg=p["surface"],
                         fg=p["warn"] if status in ("open", "pending") else p["error"],
                         font=("Segoe UI", 11), wraplength=400,
                         justify="left").pack(anchor="w", pady=(2, 0))
            if not configured:
                tk.Label(inner, text=tr.t("card.no_folder"),
                         bg=p["surface"], fg=p["warn"],
                         font=("Segoe UI", 11), wraplength=400,
                         justify="left").pack(anchor="w", pady=(2, 0))
            else:
                folder = entry.get("game_folder", "")
                shown = folder if len(folder) <= 52 else "…" + folder[-51:]
                tk.Label(inner, text=shown, bg=p["surface"], fg=p["muted"],
                         font=("Segoe UI", 10), wraplength=400,
                         justify="left").pack(anchor="w", pady=(2, 0))

            if awaiting_initial:
                if state == STATE_PENDING:
                    awaiting_note = tr.t("card.initial_pending")
                elif _initial_source == "pc":
                    awaiting_note = tr.t("card.initial_pc")
                else:
                    awaiting_note = tr.t("card.initial_android")
                tk.Label(inner, text=awaiting_note,
                         bg=p["surface"], fg=p["warn"],
                         font=("Segoe UI", 11), wraplength=400,
                         justify="left").pack(anchor="w", pady=(2, 0))

            actions = tk.Frame(inner, bg=p["surface"])
            actions.pack(fill="x", pady=(10, 0))

            def open_backups(entry=entry):
                _open_backups_window(root, app, entry, palette, tr.lang)

            def edit_game(entry=entry):
                data = _game_dialog(root, tr.t("game.edit_title"),
                                    entry["profile"],
                                    entry.get("game_folder", ""),
                                    lang=tr.lang)
                if not data:
                    return
                folder = data.pop("_game_folder")
                customs = [c for c in app.cfg.get("custom_games", [])
                           if c["game_id"] != data["game_id"]]
                customs.append(data)
                app.cfg["custom_games"] = customs
                for g in app.cfg.get("games", []):
                    if g["game_id"] == data["game_id"]:
                        g["game_folder"] = folder
                save_and_refresh(data["game_id"],
                                 tr.t("msg.game_saved", name=data["name"]))

            def toggle_game(entry=entry):
                for g in app.cfg.get("games", []):
                    if g["game_id"] == entry["game_id"]:
                        g["enabled"] = not g.get("enabled", True)
                save_and_refresh(entry["game_id"],
                                 tr.t("msg.sync_disabled")
                                 if entry.get("enabled", True)
                                 else tr.t("msg.sync_enabled"))

            def remove_game(entry=entry):
                if not messagebox.askyesno(
                        tr.t("confirm.remove_title"),
                        tr.t("confirm.remove_body",
                             name=entry['profile'].name)):
                    return
                gid2 = entry["game_id"]
                app.stop_game_services(gid2)
                app.cfg["games"] = [g for g in app.cfg.get("games", [])
                                    if g["game_id"] != gid2]
                app.cfg["custom_games"] = [c for c in app.cfg.get("custom_games", [])
                                           if c["game_id"] != gid2]
                save_and_refresh()

            # Ações em duas linhas (com "Refazer sync inicial" são 5 —
            # numa só linha o "Remover" caía para fora do cartão).
            for row_items in [[(tr.t("card.action_backups"), open_backups),
                               (tr.t("card.action_edit"), edit_game),
                               (tr.t("card.action_reset_initial"), reset_initial)],
                              [(tr.t("card.action_disable") if enabled
                                else tr.t("card.action_enable"),
                                toggle_game),
                               (tr.t("card.action_remove"), remove_game)]]:
                row = tk.Frame(actions, bg=p["surface"])
                row.pack(fill="x", pady=(0, 2))
                for text, cmd in row_items:
                    link = tk.Button(row, text=text, command=cmd, relief="flat",
                                     bg=p["surface"], fg=p["accent"],
                                     font=("Segoe UI", 10), cursor="hand2",
                                     padx=4, pady=2)
                    link.pack(side="left", padx=(0, 10))
                    # Feedback ao passar o rato: sublinhado, sem mudar a cor.
                    link.bind("<Enter>", lambda _e, b=link: b.configure(
                        font=("Segoe UI", 10, "underline")))
                    link.bind("<Leave>", lambda _e, b=link: b.configure(
                        font=("Segoe UI", 10)))

        add_support_section(cards_frame, p, tr)
        def poll_ui():
        # A UI reage ao estado (que muda nas threads do watcher/reconciler).
        if getattr(root, "_last_ui_version", -1) != app._ui_version:
            root._last_ui_version = app._ui_version
            render_all()
        # A linha da Wi-Fi atualiza sempre (o SSID pode mudar sem
        # nenhum evento de jogo); a leitura usa cache de 60 s.
        _refresh_wifi_label()
        root.after(500, poll_ui)

    root._last_ui_version = -1
    render_all()
    poll_ui()
    # Verificação automática de atualizações ao arrancar (1.1): em
    # segundo plano, sem bloquear a janela; sem rede, só fica no
    # Registro. O botão "Verificar atualizações" muda para "⬆
    # Atualização X disponível" quando há versão nova.
    root.after(3000, lambda: _run_update_check(manual=False))
    # Fechar (X) esconde na bandeja — não sai do app (ver quit_app).
    root.protocol("WM_DELETE_WINDOW", hide_window)
    # Erros nos cliques (callbacks do Tkinter) eram engolidos em
    # silêncio no .exe --windowed (sem consola, o stderr some) — o
    # utilizador via o botão "não fazer nada". Agora qualquer erro
    # num clique fica no Registro e mostra uma mensagem.
    def _on_callback_error(exc, val, tb):
        import traceback
        try:
            app.log(f"[ui] ERRO num clique: {val}")
            app.log("".join(traceback.format_exception(exc, val, tb))
                    .strip().splitlines()[-1])
        except Exception:  # noqa: BLE001 — o handler nunca pode falhar
            pass
        try:
            from tkinter import messagebox
            messagebox.showerror(
                "Erro",
                f"Algo falhou ao tocar no botão:\n{val}\n\n"
                f"Veja o Registro para o detalhe.")
        except Exception:  # noqa: BLE001
            pass
    root.report_callback_exception = _on_callback_error
    if start_hidden:
        # Arranque automático / --tray: fica escondido na bandeja,
        # com o servidor e os watchers já a correr.
        root.withdraw()
    root.mainloop()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cli", action="store_true")
    ap.add_argument("--sync-now", action="store_true")
    ap.add_argument("--discover", action="store_true")
    ap.add_argument("--tray", action="store_true",
                    help="arrancar escondido na bandeja (sem abrir a janela)")
    args = ap.parse_args()
    if args.discover:
        print(discover())
        return
    try:
        app = App()
    except Exception as exc:  # noqa: BLE001 — nunca o diálogo "Failed
        # to execute script 'app'" do PyInstaller: mostra o erro em
        # linguagem clara e sai sem rebentar (1.0.1).
        msg = (f"Não consegui arrancar o Recomp Save Sync: {exc}\n\n"
               f"Os seus dados vivem em {DATA_DIR} — verifique as "
               f"permissões dessa pasta.")
        print(msg, file=sys.stderr, flush=True)
        try:
            import tkinter as tk
            from tkinter import messagebox
            root = tk.Tk()
            root.withdraw()
            messagebox.showerror("Recomp Save Sync — erro ao arrancar", msg)
            root.destroy()
        except Exception:  # noqa: BLE001 — sem UI, fica só a consola
            pass
        return
    if args.cli:
        run_cli(app, sync_now=args.sync_now)
        return
    # Instância única: se o app já estiver a correr (em segundo plano),
    # lançar de novo só traz a janela existente para a frente.
    from recomp_sync.single_instance import SingleInstance
    single = SingleInstance()
    if not single.acquire():
        print("O Recomp Save Sync já está a correr — a janela foi "
              "trazida para a frente.", flush=True)
        return
    try:
        run_gui(app, single=single, start_hidden=args.tray)
    finally:
        single.release()


if __name__ == "__main__":
    main()

//! Serviço — port da classe `App` do `app.py` da versão antiga em Python (1.1.11), sem GUI.
//!
//! O `Service` é o `App` sem a janela Tkinter: carrega a config,
//! arranca o servidor HTTP, os watchers, os reconcilers, a descoberta
//! UDP e o sync diário, e expõe `sync_now` / `run_daily_sync` /
//! `choose_initial_sync`. A UI (Tkinter no Python; a nova UI espelho
//! do Android na versão Rust — ver `rust/rebrand-windows-android-mirror.md`)
//! lê o estado dos jogos (`game_state`) e chama estes métodos.
//!
//! Sincronizações (manual, diária, diária pendente) correm em threads
//! diferentes — um cadeado impede duas ao mesmo tempo. O Python usa
//! `RLock` porque `run_daily_sync()` chama `sync_now()` na mesma
//! thread; aqui as variantes `*_inner` (sem cadeado) são chamadas
//! pelas variantes públicas (com cadeado), com o mesmo efeito.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{Local, NaiveDateTime};

use crate::config::{Config, GameEntry};
use crate::daily::{self, DailyApp};
use crate::discovery::{self, DiscoveryResponder};
use crate::i18n::{get_translator, Translator};
use crate::initial;
use crate::log::{LogFn, SharedLog};
use crate::paths;
use crate::profiles::{self, GameProfile};
use crate::reconciler::Reconciler;
use crate::server::SyncServer;
use crate::sync_core;
use crate::watcher::{self, GameWatcher};
use crate::wifi;

/// Estado de um jogo, para os cartões da UI.
/// `status`: never|pending|syncing|synced|open|error|disabled|awaiting_initial.
#[derive(Debug, Clone)]
pub struct GameState {
    pub status: String,
    pub last_sync: Option<NaiveDateTime>,
    pub direction: Option<String>,
    pub message: String,
    /// Já se viu um dos processos do jogo a rodar?
    pub process_seen: bool,
}

impl Default for GameState {
    fn default() -> Self {
        GameState {
            status: "never".to_string(),
            last_sync: None,
            direction: None,
            message: String::new(),
            process_seen: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiagnosticCheck {
    pub key: &'static str,
    pub ok: bool,
    pub detail: String,
}

/// Uma entrada de jogo com o perfil resolvido (o `game_entries()` do Python).
#[derive(Debug, Clone)]
pub struct ResolvedEntry {
    pub entry: GameEntry,
    pub profile: GameProfile,
}

impl ResolvedEntry {
    pub fn game_id(&self) -> &str {
        &self.entry.game_id
    }
}

pub struct Service {
    pub config_path: PathBuf,
    cfg: Mutex<Arc<Config>>,
    log_fn: LogFn,
    /// Buffer em memória do Registro (últimas 300 linhas — ver
    /// `crate::log::LOG_CAP`); é o que a tela Registro mostra.
    shared_log: Arc<SharedLog>,
    pub save_error: Mutex<String>,
    game_state: Mutex<HashMap<String, GameState>>,
    phone_last_seen: Mutex<Option<(String, f64)>>,
    wifi_cache: Mutex<Option<(Option<String>, Instant)>>,
    wifi_was_blocked: Mutex<bool>,
    sync_lock: Mutex<()>,
    tr: Mutex<Translator>,
    ui_version: Mutex<u64>,
    server: Mutex<Option<Arc<SyncServer>>>,
    watchers: Mutex<HashMap<String, Arc<GameWatcher>>>,
    reconcilers: Mutex<HashMap<String, Arc<Reconciler>>>,
    discovery: Mutex<Option<Arc<DiscoveryResponder>>>,
    daily_scheduler: Mutex<Option<Arc<daily::DailySyncScheduler>>>,
}

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn parse_dt(value: &str) -> Option<NaiveDateTime> {
    if value.is_empty() {
        return None;
    }
    NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S").ok()
}

fn fmt_dt(dt: NaiveDateTime) -> String {
    dt.format("%Y-%m-%dT%H:%M:%S").to_string()
}

impl Service {
    /// Cria o serviço: migração 1.0.1, leitura da config, token, idioma.
    /// Não arranca nada — ver `start()`.
    pub fn new(config_path: PathBuf) -> Arc<Self> {
        // O log do serviço é SÓ em memória (ver `crate::log::SharedLog`):
        // o exe é GUI, sem consola, e um `println!` sem consola entra
        // em pânico. Todas as linhas — serviço, servidor, watchers,
        // reconciliadores, descoberta, sync — vão para este buffer, que
        // a tela Registro lê. Sem teto, semanas de execução enchiam a
        // memória com linhas que ninguém lê (teto: 300, como na 1.1).
        let shared_log = SharedLog::new();
        let log_fn = shared_log.log_fn();
        let svc = Arc::new(Service {
            config_path: config_path.clone(),
            cfg: Mutex::new(Arc::new(Config::default())),
            log_fn: log_fn.clone(),
            shared_log,
            save_error: Mutex::new(String::new()),
            game_state: Mutex::new(HashMap::new()),
            phone_last_seen: Mutex::new(None),
            wifi_cache: Mutex::new(None),
            wifi_was_blocked: Mutex::new(false),
            sync_lock: Mutex::new(()),
            tr: Mutex::new(get_translator(None)),
            ui_version: Mutex::new(0),
            server: Mutex::new(None),
            watchers: Mutex::new(HashMap::new()),
            reconcilers: Mutex::new(HashMap::new()),
            discovery: Mutex::new(None),
            daily_scheduler: Mutex::new(None),
        });
        svc.log(&format!(
            "[app] dados em {} (config, store, backups)",
            paths::data_dir().display()
        ));
        // Migração 1.0.1: dados antigos na pasta de instalação são
        // copiados para %APPDATA% antes de ler a config.
        let app_dir = app_dir();
        let data_dir = paths::data_dir();
        let migrated = paths::migrate_legacy_data(&app_dir, &data_dir, &log_fn);
        if !migrated.is_empty() {
            svc.log(&format!(
                "[migração] dados antigos copiados para {} (originais mantidos em {}).",
                data_dir.display(),
                app_dir.display()
            ));
        }
        let mut cfg = Config::load(&config_path);
        // Uma config migrada ainda pode apontar store/backup para a
        // pasta de instalação antiga — reescreve-se para o novo local.
        {
            let mut raw: serde_json::Map<String, serde_json::Value> = serde_json::to_value(&cfg)
                .ok()
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default();
            paths::remap_legacy_paths(&mut raw, &app_dir, &data_dir);
            if let Ok(c) = serde_json::from_value::<Config>(serde_json::Value::Object(raw)) {
                cfg = c;
            }
        }
        if cfg.ensure_token() {
            let _ = cfg.save(&config_path);
        }
        {
            let mut tr = svc.tr.lock().unwrap();
            *tr = get_translator(Some(&cfg.language.clone()));
        }
        *svc.cfg.lock().unwrap() = Arc::new(cfg);
        for e in svc.game_entries() {
            svc.init_state(e.game_id());
        }
        svc
    }

    // -- log / config ------------------------------------------------------

    /// Regista uma linha no Registro em memória (últimas 300, ver
    /// `crate::log::LOG_CAP`): é o `log()` do Python, sem o `print` —
    /// o exe é GUI e não há stdout.
    pub fn log(&self, msg: &str) {
        (self.log_fn)(msg);
    }

    /// Últimas linhas do Registro (para a janela de Registro da UI).
    pub fn log_lines(&self) -> Vec<String> {
        self.shared_log.lines()
    }

    /// Grava a config. NUNCA rebenta com o app por falha de escrita
    /// (1.0.1): regista o erro no Registro e guarda-o em `save_error`.
    pub fn save(&self) {
        let cfg = Arc::clone(&self.cfg.lock().unwrap());
        match cfg.save(&self.config_path) {
            Ok(_) => {}
            Err(e) => {
                let err = format!(
                    "Não consegui gravar a configuração em {} — verifique as permissões: {e}",
                    self.config_path.display()
                );
                *self.save_error.lock().unwrap() = err.clone();
                self.log(&format!("[config] {err}"));
            }
        }
    }

    pub fn config_snapshot(&self) -> Arc<Config> {
        Arc::clone(&self.cfg.lock().unwrap())
    }

    fn update_config(&self, f: impl FnOnce(&mut Config)) {
        let mut guard = self.cfg.lock().unwrap();
        f(Arc::make_mut(&mut guard));
        drop(guard);
        // Toda mutacao de config invalida o cache da interface
        // (R3): a versao da UI e a chave do cache de config,
        // entradas e tradutor, por isso ela sobe aqui e nao so
        // nos chamadores que lembravam de chamar bump_ui.
        self.bump_ui();
    }

    /// Idioma guardado, sem clonar a config inteira (R3: o
    /// tradutor da interface era remontado a partir de um clone
    /// completo da config em cada chamada).
    pub fn language(&self) -> String {
        self.cfg.lock().unwrap().language.clone()
    }

    pub fn ui_version(&self) -> u64 {
        *self.ui_version.lock().unwrap()
    }

    fn bump_ui(&self) {
        *self.ui_version.lock().unwrap() += 1;
    }

    // -- estado dos jogos --------------------------------------------------

    fn init_state(&self, game_id: &str) {
        let entry = self.cfg.lock().unwrap().entry(game_id).cloned();
        let last = entry
            .as_ref()
            .and_then(|e| e.last_sync.as_deref())
            .and_then(parse_dt);
        let (state, _source) = self.initial_status(game_id);
        let status = if last.is_some() {
            "synced"
        } else if state != initial::STATE_DONE {
            "awaiting_initial"
        } else {
            "never"
        };
        let mut states = self.game_state.lock().unwrap();
        states.insert(
            game_id.to_string(),
            GameState {
                status: status.to_string(),
                last_sync: last,
                direction: entry.as_ref().and_then(|e| e.last_direction.clone()),
                message: String::new(),
                process_seen: entry
                    .as_ref()
                    .and_then(|e| e.process_verified)
                    .unwrap_or(false),
            },
        );
    }

    pub fn game_state(&self, game_id: &str) -> Option<GameState> {
        self.game_state.lock().unwrap().get(game_id).cloned()
    }

    /// Recebe eventos do watcher/reconciler e atualiza o estado do jogo.
    pub fn on_game_event(&self, game_id: &str, event: &str, detail: serde_json::Value) {
        // Ordem dos cadeados: `initial_status` lê a config — calcula-se
        // ANTES de trancar o estado dos jogos para nunca trancar
        // `game_state` -> `cfg` (o `init_state` tranca `cfg` ->
        // `game_state`; inverter a ordem seria um deadlock).
        let awaiting_source = if event == "awaiting_initial" {
            Some(self.initial_status(game_id))
        } else {
            None
        };
        let mut states = self.game_state.lock().unwrap();
        let st = states.entry(game_id.to_string()).or_default();
        let now = Local::now().naive_local();
        match event {
            "conflict" => {
                st.status = "conflict".to_string();
                st.message = "Conflito: escolha PC ou celular na previa.".to_string();
            }
            "game_opened" => {
                st.status = "open".to_string();
                st.message = "O jogo está aberto — o sync espera ele fechar.".to_string();
                // Um dos processos configurados foi mesmo detetado a
                // rodar: o nome está certo. Guarda-se na config.
                if !st.process_seen {
                    st.process_seen = true;
                    drop(states);
                    self.update_config(|cfg| {
                        if let Some(g) = cfg.entry_mut(game_id) {
                            g.process_verified = Some(true);
                        }
                    });
                    self.save();
                    states = self.game_state.lock().unwrap();
                    drop(states);
                    self.bump_ui();
                    return;
                }
            }
            "syncing_started" => {
                st.status = "syncing".to_string();
                st.message = "A sincronizar…".to_string();
            }
            "game_closed" => {
                st.status = "syncing".to_string();
                st.message = "Jogo fechado — a enviar o save…".to_string();
            }
            "synced" => {
                st.status = "synced".to_string();
                st.last_sync = Some(now);
                st.direction = detail
                    .get("direction")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                st.message = String::new();
                let direction = st.direction.clone();
                drop(states);
                self.persist_sync(game_id, now, direction.as_deref());
                self.bump_ui();
                return;
            }
            "deferred" => {
                if st.status != "open" {
                    st.status = "pending".to_string();
                }
                st.message = "Jogo aberto — sync adiado para quando fechar.".to_string();
            }
            "awaiting_initial" => {
                if st.status != "open" && st.status != "syncing" {
                    st.status = "awaiting_initial".to_string();
                }
                let (_state, source) = awaiting_source
                    .as_ref()
                    .map(|(s, o)| (s.clone(), o.clone()))
                    .unwrap_or_else(|| (initial::STATE_PENDING.to_string(), None));
                st.message = match source.as_deref() {
                    None => "Escolha de qual aparelho vem o save do primeiro sync.".to_string(),
                    Some("pc") => "Aguardando o save do PC para o primeiro sync.".to_string(),
                    _ => "Aguardando o save do celular para o primeiro sync.".to_string(),
                };
            }
            "initial_done" => {
                // O sync inicial forçado terminou: a escolha fica
                // guardada na config e no marcador do store.
                let source = detail
                    .get("source")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                drop(states);
                self.set_initial(game_id, source.as_deref(), true);
                let mut states = self.game_state.lock().unwrap();
                if let Some(st) = states.get_mut(game_id) {
                    st.status = "synced".to_string();
                    st.message = String::new();
                }
                self.bump_ui();
                return;
            }
            "sync_error" => {
                st.status = "error".to_string();
                st.message = detail
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Erro ao sincronizar.")
                    .to_string();
            }
            _ => {}
        }
        drop(states);
        self.bump_ui();
    }

    fn persist_sync(&self, game_id: &str, when: NaiveDateTime, direction: Option<&str>) {
        self.update_config(|cfg| {
            if let Some(g) = cfg.entry_mut(game_id) {
                g.last_sync = Some(fmt_dt(when));
                g.last_direction = direction.map(|s| s.to_string());
            }
        });
        self.save();
    }

    // -- Wi-Fi permitida ---------------------------------------------------

    /// SSID da Wi-Fi atual, com cache de 60 s (o netsh demora ~100 ms).
    pub fn current_ssid_cached(&self, max_age: Duration) -> Option<String> {
        let now = Instant::now();
        {
            let cache = self.wifi_cache.lock().unwrap();
            if let Some((ssid, when)) = cache.as_ref() {
                if now.duration_since(*when) < max_age {
                    return ssid.clone();
                }
            }
        }
        let ssid = wifi::current_ssid();
        *self.wifi_cache.lock().unwrap() = Some((ssid.clone(), now));
        ssid
    }

    /// `true` se o sync de rede pode correr nesta Wi-Fi. Gate central:
    /// lista vazia = qualquer rede; SSID desconhecido (cabo) = permite.
    /// Só regista as transições (entrar/sair da rede permitida).
    pub fn wifi_ok(&self) -> bool {
        let allowed = wifi::normalize_allowed_wifis(&self.config_snapshot().allowed_wifis);
        if allowed.is_empty() {
            return true;
        }
        let ssid = self.current_ssid_cached(Duration::from_secs(60));
        let ok = wifi::wifi_allowed(&allowed, ssid.as_deref());
        let mut was_blocked = self.wifi_was_blocked.lock().unwrap();
        if ok {
            if *was_blocked {
                *was_blocked = false;
                drop(was_blocked);
                self.log(&format!(
                    "[wifi] de volta à Wi-Fi permitida ({}) — sync retomado",
                    ssid.as_deref().unwrap_or("desconhecida")
                ));
                self.bump_ui();
            }
        } else if !*was_blocked {
            *was_blocked = true;
            drop(was_blocked);
            self.log(&format!(
                "[wifi] fora da Wi-Fi permitida (atual: {}; permitida: {}) — sync em pausa",
                ssid.as_deref().unwrap_or("desconhecida"),
                allowed.join(", ")
            ));
            self.bump_ui();
        }
        ok
    }

    /// Guarda a lista de Wi-Fi permitidas (vazia = qualquer rede).
    pub fn set_allowed_wifis(&self, wifis: Vec<String>) -> Vec<String> {
        let allowed = wifi::normalize_allowed_wifis(&wifis);
        let allowed_clone = allowed.clone();
        self.update_config(|cfg| cfg.allowed_wifis = allowed);
        self.save();
        *self.wifi_was_blocked.lock().unwrap() = false; // reavaliar
        self.bump_ui();
        if allowed_clone.is_empty() {
            self.log("[wifi] sync em qualquer rede");
        } else {
            self.log(&format!(
                "[wifi] sync só na(s) Wi-Fi: {}",
                allowed_clone.join(", ")
            ));
        }
        allowed_clone
    }

    // -- perfis / jogos ----------------------------------------------------

    pub fn profiles(&self) -> Vec<GameProfile> {
        profiles::all_games(&self.config_snapshot().custom_games)
    }

    /// Config de cada jogo (pasta + ativado), com o perfil resolvido.
    pub fn game_entries(&self) -> Vec<ResolvedEntry> {
        let cfg = self.config_snapshot();
        // Resolver os perfis uma só vez: `get_game` por entrada
        // reconstruía os perfis padrão e relia os personalizados
        // a cada jogo, e esta lista é montada a cada frame da UI.
        let all_profiles = profiles::all_games(&cfg.custom_games);
        let mut out = Vec::with_capacity(cfg.games.len());
        for entry in &cfg.games {
            if let Some(profile) = all_profiles.iter().find(|g| g.game_id == entry.game_id) {
                out.push(ResolvedEntry {
                    entry: entry.clone(),
                    profile: profile.clone(),
                });
            }
        }
        out
    }

    /// Jogos ativados e com pasta configurada (o `enabled_entries()` do Python).
    pub fn enabled_entries(&self) -> Vec<ResolvedEntry> {
        self.game_entries()
            .into_iter()
            .filter(|e| e.entry.enabled && e.profile.enabled && !e.entry.game_folder.is_empty())
            .collect()
    }

    /// O jogo está instalado neste PC? (Home, 1.1.1.)
    /// Instalado = pasta do jogo configurada e existente no disco, o
    /// executável do jogo dentro dela, ou a pasta do save resolvida
    /// existente e acessível.
    pub fn is_installed(&self, entry: &ResolvedEntry) -> bool {
        let folder = entry.entry.game_folder.trim();
        if !folder.is_empty() {
            let folder_path = Path::new(folder);
            if folder_path.is_dir() {
                return true;
            }
            for exe in &entry.profile.pc_process_names {
                if folder_path.join(exe).is_file() {
                    return true;
                }
            }
        }
        let save_folder = entry
            .profile
            .pc_save_folder(Path::new(entry.entry.game_folder.as_str()));
        save_folder.is_dir()
    }

    /// Entradas da home (1.1.1): só os jogos instalados.
    pub fn installed_entries(&self) -> Vec<ResolvedEntry> {
        self.game_entries()
            .into_iter()
            .filter(|e| self.is_installed(e))
            .collect()
    }

    pub fn store_dir(&self, game_id: &str) -> PathBuf {
        PathBuf::from(&self.config_snapshot().store_root).join(game_id)
    }

    pub fn save_folder(&self, entry: &ResolvedEntry) -> PathBuf {
        entry
            .profile
            .pc_save_folder(Path::new(entry.entry.game_folder.as_str()))
    }

    // -- sync inicial ------------------------------------------------------

    /// `(estado, origem)` do sync inicial — ver `initial::status`.
    pub fn initial_status(&self, game_id: &str) -> (String, Option<String>) {
        let cfg = self.config_snapshot();
        let entry = cfg.entry(game_id);
        let marker = initial::read_marker(Path::new(&cfg.store_root), game_id);
        initial::status(entry, marker.as_ref())
    }

    /// Guarda a escolha do sync inicial na config E no marcador do store.
    pub fn set_initial(&self, game_id: &str, source: Option<&str>, done: bool) {
        self.update_config(|cfg| {
            if let Some(g) = cfg.entry_mut(game_id) {
                g.initial_source = source.map(|s| s.to_string());
                g.initial_done = Some(done);
            }
        });
        let store_root = self.config_snapshot().store_root.clone();
        match source {
            None => initial::delete_marker(Path::new(&store_root), game_id),
            Some(src) => {
                initial::write_marker(Path::new(&store_root), game_id, done, Some(src));
            }
        }
        self.save();
    }

    /// Executa o sync inicial com a origem escolhida (`"pc"`|`"android"`).
    /// Recusado se o jogo estiver aberto. Devolve `true` se o sync
    /// inicial ficou concluído, `false` se ficou a aguardar o celular.
    pub fn choose_initial_sync(&self, game_id: &str, source: &str) -> bool {
        let entry = self
            .enabled_entries()
            .into_iter()
            .find(|e| e.game_id() == game_id);
        let Some(entry) = entry else {
            self.log("[sync inicial] jogo sem pasta configurada");
            return false;
        };
        if watcher::is_process_running(&entry.profile.pc_process_names) {
            self.log(&format!(
                "[sync inicial] RECUSADO ({}): o jogo está aberto — feche o jogo primeiro",
                entry.profile.name
            ));
            self.on_game_event(game_id, "game_opened", serde_json::json!({}));
            return false;
        }
        self.set_initial(game_id, Some(source), false);
        self.on_game_event(game_id, "awaiting_initial", serde_json::json!({}));
        let save_folder = self.save_folder(&entry);
        let store_dir = self.store_dir(game_id);
        let backup_root = PathBuf::from(&self.config_snapshot().backup_root);
        if source == "pc" {
            self.log(&format!(
                "[sync inicial] origem: PC — {}",
                entry.profile.name
            ));
            let changed = sync_core::force_copy_folder(
                &save_folder,
                &store_dir,
                &backup_root,
                game_id,
                Some(&entry.profile.include),
                &self.log_fn,
            );
            sync_core::prune_backups(&backup_root, game_id, sync_core::KEEP_BACKUPS);
            self.set_initial(game_id, Some(source), true);
            self.on_game_event(
                game_id,
                "initial_done",
                serde_json::json!({"source": source}),
            );
            self.on_game_event(
                game_id,
                "synced",
                serde_json::json!({"direction": "PC", "changed": changed.len(), "why": "sync inicial"}),
            );
            return true;
        }
        // Origem celular.
        self.log(&format!(
            "[sync inicial] origem: celular — {}",
            entry.profile.name
        ));
        if sync_core::dir_non_empty(&store_dir) {
            let changed = sync_core::force_copy_folder(
                &store_dir,
                &save_folder,
                &backup_root,
                game_id,
                Some(&entry.profile.include),
                &self.log_fn,
            );
            sync_core::prune_backups(&backup_root, game_id, sync_core::KEEP_BACKUPS);
            self.set_initial(game_id, Some(source), true);
            self.on_game_event(
                game_id,
                "initial_done",
                serde_json::json!({"source": source}),
            );
            self.on_game_event(
                game_id,
                "synced",
                serde_json::json!({"direction": "Celular", "changed": changed.len(), "why": "sync inicial"}),
            );
            return true;
        }
        self.log("[sync inicial] à espera de o celular enviar o save");
        false
    }

    /// Apaga a escolha do sync inicial (config + marcador). Não apaga
    /// nenhum save — só a escolha (e o registo do último sync).
    pub fn reset_initial_sync(&self, game_id: &str) {
        self.set_initial(game_id, None, false);
        self.update_config(|cfg| {
            if let Some(g) = cfg.entry_mut(game_id) {
                g.initial_source = None;
                g.initial_done = Some(false);
                g.last_sync = None;
                g.last_direction = None;
            }
        });
        self.save();
        self.init_state(game_id);
        self.bump_ui();
        self.log(&format!(
            "[sync inicial] escolha apagada ({game_id}) — o primeiro sync volta a pedir a origem"
        ));
    }

    // -- nome do processo do jogo ------------------------------------------

    /// Confirma os nomes de processo de um jogo. `true` se um dos nomes
    /// está a rodar agora (nome confirmado — marca o jogo como
    /// verificado); `false` se nenhum foi detetado (aviso no Registro).
    pub fn check_process_names(&self, game_id: &str) -> bool {
        let entry = self
            .game_entries()
            .into_iter()
            .find(|e| e.game_id() == game_id);
        let Some(entry) = entry else {
            return false;
        };
        let names = &entry.profile.pc_process_names;
        if names.is_empty() {
            self.log(&format!(
                "[app] AVISO ({}): sem nomes de processo configurados — o app não sabe quando o jogo abre/fecha. Preencha o nome exato do Gerenciador de Tarefas (ex.: wwhd.exe).",
                entry.profile.name
            ));
            return false;
        }
        if watcher::is_process_running(names) {
            {
                let mut states = self.game_state.lock().unwrap();
                if let Some(st) = states.get_mut(game_id) {
                    if !st.process_seen {
                        st.process_seen = true;
                    }
                }
            }
            self.update_config(|cfg| {
                if let Some(g) = cfg.entry_mut(game_id) {
                    g.process_verified = Some(true);
                }
            });
            self.save();
            self.log(&format!(
                "[app] processo detetado ({}): {} — nome confirmado",
                entry.profile.name,
                names.join(", ")
            ));
            return true;
        }
        self.log(&format!(
            "[app] AVISO ({}): nenhum processo de {} está a rodar agora — não consegui confirmar o nome. Se o jogo estiver aberto, confira o nome exato no Gerenciador de Tarefas; sem o nome certo, o sync ao fechar não dispara.",
            entry.profile.name,
            names.join(", ")
        ));
        false
    }

    // -- compatibilidade ---------------------------------------------------

    pub fn compatibility_of(&self, game_id: &str) -> (String, String) {
        profiles::compatibility_for(game_id, &self.config_snapshot().custom_games)
    }

    pub fn is_compat_confirmed(&self, game_id: &str) -> bool {
        self.config_snapshot()
            .compat_confirmed
            .iter()
            .any(|g| g == game_id)
    }

    /// Regista que o utilizador confirmou a compatibilidade do save
    /// deste jogo (o aviso do primeiro sync não volta a aparecer).
    pub fn confirm_compat(&self, game_id: &str) {
        self.update_config(|cfg| {
            if !cfg.compat_confirmed.iter().any(|g| g == game_id) {
                cfg.compat_confirmed.push(game_id.to_string());
            }
        });
        self.save();
    }

    // -- gestão de jogos (UI: adicionar/editar/remover) -----------------

    /// Última vez que o celular foi visto na rede `(ip, epoch)`, ou
    /// `None` se ainda não foi descoberto (tela Ligação).
    pub fn phone_last_seen(&self) -> Option<(String, f64)> {
        self.phone_last_seen.lock().unwrap().clone()
    }

    /// Liga/desliga o sync diário das 06:00 (Configurações).
    pub fn set_daily_sync_enabled(&self, enabled: bool) {
        self.update_config(|cfg| cfg.daily_sync_enabled = enabled);
        self.save();
    }

    /// Liga/desliga o arranque minimizado (Configurações): com o
    /// arranque normal (sem `--tray`), a janela abre escondida.
    pub fn set_start_minimized(&self, enabled: bool) {
        self.update_config(|cfg| cfg.start_minimized = enabled);
        self.save();
    }

    /// Guarda um perfil (adicionar ou editar) + a pasta do jogo.
    ///
    /// Espelho do `add_game` / `edit_game` do Python (`app.py`): o
    /// perfil vai para `custom_games` (substitui o do mesmo
    /// `game_id`, se houver) e a pasta para `games` (cria a entrada
    /// se for jogo novo); depois os serviços do jogo são parados e
    /// ligados de novo com a pasta e os processos novos, e o nome do
    /// processo é confirmado (ver `restart_game_services` /
    /// `check_process_names`). O `enabled` da entrada é preservado
    /// ao editar (o diálogo do Python põe `enabled: true` no
    /// perfil, mas não toca na entrada).
    pub fn save_game_profile(self: &Arc<Self>, profile: GameProfile, game_folder: &str) {
        let game_id = profile.game_id.clone();
        let value = serde_json::to_value(&profile).unwrap_or(serde_json::Value::Null);
        self.update_config(|cfg| {
            let mut replaced = false;
            for c in cfg.custom_games.iter_mut() {
                if c.get("game_id").and_then(|v| v.as_str()) == Some(game_id.as_str()) {
                    *c = value.clone();
                    replaced = true;
                    break;
                }
            }
            if !replaced {
                cfg.custom_games.push(value.clone());
            }
            if let Some(entry) = cfg.entry_mut(&game_id) {
                entry.game_folder = game_folder.to_string();
            } else {
                cfg.games.push(GameEntry {
                    game_id: game_id.clone(),
                    enabled: true,
                    game_folder: game_folder.to_string(),
                    initial_source: None,
                    initial_done: None,
                    last_sync: None,
                    last_direction: None,
                    process_verified: None,
                });
            }
        });
        self.save();
        self.restart_game_services(&game_id);
        self.log(&format!(
            "[app] {} salvo — a vigiar a pasta do jogo.",
            profile.name
        ));
    }

    /// Remove um jogo: pára os serviços e apaga a entrada + o perfil
    /// personalizado (espelho do `remove_game` do Python). Não apaga
    /// saves nem backups — só a configuração.
    pub fn remove_game(self: &Arc<Self>, game_id: &str) {
        self.stop_game_services(game_id);
        self.update_config(|cfg| {
            cfg.games.retain(|g| g.game_id != game_id);
            cfg.custom_games
                .retain(|c| c.get("game_id").and_then(|v| v.as_str()) != Some(game_id));
        });
        self.save();
        self.bump_ui();
        self.log(&format!("[app] jogo removido ({game_id})"));
    }

    /// Ativa/desativa o sync de um jogo (menu ⋮ do cartão — espelho
    /// do `toggle_game` do Python).
    pub fn set_game_enabled(self: &Arc<Self>, game_id: &str, enabled: bool) {
        self.update_config(|cfg| {
            if let Some(g) = cfg.entry_mut(game_id) {
                g.enabled = enabled;
            }
        });
        self.save();
        self.restart_game_services(game_id);
    }

    // -- backups e exportação (UI) ---------------------------------------

    /// Backups de um jogo, do mais recente ao mais antigo (diálogo
    /// de backups — ver `sync_core::list_backups`).
    pub fn list_backups(&self, game_id: &str) -> Vec<sync_core::BackupInfo> {
        let backup_root = PathBuf::from(&self.config_snapshot().backup_root);
        sync_core::list_backups(&backup_root, game_id)
    }

    /// Restaura um backup (por `stamp`) para a pasta do save do
    /// jogo. Antes de sobrescrever, faz backup do save atual (ver
    /// `sync_core::restore_backup`). Devolve os arquivos restaurados.
    pub fn restore_backup(&self, game_id: &str, stamp: &str) -> Result<Vec<String>, String> {
        let cfg = self.config_snapshot();
        let backup_root = PathBuf::from(&cfg.backup_root);
        let entry = self
            .game_entries()
            .into_iter()
            .find(|e| e.game_id() == game_id)
            .ok_or_else(|| "jogo não configurado".to_string())?;
        let backup_dir = backup_root.join(game_id).join(stamp);
        let dest = self.save_folder(&entry);
        sync_core::restore_backup(
            &backup_dir,
            &dest,
            &backup_root,
            game_id,
            Some(&entry.profile.include),
        )
        .map_err(|e| e.to_string())
    }

    /// Exporta config + índice do store + marcadores do sync inicial
    /// para um zip em Downloads (espelho do `build_backup_zip` do
    /// Python — tela Log, \"Exportar backup\"). Devolve
    /// `(caminho, nº de jogos, nº de arquivos no índice)`.
    pub fn export_backup(&self) -> Result<(PathBuf, usize, usize), String> {
        let cfg = self.config_snapshot();
        crate::export::build_backup_zip(
            &self.config_path,
            Path::new(&cfg.store_root),
            &crate::updater::default_download_dir(),
            crate::VERSION,
        )
        .map_err(|e| e.to_string())
    }

    pub fn set_language(&self, code: Option<&str>) -> String {
        let code = code.unwrap_or("auto").to_string();
        self.update_config(|cfg| cfg.language = code.clone());
        let effective = {
            let mut tr = self.tr.lock().unwrap();
            tr.set_language(Some(&code)).to_string()
        };
        self.save();
        effective
    }

    /// Guarda o tema (`"dark"` | `"light"`) na config. A UI egui lê
    /// `config_snapshot().theme` a cada frame e aplica os tokens.
    pub fn set_theme(&self, theme: &str) {
        let theme = if theme == "light" { "light" } else { "dark" }.to_string();
        self.update_config(|cfg| cfg.theme = theme);
        self.save();
        self.bump_ui();
    }

    /// Guarda a aparência (`"normal"` | `"glass"`, Liquid Glass)
    /// na config, espelhada no Android. Valor desconhecido vira
    /// normal, como na leitura da config.
    pub fn set_appearance(&self, appearance: &str) {
        let appearance = if appearance == "glass" {
            "glass"
        } else {
            "normal"
        }
        .to_string();
        self.update_config(|cfg| cfg.appearance = appearance);
        self.save();
        self.bump_ui();
    }

    // -- serviços por jogo -------------------------------------------------

    fn start_game_services(self: &Arc<Self>, entry: &ResolvedEntry) {
        let profile = entry.profile.clone();
        let gid = entry.game_id().to_string();
        let save_folder = self.save_folder(entry);
        let store_dir = self.store_dir(&gid);
        let backup_root = PathBuf::from(&self.config_snapshot().backup_root);
        let log = self.log_fn.clone();

        let svc = Arc::clone(self);
        let on_event = Arc::new(
            move |game_id: &str, event: &str, detail: serde_json::Value| {
                svc.on_game_event(game_id, event, detail);
            },
        );
        let svc2 = Arc::clone(self);
        let gid_i = gid.clone();
        let initial_mode = Arc::new(move || svc2.initial_status(&gid_i));

        let watcher = GameWatcher::new(
            gid.clone(),
            save_folder.clone(),
            store_dir.clone(),
            backup_root.clone(),
            profile.pc_process_names.clone(),
            Duration::from_secs(2),
            Some(profile.include.clone()),
            log.clone(),
            on_event.clone(),
            initial_mode.clone(),
        );
        {
            let svc_last = Arc::clone(self);
            let gid_last = gid.clone();
            watcher.set_last_sync_epoch(Arc::new(move || {
                svc_last
                    .config_snapshot()
                    .entry(&gid_last)
                    .and_then(|e| e.last_sync.as_deref())
                    .and_then(parse_dt)
                    .and_then(|dt| dt.and_local_timezone(Local).single())
                    .map(|dt| dt.timestamp() as f64)
            }));
        }
        drop(watcher.start());
        self.watchers.lock().unwrap().insert(gid.clone(), watcher);

        let names = profile.pc_process_names.clone();
        let game_is_running = Arc::new(move || watcher::is_process_running(&names));
        let reconciler = Reconciler::new(
            gid.clone(),
            save_folder.clone(),
            store_dir.clone(),
            backup_root.clone(),
            game_is_running,
            Duration::from_secs(5),
            Duration::from_secs(5),
            Duration::from_secs(30),
            Duration::from_secs(300),
            Some(profile.include.clone()),
            log.clone(),
            on_event,
            initial_mode,
        );
        {
            let svc_last = Arc::clone(self);
            let gid_last = gid.clone();
            reconciler.set_last_sync_epoch(Arc::new(move || {
                svc_last
                    .config_snapshot()
                    .entry(&gid_last)
                    .and_then(|e| e.last_sync.as_deref())
                    .and_then(parse_dt)
                    .and_then(|dt| dt.and_local_timezone(Local).single())
                    .map(|dt| dt.timestamp() as f64)
            }));
        }
        drop(reconciler.start());
        self.reconcilers
            .lock()
            .unwrap()
            .insert(gid.clone(), reconciler);
        self.log(&format!(
            "[app] {}: a vigiar {}",
            profile.name,
            save_folder.display()
        ));
    }

    pub fn stop_game_services(&self, game_id: &str) {
        if let Some(w) = self.watchers.lock().unwrap().remove(game_id) {
            w.stop();
        }
        if let Some(r) = self.reconcilers.lock().unwrap().remove(game_id) {
            r.stop();
        }
    }

    /// Aplica a config atual de um jogo SEM reiniciar o app.
    /// Não sincroniza nada ao (re)ligar.
    pub fn restart_game_services(self: &Arc<Self>, game_id: &str) {
        self.init_state(game_id);
        self.stop_game_services(game_id);
        // O servidor e a descoberta passam a conhecer os jogos atuais.
        // (O `SyncServer.games` é atualizado em `start()`; aqui
        // regista-se a mudança — ver pendente no README: o servidor
        // Rust lê a lista de jogos por chamada, não por cópia.)
        let entry = self
            .enabled_entries()
            .into_iter()
            .find(|e| e.game_id() == game_id);
        if let Some(entry) = entry {
            if self.server.lock().unwrap().is_some() {
                self.start_game_services(&entry);
            }
        }
        self.check_process_names(game_id);
    }

    pub fn restart_all_game_services(self: &Arc<Self>) {
        for entry in self.game_entries() {
            let gid = entry.game_id().to_string();
            self.restart_game_services(&gid);
        }
    }

    // -- ciclo de vida -----------------------------------------------------

    /// Arranca servidor, watchers, reconcilers, descoberta e sync diário.
    pub fn start(self: &Arc<Self>) {
        let enabled = self.enabled_entries();
        let game_ids: Vec<String> = enabled.iter().map(|e| e.game_id().to_string()).collect();
        let all_ids: Vec<String> = self
            .game_entries()
            .iter()
            .map(|e| e.game_id().to_string())
            .collect();
        let server_games = if game_ids.is_empty() {
            all_ids
        } else {
            game_ids.clone()
        };

        let svc = Arc::clone(self);
        let on_marker = Arc::new(move |game_id: &str| {
            svc.on_marker_change(game_id);
        });
        let server = SyncServer::new(
            PathBuf::from(&self.config_snapshot().store_root),
            self.config_snapshot().token.clone(),
            server_games,
            self.log_fn.clone(),
            Some(on_marker),
        );
        let port = self.config_snapshot().port;
        match server.start("0.0.0.0", port) {
            Ok(_) => {}
            Err(e) => self.log(&format!(
                "[server] não consegui arrancar na porta {port}: {e}"
            )),
        }
        *self.server.lock().unwrap() = Some(server);

        for entry in &enabled {
            self.start_game_services(entry);
        }
        if enabled.is_empty() {
            self.log("[app] AVISO: nenhum jogo com pasta configurada — só o servidor está ativo. Adicione a pasta na UI.");
        }

        let svc2 = Arc::clone(self);
        let discovery = DiscoveryResponder::new(
            port,
            game_ids,
            None,
            self.log_fn.clone(),
            Some(Arc::new(move |ip: &str| {
                svc2.on_discover(ip);
            })),
            Some(Arc::new({
                let svc3 = Arc::clone(self);
                move || svc3.wifi_ok()
            })),
        );
        match discovery.start() {
            Ok(_) => {}
            Err(e) => self.log(&format!("[discovery] não consegui arrancar: {e}")),
        }
        *self.discovery.lock().unwrap() = Some(discovery);

        let daily = daily::DailySyncScheduler::new(Duration::from_secs(60), self.log_fn.clone());
        let app: Arc<dyn DailyApp> = Arc::clone(self) as Arc<dyn DailyApp>;
        drop(daily.start(app));
        *self.daily_scheduler.lock().unwrap() = Some(daily);

        self.log(&format!(
            "[app] IP local: {}:{}  token: {}",
            discovery::local_ip(),
            port,
            self.config_snapshot().token
        ));
    }

    /// O celular publicou/apagou a escolha do sync inicial: a UI do PC
    /// atualiza o cartão logo (sem esperar pelo tick de 30 s).
    fn on_marker_change(&self, game_id: &str) {
        let (state, source) = self.initial_status(game_id);
        if state == initial::STATE_DONE {
            self.on_game_event(
                game_id,
                "initial_done",
                serde_json::json!({"source": source}),
            );
        } else {
            self.on_game_event(game_id, "awaiting_initial", serde_json::json!({}));
        }
    }

    /// Chamado quando o celular descobre o PC na rede (gatilho 3).
    pub fn on_discover(&self, ip: &str) {
        // Fora da Wi-Fi permitida, o DiscoveryResponder já nem responde
        // ao broadcast — esta é a segunda barreira.
        if !self.wifi_ok() {
            return;
        }
        *self.phone_last_seen.lock().unwrap() = Some((ip.to_string(), now_epoch()));
        self.bump_ui();
        for r in self.reconcilers.lock().unwrap().values() {
            r.trigger_discovery();
        }
        if daily::is_daily_pending(&self.config_snapshot()) {
            self.run_pending_daily_sync();
        }
    }

    /// Corre o sync diário pendente, se houver e a rede permitir.
    /// Devolve `true` se correu (e limpou o pendente) ou se não havia
    /// nada pendente; `false` se continua pendente.
    pub fn run_pending_daily_sync(&self) -> bool {
        if !daily::is_daily_pending(&self.config_snapshot()) {
            return true;
        }
        if !self.wifi_ok() {
            self.log("[sync diário] pendente, mas fora da Wi-Fi permitida — continua pendente");
            return false;
        }
        self.log("[sync diário] pendente — o celular voltou à rede, a sincronizar agora");
        self.run_daily_sync();
        !daily::is_daily_pending(&self.config_snapshot())
    }

    pub fn stop(&self) {
        if let Some(d) = self.daily_scheduler.lock().unwrap().as_ref() {
            d.stop();
        }
        for w in self.watchers.lock().unwrap().values() {
            w.stop();
        }
        for r in self.reconcilers.lock().unwrap().values() {
            r.stop();
        }
        if let Some(d) = self.discovery.lock().unwrap().as_ref() {
            d.stop();
        }
        if let Some(s) = self.server.lock().unwrap().as_ref() {
            s.stop();
        }
    }

    // -- sync manual e diário ----------------------------------------------

    pub fn preview_game(&self, game_id: &str) -> Option<sync_core::SyncPreview> {
        let entry = self
            .game_entries()
            .into_iter()
            .find(|e| e.game_id() == game_id)?;
        let local = sync_core::scan_folder(&self.save_folder(&entry), Some(&entry.profile.include));
        let remote = sync_core::scan_folder(&self.store_dir(game_id), Some(&entry.profile.include));
        let last = entry
            .entry
            .last_sync
            .as_deref()
            .and_then(parse_dt)
            .and_then(|dt| dt.and_local_timezone(Local).single())
            .map(|dt| dt.timestamp() as f64);
        Some(sync_core::preview_sync(&local, &remote, last))
    }

    pub fn resolve_conflict(&self, game_id: &str, source: &str) -> bool {
        let _guard = self.sync_lock.lock().unwrap();
        let Some(entry) = self
            .enabled_entries()
            .into_iter()
            .find(|e| e.game_id() == game_id)
        else {
            return false;
        };
        if watcher::is_process_running(&entry.profile.pc_process_names) {
            self.on_game_event(game_id, "game_opened", serde_json::json!({}));
            return false;
        }
        let save = self.save_folder(&entry);
        let store = self.store_dir(game_id);
        let backup = PathBuf::from(&self.config_snapshot().backup_root);
        let (src, dst, direction) = if source == "pc" {
            (&save, &store, "PC")
        } else if source == "android" {
            (&store, &save, "Celular")
        } else {
            return false;
        };
        let changed = sync_core::force_copy_folder(
            src,
            dst,
            &backup,
            game_id,
            Some(&entry.profile.include),
            &self.log_fn,
        );
        sync_core::prune_backups(&backup, game_id, sync_core::KEEP_BACKUPS);
        self.on_game_event(game_id, "synced", serde_json::json!({"direction": direction, "changed": changed.len(), "why": "conflito resolvido"}));
        true
    }

    pub fn diagnostics(&self) -> Vec<DiagnosticCheck> {
        let cfg = self.config_snapshot();
        let server_ok = std::net::TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], cfg.port)),
            Duration::from_millis(700),
        )
        .is_ok();
        let phone = self.phone_last_seen();
        let mut checks = vec![
            DiagnosticCheck {
                key: "server",
                ok: server_ok,
                detail: cfg.port.to_string(),
            },
            DiagnosticCheck {
                key: "token",
                ok: !cfg.token.trim().is_empty(),
                detail: String::new(),
            },
            DiagnosticCheck {
                key: "wifi",
                ok: self.wifi_ok(),
                detail: self
                    .current_ssid_cached(Duration::from_secs(5))
                    .unwrap_or_default(),
            },
            DiagnosticCheck {
                key: "phone",
                ok: phone.is_some(),
                detail: phone.map(|(ip, _)| ip).unwrap_or_default(),
            },
            DiagnosticCheck {
                key: "clock",
                ok: true,
                detail: Local::now().format("%d/%m/%Y %H:%M").to_string(),
            },
        ];
        for entry in self.game_entries() {
            let folder = self.save_folder(&entry);
            checks.push(DiagnosticCheck {
                key: "game_folder",
                ok: folder.is_dir(),
                detail: entry.profile.name.clone(),
            });
            checks.push(DiagnosticCheck {
                key: "game_closed",
                ok: !watcher::is_process_running(&entry.profile.pc_process_names),
                detail: entry.profile.name.clone(),
            });
        }
        checks
    }

    /// Sync manual — recusado (por jogo) se o jogo estiver aberto, e
    /// recusado sem sincronizar se o sync inicial ainda não foi
    /// escolhido. Fora da Wi-Fi permitida, mostra o aviso e não corre
    /// nada. Devolve `true` se todos os jogos pedidos sincronizaram
    /// (ou tentaram) sem recusa.
    pub fn sync_now(&self, game_id: Option<&str>) -> bool {
        let _guard = self.sync_lock.lock().unwrap();
        self.sync_now_inner(game_id)
    }

    fn sync_now_inner(&self, game_id: Option<&str>) -> bool {
        if !self.wifi_ok() {
            self.log("[sync] RECUSADO: fora da Wi-Fi permitida — o sync manual não corre nesta rede. Volte à Wi-Fi permitida ou limpe a lista em Ligação.");
            return false;
        }
        let targets: Vec<ResolvedEntry> = self
            .enabled_entries()
            .into_iter()
            .filter(|e| game_id.map(|g| g == e.game_id()).unwrap_or(true))
            .collect();
        if targets.is_empty() {
            self.log("[app] sem jogo configurado — não há nada para sincronizar");
            return false;
        }
        let mut refused = false;
        for entry in &targets {
            let profile = &entry.profile;
            let gid = entry.game_id().to_string();
            let (state, _source) = self.initial_status(&gid);
            if state != initial::STATE_DONE {
                self.log(&format!(
                    "[sync] RECUSADO ({}): escolha primeiro a origem do sync inicial",
                    profile.name
                ));
                self.on_game_event(&gid, "awaiting_initial", serde_json::json!({}));
                refused = true;
                continue;
            }
            if watcher::is_process_running(&profile.pc_process_names) {
                self.log(&format!(
                    "[sync] RECUSADO ({}): o jogo está aberto — feche o jogo e a sincronização acontece sozinha, ou tente de novo depois de fechar",
                    profile.name
                ));
                self.on_game_event(&gid, "game_opened", serde_json::json!({}));
                refused = true;
                continue;
            }
            let (compat, _note) = self.compatibility_of(&gid);
            if compat == profiles::COMPAT_UNKNOWN && !self.is_compat_confirmed(&gid) {
                // Aviso (só no Registro — a confirmação em si é um
                // diálogo da UI). O sync continua: quem chamou
                // sync_now já decidiu sincronizar.
                self.log(&format!(
                    "[sync] AVISO ({}): compatibilidade do save não verificada — confirme o formato do save antes de sincronizar (ver Base de recomps)",
                    profile.name
                ));
            }
            if self
                .preview_game(&gid)
                .map(|p| p.has_conflicts())
                .unwrap_or(false)
            {
                self.log(&format!("[sync] CONFLITO ({}): PC e celular mudaram desde o ultimo sync. Nada foi sobrescrito; escolha o lado na previa.", profile.name));
                self.on_game_event(&gid, "conflict", serde_json::json!({}));
                refused = true;
                continue;
            }
            self.on_game_event(&gid, "syncing_started", serde_json::json!({}));
            self.log(&format!(
                "[sync] manual ({}): a comparar jogo <-> store",
                profile.name
            ));
            let watcher = self.watchers.lock().unwrap().get(&gid).cloned();
            match watcher {
                Some(w) => {
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        w.sync_store_to_game("manual");
                        w.sync_game_to_store("manual");
                    }));
                    if let Err(e) = r {
                        self.on_game_event(
                            &gid,
                            "sync_error",
                            serde_json::json!({"message": format!("{e:?}")}),
                        );
                        refused = true;
                    }
                }
                None => {
                    self.on_game_event(
                        &gid,
                        "sync_error",
                        serde_json::json!({"message": "serviços do jogo não arrancaram"}),
                    );
                    refused = true;
                }
            }
        }
        // Um sync manual completo (todos os jogos) resolve um sync
        // diário pendente.
        if game_id.is_none() && !refused && daily::is_daily_pending(&self.config_snapshot()) {
            self.update_config(|cfg| daily::set_daily_pending(cfg, false));
            self.save();
            self.log("[sync diário] pendente resolvido pelo sync manual");
        }
        !refused
    }

    /// Sync diário das 06:00 — um sync normal por jogo ativado.
    pub fn run_daily_sync(&self) {
        let _guard = self.sync_lock.lock().unwrap();
        self.run_daily_sync_inner();
    }

    fn run_daily_sync_inner(&self) {
        if !self.wifi_ok() {
            self.log("[sync diário] 06:00 — fora da Wi-Fi permitida, fica pendente para a próxima descoberta do celular");
            self.update_config(|cfg| {
                daily::set_daily_pending(cfg, true);
                cfg.last_daily_sync = fmt_dt(Local::now().naive_local());
            });
            self.save();
            return;
        }
        self.log("[sync diário] 06:00 — a sincronizar os jogos ativados");
        let mut transient_skip = false;
        for entry in self.enabled_entries() {
            let profile = &entry.profile;
            let gid = entry.game_id().to_string();
            let (state, _source) = self.initial_status(&gid);
            if state != initial::STATE_DONE {
                self.log(&format!(
                    "[sync diário] a saltar ({}): sync inicial por fazer",
                    profile.name
                ));
                continue;
            }
            if watcher::is_process_running(&profile.pc_process_names) {
                self.log(&format!(
                    "[sync diário] a saltar ({}): o jogo está aberto",
                    profile.name
                ));
                transient_skip = true;
                continue;
            }
            let (compat, _note) = self.compatibility_of(&gid);
            if compat == profiles::COMPAT_UNKNOWN && !self.is_compat_confirmed(&gid) {
                self.log(&format!(
                    "[sync diário] a saltar ({}): compatibilidade do save não verificada",
                    profile.name
                ));
                continue;
            }
            if !self.sync_now_inner(Some(&gid)) {
                transient_skip = true;
            }
        }
        // O celular nunca foi visto desde o arranque: o save dele ainda
        // não está no store — o dia só fica completo quando ele aparecer.
        let phone_never_seen = self.phone_last_seen.lock().unwrap().is_none();
        let pending = transient_skip || (phone_never_seen && !self.enabled_entries().is_empty());
        if pending {
            self.update_config(|cfg| daily::set_daily_pending(cfg, true));
            self.log("[sync diário] ficou pendente — dispara sozinho quando o celular for descoberto na rede");
        } else {
            if daily::is_daily_pending(&self.config_snapshot()) {
                self.log("[sync diário] pendente resolvido");
            }
            self.update_config(|cfg| daily::set_daily_pending(cfg, false));
        }
        let now = Local::now().naive_local();
        self.update_config(|cfg| cfg.last_daily_sync = fmt_dt(now));
        self.save();
        self.log(&format!(
            "Último sync diário: {}",
            now.format("%d/%m/%Y %H:%M")
        ));
    }
}

impl DailyApp for Service {
    fn daily_sync_enabled(&self) -> bool {
        self.config_snapshot().daily_sync_enabled
    }

    fn last_daily_sync(&self) -> Option<NaiveDateTime> {
        let s = self.config_snapshot().last_daily_sync.clone();
        parse_dt(&s)
    }

    fn run_daily_sync(&self) {
        Service::run_daily_sync(self);
    }
}

/// Pasta da aplicação (o `.exe` / pasta do binário) — para a migração
/// 1.0.1, o Python usa a pasta do `app.py` (ou do executável, com
/// `sys.frozen`). Em Rust: a pasta do executável atual.
pub fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

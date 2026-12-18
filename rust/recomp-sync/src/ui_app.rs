//! UI Windows em egui/eframe — 4 telas completas (rebrand espelho do
//! Android, aprovado pelo Harley 2026-12-09).
//!
//! Framework decidido por ele (2026-12-09): a MAIS LEVE em uso
//! (RAM/arranque), não o menor exe — egui/eframe. Ver `rust/README.md`
//! e `rust/rebrand-windows-android-mirror.md`.
//!
//! Telas (barra lateral fixa, 4 entradas — a navegação inferior do
//! Android vira lateral no desktop, ver o doc do rebrand):
//! - Início: banner de atualização, cartão Ligação, cartão sync
//!   diário 06:00, cartões de jogos, "+ Adicionar jogo" e
//!   "Escolher jogo" (catálogo Recompa), "Apoie o projeto".
//! - Ligação: servidor (IP:porta + token com copiar), celular
//!   descoberto, Wi-Fi permitida.
//! - Configurações: idioma (PT/EN/ES), tema, arranque com o Windows,
//!   sync diário, verificação de atualização.
//! - Log: linhas reais do `Service` (teto de 300, como o Python),
//!   "Exportar backup" e "Copiar registro".
//!
//! Diálogos (janelas egui, não modais — o egui não tem janelas modais;
//! o Python usava `grab_set`): adicionar/editar jogo, escolha do
//! sync inicial, backups, Wi-Fi permitida, "Escolher jogo" (base de
//! recomps com lazy loading/paginação — Space task 24), atualização
//! e confirmações genéricas. Menu ⋮ do cartão: Backups, Editar,
//! Refazer sync inicial, Ativar/Desativar, Remover.
//!
//! Bandeja do sistema: ver `ui_tray.rs` — `tray-icon` 0.21, eventos
//! por canal lidos por uma thread dedicada (a janela escondida não
//! gera frames, por isso o `poll()` no `update()` não bastava);
//! fechar (X) esconde a janela, `--tray` arranca escondido.
//!
//! Limites honestos do egui (ver README): não há widgets nativos —
//! cartões, pílulas e botões são desenhados com `Frame`/`Button` e os
//! tokens do Android são aproximados (ex.: a aba ativa usa o accent
//! com 25% em vez dos 20% exatos; os cantos são os do doc, 16dp/12dp).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::Local;
use eframe::egui;
use egui::{Color32, RichText};

use recomp_sync::autostart;
use recomp_sync::config::Config;
use recomp_sync::covers;
use recomp_sync::daily;
use recomp_sync::discovery;
use recomp_sync::i18n::{available_languages, Translator};
use recomp_sync::initial;
use recomp_sync::paths;
use recomp_sync::profiles::{self, GameProfile};
use recomp_sync::recompa;
use recomp_sync::service::{GameState, ResolvedEntry, Service};
use recomp_sync::sync_core::BackupInfo;
use recomp_sync::updater::{self, UpdateInfo};
use recomp_sync::wifi;

use crate::ui_tray::{Tray, TrayAction, WINDOW_TITLE};

/// Tokens do rebrand (espelho do Android) — ver
/// `rust/rebrand-windows-android-mirror.md`.
#[derive(Debug, Clone, Copy)]
struct Palette {
    bg: Color32,
    surface: Color32,
    text: Color32,
    secondary: Color32,
    border: Color32,
    accent: Color32,
    accent_fg: Color32,
    ok: Color32,
    warn: Color32,
    error: Color32,
    muted: Color32,
    kofi: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb(
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
    )
}

const DARK: Palette = Palette {
    bg: hex(0x0B0E13),
    surface: hex(0x171C24),
    text: hex(0xE6E9EF),
    secondary: hex(0x9AA4B2),
    border: hex(0x262E3A),
    accent: hex(0x5B9DFF),
    accent_fg: hex(0x0B0E13),
    ok: hex(0x3FB950),
    warn: hex(0xD29922),
    error: hex(0xF85149),
    muted: hex(0x6E7681),
    kofi: hex(0xFF5E5B),
};

const LIGHT: Palette = Palette {
    bg: hex(0xF6F6F4),
    surface: hex(0xFFFFFF),
    text: hex(0x1A1A1C),
    secondary: hex(0x71717A),
    border: hex(0xE7E7E4),
    accent: hex(0x2563EB),
    accent_fg: hex(0xFFFFFF),
    ok: hex(0x16A34A),
    warn: hex(0xD97706),
    error: hex(0xDC2626),
    muted: hex(0x9C9C9E),
    kofi: hex(0xFF5E5B),
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Connection,
    Settings,
    Log,
}

/// Resultado de uma verificação de atualização (thread -> UI).
enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(UpdateInfo),
    Failed(String),
}

/// Estado do download do instalador (thread -> UI, diálogo de update).
enum DownloadState {
    Idle,
    Downloading,
    Done(std::path::PathBuf),
    Failed(String),
}

/// Estado do catálogo Recompa (thread -> UI, "Escolher jogo").
enum CatalogState {
    Idle,
    Loading,
    Loaded(recompa::Loaded),
}

/// Estado da capa de um jogo no cartão da Principal.
struct CoverEntry {
    /// URL da capa resolvida no catálogo (`None` = ainda por
    /// resolver, ou sem correspondência).
    url: Option<String>,
    /// Textura pronta a mostrar (`None` = mostrar a inicial).
    texture: Option<egui::TextureHandle>,
    /// `true` depois de a URL ter sido procurada no catálogo (com
    /// ou sem resultado) — evita voltar a procurar a cada frame.
    resolved: bool,
    /// `true` enquanto há um download desta capa a correr.
    downloading: bool,
}

/// Quantos jogos mostrar de cada vez na lista do catálogo (lazy
/// loading/paginação — Space task 24: desenhar as ~818 linhas de uma
/// vez congelava a tela ao abrir).
const CATALOG_PAGE: usize = 50;

/// Resultado de um restauro a correr numa thread.
type RestoreResultSlot = Arc<Mutex<Option<Result<Vec<String>, String>>>>;
/// Resultado de uma exportação de backup a correr numa thread.
type ExportResultSlot = Arc<Mutex<Option<Result<(std::path::PathBuf, usize, usize), String>>>>;

enum Dialog {
    None,
    Game(GameDialog),
    Initial {
        game_id: String,
    },
    Backups {
        game_id: String,
        items: Vec<BackupInfo>,
        selected: Option<usize>,
        restoring: bool,
        restore_result: RestoreResultSlot,
    },
    Wifi {
        text: String,
        current: Option<String>,
    },
    Choose(ChooseDialog),
    Update,
    Confirm(ConfirmDialog),
}

#[derive(Debug, Clone)]
struct ConfirmDialog {
    title: String,
    body: String,
    confirm_label: String,
    action: ConfirmAction,
}

#[derive(Debug, Clone)]
enum ConfirmAction {
    RemoveGame {
        game_id: String,
        name: String,
    },
    ResetInitial {
        game_id: String,
    },
    RestoreBackup {
        game_id: String,
        stamp: String,
        when: String,
    },
    ConfirmCompatAndSync {
        game_id: String,
        name: String,
        enabled: bool,
        configured: bool,
        status: String,
    },
    AddUnverifiedPort {
        port: recompa::Port,
    },
}

/// Diálogo adicionar/editar jogo — as mesmas secções do Python
/// (`_game_dialog` em `app.py`): Jogo / PC / Android.
struct GameDialog {
    /// `Some(game_id)` ao editar; `None` ao adicionar.
    editing: Option<String>,
    name: String,
    game_id: String,
    game_folder: String,
    pc_save_rel: String,
    pc_process_names: String,
    include: String,
    android_save_path: String,
    android_package: String,
    compat_status: String,
    compat_note: String,
    error: String,
}

impl GameDialog {
    fn new_add() -> Self {
        GameDialog {
            editing: None,
            name: String::new(),
            game_id: String::new(),
            game_folder: String::new(),
            pc_save_rel: "data/save/user".to_string(),
            pc_process_names: String::new(),
            include: "*".to_string(),
            android_save_path: String::new(),
            android_package: String::new(),
            compat_status: profiles::COMPAT_UNKNOWN.to_string(),
            compat_note: String::new(),
            error: String::new(),
        }
    }

    fn edit(entry: &ResolvedEntry) -> Self {
        let p = &entry.profile;
        GameDialog {
            editing: Some(entry.game_id().to_string()),
            name: p.name.clone(),
            game_id: entry.game_id().to_string(),
            game_folder: entry.entry.game_folder.clone(),
            pc_save_rel: p.pc_save_rel.clone(),
            pc_process_names: p.pc_process_names.join(", "),
            include: p.include.join(", "),
            android_save_path: p.android_save_path.clone(),
            android_package: p.android_package.clone(),
            compat_status: p.save_compatibility.clone(),
            compat_note: p.compatibility_note.clone(),
            error: String::new(),
        }
    }

    /// Pré-preenchimento a partir de um jogo do catálogo Recompa:
    /// o perfil base do catálogo (sempre desativado, sem caminhos)
    /// + os valores conhecidos do perfil local, quando há (ex.:
    ///   Wind Waker tem `pc_save_rel` e processos conhecidos).
    fn from_port(port: &recompa::Port, svc: &Service) -> Self {
        let base = recompa::to_game_profile(port);
        let local = profiles::get_game(&base.game_id, &svc.config_snapshot().custom_games);
        let mut dlg = GameDialog::new_add();
        dlg.game_id = base.game_id.clone();
        dlg.name = port.name.clone();
        dlg.android_package = port.android_package.clone().unwrap_or_default();
        dlg.compat_status = base.save_compatibility.clone();
        dlg.compat_note = base.compatibility_note.clone();
        if let Some(local) = local {
            dlg.pc_save_rel = local.pc_save_rel.clone();
            dlg.android_save_path = local.android_save_path.clone();
            dlg.pc_process_names = local.pc_process_names.join(", ");
            dlg.include = local.include.join(", ");
            dlg.compat_status = local.save_compatibility.clone();
            dlg.compat_note = local.compatibility_note.clone();
        }
        dlg
    }

    /// Perfil a guardar (o `on_ok` do Python): `game_id` vazio vira
    /// slug do nome; `include` vazio vira `["*"]`; o diálogo guarda
    /// sempre o perfil ativado (a entrada `games` preserva o seu
    /// `enabled` — ver `Service::save_game_profile`).
    fn to_profile(&self) -> GameProfile {
        let game_id = if self.game_id.trim().is_empty() {
            slug(&self.name)
        } else {
            self.game_id.trim().to_string()
        };
        let split = |s: &str| {
            s.split(',')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
        };
        let mut include = split(&self.include);
        if include.is_empty() {
            include = vec!["*".to_string()];
        }
        GameProfile {
            game_id,
            name: self.name.trim().to_string(),
            pc_save_rel: self.pc_save_rel.trim().to_string(),
            android_save_path: self.android_save_path.trim().to_string(),
            android_package: self.android_package.trim().to_string(),
            pc_process_names: split(&self.pc_process_names),
            include,
            enabled: true,
            save_compatibility: self.compat_status.clone(),
            compatibility_note: self.compat_note.clone(),
        }
    }
}

/// "Escolher jogo" — catálogo Recompa com busca e paginação.
struct ChooseDialog {
    search: String,
    shown: usize,
    catalog: Arc<Mutex<CatalogState>>,
    /// Indices filtrados da busca, guardados entre quadros. So
    /// refiltra quando a busca ou o catalogo muda, em vez de
    /// percorrer os cerca de 818 ports a cada quadro.
    filtered: Vec<usize>,
    filtered_key: Option<(u64, String)>,
}

pub struct UiApp {
    svc: Arc<Service>,
    screen: Screen,
    /// `true` com `--demo`: mostra um cartão de exemplo quando ainda
    /// não há jogos configurados (só para a prévia).
    demo: bool,
    /// Último tema aplicado aos visuals (evita reaplicar a cada frame).
    applied_theme: String,
    dialog: Dialog,
    /// Mensagem curta de confirmação (some ao fim de 4 s, como o
    /// `flash_status` do Python).
    status_msg: Option<(String, Instant)>,
    update_state: Arc<Mutex<UpdateState>>,
    update_checked_once: bool,
    download_state: Arc<Mutex<DownloadState>>,
    catalog: Arc<Mutex<CatalogState>>,
    /// Capas dos jogos (cartão da Principal), por `game_id`.
    covers: HashMap<String, CoverEntry>,
    tray: Option<Tray>,
    /// `true` enquanto a janela está visível (a bandeja esconde-a).
    /// Partilhado com a thread da bandeja, que o põe a `true` ao
    /// mostrar a janela — o `update()` não corre com ela escondida.
    visible: Arc<AtomicBool>,
    /// Arranque escondido (`--tray` ou "Iniciar minimizado"): a
    /// janela nasceu escondida e ainda ninguém a mostrou — o
    /// `update()` volta a escondê-la se o eframe a mostrar (ver
    /// `spawn_hide_watchdog` em `ui_tray.rs`).
    started_hidden: bool,
    /// `true` quando "Sair" foi pedido (bandeja) — aí o X fecha mesmo.
    /// Partilhado com a thread da bandeja pelo mesmo motivo.
    quit_requested: Arc<AtomicBool>,
    /// Resultado do sync inicial a correr numa thread
    /// `(origem, done)`.
    initial_pending: Option<(String, Arc<Mutex<Option<bool>>>)>,
    /// Resultado da exportação de backup a correr numa thread.
    export_result: ExportResultSlot,
    /// Arranque automático lido do registo (`None` = ainda não lido).
    autostart: Option<bool>,
}

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Slug de um nome (`_slug` do Python): minúsculas, `[^a-z0-9]+` ->
/// `-`, sem `-` nas pontas; vazio -> `"jogo"`.
fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true; // evita `-` no início e repetições
    for ch in name.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "jogo".to_string()
    } else {
        out
    }
}

/// `1024 B` / `1.5 KB` / `3.2 MB` / `1.1 GB` (o `_fmt_size` do Python).
fn fmt_size(n: u64) -> String {
    let mut v = n as f64;
    for unit in ["B", "KB", "MB"] {
        if v < 1024.0 {
            return format!("{v:.0} {unit}");
        }
        v /= 1024.0;
    }
    format!("{v:.1} GB")
}

impl UiApp {
    pub fn new(
        svc: Arc<Service>,
        demo: bool,
        tray: Option<Tray>,
        quit_requested: Arc<AtomicBool>,
        visible: Arc<AtomicBool>,
        started_hidden: bool,
    ) -> Self {
        // `applied_theme` vazio de propósito: o primeiro `update()`
        // aplica os visuals do tema guardado na config.
        UiApp {
            svc,
            screen: Screen::Home,
            demo,
            applied_theme: String::new(),
            dialog: Dialog::None,
            status_msg: None,
            update_state: Arc::new(Mutex::new(UpdateState::Idle)),
            update_checked_once: false,
            download_state: Arc::new(Mutex::new(DownloadState::Idle)),
            catalog: Arc::new(Mutex::new(CatalogState::Idle)),
            covers: HashMap::new(),
            tray,
            visible,
            started_hidden,
            quit_requested,
            initial_pending: None,
            export_result: Arc::new(Mutex::new(None)),
            autostart: None,
        }
    }

    fn palette(&self, cfg: &Config) -> Palette {
        if cfg.theme == "light" {
            LIGHT
        } else {
            DARK
        }
    }

    fn tr(&self) -> Translator {
        Translator::new(Some(&self.svc.config_snapshot().language))
    }

    /// Mensagem curta de confirmação (some sozinha ao fim de 4 s).
    fn flash(&mut self, msg: String) {
        self.status_msg = Some((msg, Instant::now()));
    }

    fn apply_visuals(&mut self, ctx: &egui::Context, pal: Palette, dark: bool) {
        let mut visuals = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.window_fill = pal.bg;
        visuals.panel_fill = pal.bg;
        visuals.extreme_bg_color = pal.surface;
        visuals.override_text_color = Some(pal.text);
        visuals.widgets.noninteractive.bg_fill = pal.surface;
        visuals.widgets.inactive.bg_fill = pal.surface;
        visuals.widgets.hovered.bg_fill = pal.surface;
        visuals.selection.bg_fill = pal.accent;
        visuals.selection.stroke.color = pal.accent;
        ctx.set_visuals(visuals);
    }

    fn card_frame(&self, pal: Palette) -> egui::Frame {
        egui::Frame::default()
            .fill(pal.surface)
            .stroke(egui::Stroke::new(1.0_f32, pal.border))
            .corner_radius(egui::CornerRadius::same(16))
            .inner_margin(egui::Margin::same(16))
    }

    /// Botão outline (fundo transparente, borda 1dp `accent`, texto
    /// `accent`) — o `btn_outline.xml` do Android.
    fn outline_button(&self, ui: &mut egui::Ui, pal: Palette, text: &str) -> egui::Response {
        ui.add(
            egui::Button::new(RichText::new(text).size(14.0).strong().color(pal.accent))
                .fill(Color32::TRANSPARENT)
                .stroke(egui::Stroke::new(1.0_f32, pal.accent))
                .corner_radius(egui::CornerRadius::same(12))
                .min_size(egui::vec2(ui.available_width(), 48.0)),
        )
    }

    /// Botão primário (fundo `accent`, texto `accent_fg`, 48dp).
    fn primary_button(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        text: &str,
        enabled: bool,
    ) -> egui::Response {
        let btn = egui::Button::new(RichText::new(text).size(14.0).strong().color(pal.accent_fg))
            .fill(if enabled { pal.accent } else { pal.border })
            .corner_radius(egui::CornerRadius::same(12))
            .min_size(egui::vec2(ui.available_width(), 48.0));
        ui.add_enabled(enabled, btn)
    }

    /// (cor de fundo da pílula, cor do texto) para um estado de jogo.
    fn status_colors(&self, pal: Palette, status: &str) -> (Color32, Color32) {
        let solid = match status {
            "synced" => pal.ok,
            "syncing" | "open" | "pending" | "awaiting_initial" | "wifi_blocked" => pal.warn,
            "error" => pal.error,
            _ => pal.muted,
        };
        (solid.gamma_multiply(0.25), solid)
    }

    fn status_text(&self, tr: &Translator, status: &str) -> String {
        let key = match status {
            "synced" => "status.synced",
            "syncing" => "status.syncing",
            "open" => "status.open",
            "pending" => "status.pending",
            "awaiting_initial" => "status.awaiting_initial",
            "wifi_blocked" => "status.wifi_blocked",
            "disabled" => "status.disabled",
            "error" => "status.error",
            _ => "status.never",
        };
        tr.tr(key)
    }

    /// Estado que o cartão MOSTRA (`effective_card_status` do
    /// Python): fora da Wi-Fi permitida, "Fora da Wi-Fi" — exceto
    /// quando o jogo está aberto, a sincronizar ou em erro.
    fn effective_status(status: &str, wifi_blocked: bool) -> &str {
        if wifi_blocked && !matches!(status, "open" | "syncing" | "error") {
            "wifi_blocked"
        } else {
            status
        }
    }

    /// Texto e estado do botão do cartão (`initial_button` do Python).
    fn initial_button(
        &self,
        tr: &Translator,
        enabled: bool,
        configured: bool,
        status: &str,
        initial_state: &str,
        initial_source: Option<&str>,
    ) -> (String, bool) {
        if initial_state != initial::STATE_DONE {
            if initial_state == initial::STATE_PENDING {
                return (tr.tr("card.choose_initial"), enabled && configured);
            }
            if initial_source == Some("pc") {
                return (
                    tr.tr("card.sync_initial_pc"),
                    enabled && configured && !matches!(status, "syncing" | "open"),
                );
            }
            return (tr.tr("card.waiting_phone"), false);
        }
        if status == "syncing" {
            return (tr.tr("card.syncing"), false);
        }
        (
            tr.tr("card.sync_now"),
            enabled && configured && status != "open",
        )
    }

    /// Último sync (`_fmt_last_sync` do Python): hoje / ontem / data.
    fn fmt_last_sync(&self, tr: &Translator, when: Option<chrono::NaiveDateTime>) -> String {
        let Some(when) = when else {
            return tr.tr("card.last_sync_never");
        };
        let today = Local::now().date_naive();
        let day = when.date();
        let hour = when.format("%H:%M").to_string();
        if day == today {
            tr.t("card.last_sync_today", &[("hour", &hour)])
        } else if (today - day).num_days() == 1 {
            tr.t("card.last_sync_yesterday", &[("hour", &hour)])
        } else {
            tr.t(
                "card.last_sync_date",
                &[("date", &when.format("%d/%m").to_string()), ("hour", &hour)],
            )
        }
    }

    /// "Mais recente: PC/celular…" (o `direction_text` do Python).
    fn direction_text(&self, tr: &Translator, direction: Option<&str>) -> String {
        let key = match direction {
            Some("PC") => "dir.pc",
            Some("Celular") => "dir.phone",
            Some("ambos") => "dir.both",
            Some("iguais") => "dir.same",
            _ => return String::new(),
        };
        tr.tr(key)
    }

    /// Linha do celular (`conn.phone_now` / `conn.phone_ago` /
    /// `conn.no_phone` — o `_on_discover` do Python).
    fn phone_line(&self, tr: &Translator) -> String {
        match self.svc.phone_last_seen() {
            Some((ip, when)) => {
                let ago = (now_epoch() - when) as i64;
                if ago >= 60 {
                    tr.t(
                        "conn.phone_ago",
                        &[("ip", &ip), ("mins", &(ago / 60).to_string())],
                    )
                } else {
                    tr.t("conn.phone_now", &[("ip", &ip)])
                }
            }
            None => tr.tr("conn.no_phone"),
        }
    }

    /// Texto da Wi-Fi permitida (`_refresh_wifi_label` do Python) +
    /// tom (`"ok"` | `"warn"` | `"secondary"`).
    fn wifi_label(&self, tr: &Translator) -> (String, &'static str) {
        let cfg = self.svc.config_snapshot();
        let allowed = wifi::normalize_allowed_wifis(&cfg.allowed_wifis);
        let ssid = self.svc.current_ssid_cached(Duration::from_secs(60));
        if allowed.is_empty() {
            if let Some(ssid) = ssid {
                (tr.t("wifi.any", &[("ssid", &ssid)]), "secondary")
            } else {
                (tr.tr("wifi.unknown_any"), "secondary")
            }
        } else if let Some(ssid) = ssid {
            if allowed.iter().any(|a| a == &ssid) {
                (tr.t("wifi.ok", &[("ssid", &ssid)]), "ok")
            } else {
                (tr.t("wifi.blocked", &[("ssid", &ssid)]), "warn")
            }
        } else {
            (tr.tr("wifi.unknown_allowed"), "secondary")
        }
    }
}

impl UiApp {
    fn show_sidebar(&mut self, ctx: &egui::Context, pal: Palette, tr: &Translator) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .default_width(200.0)
            .show(ctx, |ui| {
                ui.add_space(16.0);
                ui.label(
                    RichText::new("Recomp Save Sync")
                        .size(18.0)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(format!("v{}", recomp_sync::VERSION))
                        .size(12.0)
                        .color(pal.secondary),
                );
                ui.add_space(20.0);
                // Sem ícones: os glifos ⌂ ⇄ ⚙ ≡ não existem na fonte
                // do egui (só o ⚙ renderizava, via emoji-icon-font) e
                // apareciam como quadrados vazios no print da 2.0 —
                // e um ícone só num dos quatro itens ficava estranho.
                // Só texto, como a barra inferior do Android.
                let items = [
                    (Screen::Home, tr.tr("nav.home")),
                    (Screen::Connection, tr.tr("home.connection_title")),
                    (Screen::Settings, tr.tr("settings.title")),
                    (Screen::Log, tr.tr("btn.log")),
                ];
                for (screen, label) in items {
                    let active = self.screen == screen;
                    let fill = if active {
                        pal.accent.gamma_multiply(0.25)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let text_color = if active { pal.accent } else { pal.text };
                    let btn = egui::Button::new(
                        RichText::new(label).size(15.0).strong().color(text_color),
                    )
                    .fill(fill)
                    .corner_radius(egui::CornerRadius::same(12))
                    .min_size(egui::vec2(168.0, 44.0));
                    if ui.add(btn).clicked() {
                        self.screen = screen;
                    }
                    ui.add_space(6.0);
                }
                // Mensagem curta de confirmação (some ao fim de 4 s).
                if let Some((msg, when)) = &self.status_msg {
                    if when.elapsed() < Duration::from_secs(4) {
                        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                            ui.label(RichText::new(msg.clone()).size(12.0).color(pal.ok));
                            ui.add_space(8.0);
                        });
                    }
                }
            });
    }

    fn show_support(&self, ui: &mut egui::Ui, pal: Palette, tr: &Translator) {
        ui.add_space(24.0);
        self.card_frame(pal).show(ui, |ui| {
            ui.label(
                RichText::new(format!("☕  {}", tr.tr("support.title")))
                    .size(16.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr.tr("support.text"))
                    .size(13.0)
                    .color(pal.secondary),
            );
            ui.add_space(12.0);
            let btn = egui::Button::new(
                RichText::new(tr.tr("support.button"))
                    .size(14.0)
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(pal.kofi)
            .corner_radius(egui::CornerRadius::same(12))
            .min_size(egui::vec2(ui.available_width(), 48.0));
            if ui.add(btn).clicked() {
                ui.ctx()
                    .open_url(egui::OpenUrl::new_tab("https://ko-fi.com/harleynascimento"));
            }
            ui.add_space(6.0);
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("ko-fi.com/harleynascimento")
                        .size(12.0)
                        .color(pal.secondary),
                );
            });
        });
    }

    /// Ações do menu ⋮ do cartão (espelho dos links de ação do Python).
    fn handle_card_action(&mut self, tr: &Translator, action: CardAction, entry: &ResolvedEntry) {
        let gid = entry.game_id().to_string();
        let name = entry.profile.name.clone();
        let enabled = entry.entry.enabled && entry.profile.enabled;
        match action {
            CardAction::Backups => {
                let items = self.svc.list_backups(&gid);
                self.dialog = Dialog::Backups {
                    game_id: gid,
                    items,
                    selected: None,
                    restoring: false,
                    restore_result: Arc::new(Mutex::new(None)),
                };
            }
            CardAction::Edit => {
                self.dialog = Dialog::Game(GameDialog::edit(entry));
            }
            CardAction::ResetInitial => {
                self.dialog = Dialog::Confirm(ConfirmDialog {
                    title: tr.tr("confirm.reset_initial_title"),
                    body: tr.t("confirm.reset_initial_body", &[("name", &name)]),
                    confirm_label: tr.tr("dialog.yes"),
                    action: ConfirmAction::ResetInitial { game_id: gid },
                });
            }
            CardAction::ToggleEnabled => {
                let svc = Arc::clone(&self.svc);
                let gid2 = gid.clone();
                std::thread::spawn(move || {
                    svc.set_game_enabled(&gid2, !enabled);
                });
                // O Python mostra a mensagem do estado ANTERIOR ("Sync
                // desativado" quando estava ativado).
                self.flash(if enabled {
                    tr.tr("msg.sync_disabled")
                } else {
                    tr.tr("msg.sync_enabled")
                });
            }
            CardAction::Remove => {
                self.dialog = Dialog::Confirm(ConfirmDialog {
                    title: tr.tr("confirm.remove_title"),
                    body: tr.t("confirm.remove_body", &[("name", &name)]),
                    confirm_label: tr.tr("dialog.yes"),
                    action: ConfirmAction::RemoveGame { game_id: gid, name },
                });
            }
        }
    }

    /// Abre o seletor da origem do primeiro sync.
    fn open_initial_chooser(&mut self, game_id: &str) {
        self.svc.log(&format!(
            "[ui] botão tocado: abrir o seletor da origem do primeiro sync ({game_id})"
        ));
        self.dialog = Dialog::Initial {
            game_id: game_id.to_string(),
        };
    }

    /// Corre o sync inicial com a origem escolhida, numa thread (o
    /// `choose_initial_sync` copia pastas — nunca bloquear a UI).
    fn run_initial_sync(&mut self, game_id: &str, source: &str) {
        let svc = Arc::clone(&self.svc);
        let gid = game_id.to_string();
        let src = source.to_string();
        let slot: Arc<Mutex<Option<bool>>> = Arc::new(Mutex::new(None));
        let slot2 = Arc::clone(&slot);
        let src2 = src.clone();
        std::thread::spawn(move || {
            let done = svc.choose_initial_sync(&gid, &src2);
            *slot2.lock().unwrap() = Some(done);
        });
        self.initial_pending = Some((src, slot));
    }

    /// O botão do cartão (`do_sync` do Python): Wi-Fi, compatibilidade
    /// (primeiro sync), sync inicial (escolha / PC / espera do celular)
    /// ou sync manual.
    fn on_sync_button(
        &mut self,
        tr: &Translator,
        gid: &str,
        name: &str,
        enabled: bool,
        configured: bool,
        status: &str,
    ) {
        if !self.svc.wifi_ok() {
            self.svc.log(&format!(
                "[ui] sincronização recusada ({name}): fora da Wi-Fi permitida"
            ));
            self.flash(tr.tr("msg.wifi_blocked_sync"));
            return;
        }
        let (state, source) = self.svc.initial_status(gid);
        // Compatibilidade do save não verificada: avisar e pedir
        // confirmação no PRIMEIRO sync (depois fica guardado em
        // compat_confirmed e não volta a perguntar). Não se pergunta
        // quando a ação é no celular (à espera do save dele).
        let (compat, note) = self.svc.compatibility_of(gid);
        if compat == profiles::COMPAT_UNKNOWN
            && !self.svc.is_compat_confirmed(gid)
            && !(state == initial::STATE_AWAITING && source.as_deref() == Some("android"))
        {
            self.svc.log(&format!(
                "[ui] compatibilidade do save não verificada ({name}) — a pedir confirmação"
            ));
            self.dialog = Dialog::Confirm(ConfirmDialog {
                title: tr.tr("confirm.compat_title"),
                body: tr.t("confirm.compat_body", &[("name", name), ("note", &note)]),
                confirm_label: tr.tr("dialog.yes"),
                action: ConfirmAction::ConfirmCompatAndSync {
                    game_id: gid.to_string(),
                    name: name.to_string(),
                    enabled,
                    configured,
                    status: status.to_string(),
                },
            });
            return;
        }
        match state.as_str() {
            initial::STATE_PENDING => {
                // Ainda sem escolha: o botão abre o seletor.
                self.open_initial_chooser(gid);
            }
            initial::STATE_AWAITING if source.as_deref() == Some("pc") => {
                // A escolha já foi feita (origem: PC): o botão executa
                // o sync inicial forçado, não reabre o seletor.
                self.svc
                    .log(&format!("[ui] sync inicial (origem: PC) — {name}"));
                self.run_initial_sync(gid, "pc");
            }
            initial::STATE_AWAITING => {
                // A ação é no celular: aqui só se espera por ele.
                self.flash(tr.tr("msg.waiting_phone"));
            }
            _ => {
                if !enabled || !configured {
                    self.flash(tr.tr("msg.no_folder_sync"));
                    return;
                }
                if status == "open" {
                    self.flash(tr.tr("msg.game_open_sync"));
                    return;
                }
                if status == "syncing" {
                    return;
                }
                let svc = Arc::clone(&self.svc);
                let gid = gid.to_string();
                std::thread::spawn(move || {
                    svc.sync_now(Some(&gid));
                });
            }
        }
    }

    /// Textura da capa de um jogo (ou `None` = mostrar a inicial).
    ///
    /// Resolve a URL no catálogo Recompa (quando carregado), usa o
    /// cache em disco e baixa em segundo plano quando falta — a UI
    /// nunca bloqueia: enquanto baixa, o cartão mostra a letra.
    fn cover_texture(
        &mut self,
        ctx: &egui::Context,
        game_id: &str,
        profile: &GameProfile,
    ) -> Option<egui::TextureHandle> {
        let entry = self
            .covers
            .entry(game_id.to_string())
            .or_insert_with(|| CoverEntry {
                url: None,
                texture: None,
                resolved: false,
                downloading: false,
            });
        if let Some(tex) = &entry.texture {
            return Some(tex.clone());
        }
        // 1. Resolver a URL no catálogo (uma só vez por arranque).
        if !entry.resolved {
            match &*self.catalog.lock().unwrap() {
                CatalogState::Loaded(loaded) => {
                    entry.url = covers::cover_url_for_profile(profile, loaded);
                    entry.resolved = true;
                }
                // Catálogo ainda a carregar — a letra fica até lá.
                _ => return None,
            }
        }
        let url = entry.url.clone()?;
        // 2. Cache em disco -> textura.
        let path = covers::cache_path_for_url(&url);
        if path.exists() {
            if let Some(tex) = Self::load_cover_texture(ctx, &path, &url) {
                entry.texture = Some(tex.clone());
                return Some(tex);
            }
            // Ficheiro inválido (ex.: formato que o descodificador
            // não lê): fica a letra; o ficheiro fica em disco para
            // uma versão futura o ler.
            return None;
        }
        // 3. Sem cache: baixar em segundo plano (uma só vez por jogo).
        if !entry.downloading {
            entry.downloading = true;
            std::thread::spawn(move || {
                let _ = covers::download_cover(&url);
            });
        }
        None
    }

    /// Lê o ficheiro de capa em cache, reduz para caber em 144x144 e
    /// cria a textura (ou `None` se o ficheiro for inválido).
    fn load_cover_texture(
        ctx: &egui::Context,
        path: &std::path::Path,
        url: &str,
    ) -> Option<egui::TextureHandle> {
        let bytes = std::fs::read(path).ok()?;
        let img = image::load_from_memory(&bytes).ok()?;
        let thumb = img.thumbnail(144, 144);
        let rgba = thumb.to_rgba8();
        let (w, h) = rgba.dimensions();
        let color =
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        Some(ctx.load_texture(format!("cover:{url}"), color, egui::TextureOptions::LINEAR))
    }

    /// Cartão de um jogo (Principal) — o `item_game_card.xml` do
    /// Android: capa (inicial), nome, último sync, aviso, pílula de
    /// estado, linha de compatibilidade, botão "Sincronizar agora"
    /// 48dp e menu ⋮.
    fn show_game_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        tr: &Translator,
        entry: &ResolvedEntry,
        wifi_blocked: bool,
    ) {
        let gid = entry.game_id().to_string();
        let profile = &entry.profile;
        let state: GameState = self.svc.game_state(&gid).unwrap_or_default();
        let enabled = entry.entry.enabled && profile.enabled;
        let configured = !entry.entry.game_folder.is_empty();
        let mut status = state.status.clone();
        if !enabled {
            status = "disabled".to_string();
        } else if !configured {
            status = "never".to_string();
        }
        let shown_status = Self::effective_status(&status, wifi_blocked);
        let (initial_state, initial_source) = self.svc.initial_status(&gid);
        let awaiting_initial = initial_state != initial::STATE_DONE;
        let (btn_text, btn_enabled) = self.initial_button(
            tr,
            enabled,
            configured,
            &status,
            &initial_state,
            initial_source.as_deref(),
        );
        let (compat_status, compat_note) = self.svc.compatibility_of(&gid);

        let mut card_action: Option<CardAction> = None;
        let mut sync_clicked = false;
        self.card_frame(pal).show(ui, |ui| {
            ui.horizontal(|ui| {
                // Pílula de estado (ponto + texto).
                let (pill_bg, pill_fg) = self.status_colors(pal, shown_status);
                egui::Frame::default()
                    .fill(pill_bg)
                    .corner_radius(egui::CornerRadius::same(255))
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 10,
                        top: 4,
                        bottom: 4,
                    })
                    .show(ui, |ui| {
                        // Ponto desenhado, não glifo: o "●" não existe
                        // na fonte do egui e saía como quadrado vazio.
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(rect.center(), 4.0, pill_fg);
                            ui.label(
                                RichText::new(self.status_text(tr, shown_status))
                                    .size(13.0)
                                    .strong()
                                    .color(pill_fg),
                            );
                        });
                    });
                // Menu "…" (ações secundárias) — o "⋮" não existe na
                // fonte do egui e saía como quadrado vazio; "…" existe
                // (Ubuntu-Light) e rende o mesmo papel.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    ui.menu_button("…", |ui| {
                        if ui.button(tr.tr("card.action_backups")).clicked() {
                            card_action = Some(CardAction::Backups);
                            ui.close();
                        }
                        if ui.button(tr.tr("card.action_edit")).clicked() {
                            card_action = Some(CardAction::Edit);
                            ui.close();
                        }
                        if ui.button(tr.tr("card.action_reset_initial")).clicked() {
                            card_action = Some(CardAction::ResetInitial);
                            ui.close();
                        }
                        let toggle_label = if enabled {
                            tr.tr("card.action_disable")
                        } else {
                            tr.tr("card.action_enable")
                        };
                        if ui.button(toggle_label).clicked() {
                            card_action = Some(CardAction::ToggleEnabled);
                            ui.close();
                        }
                        if ui.button(tr.tr("card.action_remove")).clicked() {
                            card_action = Some(CardAction::Remove);
                            ui.close();
                        }
                    });
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                // Capa 72x72 fixa à esquerda: a imagem do Recompa
                // quando já está em cache (ou a inicial do nome em
                // accent, enquanto baixa ou sem capa). O
                // `allocate_ui` é obrigatório — sem ele o
                // `centered_and_justified` esticava o Frame por toda
                // a largura da linha (a caixa preta larga do print)
                // e espremia o título numa faixa de ~10px, que
                // quebrava uma letra por linha e inchava o cartão.
                let cover = self.cover_texture(ui.ctx(), &gid, profile);
                ui.allocate_ui(egui::vec2(72.0, 72.0), |ui| {
                    if let Some(tex) = cover {
                        let size = tex.size();
                        ui.add(
                            egui::Image::from_texture(egui::load::SizedTexture::new(
                                tex.id(),
                                egui::vec2(size[0] as f32, size[1] as f32),
                            ))
                            .fit_to_exact_size(egui::vec2(72.0, 72.0))
                            .corner_radius(egui::CornerRadius::same(12)),
                        );
                    } else {
                        let initial = profile.name.chars().next().unwrap_or('?').to_string();
                        egui::Frame::default()
                            .fill(pal.bg)
                            .stroke(egui::Stroke::new(1.0_f32, pal.border))
                            .corner_radius(egui::CornerRadius::same(12))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_min_size(egui::vec2(56.0, 56.0));
                                ui.centered_and_justified(|ui| {
                                    ui.label(
                                        RichText::new(initial)
                                            .size(28.0)
                                            .strong()
                                            .color(pal.accent),
                                    );
                                });
                            });
                    }
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    // Título na horizontal, com elipse se for comprido
                    // (e tooltip ao passar o rato) — nunca quebrar
                    // uma letra por linha, como no print.
                    ui.add(
                        egui::Label::new(
                            RichText::new(&profile.name)
                                .size(17.0)
                                .strong()
                                .color(pal.text),
                        )
                        .truncate(),
                    );
                    let last = self.fmt_last_sync(tr, state.last_sync);
                    let direction = self.direction_text(tr, state.direction.as_deref());
                    let sub = if direction.is_empty() || state.last_sync.is_none() {
                        last
                    } else {
                        format!("{last}  ·  {direction}")
                    };
                    ui.label(RichText::new(sub).size(13.0).color(pal.secondary));
                    // Compatibilidade do save PC <-> Android.
                    let (compat_text, compat_color) = match compat_status.as_str() {
                        "compatible" => (tr.tr("compat.ok"), pal.ok),
                        "partial" => (
                            if compat_note.is_empty() {
                                tr.tr("compat.partial_short")
                            } else {
                                tr.t("compat.partial", &[("note", &compat_note)])
                            },
                            pal.warn,
                        ),
                        _ => (tr.tr("compat.unknown"), pal.warn),
                    };
                    ui.label(RichText::new(compat_text).size(12.0).color(compat_color));
                });
            });
            if wifi_blocked {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr.tr("card.wifi_paused"))
                        .size(13.0)
                        .color(pal.warn),
                );
            }
            if compat_status == profiles::COMPAT_UNKNOWN && !compat_note.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(&compat_note).size(12.0).color(pal.warn));
            }
            // Nome do processo ainda por confirmar.
            if !profile.pc_process_names.is_empty() && !state.process_seen {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr.t(
                        "proc.warn",
                        &[("names", &profile.pc_process_names.join(", "))],
                    ))
                    .size(13.0)
                    .color(pal.warn),
                );
            }
            if !state.message.is_empty() {
                ui.add_space(4.0);
                let color = if matches!(status.as_str(), "open" | "pending") {
                    pal.warn
                } else {
                    pal.error
                };
                ui.label(RichText::new(&state.message).size(13.0).color(color));
            }
            if !configured {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr.tr("card.no_folder"))
                        .size(13.0)
                        .color(pal.warn),
                );
            } else {
                ui.add_space(4.0);
                let folder = &entry.entry.game_folder;
                let shown = if folder.chars().count() <= 52 {
                    folder.clone()
                } else {
                    format!(
                        "…{}",
                        folder
                            .chars()
                            .skip(folder.chars().count() - 51)
                            .collect::<String>()
                    )
                };
                ui.label(RichText::new(shown).size(12.0).color(pal.muted));
            }
            if awaiting_initial {
                ui.add_space(4.0);
                let note = if initial_state == initial::STATE_PENDING {
                    tr.tr("card.initial_pending")
                } else if initial_source.as_deref() == Some("pc") {
                    tr.tr("card.initial_pc")
                } else {
                    tr.tr("card.initial_android")
                };
                ui.label(RichText::new(note).size(13.0).color(pal.warn));
            }
            ui.add_space(12.0);
            if self
                .primary_button(ui, pal, &btn_text, btn_enabled)
                .clicked()
            {
                sync_clicked = true;
            }
        });
        if let Some(action) = card_action {
            self.handle_card_action(tr, action, entry);
        }
        if sync_clicked {
            // O `&ResolvedEntry` emprestado acima já saiu do âmbito.
            self.on_sync_button(tr, &gid, &profile.name, enabled, configured, &status);
        }
    }
}

/// Ação do menu ⋮ do cartão.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardAction {
    Backups,
    Edit,
    ResetInitial,
    ToggleEnabled,
    Remove,
}

impl UiApp {
    fn show_home(&mut self, ui: &mut egui::Ui, pal: Palette, tr: &Translator) {
        ui.label(
            RichText::new("Recomp Save Sync")
                .size(22.0)
                .strong()
                .color(pal.text),
        );
        ui.label(
            RichText::new(tr.tr("app.subtitle"))
                .size(14.0)
                .color(pal.secondary),
        );
        ui.add_space(16.0);

        // Banner de atualização (só quando há versão nova).
        let update_available = matches!(
            *self.update_state.lock().unwrap(),
            UpdateState::Available(_)
        );
        if update_available {
            let version = match &*self.update_state.lock().unwrap() {
                UpdateState::Available(info) => info.version.clone(),
                _ => String::new(),
            };
            self.card_frame(pal).show(ui, |ui| {
                ui.label(
                    RichText::new(tr.t("btn.update_available", &[("version", &version)]))
                        .size(15.0)
                        .strong()
                        .color(pal.warn),
                );
            });
            ui.add_space(4.0);
            if self
                .outline_button(ui, pal, &tr.tr("btn.check_updates"))
                .clicked()
            {
                self.dialog = Dialog::Update;
            }
            ui.add_space(12.0);
        }

        // Cartão Ligação (PC + servidor, em vez de PC + Shizuku).
        let cfg = self.svc.config_snapshot();
        self.card_frame(pal).show(ui, |ui| {
            ui.label(
                RichText::new(tr.tr("home.connection_title"))
                    .size(15.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr.t(
                    "conn.server",
                    &[
                        ("ip", &discovery::local_ip()),
                        ("port", &cfg.port.to_string()),
                    ],
                ))
                .size(14.0)
                .color(pal.ok),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(self.phone_line(tr))
                    .size(13.0)
                    .color(pal.secondary),
            );
        });
        ui.add_space(12.0);

        // Cartão sync diário 06:00 (switch + último sync).
        let daily_enabled = cfg.daily_sync_enabled;
        let last_daily = daily::last_daily_sync_of(&cfg);
        let daily_pending = daily::is_daily_pending(&cfg);
        self.card_frame(pal).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr.tr("home.daily_title"))
                        .size(15.0)
                        .strong()
                        .color(pal.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    let mut on = daily_enabled;
                    if ui.checkbox(&mut on, "").changed() {
                        self.svc.set_daily_sync_enabled(on);
                    }
                });
            });
            ui.add_space(4.0);
            let mut text = match last_daily {
                Some(dt) => tr.t(
                    "conn.daily_last",
                    &[("when", &dt.format("%d/%m/%Y %H:%M").to_string())],
                ),
                None => {
                    if daily_enabled {
                        tr.tr("conn.daily_on_never")
                    } else {
                        tr.tr("conn.daily_off")
                    }
                }
            };
            if daily_pending {
                text.push_str(&tr.tr("conn.daily_pending"));
            }
            ui.label(RichText::new(text).size(13.0).color(pal.secondary));
        });
        ui.add_space(16.0);

        // Jogos.
        let entries: Vec<ResolvedEntry> = self.svc.installed_entries();
        let wifi_blocked = !self.svc.wifi_ok();
        if entries.is_empty() && !self.demo {
            ui.label(
                RichText::new(tr.tr("card.no_games_title"))
                    .size(16.0)
                    .strong()
                    .color(pal.text),
            );
            ui.label(
                RichText::new(tr.tr("card.no_games_body"))
                    .size(14.0)
                    .color(pal.secondary),
            );
            ui.add_space(12.0);
            if self
                .primary_button(ui, pal, &tr.tr("btn.add_first_game"), true)
                .clicked()
            {
                self.dialog = Dialog::Game(GameDialog::new_add());
            }
            ui.add_space(12.0);
            if self
                .outline_button(ui, pal, &tr.tr("home.choose_game"))
                .clicked()
            {
                self.open_choose_dialog();
            }
        } else {
            if entries.is_empty() && self.demo {
                // Cartão de exemplo da prévia (dados falsos, marcados).
                ui.label(
                    RichText::new(tr.tr("games.title"))
                        .size(15.0)
                        .strong()
                        .color(pal.text),
                );
                ui.add_space(12.0);
                ui.label(
                    RichText::new("Prévia com dados de exemplo — o cartão real lê o Service.")
                        .size(12.0)
                        .color(pal.secondary),
                );
                ui.add_space(12.0);
            } else {
                ui.label(
                    RichText::new(tr.tr("games.title"))
                        .size(15.0)
                        .strong()
                        .color(pal.text),
                );
                for entry in &entries {
                    ui.add_space(12.0);
                    // Clonar a entrada: o cartão pode abrir diálogos
                    // (que mexem em `self`) ao clicar.
                    let entry = entry.clone();
                    self.show_game_card(ui, pal, tr, &entry, wifi_blocked);
                }
            }
            ui.add_space(16.0);
            if self
                .outline_button(ui, pal, &tr.tr("btn.add_game"))
                .clicked()
            {
                self.dialog = Dialog::Game(GameDialog::new_add());
            }
            ui.add_space(8.0);
            if self
                .outline_button(ui, pal, &tr.tr("home.choose_game"))
                .clicked()
            {
                self.open_choose_dialog();
            }
        }
        self.show_support(ui, pal, tr);
    }

    fn show_connection(&mut self, ui: &mut egui::Ui, pal: Palette, tr: &Translator) {
        let cfg = self.svc.config_snapshot();
        ui.label(
            RichText::new(tr.tr("home.connection_title"))
                .size(22.0)
                .strong()
                .color(pal.text),
        );
        ui.add_space(16.0);
        // Servidor.
        self.card_frame(pal).show(ui, |ui| {
            ui.label(
                RichText::new(tr.t(
                    "conn.server",
                    &[
                        ("ip", &discovery::local_ip()),
                        ("port", &cfg.port.to_string()),
                    ],
                ))
                .size(15.0)
                .strong()
                .color(pal.ok),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Token: {}", cfg.token))
                        .size(13.0)
                        .color(pal.secondary),
                );
                if ui.small_button(tr.tr("conn.copy_token")).clicked() {
                    ui.ctx().copy_text(cfg.token.clone());
                    self.flash(tr.tr("msg.token_copied"));
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new(self.phone_line(tr))
                    .size(13.0)
                    .color(pal.secondary),
            );
        });
        ui.add_space(12.0);
        // Wi-Fi permitida.
        let (wifi_text, wifi_tone) = self.wifi_label(tr);
        let wifi_color = match wifi_tone {
            "ok" => pal.ok,
            "warn" => pal.warn,
            _ => pal.secondary,
        };
        self.card_frame(pal).show(ui, |ui| {
            ui.label(
                RichText::new(tr.tr("wifi.title"))
                    .size(15.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(wifi_text).size(13.0).color(wifi_color));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.small_button(tr.tr("btn.wifi_only_here")).clicked() {
                    self.wifi_only_here(tr);
                }
                if ui.small_button(tr.tr("btn.wifi_any")).clicked() {
                    self.svc.set_allowed_wifis(Vec::new());
                    self.flash(tr.tr("msg.wifi_any"));
                }
                if ui.small_button(tr.tr("btn.wifi_edit")).clicked() {
                    let current = self.svc.current_ssid_cached(Duration::from_secs(60));
                    let text = wifi::normalize_allowed_wifis(&cfg.allowed_wifis).join(", ");
                    self.dialog = Dialog::Wifi { text, current };
                }
            });
        });
        self.show_support(ui, pal, tr);
    }

    /// "Só nesta Wi-Fi": guarda o SSID atual como único permitido.
    fn wifi_only_here(&mut self, tr: &Translator) {
        let Some(ssid) = self.svc.current_ssid_cached(Duration::from_secs(60)) else {
            self.flash(tr.tr("msg.wifi_read_fail"));
            self.svc.log("[wifi] não consegui ler o SSID atual");
            return;
        };
        self.svc.set_allowed_wifis(vec![ssid.clone()]);
        self.flash(tr.t("msg.wifi_only_here", &[("ssid", &ssid)]));
    }

    fn show_settings(&mut self, ui: &mut egui::Ui, pal: Palette, tr: &Translator) {
        let cfg = self.svc.config_snapshot();
        ui.label(
            RichText::new(tr.tr("settings.title"))
                .size(22.0)
                .strong()
                .color(pal.text),
        );
        ui.add_space(16.0);
        self.card_frame(pal).show(ui, |ui| {
            // Idioma — ligado ao Service (PT/EN/ES).
            ui.label(
                RichText::new(tr.tr("settings.language"))
                    .size(15.0)
                    .strong()
                    .color(pal.text),
            );
            let mut lang = cfg.language.clone();
            let current_name = available_languages()
                .iter()
                .find(|(c, _)| *c == lang.as_str())
                .map(|(_, n)| *n)
                .unwrap_or("Automático");
            egui::ComboBox::from_label("")
                .selected_text(current_name)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut lang,
                        "auto".to_string(),
                        tr.tr("settings.language_auto"),
                    );
                    for (code, name) in available_languages() {
                        ui.selectable_value(&mut lang, code.to_string(), name);
                    }
                });
            if lang != cfg.language {
                self.svc.set_language(Some(&lang));
            }
            ui.add_space(16.0);
            // Tema.
            ui.label(
                RichText::new(tr.tr("settings.theme"))
                    .size(15.0)
                    .strong()
                    .color(pal.text),
            );
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(cfg.theme == "dark", tr.tr("settings.theme_dark"))
                    .clicked()
                {
                    self.svc.set_theme("dark");
                }
                if ui
                    .selectable_label(cfg.theme == "light", tr.tr("settings.theme_light"))
                    .clicked()
                {
                    self.svc.set_theme("light");
                }
            });
            ui.add_space(16.0);
            // Arranque com o Windows.
            if self.autostart.is_none() {
                self.autostart = Some(autostart::get_autostart());
            }
            let mut auto = self.autostart.unwrap_or(false);
            if ui
                .checkbox(&mut auto, tr.tr("settings.autostart"))
                .changed()
            {
                let exe = std::env::current_exe()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let command = format!("\"{exe}\" --tray");
                if autostart::set_autostart(auto, &command) {
                    self.autostart = Some(auto);
                } else {
                    self.flash(tr.tr("msg.autostart_failed"));
                    self.autostart = Some(autostart::get_autostart());
                }
            }
            // Iniciar minimizado.
            let mut minimized = cfg.start_minimized;
            if ui
                .checkbox(&mut minimized, tr.tr("settings.start_minimized"))
                .changed()
            {
                self.svc.set_start_minimized(minimized);
                self.flash(tr.tr("msg.settings_saved"));
            }
            // Sync diário às 06:00.
            let mut daily_on = cfg.daily_sync_enabled;
            if ui
                .checkbox(&mut daily_on, tr.tr("settings.daily"))
                .changed()
            {
                self.svc.set_daily_sync_enabled(daily_on);
            }
        });
        ui.add_space(12.0);
        // Atualização.
        self.card_frame(pal).show(ui, |ui| {
            ui.label(
                RichText::new(tr.tr("update.title"))
                    .size(15.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr.t("update.current", &[("version", recomp_sync::VERSION)]))
                    .size(13.0)
                    .color(pal.secondary),
            );
            ui.add_space(8.0);
            let checking = matches!(*self.update_state.lock().unwrap(), UpdateState::Checking);
            let label = if checking {
                tr.tr("update.checking")
            } else {
                tr.tr("btn.check_updates")
            };
            if ui
                .add_enabled(!checking, egui::Button::new(label))
                .clicked()
            {
                self.start_update_check(true);
            }
            if let UpdateState::Available(info) = &*self.update_state.lock().unwrap() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr.t("update.available", &[("version", &info.version)]))
                        .size(13.0)
                        .color(pal.warn),
                );
            }
        });
        self.show_support(ui, pal, tr);
    }

    fn show_log(&mut self, ui: &mut egui::Ui, pal: Palette, tr: &Translator) {
        ui.label(
            RichText::new(tr.tr("log.title"))
                .size(22.0)
                .strong()
                .color(pal.text),
        );
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            if ui.button(tr.tr("btn.export_backup")).clicked() {
                let svc = Arc::clone(&self.svc);
                let slot = Arc::clone(&self.export_result);
                std::thread::spawn(move || {
                    let r = svc.export_backup();
                    *slot.lock().unwrap() = Some(r);
                });
            }
            if ui.button(tr.tr("log.copy")).clicked() {
                let lines = self.svc.log_lines();
                ui.ctx().copy_text(lines.join("\n"));
                self.flash(tr.tr("msg.log_copied"));
            }
        });
        ui.add_space(12.0);
        let lines = self.svc.log_lines();
        let text = if lines.is_empty() {
            "(sem registros ainda)".to_string()
        } else {
            lines.join("\n")
        };
        self.card_frame(pal).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| {
                    ui.label(RichText::new(text).size(13.0).monospace().color(pal.text));
                });
        });
        self.show_support(ui, pal, tr);
    }

    /// Verificação de atualização numa thread (nunca bloqueia a UI).
    /// Manual: abre sempre o diálogo com o resultado; automática (ao
    /// arrancar): só muda o estado — o banner da Início aparece quando
    /// há versão nova.
    fn start_update_check(&mut self, manual: bool) {
        if matches!(*self.update_state.lock().unwrap(), UpdateState::Checking) {
            return;
        }
        *self.update_state.lock().unwrap() = UpdateState::Checking;
        if manual {
            self.flash(self.tr().tr("update.checking"));
            self.dialog = Dialog::Update;
        }
        let slot = Arc::clone(&self.update_state);
        std::thread::spawn(move || {
            let result = updater::check_for_update(recomp_sync::VERSION, Duration::from_secs(15));
            let next = match result {
                Ok(Some(info)) => UpdateState::Available(info),
                Ok(None) => UpdateState::UpToDate,
                Err(e) => UpdateState::Failed(e.to_string()),
            };
            *slot.lock().unwrap() = next;
        });
    }

    /// Arranca o carregamento do catálogo Recompa em segundo plano
    /// (uma só vez) — as capas dos cartões precisam dele; o
    /// "Escolher jogo" usa o mesmo estado.
    fn ensure_catalog_loading(&mut self) {
        if !matches!(*self.catalog.lock().unwrap(), CatalogState::Idle) {
            return;
        }
        *self.catalog.lock().unwrap() = CatalogState::Loading;
        let slot = Arc::clone(&self.catalog);
        std::thread::spawn(move || {
            let loaded = recompa::load(&paths::data_dir().join("catalog"), false);
            *slot.lock().unwrap() = CatalogState::Loaded(loaded);
        });
    }

    /// Abre o "Escolher jogo" e arranca o carregamento do catálogo
    /// (thread em segundo plano — o `index.json` tem ~9 MB).
    fn open_choose_dialog(&mut self) {
        self.ensure_catalog_loading();
        self.dialog = Dialog::Choose(ChooseDialog {
            search: String::new(),
            shown: CATALOG_PAGE,
            catalog: Arc::clone(&self.catalog),
            filtered: Vec::new(),
            filtered_key: None,
        });
    }
}

impl UiApp {
    /// Mostra o diálogo aberto (`None` = nenhum). Devolve `true` se o
    /// diálogo continua aberto. O diálogo é retirado de `self.dialog`
    /// antes de desenhar (para poder abrir outro diálogo a partir
    /// dele, ex.: confirmação -> seletor de sync inicial) e reposto
    /// no fim, se ainda estiver aberto e nenhum outro o substituiu.
    fn show_dialogs(&mut self, ctx: &egui::Context, pal: Palette, tr: &Translator) {
        let mut dialog = std::mem::replace(&mut self.dialog, Dialog::None);
        if matches!(dialog, Dialog::None) {
            return;
        }
        let keep_open = self.render_dialog(ctx, pal, tr, &mut dialog);
        if keep_open && matches!(self.dialog, Dialog::None) {
            self.dialog = dialog;
        }
    }

    /// Desenha um diálogo. Devolve `false` quando foi fechado.
    fn render_dialog(
        &mut self,
        ctx: &egui::Context,
        pal: Palette,
        tr: &Translator,
        dialog: &mut Dialog,
    ) -> bool {
        match dialog {
            Dialog::None => false,
            Dialog::Game(dlg) => self.render_game_dialog(ctx, pal, tr, dlg),
            Dialog::Initial { game_id } => {
                let game_id = game_id.clone();
                self.render_initial_dialog(ctx, pal, tr, &game_id)
            }
            Dialog::Backups {
                game_id,
                items,
                selected,
                restoring,
                restore_result,
            } => {
                let game_id = game_id.clone();
                // Tirar os dados para desenhar sem o empréstimo do
                // `dialog` bloquear `&mut self`.
                let mut items = std::mem::take(items);
                let mut selected = *selected;
                let mut restoring = *restoring;
                let restore_result = Arc::clone(restore_result);
                let keep = self.render_backups_dialog(
                    ctx,
                    pal,
                    tr,
                    &game_id,
                    &mut items,
                    &mut selected,
                    &mut restoring,
                    &restore_result,
                );
                // Repor o estado (o diálogo pode ter sido substituído
                // por uma confirmação — nesse caso `self.dialog` já
                // não é `None` e quem chama não repõe este).
                if keep && matches!(self.dialog, Dialog::None) {
                    *dialog = Dialog::Backups {
                        game_id,
                        items,
                        selected,
                        restoring,
                        restore_result,
                    };
                }
                keep
            }
            Dialog::Wifi { text, current } => {
                let mut text = std::mem::take(text);
                let current = current.clone();
                let keep = self.render_wifi_dialog(ctx, pal, tr, &mut text, &current);
                if keep && matches!(self.dialog, Dialog::None) {
                    *dialog = Dialog::Wifi { text, current };
                }
                keep
            }
            Dialog::Choose(choose) => self.render_choose_dialog(ctx, pal, tr, choose),
            Dialog::Update => self.render_update_dialog(ctx, pal, tr),
            Dialog::Confirm(orig) => {
                // Tirar os dados para desenhar sem o empréstimo do
                // `dialog` bloquear `&mut self` — e repor no fim, senão
                // no frame seguinte o diálogo aparecia em branco.
                let mut confirm = ConfirmDialog {
                    title: std::mem::take(&mut orig.title),
                    body: std::mem::take(&mut orig.body),
                    confirm_label: std::mem::take(&mut orig.confirm_label),
                    action: orig.action.clone(),
                };
                let keep = self.render_confirm_dialog(ctx, pal, tr, &mut confirm);
                if keep && matches!(self.dialog, Dialog::None) {
                    *orig = confirm;
                }
                keep
            }
        }
    }

    fn render_game_dialog(
        &mut self,
        ctx: &egui::Context,
        pal: Palette,
        tr: &Translator,
        dlg: &mut GameDialog,
    ) -> bool {
        let title = if dlg.editing.is_some() {
            tr.tr("game.edit_title")
        } else {
            tr.tr("game.add_title")
        };
        let mut win_open = true;
        let mut close = false;
        let mut save = false;
        egui::Window::new(title)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_size(egui::vec2(520.0, 620.0))
            .open(&mut win_open)
            .collapsible(false)
            .resizable(true)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(
                        RichText::new(tr.tr("game.section_game"))
                            .size(15.0)
                            .strong()
                            .color(pal.text),
                    );
                    field(ui, tr.tr("game.name"), &mut dlg.name);
                    field(ui, tr.tr("game.id"), &mut dlg.game_id);
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(tr.tr("game.section_pc"))
                            .size(15.0)
                            .strong()
                            .color(pal.text),
                    );
                    field(ui, tr.tr("game.folder"), &mut dlg.game_folder);
                    if ui.button(tr.tr("game.choose_folder")).clicked() {
                        if let Some(dir) = rfd::FileDialog::new()
                            .set_title(tr.tr("game.choose_folder"))
                            .pick_folder()
                        {
                            dlg.game_folder = dir.to_string_lossy().into_owned();
                        }
                    }
                    field(ui, tr.tr("game.pc_save_rel"), &mut dlg.pc_save_rel);
                    field(
                        ui,
                        tr.tr("game.pc_process_names"),
                        &mut dlg.pc_process_names,
                    );
                    ui.label(
                        RichText::new(tr.tr("game.pc_process_hint"))
                            .size(12.0)
                            .color(pal.secondary),
                    );
                    field(ui, tr.tr("game.include"), &mut dlg.include);
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(tr.tr("game.section_android"))
                            .size(15.0)
                            .strong()
                            .color(pal.text),
                    );
                    field(
                        ui,
                        tr.tr("game.android_save_path"),
                        &mut dlg.android_save_path,
                    );
                    field(ui, tr.tr("game.android_package"), &mut dlg.android_package);
                });
                ui.add_space(8.0);
                if !dlg.error.is_empty() {
                    ui.label(RichText::new(&dlg.error).size(13.0).color(pal.error));
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    if ui.button(tr.tr("game.cancel")).clicked() {
                        close = true;
                    }
                    if self
                        .primary_button(ui, pal, &tr.tr("game.save"), true)
                        .clicked()
                    {
                        save = true;
                    }
                });
            });
        let open = win_open && !close;
        if save {
            // Validação (a do Python): nome e pasta obrigatórios —
            // sem pasta o jogo fica invisível na Início e o diálogo
            // parecia fechar sem fazer nada.
            if dlg.name.trim().is_empty() {
                dlg.error = tr.tr("game.name_required");
                return true;
            }
            if dlg.game_folder.trim().is_empty() {
                dlg.error = tr.tr("game.folder_required");
                return true;
            }
            let profile = dlg.to_profile();
            let folder = dlg.game_folder.trim().to_string();
            let name = profile.name.clone();
            let svc = Arc::clone(&self.svc);
            std::thread::spawn(move || {
                svc.save_game_profile(profile, &folder);
            });
            self.flash(tr.t("msg.game_saved", &[("name", &name)]));
            return false;
        }
        open
    }

    fn render_initial_dialog(
        &mut self,
        ctx: &egui::Context,
        pal: Palette,
        tr: &Translator,
        game_id: &str,
    ) -> bool {
        let name = self
            .svc
            .game_entries()
            .into_iter()
            .find(|e| e.game_id() == game_id)
            .map(|e| e.profile.name)
            .unwrap_or_else(|| game_id.to_string());
        let mut win_open = true;
        let mut close = false;
        let mut choice: Option<String> = None;
        egui::Window::new(tr.t("initial.title", &[("name", &name)]))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_size(egui::vec2(480.0, 470.0))
            .open(&mut win_open)
            .collapsible(false)
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(tr.tr("initial.heading"))
                        .size(16.0)
                        .strong()
                        .color(pal.text),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(tr.tr("initial.body"))
                        .size(14.0)
                        .color(pal.text),
                );
                ui.add_space(16.0);
                if self
                    .primary_button(ui, pal, &tr.tr("initial.from_pc"), true)
                    .clicked()
                {
                    choice = Some("pc".to_string());
                }
                ui.add_space(8.0);
                if self
                    .primary_button(ui, pal, &tr.tr("initial.from_android"), true)
                    .clicked()
                {
                    choice = Some("android".to_string());
                }
                ui.add_space(8.0);
                if ui.button(tr.tr("initial.cancel")).clicked() {
                    close = true;
                }
                ui.add_space(14.0);
                ui.label(
                    RichText::new(tr.tr("initial.footer"))
                        .size(12.0)
                        .color(pal.secondary),
                );
            });
        let open = win_open && !close;
        if let Some(source) = choice {
            self.svc.log(&format!(
                "[ui] sync inicial ({name}): origem escolhida — {source}"
            ));
            self.run_initial_sync(game_id, &source);
            return false;
        }
        open
    }

    #[allow(clippy::too_many_arguments)]
    fn render_backups_dialog(
        &mut self,
        ctx: &egui::Context,
        pal: Palette,
        tr: &Translator,
        game_id: &str,
        items: &mut Vec<BackupInfo>,
        selected: &mut Option<usize>,
        restoring: &mut bool,
        restore_result: &RestoreResultSlot,
    ) -> bool {
        // Resultado do restauro a correr numa thread.
        if let Some(result) = restore_result.lock().unwrap().take() {
            *restoring = false;
            match result {
                Ok(restored) => {
                    self.flash(tr.t(
                        "confirm.restored_body",
                        &[("count", &restored.len().to_string())],
                    ));
                    self.svc.log(&format!(
                        "[backup] restaurado ({game_id}): {} arquivo(s)",
                        restored.len()
                    ));
                    *items = self.svc.list_backups(game_id);
                    *selected = None;
                }
                Err(e) => {
                    self.flash(tr.tr("backups.restore_failed"));
                    self.svc
                        .log(&format!("[backup] ERRO ao restaurar ({game_id}): {e}"));
                }
            }
        }
        let name = self
            .svc
            .game_entries()
            .into_iter()
            .find(|e| e.game_id() == game_id)
            .map(|e| e.profile.name)
            .unwrap_or_else(|| game_id.to_string());
        let mut open = true;
        let mut restore_clicked = false;
        egui::Window::new(tr.t("backups.title", &[("name", &name)]))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_size(egui::vec2(520.0, 420.0))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(tr.tr("backups.intro"))
                        .size(13.0)
                        .color(pal.secondary),
                );
                ui.add_space(8.0);
                if items.is_empty() {
                    ui.label(
                        RichText::new(tr.tr("backups.empty"))
                            .size(14.0)
                            .color(pal.text),
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            for (i, it) in items.iter().enumerate() {
                                let when = match it.date {
                                    Some(d) => d.format("%d/%m/%Y %H:%M").to_string(),
                                    None => it.stamp.clone(),
                                };
                                let label = format!(
                                    "{when}  ·  {} arquivo(s)  ·  {}",
                                    it.files,
                                    fmt_size(it.size)
                                );
                                if ui.selectable_label(*selected == Some(i), label).clicked() {
                                    *selected = Some(i);
                                }
                            }
                        });
                }
                ui.add_space(12.0);
                let can_restore = selected.is_some() && !*restoring;
                if self
                    .primary_button(ui, pal, &tr.tr("backups.restore"), can_restore)
                    .clicked()
                {
                    restore_clicked = true;
                }
            });
        if restore_clicked {
            if let Some(i) = *selected {
                if let Some(it) = items.get(i).cloned() {
                    let when = match it.date {
                        Some(d) => d.format("%d/%m/%Y %H:%M").to_string(),
                        None => it.stamp.clone(),
                    };
                    // A confirmação é um diálogo à parte (o restauro
                    // pergunta sempre, como o Python).
                    self.dialog = Dialog::Confirm(ConfirmDialog {
                        title: tr.tr("backups.restore_title"),
                        body: tr.t("confirm.restore_body", &[("when", &when)]),
                        confirm_label: tr.tr("dialog.yes"),
                        action: ConfirmAction::RestoreBackup {
                            game_id: game_id.to_string(),
                            stamp: it.stamp.clone(),
                            when,
                        },
                    });
                    return false;
                }
            }
        }
        open
    }

    fn render_wifi_dialog(
        &mut self,
        ctx: &egui::Context,
        pal: Palette,
        tr: &Translator,
        text: &mut String,
        current: &Option<String>,
    ) -> bool {
        let mut win_open = true;
        let mut close = false;
        let mut save = false;
        let mut use_current = false;
        egui::Window::new(tr.tr("wifi.title"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_size(egui::vec2(480.0, 360.0))
            .open(&mut win_open)
            .collapsible(false)
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(tr.tr("wifi.heading"))
                        .size(16.0)
                        .strong()
                        .color(pal.text),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(tr.tr("wifi.body"))
                        .size(13.0)
                        .color(pal.secondary),
                );
                ui.add_space(8.0);
                match current {
                    Some(ssid) => {
                        ui.label(
                            RichText::new(tr.t("wifi.current", &[("ssid", ssid)]))
                                .size(13.0)
                                .color(pal.text),
                        );
                    }
                    None => {
                        ui.label(
                            RichText::new(tr.tr("wifi.current_unknown"))
                                .size(13.0)
                                .color(pal.text),
                        );
                    }
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new(tr.tr("wifi.entry_label"))
                        .size(13.0)
                        .color(pal.text),
                );
                ui.text_edit_singleline(text);
                ui.add_space(8.0);
                if ui.button(tr.tr("wifi.use_current")).clicked() {
                    use_current = true;
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button(tr.tr("wifi.cancel")).clicked() {
                        close = true;
                    }
                    if self
                        .primary_button(ui, pal, &tr.tr("wifi.save"), true)
                        .clicked()
                    {
                        save = true;
                    }
                });
            });
        let open = win_open && !close;
        if use_current {
            if let Some(ssid) = current {
                *text = ssid.clone();
            }
            return true;
        }
        if save {
            let allowed = wifi::normalize_allowed_wifis(
                &text
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .collect::<Vec<_>>(),
            );
            let allowed = self.svc.set_allowed_wifis(allowed.clone());
            self.svc.log(&format!(
                "[wifi] redes permitidas guardadas: {}",
                if allowed.is_empty() {
                    "qualquer rede".to_string()
                } else {
                    allowed.join(", ")
                }
            ));
            if allowed.is_empty() {
                self.flash(tr.tr("msg.wifi_any"));
            } else if allowed.len() == 1 {
                self.flash(tr.t("msg.wifi_only_here", &[("ssid", &allowed[0])]));
            } else {
                self.flash(tr.tr("msg.settings_saved"));
            }
            return false;
        }
        open
    }
}

/// Campo de texto com rótulo (o `add_row` do Python).
fn field(ui: &mut egui::Ui, label: String, value: &mut String) {
    ui.label(RichText::new(label).size(13.0));
    ui.text_edit_singleline(value);
    ui.add_space(4.0);
}

impl UiApp {
    fn render_choose_dialog(
        &mut self,
        ctx: &egui::Context,
        pal: Palette,
        tr: &Translator,
        choose: &mut ChooseDialog,
    ) -> bool {
        let mut open = true;
        let mut refresh = false;
        let mut chosen: Option<recompa::Port> = None;
        let mut edit_existing: Option<ResolvedEntry> = None;
        egui::Window::new(tr.tr("choose.title"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_size(egui::vec2(620.0, 560.0))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr.tr("choose.search")).size(13.0));
                    ui.text_edit_singleline(&mut choose.search);
                    if ui.button(tr.tr("choose.refresh")).clicked() {
                        refresh = true;
                    }
                });
                ui.add_space(8.0);
                match &*choose.catalog.lock().unwrap() {
                    CatalogState::Idle | CatalogState::Loading => {
                        ui.label(
                            RichText::new(tr.tr("choose.loading"))
                                .size(14.0)
                                .color(pal.secondary),
                        );
                    }
                    CatalogState::Loaded(loaded) => {
                        let source = match loaded.source {
                            recompa::Source::Network => tr.tr("choose.source_network"),
                            recompa::Source::Cache => tr.tr("choose.source_cache"),
                            recompa::Source::Embedded => tr.tr("choose.source_embedded"),
                        };
                        let source = match &loaded.generated_at {
                            Some(when) => format!("{source} · {when}"),
                            None => source,
                        };
                        ui.label(RichText::new(source).size(12.0).color(pal.secondary));
                        ui.label(
                            RichText::new(tr.t(
                                "choose.count",
                                &[("count", &loaded.ports.len().to_string())],
                            ))
                            .size(12.0)
                            .color(pal.secondary),
                        );
                        ui.add_space(8.0);
                        // Busca (nome, jogo, id, pacote) sobre o texto
                        // pronto de cada port, com o resultado guardado
                        // entre quadros: so refiltra quando a busca ou
                        // o catalogo muda.
                        let query = choose.search.trim().to_lowercase();
                        if choose.filtered_key.as_ref() != Some(&(loaded.generation, query.clone()))
                        {
                            choose.filtered = loaded
                                .ports
                                .iter()
                                .enumerate()
                                .filter(|(_, p)| query.is_empty() || p.search_text.contains(&query))
                                .map(|(i, _)| i)
                                .collect();
                            choose.filtered_key = Some((loaded.generation, query));
                        }
                        if choose.filtered.is_empty() {
                            ui.label(
                                RichText::new(if loaded.ports.is_empty() {
                                    tr.tr("choose.empty")
                                } else {
                                    tr.tr("choose.no_match")
                                })
                                .size(14.0)
                                .color(pal.text),
                            );
                        } else {
                            let shown = choose.shown.min(choose.filtered.len());
                            // Jogos ja configurados, resolvidos uma vez
                            // por quadro em vez de uma consulta ao
                            // servico por port desenhado.
                            let entries = self.svc.game_entries();
                            egui::ScrollArea::vertical()
                                .max_height(380.0)
                                .show(ui, |ui| {
                                    for &index in &choose.filtered[..shown] {
                                        let port = &loaded.ports[index];
                                        self.card_frame(pal).show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.label(
                                                        RichText::new(&port.name)
                                                            .size(15.0)
                                                            .strong()
                                                            .color(pal.text),
                                                    );
                                                    ui.label(
                                                        RichText::new(&port.game)
                                                            .size(12.0)
                                                            .color(pal.secondary),
                                                    );
                                                    let (pill, pill_fg) = if port.verified {
                                                        (tr.tr("recomps.verified"), pal.ok)
                                                    } else {
                                                        (tr.tr("recomps.pending"), pal.warn)
                                                    };
                                                    ui.label(
                                                        RichText::new(pill)
                                                            .size(12.0)
                                                            .color(pill_fg),
                                                    );
                                                });
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::TOP),
                                                    |ui| {
                                                        // Já configurado? Abre a edição.
                                                        let existing = entries
                                                            .iter()
                                                            .find(|e| {
                                                                port.local_game_id.as_deref()
                                                                    == Some(e.game_id())
                                                                    || port
                                                                        .android_package
                                                                        .as_deref()
                                                                        .map(|pkg| {
                                                                            !pkg.is_empty()
                                                                                && e.profile
                                                                                    .android_package
                                                                                    == pkg
                                                                        })
                                                                        .unwrap_or(false)
                                                            })
                                                            .cloned();
                                                        if existing.is_some() {
                                                            if ui
                                                                .small_button(
                                                                    tr.tr("choose.already_added"),
                                                                )
                                                                .clicked()
                                                            {
                                                                edit_existing = existing;
                                                            }
                                                        } else if ui
                                                            .small_button(tr.tr("choose.use_game"))
                                                            .clicked()
                                                        {
                                                            chosen = Some((*port).clone());
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                        ui.add_space(8.0);
                                    }
                                });
                            if choose.filtered.len() > choose.shown {
                                ui.add_space(8.0);
                                let remaining = choose.filtered.len() - choose.shown;
                                if ui
                                    .button(tr.t(
                                        "choose.show_more",
                                        &[("remaining", &remaining.to_string())],
                                    ))
                                    .clicked()
                                {
                                    choose.shown += CATALOG_PAGE;
                                }
                            }
                        }
                    }
                }
            });
        if refresh {
            // Forçar a atualização: ignora a idade do cache.
            *choose.catalog.lock().unwrap() = CatalogState::Loading;
            let slot = Arc::clone(&choose.catalog);
            std::thread::spawn(move || {
                let loaded = recompa::load(&paths::data_dir().join("catalog"), true);
                *slot.lock().unwrap() = CatalogState::Loaded(loaded);
            });
            return true;
        }
        if let Some(entry) = edit_existing {
            self.dialog = Dialog::Game(GameDialog::edit(&entry));
            return false;
        }
        if let Some(port) = chosen {
            if port.verified {
                self.dialog = Dialog::Game(GameDialog::from_port(&port, &self.svc));
                return false;
            }
            // Não verificado: avisar que os caminhos precisam de ser
            // confirmados antes de sincronizar (o `onPortChosen` do
            // Android).
            self.svc.log(&format!(
                "[ui] {}: compatibilidade do save não verificada — a pedir confirmação antes de adicionar.",
                port.name
            ));
            self.dialog = Dialog::Confirm(ConfirmDialog {
                title: tr.tr("choose.unverified_title"),
                body: tr.t("choose.unverified_body", &[("name", &port.name)]),
                confirm_label: tr.tr("choose.unverified_confirm"),
                action: ConfirmAction::AddUnverifiedPort { port },
            });
            return false;
        }
        open
    }

    fn render_update_dialog(&mut self, ctx: &egui::Context, pal: Palette, tr: &Translator) -> bool {
        let mut win_open = true;
        let mut close = false;
        let mut download_clicked = false;
        let state = self.update_state.lock().unwrap();
        let (info, error, checking) = match &*state {
            UpdateState::Available(info) => (Some(info.clone()), None, false),
            UpdateState::Failed(e) => (None, Some(e.clone()), false),
            UpdateState::Checking => (None, None, true),
            _ => (None, None, false),
        };
        drop(state);
        egui::Window::new(tr.tr("update.title"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_size(egui::vec2(520.0, 480.0))
            .open(&mut win_open)
            .collapsible(false)
            .resizable(true)
            .show(ctx, |ui| {
                if checking {
                    ui.label(
                        RichText::new(tr.tr("update.checking"))
                            .size(14.0)
                            .color(pal.text),
                    );
                } else if let Some(err) = &error {
                    ui.label(
                        RichText::new(tr.t("update.failed", &[("error", err)]))
                            .size(14.0)
                            .color(pal.error),
                    );
                } else if let Some(info) = &info {
                    ui.label(
                        RichText::new(tr.t("update.available", &[("version", &info.version)]))
                            .size(16.0)
                            .strong()
                            .color(pal.text),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr.t("update.current", &[("version", recomp_sync::VERSION)]))
                            .size(13.0)
                            .color(pal.secondary),
                    );
                    if !info.notes.is_empty() {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(tr.tr("update.notes"))
                                .size(13.0)
                                .strong()
                                .color(pal.text),
                        );
                        let notes: String = info.notes.chars().take(2000).collect();
                        egui::ScrollArea::vertical()
                            .max_height(220.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new(notes).size(13.0).color(pal.text));
                            });
                    }
                } else {
                    ui.label(
                        RichText::new(
                            tr.t("update.up_to_date", &[("version", recomp_sync::VERSION)]),
                        )
                        .size(14.0)
                        .color(pal.text),
                    );
                }
                // Estado do download.
                let dl = self.download_state.lock().unwrap();
                match &*dl {
                    DownloadState::Downloading => {
                        ui.add_space(10.0);
                        if let Some(info) = &info {
                            ui.label(
                                RichText::new(
                                    tr.t("update.downloading", &[("name", &info.asset_name)]),
                                )
                                .size(13.0)
                                .color(pal.secondary),
                            );
                        }
                    }
                    DownloadState::Done(path) => {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(tr.tr("update.installer_open"))
                                .size(13.0)
                                .color(pal.ok),
                        );
                        let _ = path;
                    }
                    DownloadState::Failed(e) => {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(tr.t("update.failed", &[("error", e)]))
                                .size(13.0)
                                .color(pal.error),
                        );
                    }
                    DownloadState::Idle => {}
                }
                drop(dl);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.button(tr.tr("update.later")).clicked() {
                        close = true;
                    }
                    if info.is_some() {
                        let downloading = matches!(
                            *self.download_state.lock().unwrap(),
                            DownloadState::Downloading
                        );
                        if self
                            .primary_button(
                                ui,
                                pal,
                                &tr.tr("update.download_install"),
                                !downloading,
                            )
                            .clicked()
                        {
                            download_clicked = true;
                        }
                    }
                });
            });
        let open = win_open && !close;
        if download_clicked {
            if let Some(info) = info {
                *self.download_state.lock().unwrap() = DownloadState::Downloading;
                let slot = Arc::clone(&self.download_state);
                let svc_log = Arc::clone(&self.svc);
                std::thread::spawn(move || {
                    let result = updater::download_update(
                        &info.download_url,
                        None,
                        Some(&info.asset_name),
                        None,
                        Duration::from_secs(600),
                    );
                    let next = match result {
                        Ok(path) => {
                            svc_log
                                .log(&format!("[update] instalador baixado: {}", path.display()));
                            if updater::launch_installer(&path) {
                                svc_log.log("[update] instalador aberto — a aguardar a confirmação do utilizador");
                                DownloadState::Done(path)
                            } else {
                                DownloadState::Failed(path.to_string_lossy().into_owned())
                            }
                        }
                        Err(e) => DownloadState::Failed(e.to_string()),
                    };
                    *slot.lock().unwrap() = next;
                });
            }
        }
        open
    }

    fn render_confirm_dialog(
        &mut self,
        ctx: &egui::Context,
        pal: Palette,
        tr: &Translator,
        confirm: &mut ConfirmDialog,
    ) -> bool {
        let mut win_open = true;
        let mut close = false;
        let mut confirmed = false;
        egui::Window::new(confirm.title.clone())
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_size(egui::vec2(460.0, 240.0))
            .open(&mut win_open)
            .collapsible(false)
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(RichText::new(&confirm.body).size(14.0).color(pal.text));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if ui.button(tr.tr("game.cancel")).clicked() {
                        close = true;
                    }
                    if self
                        .primary_button(ui, pal, &confirm.confirm_label, true)
                        .clicked()
                    {
                        confirmed = true;
                    }
                });
            });
        let open = win_open && !close;
        if confirmed {
            self.run_confirm_action(tr, confirm);
            return false;
        }
        if !open {
            // Cancelado (ou X): se era um restauro, volta ao diálogo
            // de backups (o Python deixa a janela de backups aberta
            // atrás da confirmação).
            if let ConfirmAction::RestoreBackup { game_id, .. } = &confirm.action {
                self.dialog = Dialog::Backups {
                    game_id: game_id.clone(),
                    items: self.svc.list_backups(game_id),
                    selected: None,
                    restoring: false,
                    restore_result: Arc::new(Mutex::new(None)),
                };
            }
        }
        open
    }

    /// Executa a ação confirmada (os `askyesno` do Python).
    fn run_confirm_action(&mut self, tr: &Translator, confirm: &ConfirmDialog) {
        match &confirm.action {
            ConfirmAction::RemoveGame { game_id, name } => {
                let svc = Arc::clone(&self.svc);
                let gid = game_id.clone();
                std::thread::spawn(move || {
                    svc.remove_game(&gid);
                });
                self.flash(tr.t("msg.game_removed", &[("name", name)]));
            }
            ConfirmAction::ResetInitial { game_id } => {
                self.svc.reset_initial_sync(game_id);
                // Depois de apagar a escolha, volta a pedir a origem.
                self.open_initial_chooser(game_id);
            }
            ConfirmAction::RestoreBackup {
                game_id,
                stamp,
                when,
            } => {
                let _ = when;
                // O restauro corre numa thread; o resultado volta ao
                // diálogo de backups (que reabre a seguir).
                let svc = Arc::clone(&self.svc);
                let gid = game_id.clone();
                let stamp = stamp.clone();
                let slot: RestoreResultSlot = Arc::new(Mutex::new(None));
                let slot2 = Arc::clone(&slot);
                let gid2 = gid.clone();
                std::thread::spawn(move || {
                    let r = svc.restore_backup(&gid2, &stamp);
                    *slot2.lock().unwrap() = Some(r);
                });
                self.dialog = Dialog::Backups {
                    game_id: gid,
                    items: self.svc.list_backups(game_id),
                    selected: None,
                    restoring: true,
                    restore_result: slot,
                };
            }
            ConfirmAction::ConfirmCompatAndSync {
                game_id,
                name,
                enabled,
                configured,
                status,
            } => {
                self.svc.confirm_compat(game_id);
                self.svc.log(&format!(
                    "[ui] compatibilidade confirmada ({name}) — a sincronizar"
                ));
                // Continua o fluxo do botão (agora sem a pergunta).
                let gid = game_id.clone();
                let name = name.clone();
                let (enabled, configured, status) = (*enabled, *configured, status.clone());
                self.on_sync_button(tr, &gid, &name, enabled, configured, &status);
            }
            ConfirmAction::AddUnverifiedPort { port } => {
                self.dialog = Dialog::Game(GameDialog::from_port(port, &self.svc));
            }
        }
    }
}

impl eframe::App for UiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // --- bandeja + 2ª instância + fechar-esconder ------------------
        if let Some(tray) = &self.tray {
            for action in tray.poll() {
                match action {
                    TrayAction::Show => self.show_window(ctx),
                    TrayAction::SyncNow => {
                        let svc = Arc::clone(&self.svc);
                        std::thread::spawn(move || {
                            svc.sync_now(None);
                        });
                    }
                    TrayAction::Quit => {
                        self.quit_requested.store(true, Ordering::SeqCst);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
        // Arranque escondido (2.0.2): rede de segurança da vigia —
        // se o eframe mostrou a janela no primeiro quadro e a vigia
        // não a escondeu, volta a escondê-la aqui; quando o
        // utilizador a mostrar (`visible`), isto deixa de correr.
        if self.started_hidden && !self.visible.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        // Capas dos cartões: o catálogo Recompa (cache 24 h, rede
        // só se estiver velho) carrega em segundo plano no primeiro
        // frame — sem ele não há URL de capa para os jogos já
        // configurados. O "Escolher jogo" usa o mesmo estado.
        self.ensure_catalog_loading();
        // Fechar (X) esconde na bandeja em vez de sair — só "Sair"
        // (bandeja) fecha mesmo. Sem bandeja, o X sai normalmente.
        if ctx.input(|i| i.viewport().close_requested())
            && self.tray.is_some()
            && !self.quit_requested.load(Ordering::SeqCst)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.visible.store(false, Ordering::SeqCst);
        }

        // --- resultados das threads ------------------------------------
        let initial_done = self
            .initial_pending
            .as_ref()
            .map(|(source, slot)| (source.clone(), slot.lock().unwrap().take()));
        if let Some((source, Some(done))) = initial_done {
            let tr = self.tr();
            if done && source == "pc" {
                self.flash(tr.tr("msg.first_sync_done_pc"));
            } else if done {
                self.flash(tr.tr("msg.first_sync_done_phone"));
            } else {
                self.flash(tr.tr("msg.first_sync_waiting"));
            }
            self.initial_pending = None;
        }
        let export_result = self.export_result.lock().unwrap().take();
        if let Some(result) = export_result {
            let tr = self.tr();
            match result {
                Ok((path, n_games, n_files)) => {
                    self.svc.log(&format!(
                        "[backup] configurações exportadas: {} ({n_games} jogo(s), {n_files} arquivo(s) no índice)",
                        path.display()
                    ));
                    self.flash(tr.tr("export.done_title"));
                }
                Err(e) => {
                    self.svc.log(&format!("[backup] ERRO ao exportar: {e}"));
                    self.flash(tr.tr("export.failed_title"));
                }
            }
        }

        // --- verificação automática de atualização (uma vez) -----------
        if !self.update_checked_once {
            self.update_checked_once = true;
            self.start_update_check(false);
        }

        // --- tema / paleta ----------------------------------------------
        let cfg = self.svc.config_snapshot();
        let pal = self.palette(&cfg);
        let dark = cfg.theme != "light";
        if self.applied_theme != cfg.theme {
            self.apply_visuals(ctx, pal, dark);
            self.applied_theme = cfg.theme.clone();
        }
        let tr = self.tr();
        self.show_sidebar(ctx, pal, &tr);
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Coluna de conteúdo centrada, largura máxima ~720px.
                    let width = (ui.available_width() - 720.0).max(0.0) / 2.0;
                    ui.horizontal(|ui| {
                        ui.add_space(width);
                        ui.vertical(|ui| {
                            ui.set_max_width(720.0);
                            match self.screen {
                                Screen::Home => self.show_home(ui, pal, &tr),
                                Screen::Connection => self.show_connection(ui, pal, &tr),
                                Screen::Settings => self.show_settings(ui, pal, &tr),
                                Screen::Log => self.show_log(ui, pal, &tr),
                            }
                        });
                    });
                });
        });
        self.show_dialogs(ctx, pal, &tr);
        // Repintar para acompanhar o estado do Service (sync, log).
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

impl UiApp {
    fn show_window(&mut self, ctx: &egui::Context) {
        // Marcar primeiro: a vigia anti-pisca (`spawn_hide_watchdog`)
        // lê este estado — se a janela aparecesse antes de ele estar
        // a `true`, a vigia podia escondê-la outra vez.
        self.visible.store(true, Ordering::SeqCst);
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    }
}

/// Arranca a UI egui por cima do `Service` já iniciado.
pub fn run_gui(
    svc: Arc<Service>,
    demo: bool,
    start_hidden: bool,
    show_rx: mpsc::Receiver<()>,
) -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 720.0])
            .with_visible(!start_hidden)
            .with_title(WINDOW_TITLE),
        ..Default::default()
    };
    eframe::run_native(
        "Recomp Save Sync 2.0",
        options,
        Box::new(move |cc| {
            let tr = Translator::new(Some(&svc.config_snapshot().language));
            let ctx = cc.egui_ctx.clone();
            let quit_requested = Arc::new(AtomicBool::new(false));
            let visible = Arc::new(AtomicBool::new(!start_hidden));
            // Arranque escondido (2.0.2): o eframe mostra a janela à
            // força depois do primeiro quadro — a vigia esconde-a de
            // novo mal ela aparece, sem piscar.
            if start_hidden {
                crate::ui_tray::spawn_hide_watchdog(
                    Arc::clone(&visible),
                    Arc::clone(&quit_requested),
                );
            }
            let tray = Tray::build(
                &tr,
                ctx,
                Arc::clone(&svc),
                Arc::clone(&quit_requested),
                Arc::clone(&visible),
                show_rx,
            );
            Ok(Box::new(UiApp::new(
                svc,
                demo,
                tray,
                quit_requested,
                visible,
                start_hidden,
            )))
        }),
    )
}

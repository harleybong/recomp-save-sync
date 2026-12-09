//! UI Windows em egui/eframe — esqueleto (prévia, 2026-12-09).
//!
//! Framework decidido pelo Harley (2026-12-09): a MAIS LEVE em uso
//! (RAM/arranque), não o menor exe — egui/eframe. Ver `rust/README.md`
//! e `rust/rebrand-windows-android-mirror.md`.
//!
//! Estado nesta rodada (prévia — NÃO implementar as 4 telas completas
//! sem a aprovação dele):
//! - Navegação lateral fixa: Início, Ligação, Configurações, Log.
//! - Principal: cartões de jogos reais (do `Service`) + "Apoie o projeto".
//! - Ligação: estado do servidor (IP:porta + token), Wi-Fi, sync diário.
//! - Configurações: idioma (PT/EN/ES, ligado ao `Service`) e tema.
//! - Log: linhas reais do `Service` (teto de 300, como o Python).
//! - Falta (após a prévia): diálogos (adicionar/editar jogo, sync
//!   inicial, backups, Wi-Fi), "Escolher jogo" (base de recomps),
//!   menu ⋮ do cartão, verificação de atualização na UI e tray.
//!
//! Limites honestos do egui (ver README): não há widgets nativos —
//! cartões, pílulas e botões são desenhados com `Frame`/`Button` e os
//! tokens do Android são aproximados (ex.: a aba ativa usa o accent
//! com 25% em vez dos 20% exatos; os cantos são os do doc, 16dp/12dp).
//! A bandeja do sistema (tray) NÃO está aqui: o `tray-icon` 0.21
//! partilha o winit 0.30 com o eframe 0.32 e expõe os eventos por
//! canal (`TrayIconEvent::receiver()`), por isso dá para a integrar a
//! sondar o canal a cada frame — fica para a próxima rodada, não é
//! bloqueador.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui;
use egui::{Color32, RichText};

use recomp_sync::config::Config;
use recomp_sync::discovery;
use recomp_sync::i18n::{available_languages, Translator};
use recomp_sync::service::{GameState, ResolvedEntry, Service};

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

pub struct UiApp {
    svc: Arc<Service>,
    screen: Screen,
    /// `true` com `--demo`: mostra um cartão de exemplo quando ainda
    /// não há jogos configurados (só para a prévia).
    demo: bool,
    /// Último tema aplicado aos visuals (evita reaplicar a cada frame).
    applied_theme: String,
}

impl UiApp {
    pub fn new(svc: Arc<Service>, demo: bool) -> Self {
        // `applied_theme` vazio de propósito: o primeiro `update()`
        // aplica os visuals do tema guardado na config.
        UiApp {
            svc,
            screen: Screen::Home,
            demo,
            applied_theme: String::new(),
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

    fn card_frame<'a>(&self, pal: Palette) -> egui::Frame<'a> {
        egui::Frame::default()
            .fill(pal.surface)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(egui::CornerRadius::same(16))
            .inner_margin(egui::Margin::same(16))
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

    fn show_sidebar(&mut self, ctx: &egui::Context, pal: Palette, tr: &Translator) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .default_width(200.0)
            .show(ctx, |ui| {
                ui.add_space(16.0);
                ui.label(RichText::new("Recomp Save Sync").size(18.0).strong().color(pal.text));
                ui.label(
                    RichText::new(format!("v{}", recomp_sync::VERSION))
                        .size(12.0)
                        .color(pal.secondary),
                );
                ui.add_space(20.0);
                let items = [
                    (Screen::Home, "⌂", "Início"),
                    (Screen::Connection, "⇄", "Ligação"),
                    (Screen::Settings, "⚙", "Configurações"),
                    (Screen::Log, "≡", "Log"),
                ];
                for (screen, icon, label) in items {
                    let active = self.screen == screen;
                    let fill = if active {
                        pal.accent.gamma_multiply(0.25)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let text_color = if active { pal.accent } else { pal.text };
                    let btn = egui::Button::new(
                        RichText::new(format!("{icon}  {label}"))
                            .size(15.0)
                            .strong()
                            .color(text_color),
                    )
                    .fill(fill)
                    .corner_radius(egui::CornerRadius::same(12))
                    .min_size(egui::vec2(168.0, 44.0));
                    if ui.add(btn).clicked() {
                        self.screen = screen;
                    }
                    ui.add_space(6.0);
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(
                        RichText::new(tr.tr("support.title"))
                            .size(12.0)
                            .color(pal.secondary),
                    );
                    ui.add_space(8.0);
                });
            });
    }

    /// Cartão de um jogo (Principal). `game_id = None` => cartão de
    /// exemplo da prévia, sem botão funcional.
    fn show_game_card(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        tr: &Translator,
        name: &str,
        status: &str,
        last_sync: &str,
        compat: &str,
        game_id: Option<&str>,
    ) {
        self.card_frame(pal).show(ui, |ui| {
            ui.horizontal(|ui| {
                // Capa 72x72: inicial do nome em accent (sem capa).
                let initial = name.chars().next().unwrap_or('?').to_string();
                egui::Frame::default()
                    .fill(pal.bg)
                    .stroke(egui::Stroke::new(1.0, pal.border))
                    .corner_radius(egui::CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_size(egui::vec2(56.0, 56.0));
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                RichText::new(initial).size(28.0).strong().color(pal.accent),
                            );
                        });
                    });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).size(17.0).strong().color(pal.text));
                    ui.label(RichText::new(last_sync).size(13.0).color(pal.secondary));
                    if !compat.is_empty() {
                        ui.label(RichText::new(compat).size(12.0).color(pal.secondary));
                    }
                    ui.add_space(4.0);
                    // Pílula de estado.
                    let (pill_bg, pill_fg) = self.status_colors(pal, status);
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
                            ui.label(
                                RichText::new(self.status_text(tr, status))
                                    .size(13.0)
                                    .strong()
                                    .color(pill_fg),
                            );
                        });
                });
            });
            ui.add_space(12.0);
            // "Sincronizar agora" — 48dp, accent; recusado com o jogo
            // aberto (o `sync_now` do Service já recusa).
            let label = tr.tr("card.sync_now");
            let enabled = game_id.is_some() && status != "open";
            let btn = egui::Button::new(
                RichText::new(label).size(14.0).strong().color(pal.accent_fg),
            )
            .fill(pal.accent)
            .corner_radius(egui::CornerRadius::same(12))
            .min_size(egui::vec2(ui.available_width(), 48.0));
            if ui.add_enabled(enabled, btn).clicked() {
                if let Some(id) = game_id {
                    let svc = Arc::clone(&self.svc);
                    let id = id.to_string();
                    std::thread::spawn(move || {
                        svc.sync_now(Some(&id));
                    });
                }
            }
            if game_id.is_none() {
                ui.label(
                    RichText::new("Prévia — botão sem efeito até a UI final.")
                        .size(12.0)
                        .color(pal.secondary),
                );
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

    fn show_home(&self, ui: &mut egui::Ui, pal: Palette, tr: &Translator) {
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
        let entries: Vec<ResolvedEntry> = self.svc.installed_entries();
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
        } else if entries.is_empty() && self.demo {
            // Cartão de exemplo da prévia (dados falsos, marcados).
            self.show_game_card(
                ui,
                pal,
                tr,
                "Wind Waker HD Recomp",
                "synced",
                &tr.t("card.last_sync_today", &[("hour", "09:41")]),
                &tr.tr("compat.ok"),
                None,
            );
            ui.add_space(12.0);
            ui.label(
                RichText::new("Prévia com dados de exemplo — o cartão real lê o Service.")
                    .size(12.0)
                    .color(pal.secondary),
            );
        } else {
            ui.label(
                RichText::new(tr.tr("games.title"))
                    .size(15.0)
                    .strong()
                    .color(pal.text),
            );
            for entry in &entries {
                let state: GameState = self
                    .svc
                    .game_state(&entry.game_id)
                    .unwrap_or(GameState {
                        status: "never".to_string(),
                        last_sync: None,
                        direction: None,
                        message: String::new(),
                        process_seen: false,
                    });
                let last = match state.last_sync {
                    Some(dt) => tr.t(
                        "card.last_sync_date",
                        &[
                            ("date", &dt.format("%d/%m/%Y").to_string()),
                            ("hour", &dt.format("%H:%M").to_string()),
                        ],
                    ),
                    None => tr.tr("card.last_sync_never"),
                };
                let (compat_key, compat_note) = self.svc.compatibility_of(&entry.game_id);
                let compat = match compat_key.as_str() {
                    "compatible" => tr.tr("compat.ok"),
                    "partial" => tr.t("compat.partial", &[("note", &compat_note)]),
                    _ => tr.tr("compat.unknown"),
                };
                ui.add_space(12.0);
                self.show_game_card(
                    ui,
                    pal,
                    tr,
                    &entry.profile.name,
                    &state.status,
                    &last,
                    &compat,
                    Some(&entry.game_id),
                );
            }
        }
        self.show_support(ui, pal, tr);
    }

    fn show_connection(&self, ui: &mut egui::Ui, pal: Palette, tr: &Translator) {
        let cfg = self.svc.config_snapshot();
        ui.label(
            RichText::new("Ligação")
                .size(22.0)
                .strong()
                .color(pal.text),
        );
        ui.add_space(16.0);
        self.card_frame(pal).show(ui, |ui| {
            let ip = discovery::local_ip();
            ui.label(
                RichText::new(tr.t("conn.server", &[("ip", &ip), ("port", &cfg.port.to_string())]))
                    .size(15.0)
                    .strong()
                    .color(pal.ok),
            );
            ui.add_space(8.0);
            ui.label(RichText::new(format!("Token: {}", cfg.token)).size(13.0).color(pal.secondary));
            ui.add_space(8.0);
            let ssid = self
                .svc
                .current_ssid_cached(Duration::from_secs(60))
                .unwrap_or_else(|| tr.tr("wifi.current_unknown"));
            ui.label(
                RichText::new(tr.t("wifi.current", &[("ssid", &ssid)]))
                    .size(13.0)
                    .color(pal.secondary),
            );
            ui.add_space(8.0);
            let daily = if cfg.daily_sync_enabled {
                tr.tr("conn.daily_on_never")
            } else {
                tr.tr("conn.daily_off")
            };
            ui.label(RichText::new(daily).size(13.0).color(pal.secondary));
        });
        ui.add_space(12.0);
        ui.label(
            RichText::new("Prévia — faltam: botão Procurar PC, edição de Wi-Fi permitida e estado da descoberta UDP.")
                .size(12.0)
                .color(pal.secondary),
        );
        self.show_support(ui, pal, tr);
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
                    ui.selectable_value(&mut lang, "auto".to_string(), tr.tr("settings.language_auto"));
                    for (code, name) in available_languages() {
                        ui.selectable_value(&mut lang, code.to_string(), *name);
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
            ui.label(
                RichText::new(tr.t("update.current", &[("version", recomp_sync::VERSION)]))
                    .size(13.0)
                    .color(pal.secondary),
            );
        });
        ui.add_space(12.0);
        ui.label(
            RichText::new("Prévia — faltam: arranque com o Windows, sync diário e verificação de atualização na UI.")
                .size(12.0)
                .color(pal.secondary),
        );
        self.show_support(ui, pal, tr);
    }

    fn show_log(&self, ui: &mut egui::Ui, pal: Palette, tr: &Translator) {
        ui.label(
            RichText::new(tr.tr("log.title"))
                .size(22.0)
                .strong()
                .color(pal.text),
        );
        ui.add_space(16.0);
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
}

impl eframe::App for UiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
        // Repintar para acompanhar o estado do Service (sync, log).
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

/// Arranca a UI egui por cima do `Service` já iniciado.
pub fn run_gui(svc: Arc<Service>, demo: bool) -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 720.0])
            .with_title("Recomp Save Sync 2.0"),
        ..Default::default()
    };
    eframe::run_native(
        "Recomp Save Sync 2.0",
        options,
        Box::new(move |_cc| Ok(Box::new(UiApp::new(svc, demo)))),
    )
}

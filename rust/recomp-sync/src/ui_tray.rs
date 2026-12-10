//! Bandeja do sistema (tray) — port de `windows/recomp_sync/tray.py`.
//!
//! `tray-icon` 0.21 partilha o winit 0.30 com o eframe 0.32 e expõe os
//! eventos por canal (`TrayIconEvent::receiver()` /
//! `MenuEvent::receiver()`), sondados a cada frame pela UI (ver o
//! exemplo `egui.rs` do próprio tray-icon 0.21). Menu: Abrir /
//! Sincronizar agora / Sair — o mesmo do Python. Clique esquerdo (ou
//! duplo clique) no ícone mostra a janela; fechar (X) esconde-a na
//! bandeja em vez de sair (ver `UiApp::update` — `CancelClose`).
//!
//! O ícone é desenhado em código (quadrado azul com seta circular
//! branca), como o Pillow faz no Python — sem ficheiro de imagem.
//! Sem bandeja (falha ao criar), a UI continua normal, como o Python
//! sem o pystray.

use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use recomp_sync::i18n::Translator;

/// Ação pedida pela bandeja (a UI executa-a no `update()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    SyncNow,
    Quit,
}

pub struct Tray {
    /// Guardar o ícone é o que o mantém vivo — largá-lo remove-o da
    /// bandeja.
    _icon: TrayIcon,
}

impl Tray {
    /// Cria o ícone da bandeja com o menu. `None` se não der para
    /// criar (a UI continua sem bandeja).
    pub fn build(tr: &Translator) -> Option<Tray> {
        let (rgba, width, height) = make_icon_rgba();
        let icon = Icon::from_rgba(rgba, width, height).ok()?;
        let menu = Menu::new();
        let open = MenuItem::with_id("tray-open", tr.tr("tray.open"), true, None);
        let sync = MenuItem::with_id("tray-sync", tr.tr("tray.sync_now"), true, None);
        let quit = MenuItem::with_id("tray-quit", tr.tr("tray.quit"), true, None);
        menu.append(&open).ok()?;
        menu.append(&sync).ok()?;
        menu.append(&quit).ok()?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Recomp Save Sync")
            .with_icon(icon)
            .build()
            .ok()?;
        Some(Tray { _icon: icon })
    }

    /// Esvazia os canais de eventos e devolve as ações pedidas.
    pub fn poll(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick { .. } => actions.push(TrayAction::Show),
                _ => {}
            }
        }
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == "tray-open" {
                actions.push(TrayAction::Show);
            } else if event.id == "tray-sync" {
                actions.push(TrayAction::SyncNow);
            } else if event.id == "tray-quit" {
                actions.push(TrayAction::Quit);
            }
        }
        actions
    }
}

/// Ícone 64x64 RGBA: quadrado azul de cantos arredondados com uma
/// seta circular branca — o mesmo desenho do `make_icon_image()` do
/// Python (Pillow): arco de 40° a 320° + ponta de seta no intervalo.
fn make_icon_rgba() -> (Vec<u8>, u32, u32) {
    const SIZE: i32 = 64;
    const CORNER: f64 = 14.0;
    const CX: f64 = 32.0;
    const CY: f64 = 32.0;
    const ARC_R: f64 = 16.0;
    const ARC_HALF_W: f64 = 2.5;
    // Ponta da seta (os mesmos 3 vértices do Python, com size = 64):
    // (45, 16), (55, 24), (45, 32).
    const TIP: [(f64, f64); 3] = [(45.0, 16.0), (55.0, 24.0), (45.0, 32.0)];

    fn in_triangle(px: f64, py: f64, t: [(f64, f64); 3]) -> bool {
        let d = |x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64| {
            (x1 - x3) * (y2 - y3) - (x2 - x3) * (y1 - y3)
        };
        let d1 = d(px, py, t[0].0, t[0].1, t[1].0, t[1].1);
        let d2 = d(px, py, t[1].0, t[1].1, t[2].0, t[2].1);
        let d3 = d(px, py, t[2].0, t[2].1, t[0].0, t[0].1);
        let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
        let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
        !(has_neg && has_pos)
    }

    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let i = ((y * SIZE + x) * 4) as usize;
            // Dentro do quadrado de cantos arredondados (raio 14)?
            let qx = (x as f64).clamp(CORNER, SIZE as f64 - 1.0 - CORNER);
            let qy = (y as f64).clamp(CORNER, SIZE as f64 - 1.0 - CORNER);
            let dx = x as f64 - qx;
            let dy = y as f64 - qy;
            if dx * dx + dy * dy > CORNER * CORNER {
                continue;
            }
            // Fundo azul.
            rgba[i] = 37;
            rgba[i + 1] = 99;
            rgba[i + 2] = 235;
            rgba[i + 3] = 255;
            // Seta circular branca: arco + ponta.
            let px = x as f64 + 0.5;
            let py = y as f64 + 0.5;
            let adx = px - CX;
            let ady = py - CY;
            let dist = (adx * adx + ady * ady).sqrt();
            let mut angle = ady.atan2(adx).to_degrees();
            if angle < 0.0 {
                angle += 360.0;
            }
            let on_arc = (dist - ARC_R).abs() <= ARC_HALF_W && (40.0..=320.0).contains(&angle);
            if on_arc || in_triangle(px, py, TIP) {
                rgba[i] = 255;
                rgba[i + 1] = 255;
                rgba[i + 2] = 255;
            }
        }
    }
    (rgba, SIZE as u32, SIZE as u32)
}

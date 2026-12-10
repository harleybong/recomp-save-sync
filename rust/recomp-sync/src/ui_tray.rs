//! Bandeja do sistema (tray) — port de `windows/recomp_sync/tray.py`.
//!
//! `tray-icon` 0.21 partilha o winit 0.30 com o eframe 0.32 e expõe os
//! eventos por canal (`TrayIconEvent::receiver()` /
//! `MenuEvent::receiver()`). Menu: Abrir / Sincronizar agora / Sair —
//! o mesmo do Python. Clique esquerdo (ou duplo clique) no ícone
//! mostra a janela; fechar (X) esconde-a na bandeja em vez de sair
//! (ver `UiApp::update` — `CancelClose`).
//!
//! Os eventos são lidos por threads dedicadas, NÃO no `update()`.
//! Causa (confirmada no winit 0.30.13 / eframe 0.32.3): uma janela
//! escondida não gera `WM_PAINT` — o Win32 só pinta janelas visíveis
//! — e o winit só emite `WindowEvent::RedrawRequested` a partir do
//! `WM_PAINT`; o eframe só corre a UI (`App::update`) nesse evento.
//! O `request_repaint_after(500ms)` do `update()` acorda o ciclo, mas
//! o `request_redraw()` daí resultante é um `RedrawWindow` sem efeito
//! numa janela escondida. Resultado: com o app escondido o `update()`
//! nunca mais corria, o `poll()` nunca lia os canais e o "Abrir" (tal
//! como o "Sair" e o "Sincronizar agora") ficava sem efeito para
//! sempre. O `poll()` continua no `update()` como reserva para quando
//! a janela está visível.
//!
//! E atenção: um `egui::Context` clonado com `send_viewport_cmd` +
//! `request_repaint()` SOZINHO não chegava — os comandos de viewport
//! só são aplicados dentro de um frame (`process_viewport_commands`
//! corre em `run_ui_and_paint`), e o `request_repaint()` cai no mesmo
//! `request_redraw()` sem `WM_PAINT`. Por isso a thread, ao receber
//! "Abrir", mostra primeiro a janela ao nível do Win32
//! (`ShowWindow(SW_SHOW)` por `FindWindowW` pelo título — o eframe
//! não expõe o `HWND` ao app); o `WM_PAINT` daí resultante volta a
//! pôr os frames a correr e os comandos `Visible(true)`/`Focus` são
//! então aplicados. O "Sair" faz o mesmo para o `Close` poder ser
//! aplicado (a janela só pisca um instante).
//!
//! O ícone é desenhado em código (quadrado azul com seta circular
//! branca), como o Pillow faz no Python — sem ficheiro de imagem.
//! Sem bandeja (falha ao criar), a UI continua normal, como o Python
//! sem o pystray — mas a 2ª instância (`show_rx`) continua vigiada
//! pela sua própria thread.
//!
//! O `Tray` guarda o ícone vivo enquanto a UI existir; as threads são
//! destacadas e vivem até o processo sair (os canais são globais e
//! nunca fecham antes disso).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use eframe::egui;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use recomp_sync::i18n::Translator;
use recomp_sync::service::Service;

/// Título da janela principal — tem de ser igual ao `with_title` do
/// `run_gui` (`ui_app.rs`): é por ele que se encontra a janela no
/// Win32 (`FindWindowW`).
pub const WINDOW_TITLE: &str = "Recomp Save Sync 2.0";

/// Ação pedida pela bandeja (a UI executa-a no `update()` — reserva;
/// a thread dedicada já trata os mesmos eventos, ver abaixo).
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
    /// Cria o ícone da bandeja com o menu e arranca as threads que
    /// leem os eventos. `None` se não der para criar o ícone (a UI
    /// continua sem bandeja) — a 2ª instância continua vigiada na
    /// mesma.
    ///
    /// `ctx` é o `egui::Context` clonado da criação da UI (é
    /// `Send + Sync` e serve para enviar comandos de viewport a
    /// partir das threads); `quit_requested`/`visible` são o estado
    /// partilhado com a `UiApp` (o `update()` não corre com a janela
    /// escondida, por isso a thread tem de os escrever).
    pub fn build(
        tr: &Translator,
        ctx: egui::Context,
        svc: Arc<Service>,
        quit_requested: Arc<AtomicBool>,
        visible: Arc<AtomicBool>,
        show_rx: mpsc::Receiver<()>,
    ) -> Option<Tray> {
        // A 2ª instância é vigiada mesmo que a bandeja falhe a criar.
        spawn_show_watcher(ctx.clone(), Arc::clone(&visible), show_rx);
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
        spawn_tray_watcher(ctx, svc, quit_requested, visible);
        Some(Tray { _icon: icon })
    }

    /// Esvazia os canais de eventos e devolve as ações pedidas.
    /// Reserva para quando a janela está visível — a thread dedicada
    /// já consome os mesmos eventos; cada evento só é lido uma vez.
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

/// Threads que leem os eventos da bandeja e da 2ª instância sem
/// depender de frames: cada uma bloqueia no seu canal (`recv()`) e
/// acorda no instante do evento, mesmo com a janela escondida.
fn spawn_tray_watcher(
    ctx: egui::Context,
    svc: Arc<Service>,
    quit_requested: Arc<AtomicBool>,
    visible: Arc<AtomicBool>,
) {
    // Cliques no ícone (esquerdo ao largar, ou duplo clique).
    let ctx_icon = ctx.clone();
    let visible_icon = Arc::clone(&visible);
    std::thread::spawn(move || {
        while let Ok(event) = TrayIconEvent::receiver().recv() {
            match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick { .. } => {
                    show_window(&ctx_icon, &visible_icon);
                }
                _ => {}
            }
        }
    });
    // Itens do menu (Abrir / Sincronizar agora / Sair).
    std::thread::spawn(move || {
        while let Ok(event) = MenuEvent::receiver().recv() {
            if event.id == "tray-open" {
                show_window(&ctx, &visible);
            } else if event.id == "tray-sync" {
                let svc = Arc::clone(&svc);
                std::thread::spawn(move || {
                    svc.sync_now(None);
                });
            } else if event.id == "tray-quit" {
                quit(&ctx, &quit_requested);
            }
        }
    });
}

/// A 2ª instância (`SingleInstance`, ver `main.rs`) pedia para
/// mostrar a janela, mas o pedido só era lido no `update()` — o mesmo
/// problema latente da bandeja. Agora tem a sua thread, que funciona
/// mesmo sem bandeja.
fn spawn_show_watcher(ctx: egui::Context, visible: Arc<AtomicBool>, show_rx: mpsc::Receiver<()>) {
    std::thread::spawn(move || {
        while show_rx.recv().is_ok() {
            show_window(&ctx, &visible);
        }
    });
}

/// Mostra a janela a pedido da bandeja ou da 2ª instância, a partir
/// de uma thread que não é a da UI.
fn show_window(ctx: &egui::Context, visible: &Arc<AtomicBool>) {
    // Marcar primeiro: a vigia anti-pisca (`spawn_hide_watchdog`)
    // lê este estado — se a janela aparecesse antes de ele estar
    // a `true`, a vigia podia escondê-la outra vez.
    visible.store(true, Ordering::SeqCst);
    // Os comandos só são aplicados dentro de um frame — e com a janela
    // escondida não há frames. Por isso a janela é mostrada primeiro
    // ao nível do Win32 (ver `show_window_native`); o `WM_PAINT` daí
    // resultante volta a pôr o `update()` a correr e os comandos são
    // então aplicados (o `Focus` traz a janela para a frente).
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.request_repaint();
    show_window_native();
}

/// Vigia anti-pisca do arranque escondido (2.0.2).
///
/// Causa (confirmada no eframe 0.32.3): o `EpiIntegration::post_rendering`
/// faz `window.set_visible(true)` depois do primeiro quadro, sem olhar
/// ao `with_visible(false)` do `ViewportBuilder` — o eframe parte do
/// princípio de que a janela escondida é só para evitar o clarão branco
/// do arranque. Sem isto, um arranque escondido (`--tray` ou "Iniciar
/// minimizado") mostrava a janela na mesma.
///
/// A thread esconde a janela de novo ao nível do Win32 (`ShowWindow
/// (SW_HIDE)`) mal ela aparece — sondagem de 1 ms, por isso a janela
/// fica visível menos de um quadro (sem piscar). Sai quando o
/// utilizador mostra a janela (`visible`), quando pedem para sair
/// (`quit_requested`), 500 ms depois de a ter escondido uma vez, ou
/// ao fim de 10 s. Nota: há uma corrida mínima com o "Sair" da
/// bandeja (que mostra a janela para o `Close` poder ser aplicado) —
/// se a vigia a esconder nesse instante, o fecho fica à espera do
/// próximo "Abrir"; na prática a vigia já saiu nessa altura.
pub fn spawn_hide_watchdog(visible: Arc<AtomicBool>, quit_requested: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, IsWindowVisible, ShowWindow, SW_HIDE,
        };
        let title: Vec<u16> = WINDOW_TITLE
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let start = std::time::Instant::now();
        let mut hwnd: HWND = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        let mut hidden_once_at: Option<std::time::Instant> = None;
        loop {
            if visible.load(Ordering::SeqCst) || quit_requested.load(Ordering::SeqCst) {
                return;
            }
            if start.elapsed() > std::time::Duration::from_secs(10) {
                return;
            }
            if let Some(t) = hidden_once_at {
                if t.elapsed() > std::time::Duration::from_millis(500) {
                    return;
                }
            }
            if hwnd.is_null() {
                hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
            } else if !quit_requested.load(Ordering::SeqCst)
                && unsafe { IsWindowVisible(hwnd) } != 0
            {
                unsafe { ShowWindow(hwnd, SW_HIDE) };
                if hidden_once_at.is_none() {
                    hidden_once_at = Some(std::time::Instant::now());
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    });
}

/// "Sair" da bandeja, a partir da thread: marca o pedido no estado
/// partilhado (o `update()` lê-o ao tratar o fecho) e envia o `Close`.
/// O `Close` também só é aplicado dentro de um frame, por isso a
/// janela é mostrada primeiro — sem isso o fecho ficava na fila para
/// sempre. A janela só pisca um instante antes de fechar.
fn quit(ctx: &egui::Context, quit_requested: &Arc<AtomicBool>) {
    quit_requested.store(true, Ordering::SeqCst);
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    ctx.request_repaint();
    show_window_native();
}

/// Mostra a janela ao nível do Win32. O `Visible(true)` do egui não
/// chega aqui sozinho: os comandos de viewport só são aplicados dentro
/// de um frame, e uma janela escondida não gera `WM_PAINT`, logo não
/// há frames. O `ShowWindow(SW_SHOW)` gera o `WM_PAINT` que volta a
/// pôr o ciclo de eventos a correr. O `HWND` vem por `FindWindowW`
/// pelo título — o eframe não expõe a janela ao app.
fn show_window_native() {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_SHOW,
    };
    let title: Vec<u16> = WINDOW_TITLE
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let hwnd: HWND = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if hwnd.is_null() {
        return;
    }
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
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

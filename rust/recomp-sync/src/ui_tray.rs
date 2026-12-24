//! Bandeja, janela e visibilidade desejada, pelo padrão provado
//! do Perin e do Farol. Fechar e minimizar escondem para a
//! bandeja sem moldura fantasma, a janela escondida nunca
//! ressuscita com mudança de tela, sessão ou monitor, e quem
//! mostra é sempre o caminho completo daqui, nunca um ShowWindow
//! solto de segunda abertura.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::Receiver;

use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use recomp_sync::i18n::Translator;
use recomp_sync::single_instance::WINDOW_TITLE;

pub use recomp_sync::single_instance::WINDOW_TITLE as TITULO_JANELA;

/// Tamanho lógico fixo da janela. Sem redimensionar, sem
/// maximizar, sem tela cheia.
pub const LARGURA_JANELA: f32 = 1120.0;
pub const ALTURA_JANELA: f32 = 720.0;

const AUMID: &str = "HarleyNascimento.RecompSaveSync";

static JANELA_HWND: AtomicIsize = AtomicIsize::new(0);
static VISIBILIDADE_DESEJADA: AtomicBool = AtomicBool::new(true);
static FECHAR_PARA_BANDEJA: AtomicBool = AtomicBool::new(true);
static BANDEJA_CRIADA: AtomicBool = AtomicBool::new(false);
static BANDEJA_FALHOU: AtomicBool = AtomicBool::new(false);
static ESCONDIDA_DESDE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static AUXILIARES_ATE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static METRICAS_TELA: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    SyncNow,
    Quit,
}

pub struct Tray {
    _icon: Option<TrayIcon>,
    rx: Receiver<TrayAction>,
    pub failed: bool,
}

impl Tray {
    /// Cria o ícone conferido na abertura, inclusive no início
    /// minimizado. Sem ícone, `failed` avisa a interface e
    /// fechar não esconde a janela sem volta.
    pub fn criar(tr: &Translator) -> Tray {
        let (tx, rx) = std::sync::mpsc::channel::<TrayAction>();
        let menu = Menu::new();
        let abrir = MenuItem::new(tr.tr("tray.open"), true, None);
        let sincronizar = MenuItem::new(tr.tr("tray.sync_now"), true, None);
        let sair = MenuItem::new(tr.tr("tray.quit"), true, None);
        let _ = menu.append(&abrir);
        let _ = menu.append(&sincronizar);
        let _ = menu.append(&sair);
        let abrir_id = abrir.id().clone();
        let sincronizar_id = sincronizar.id().clone();
        let sair_id = sair.id().clone();
        let tx_menu = tx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let action = if event.id == abrir_id {
                Some(TrayAction::Show)
            } else if event.id == sincronizar_id {
                Some(TrayAction::SyncNow)
            } else if event.id == sair_id {
                Some(TrayAction::Quit)
            } else {
                None
            };
            if let Some(action) = action {
                let _ = tx_menu.send(action);
            }
        }));
        let tx_icon = tx;
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            // Clique esquerdo ao soltar e clique duplo abrem. O
            // menu é só do botão direito.
            let abrir = matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            );
            if abrir {
                let _ = tx_icon.send(TrayAction::Show);
            }
        }));
        let icon = icone_cartucho();
        let builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Recomp Save Sync")
            .with_icon(icon);
        match builder.build() {
            Ok(icon) => {
                BANDEJA_CRIADA.store(true, Ordering::SeqCst);
                BANDEJA_FALHOU.store(false, Ordering::SeqCst);
                Tray {
                    _icon: Some(icon),
                    rx,
                    failed: false,
                }
            }
            Err(_) => {
                BANDEJA_CRIADA.store(false, Ordering::SeqCst);
                BANDEJA_FALHOU.store(true, Ordering::SeqCst);
                Tray {
                    _icon: None,
                    rx,
                    failed: true,
                }
            }
        }
    }

    pub fn poll(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();
        while let Ok(action) = self.rx.try_recv() {
            actions.push(action);
        }
        actions
    }
}

/// Ícone de cartucho desenhado em RGBA, legível em 16 px: corpo
/// roxo, etiqueta amarela, coração rosa e detalhe ciano.
fn icone_cartucho() -> tray_icon::Icon {
    const N: u32 = 64;
    let mut rgba = vec![0u8; (N * N * 4) as usize];
    let mut px = |x: u32, y: u32, c: [u8; 4]| {
        let i = ((y * N + x) * 4) as usize;
        rgba[i..i + 4].copy_from_slice(&c);
    };
    for y in 0..N {
        for x in 0..N {
            let dentro = (10..54).contains(&x) && (4..60).contains(&y);
            if !dentro {
                continue;
            }
            let mut cor = [58u8, 32, 120, 255];
            if (16..48).contains(&x) && (12..44).contains(&y) {
                cor = [245, 197, 66, 255];
            }
            if (28..36).contains(&x) && (48..56).contains(&y) {
                cor = [64, 224, 255, 255];
            }
            // Coração simples sobre a etiqueta.
            let coracao = ((22..30).contains(&x) && (18..26).contains(&y))
                || ((34..42).contains(&x) && (18..26).contains(&y))
                || ((24..40).contains(&x) && (24..32).contains(&y))
                || ((28..36).contains(&x) && (32..38).contains(&y));
            if coracao {
                cor = [236, 72, 153, 255];
            }
            px(x, y, cor);
        }
    }
    tray_icon::Icon::from_rgba(rgba, N, N).expect("icone de bandeja")
}

pub fn definir_fechar_para_bandeja(ativo: bool) {
    FECHAR_PARA_BANDEJA.store(ativo, Ordering::SeqCst);
}

pub fn fechar_para_bandeja_ativo() -> bool {
    FECHAR_PARA_BANDEJA.load(Ordering::SeqCst) && BANDEJA_CRIADA.load(Ordering::SeqCst)
}

pub fn visibilidade_desejada() -> bool {
    VISIBILIDADE_DESEJADA.load(Ordering::SeqCst)
}

pub fn guardar_hwnd(hwnd: isize) {
    if hwnd != 0 && JANELA_HWND.swap(hwnd, Ordering::SeqCst) == 0 {
        // Varredura de auxiliares nos primeiros segundos com a
        // janela visível, como no Perin: a janela auxiliar do
        // GPUI nasce junto e deixava moldura transparente sobre
        // a área de trabalho mesmo com o app aberto.
        AUXILIARES_ATE.store(agora_ms() + 10_000, Ordering::SeqCst);
    }
}

pub fn hwnd_guardado() -> isize {
    JANELA_HWND.load(Ordering::SeqCst)
}

/// AUMID próprio: a notificação aparece com nome e ícone do app,
/// nunca como PowerShell nem identidade genérica.
pub fn registrar_aumid() {
    unsafe {
        let nome = wide(AUMID);
        win::SetCurrentProcessExplicitAppUserModelID(nome.as_ptr());
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

mod win {
    #[link(name = "user32")]
    extern "system" {
        pub fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        pub fn IsWindowVisible(hwnd: isize) -> i32;
        pub fn IsIconic(hwnd: isize) -> i32;
        pub fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        pub fn SetForegroundWindow(hwnd: isize) -> i32;
        pub fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        pub fn GetClientRect(hwnd: isize, rect: *mut Rect) -> i32;
        pub fn SetWindowPos(
            hwnd: isize,
            after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        pub fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        pub fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
        pub fn EnumWindows(callback: extern "system" fn(isize, isize) -> i32, param: isize) -> i32;
        pub fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        pub fn GetSystemMetrics(index: i32) -> i32;
        pub fn GetClassNameW(hwnd: isize, nome: *mut u16, max: i32) -> i32;
        pub fn GetDpiForWindow(hwnd: isize) -> u32;
        pub fn RedrawWindow(hwnd: isize, rect: *const Rect, regiao: isize, flags: u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentProcessId() -> u32;
    }
    #[link(name = "shell32")]
    extern "system" {
        pub fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmSetWindowAttribute(
            hwnd: isize,
            attribute: u32,
            value: *const i32,
            size: u32,
        ) -> i32;
    }
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Rect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }
}

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const GWL_EXSTYLE: i32 = -20;
const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
const WS_EX_APPWINDOW: isize = 0x0004_0000;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_HIDEWINDOW: u32 = 0x0080;
const DWMWA_NCRENDERING_POLICY: u32 = 2;
const DWMNCRP_DISABLED: i32 = 1;
const DWMNCRP_ENABLED: i32 = 2;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const RDW_INVALIDATE: u32 = 0x0001;
const RDW_UPDATENOW: u32 = 0x0100;
const RDW_ALLCHILDREN: u32 = 0x0080;
static VIGIA_PERMANENTE: AtomicBool = AtomicBool::new(false);
static MOSTRADA_EM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn hwnd_principal() -> isize {
    let guardado = hwnd_guardado();
    if guardado != 0 {
        return guardado;
    }
    unsafe {
        let titulo = wide(WINDOW_TITLE);
        win::FindWindowW(std::ptr::null(), titulo.as_ptr())
    }
}

fn rect_janela(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let mut r = win::Rect::default();
        if win::GetWindowRect(hwnd, &mut r) == 0 {
            return None;
        }
        Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
    }
}

fn tamanho_cliente(hwnd: isize) -> Option<(i32, i32)> {
    unsafe {
        let mut r = win::Rect::default();
        if win::GetClientRect(hwnd, &mut r) == 0 {
            return None;
        }
        Some((r.right - r.left, r.bottom - r.top))
    }
}

/// Área cliente alvo em pixels físicos para o tamanho lógico do
/// layout na escala dada. Função pura, testável.
pub fn tamanho_cliente_alvo(largura_logica: f32, altura_logica: f32, escala: f32) -> (i32, i32) {
    (
        (largura_logica * escala).round() as i32,
        (altura_logica * escala).round() as i32,
    )
}

/// Correção da janela inteira para a área cliente bater com o
/// alvo: janela nova é cliente alvo mais moldura medida na janela
/// real. Função pura, testável.
pub fn correcao_cliente(
    janela: (i32, i32),
    cliente: (i32, i32),
    alvo: (i32, i32),
) -> Option<(i32, i32)> {
    if janela == alvo && cliente == alvo {
        return None;
    }
    let moldura = (janela.0 - cliente.0, janela.1 - cliente.1);
    let nova = (alvo.0 + moldura.0, alvo.1 + moldura.1);
    if nova == janela {
        None
    } else {
        Some(nova)
    }
}

/// Posição centrada da janela na tela. Função pura, testável.
pub fn janela_centrada(tela: (i32, i32), janela: (i32, i32)) -> (i32, i32) {
    (
        ((tela.0 - janela.0) / 2).max(0),
        ((tela.1 - janela.1) / 2).max(0),
    )
}

/// Janela fora da tela visível? Função pura, testável.
pub fn janela_fora_da_tela(pos: (i32, i32), tamanho: (i32, i32), tela: (i32, i32)) -> bool {
    pos.0 + tamanho.0 <= 0 || pos.1 + tamanho.1 <= 0 || pos.0 >= tela.0 || pos.1 >= tela.1
}

/// Janela auxiliar que pode ficar visível, por classe como no
/// Perin corrigido: diálogo do sistema nunca se esconde, popup
/// de menu e dona do ícone só em tamanho próprio. Qualquer
/// outra classe do processo é auxiliar do GPUI e se esconde,
/// seja qual for o tamanho. A regra antiga por tamanho deixava
/// passar auxiliar de até 420 por 640, moldura transparente
/// incluída. Função pura, testável.
pub fn auxiliar_permitido(classe: &str, largura: i32, altura: i32) -> bool {
    match classe {
        "#32770" => true,
        "#32768" => largura <= 512 && altura <= 512,
        "tray_icon_app" => largura <= 128 && altura <= 128,
        _ => false,
    }
}

/// Ação da vigia para o estado atual. Função pura, testável.
#[derive(Debug, PartialEq, Eq)]
pub enum AcaoJanela {
    Nada,
    Esconder,
    Mostrar,
}

pub fn acao_janela(
    desejada_visivel: bool,
    visivel: bool,
    minimizada: bool,
    metricas_mudaram: bool,
) -> AcaoJanela {
    if !desejada_visivel && (visivel || minimizada || metricas_mudaram) {
        // Ressurreição, minimizada escondida ou tela que mudou
        // com a janela na bandeja: refaz o esconder completo
        // para o DWM redesenhar sem sombra nem moldura.
        AcaoJanela::Esconder
    } else if desejada_visivel && !visivel {
        // Minimizada visível é escolha do usuário: não restaurar.
        let _ = minimizada;
        AcaoJanela::Mostrar
    } else {
        AcaoJanela::Nada
    }
}

fn definir_estilo_bandeja(hwnd: isize, escondida: bool) {
    unsafe {
        let estilo = win::GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let novo = if escondida {
            (estilo | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW
        } else {
            (estilo | WS_EX_APPWINDOW) & !WS_EX_TOOLWINDOW
        };
        if novo != estilo {
            win::SetWindowLongPtrW(hwnd, GWL_EXSTYLE, novo);
            win::SetWindowPos(
                hwnd,
                0,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        let politica = if escondida {
            DWMNCRP_DISABLED
        } else {
            DWMNCRP_ENABLED
        };
        win::DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            &politica,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Corrige a área cliente para o tamanho exato do layout na
/// escala atual, medindo janela e cliente reais.
pub fn corrigir_area_cliente(escala: f32) {
    if !visibilidade_desejada() {
        return;
    }
    let hwnd = hwnd_principal();
    if hwnd == 0 {
        return;
    }
    let Some((_, _, janela_l, janela_a)) = rect_janela(hwnd) else {
        return;
    };
    let Some(cliente) = tamanho_cliente(hwnd) else {
        return;
    };
    let alvo = tamanho_cliente_alvo(LARGURA_JANELA, ALTURA_JANELA, escala);
    if let Some((nova_l, nova_a)) = correcao_cliente((janela_l, janela_a), cliente, alvo) {
        unsafe {
            win::SetWindowPos(
                hwnd,
                0,
                0,
                0,
                nova_l,
                nova_a,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

/// Esconde para a bandeja de verdade: sem moldura, sem sombra,
/// sem capturar clique e fora da barra de tarefas.
pub fn esconder_para_bandeja() {
    VISIBILIDADE_DESEJADA.store(false, Ordering::SeqCst);
    ESCONDIDA_DESDE.store(agora_ms(), Ordering::SeqCst);
    let hwnd = hwnd_principal();
    if hwnd == 0 {
        return;
    }
    definir_estilo_bandeja(hwnd, true);
    unsafe {
        win::ShowWindow(hwnd, SW_HIDE);
        win::SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        );
    }
    esconder_auxiliares();
}

/// Mostra pelo caminho completo: estilo de barra de tarefas,
/// moldura do DWM de volta, restaura se minimizada, centra se
/// nasceu escondida fora da tela e traz para a frente.
pub fn mostrar_janela(escala: f32) {
    VISIBILIDADE_DESEJADA.store(true, Ordering::SeqCst);
    MOSTRADA_EM.store(agora_ms(), Ordering::SeqCst);
    let hwnd = hwnd_principal();
    if hwnd == 0 {
        return;
    }
    definir_estilo_bandeja(hwnd, false);
    unsafe {
        if win::IsIconic(hwnd) != 0 {
            win::ShowWindow(hwnd, SW_RESTORE);
        } else {
            win::ShowWindow(hwnd, SW_SHOW);
        }
    }
    corrigir_area_cliente(escala);
    if let Some((x, y, l, a)) = rect_janela(hwnd) {
        let tela = unsafe {
            (
                win::GetSystemMetrics(SM_CXSCREEN),
                win::GetSystemMetrics(SM_CYSCREEN),
            )
        };
        if janela_fora_da_tela((x, y), (l, a), tela) {
            let (cx, cy) = janela_centrada(tela, (l, a));
            unsafe {
                win::SetWindowPos(hwnd, 0, cx, cy, 0, 0, 0x0001 | SWP_NOZORDER);
            }
        }
    }
    unsafe {
        win::SetForegroundWindow(hwnd);
        // Mostrar por ShowWindow não garante quadro novo do
        // GPUI: sem redesenho a janela volta como moldura
        // transparente sem conteúdo. Invalida e atualiza já.
        win::RedrawWindow(
            hwnd,
            std::ptr::null(),
            0,
            RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN,
        );
    }
}

fn agora_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn classe_janela(hwnd: isize) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { win::GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n as usize])
}

extern "system" fn enum_auxiliar(hwnd: isize, _param: isize) -> i32 {
    unsafe {
        let mut pid: u32 = 0;
        win::GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != win::GetCurrentProcessId() {
            return 1;
        }
        if hwnd == hwnd_guardado() {
            return 1;
        }
        if win::IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        if let Some((_, _, l, a)) = rect_janela(hwnd) {
            if l > 0 && a > 0 && !auxiliar_permitido(&classe_janela(hwnd), l, a) {
                definir_estilo_bandeja(hwnd, true);
                win::ShowWindow(hwnd, SW_HIDE);
                win::SetWindowPos(
                    hwnd,
                    0,
                    0,
                    0,
                    0,
                    0,
                    SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                );
            }
        }
        1
    }
}

/// Esconde janelas auxiliares visíveis do processo, com as
/// exceções de diálogo, menu e dona do ícone. Sem o HWND da
/// principal guardado não roda, senão esconderia o próprio app.
pub fn esconder_auxiliares() {
    if hwnd_guardado() == 0 {
        return;
    }
    unsafe {
        win::EnumWindows(enum_auxiliar, 0);
    }
}

fn metricas_tela(hwnd: isize) -> i64 {
    unsafe {
        let l = win::GetSystemMetrics(SM_CXSCREEN) as i64;
        let a = win::GetSystemMetrics(SM_CYSCREEN) as i64;
        let dpi = win::GetDpiForWindow(hwnd) as i64;
        (l << 42) | (a << 21) | dpi
    }
}

/// Vigia de visibilidade, chamada pelo pulso da interface depois
/// de consumir segunda abertura e ações da bandeja. Janela
/// escondida que o sistema ressuscitou volta a esconder; janela
/// desejada visível que sumiu volta pelo caminho completo.
pub fn vigia_visibilidade(escala: f32) {
    let hwnd = hwnd_principal();
    if hwnd == 0 {
        return;
    }
    let metricas = metricas_tela(hwnd);
    let anteriores = METRICAS_TELA.swap(metricas, Ordering::SeqCst);
    let metricas_mudaram = anteriores != 0 && anteriores != metricas;
    let (visivel, minimizada) =
        unsafe { (win::IsWindowVisible(hwnd) != 0, win::IsIconic(hwnd) != 0) };
    match acao_janela(
        visibilidade_desejada(),
        visivel,
        minimizada,
        metricas_mudaram,
    ) {
        AcaoJanela::Esconder => {
            // Minimizar vira bandeja quando fechar para bandeja
            // está ativo; ressurreição também volta a esconder.
            if fechar_para_bandeja_ativo() || !visibilidade_desejada() {
                esconder_para_bandeja();
            }
        }
        AcaoJanela::Mostrar => mostrar_janela(escala),
        AcaoJanela::Nada => {
            if visivel && minimizada && fechar_para_bandeja_ativo() {
                esconder_para_bandeja();
            }
        }
    }
    if !visibilidade_desejada() || agora_ms() <= AUXILIARES_ATE.load(Ordering::SeqCst) {
        esconder_auxiliares();
    }
}

/// Janela mostrada há menos de 2 segundos: o pulso força
/// quadro novo nesse período para o conteúdo pintar inteiro.
pub fn mostrada_recentemente() -> bool {
    let em = MOSTRADA_EM.load(Ordering::SeqCst);
    em != 0 && agora_ms().saturating_sub(em) < 2_000
}

/// Visibilidade desejada definida antes de criar a aplicação,
/// como no Perin. Antes ela nascia verdadeira mesmo no início
/// escondido e só virava falsa dentro da interface, janela de
/// corrida em que a vigia podia mostrar o que devia esconder.
pub fn definir_visibilidade_inicial(visivel: bool) {
    VISIBILIDADE_DESEJADA.store(visivel, Ordering::SeqCst);
    if !visivel {
        ESCONDIDA_DESDE.store(agora_ms(), Ordering::SeqCst);
    }
}

/// Vigia permanente em thread própria, fora do pulso da
/// interface. Causa da moldura transparente provada na tela em
/// 24/12: a janela principal inteira, 1122 por 752, visível sem
/// pintar conteúdo. A vigia antiga só rodava no pulso do GPUI;
/// com a janela escondida o GPUI pode parar de pulsar, e uma
/// ressurreição do sistema ficava na tela sem ninguém reesconder
/// nem redesenhar. Esta thread impõe a visibilidade desejada a
/// cada 50 ms, escondendo ressurreição e varrendo auxiliares,
/// sem depender de quadro da interface.
pub fn iniciar_vigia_permanente() {
    if VIGIA_PERMANENTE.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::Builder::new()
        .name("recomp-vigia-janela".to_string())
        .spawn(|| loop {
            let hwnd = hwnd_principal();
            if hwnd != 0 && !visibilidade_desejada() {
                let metricas = metricas_tela(hwnd);
                let anteriores = METRICAS_TELA.swap(metricas, Ordering::SeqCst);
                let mudaram = anteriores != 0 && anteriores != metricas;
                let (visivel, minimizada) =
                    unsafe { (win::IsWindowVisible(hwnd) != 0, win::IsIconic(hwnd) != 0) };
                if visivel || minimizada || mudaram {
                    esconder_para_bandeja();
                } else {
                    esconder_auxiliares();
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        })
        .ok();
}

/// Arranque escondido: thread curta reescondendo se o GPUI
/// mostrar a janela depois do primeiro quadro. A janela nasce
/// com show false e focus false; isto é a rede de segurança.
pub fn vigia_arranque_escondido() {
    VISIBILIDADE_DESEJADA.store(false, Ordering::SeqCst);
    ESCONDIDA_DESDE.store(agora_ms(), Ordering::SeqCst);
    std::thread::Builder::new()
        .name("recomp-arranque-escondido".to_string())
        .spawn(|| {
            for _ in 0..60 {
                let hwnd = hwnd_principal();
                if hwnd != 0 && !visibilidade_desejada() {
                    unsafe {
                        if win::IsWindowVisible(hwnd) != 0 {
                            definir_estilo_bandeja(hwnd, true);
                            win::ShowWindow(hwnd, SW_HIDE);
                        }
                    }
                    esconder_auxiliares();
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        })
        .ok();
}

/// HWND para pai do seletor de pasta do sistema.
pub fn hwnd_para_dialogo() -> Option<isize> {
    let hwnd = hwnd_principal();
    if hwnd == 0 {
        None
    } else {
        Some(hwnd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cliente_alvo_e_correcao() {
        assert_eq!(tamanho_cliente_alvo(1120.0, 720.0, 1.0), (1120, 720));
        assert_eq!(tamanho_cliente_alvo(1120.0, 720.0, 1.25), (1400, 900));
        assert_eq!(
            correcao_cliente((1120, 720), (1120, 720), (1120, 720)),
            None
        );
        assert_eq!(
            correcao_cliente((1136, 759), (1120, 720), (1400, 900)),
            Some((1416, 939))
        );
    }

    #[test]
    fn centrada_e_fora_da_tela() {
        assert_eq!(janela_centrada((1920, 1080), (1120, 720)), (400, 180));
        assert!(janela_fora_da_tela((-2000, 0), (1120, 720), (1920, 1080)));
        assert!(!janela_fora_da_tela((100, 100), (1120, 720), (1920, 1080)));
    }

    #[test]
    fn auxiliar_e_acao() {
        assert!(auxiliar_permitido("#32770", 800, 600));
        assert!(auxiliar_permitido("#32768", 300, 400));
        assert!(!auxiliar_permitido("#32768", 800, 600));
        assert!(auxiliar_permitido("tray_icon_app", 32, 32));
        assert!(!auxiliar_permitido("tray_icon_app", 300, 400));
        assert!(!auxiliar_permitido("GPUI Window", 300, 400));
        assert!(!auxiliar_permitido("GPUI Window", 32, 32));
        assert_eq!(acao_janela(false, true, false, false), AcaoJanela::Esconder);
        assert_eq!(acao_janela(false, false, false, true), AcaoJanela::Esconder);
        assert_eq!(acao_janela(true, false, false, false), AcaoJanela::Mostrar);
        assert_eq!(acao_janela(true, true, false, false), AcaoJanela::Nada);
        assert_eq!(acao_janela(false, false, false, false), AcaoJanela::Nada);
    }
}

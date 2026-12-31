//! Interface Windows 3.0 em GPUI, idêntica à prévia normal
//! aprovada em 21/12/2026: fundo claro acinzentado, logo em
//! gradiente verde-azulado, menu lateral, cartões de estado e
//! de jogos em grade, selos Em dia e Aguardando, botão grande
//! Sincronizar agora e temas Claro, Escuro e OLED.
//!
//! Todas as telas existentes vivem nesta casca: início, meus
//! jogos, escolher jogo com busca e catálogo, registro, ajustes,
//! pareamento, atualização com download, progresso, erro com
//! motivo e tentar de novo, e modo demonstração com saída
//! visível restaurando o estado real. A regra de sync não muda:
//! quem decide é o `Service`, a interface só mostra e pede.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::Local;
use gpui::{
    canvas, div, ease_in_out, ease_out_quint, img, linear_color_stop, linear_gradient, prelude::*,
    px, relative, rgb, size, Animation, AnimationExt, AnyElement, App, Application, Bounds,
    ClipboardItem, Context, Div, ElementId, ElementInputHandler, EntityInputHandler, FocusHandle,
    FontWeight, Image, ImageFormat, KeyDownEvent, ObjectFit, Pixels, Point, ScrollHandle,
    SharedString, TitlebarOptions, UTF16Selection, Window, WindowBounds, WindowOptions,
};
use recomp_sync::config::Config;
use recomp_sync::i18n::Translator;
use recomp_sync::profiles::{self, GameProfile};
use recomp_sync::service::{GameState, ResolvedEntry, Service};
use recomp_sync::updater::{self, UpdateInfo};
use recomp_sync::{autostart, covers, initial, paths, recompa, wifi};

use crate::ui_tray::{self, Tray, TrayAction};

const KOFI_URL: &str = "https://ko-fi.com/harleynascimento";
const CATALOG_PAGE: usize = 50;

// ----------------------------------------------------------------
// Temas da prévia aprovada: Claro, Escuro e OLED. O tema mora em
// arquivo próprio da interface, na pasta de dados; a config do
// Service recebe light ou dark para continuar coerente. Nomes
// antigos do visual descartado migram para Escuro, sem aparecer.
// ----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tema {
    Claro,
    Escuro,
    Oled,
}

#[derive(Debug, Clone, Copy)]
struct Paleta {
    fundo: u32,
    borda_hover: u32,
    texto: u32,
    suave: u32,
    acento: u32,
    acento2: u32,
    sobre_acento: u32,
    ok: u32,
    ok_bg: u32,
    aviso: u32,
    aviso_bg: u32,
    pilula_bg: u32,
    pilula_fg: u32,
    vermelho: u32,
    trilho: u32,
    campo: u32,
    // Liquid Glass (aparencia vidro, ortogonal ao tema): fundo em
    // degrade, cartoes e menu lateral translucidos em RGBA e raio
    // maior, nos valores da previa aprovada. No modo normal os
    // RGBA sao os mesmos solidos de sempre com alfa cheio.
    vidro: bool,
    fundo_de: u32,
    fundo_para: u32,
    cartao_rgba: u32,
    cartao2_rgba: u32,
    lateral_rgba: u32,
    borda_rgba: u32,
    raio_cartao: f32,
}

impl Tema {
    fn paleta(self, vidro: bool) -> Paleta {
        let mut p = match self {
            Tema::Claro => Paleta {
                fundo: 0xf4f6f8,
                borda_hover: 0xb9cbd4,
                texto: 0x16232b,
                suave: 0x5d6f7a,
                acento: 0x0e7c86,
                acento2: 0x35c4a0,
                sobre_acento: 0xffffff,
                ok: 0x1a9e54,
                ok_bg: 0xe7f7ee,
                aviso: 0xd97706,
                aviso_bg: 0xfdf0e0,
                pilula_bg: 0xe6f4f5,
                pilula_fg: 0x0e7c86,
                vermelho: 0xc0392b,
                trilho: 0xdde4ea,
                campo: 0xffffff,
                vidro: false,
                fundo_de: 0xf4f6f8,
                fundo_para: 0xf4f6f8,
                cartao_rgba: 0xffffffff,
                cartao2_rgba: 0xeef3f5ff,
                lateral_rgba: 0xffffffff,
                borda_rgba: 0xdde4eaff,
                raio_cartao: 16.0,
            },
            Tema::Escuro => Paleta {
                fundo: 0x12181e,
                borda_hover: 0x3a4a58,
                texto: 0xeef4f7,
                suave: 0x9fb0bc,
                acento: 0x2bb3bf,
                acento2: 0x35c4a0,
                sobre_acento: 0x04262b,
                ok: 0x4cc38a,
                ok_bg: 0x143527,
                aviso: 0xe8a33d,
                aviso_bg: 0x3a2a12,
                pilula_bg: 0x17333a,
                pilula_fg: 0x2bb3bf,
                vermelho: 0xff7a7a,
                trilho: 0x2a3642,
                campo: 0x12181e,
                vidro: false,
                fundo_de: 0x12181e,
                fundo_para: 0x12181e,
                cartao_rgba: 0x1b242eff,
                cartao2_rgba: 0x232f3aff,
                lateral_rgba: 0x161f28ff,
                borda_rgba: 0x2a3642ff,
                raio_cartao: 16.0,
            },
            Tema::Oled => Paleta {
                fundo: 0x000000,
                borda_hover: 0x3d3d3d,
                texto: 0xf5f5f5,
                suave: 0xa8a8a8,
                acento: 0x2bb3bf,
                acento2: 0x35c4a0,
                sobre_acento: 0x04262b,
                ok: 0x4cc38a,
                ok_bg: 0x0d281a,
                aviso: 0xe8a33d,
                aviso_bg: 0x2e2008,
                pilula_bg: 0x0d2b30,
                pilula_fg: 0x2bb3bf,
                vermelho: 0xff7a7a,
                trilho: 0x262626,
                campo: 0x0a0a0a,
                vidro: false,
                fundo_de: 0x000000,
                fundo_para: 0x000000,
                cartao_rgba: 0x0a0a0aff,
                cartao2_rgba: 0x141414ff,
                lateral_rgba: 0x000000ff,
                borda_rgba: 0x262626ff,
                raio_cartao: 16.0,
            },
        };
        if vidro {
            // Liquid Glass da previa aprovada, mesma estrutura e
            // mesmo menu lateral: so o material muda. Claro usa
            // os valores exatos da previa (degrade claro, vidro
            // branco 42%, borda branca 75%, texto #102a2e, pilula
            // verde #dcfce7/#166534, raio 24). Escuro e OLED
            // mantem texto e icones legiveis sobre o vidro, sem
            // controle sumindo no preto.
            p.vidro = true;
            p.raio_cartao = 24.0;
            match self {
                Tema::Claro => {
                    p.fundo_de = 0xdff7f2;
                    p.fundo_para = 0xf7e8ff;
                    p.cartao_rgba = 0xffffff6b;
                    p.cartao2_rgba = 0xffffff8c;
                    p.lateral_rgba = 0xffffff59;
                    p.borda_rgba = 0xffffffbf;
                    p.texto = 0x102a2e;
                    p.suave = 0x3d5a5e;
                    p.acento = 0x0f766e;
                    p.acento2 = 0x14b8a6;
                    p.ok = 0x166534;
                    p.ok_bg = 0xdcfce7;
                    p.pilula_bg = 0xdcfce7;
                    p.pilula_fg = 0x166534;
                    p.campo = 0xffffff;
                }
                Tema::Escuro => {
                    p.fundo_de = 0x0b2530;
                    p.fundo_para = 0x241a3d;
                    p.cartao_rgba = 0xffffff24;
                    p.cartao2_rgba = 0xffffff33;
                    p.lateral_rgba = 0xffffff1a;
                    p.borda_rgba = 0xffffff40;
                    p.texto = 0xf2f8f7;
                    p.suave = 0xc3d4d6;
                }
                Tema::Oled => {
                    p.fundo_de = 0x000000;
                    p.fundo_para = 0x07161a;
                    p.cartao_rgba = 0xffffff17;
                    p.cartao2_rgba = 0xffffff24;
                    p.lateral_rgba = 0xffffff0f;
                    p.borda_rgba = 0xffffff38;
                    p.texto = 0xf5f5f5;
                    p.suave = 0xbdbdbd;
                }
            }
        }
        p
    }

    fn nome(self) -> &'static str {
        match self {
            Tema::Claro => "claro",
            Tema::Escuro => "escuro",
            Tema::Oled => "oled",
        }
    }

    fn de_nome(nome: &str) -> Option<Tema> {
        match nome.trim() {
            "claro" | "light" => Some(Tema::Claro),
            "escuro" | "dark" => Some(Tema::Escuro),
            "oled" => Some(Tema::Oled),
            // Visual descartado: migra sem mostrar nome antigo.
            "arcade" | "crt" | "sunset84" => Some(Tema::Escuro),
            _ => None,
        }
    }

    fn chave(self) -> &'static str {
        match self {
            Tema::Claro => "theme.light",
            Tema::Escuro => "theme.dark",
            Tema::Oled => "theme.oled",
        }
    }

    fn config(self) -> &'static str {
        match self {
            Tema::Claro => "light",
            Tema::Escuro | Tema::Oled => "dark",
        }
    }
}

fn arquivo_tema() -> PathBuf {
    paths::data_dir().join("ui-theme.txt")
}

/// Tema atual: arquivo próprio da interface; sem ele, o tema da
/// config, e sem config o Claro da prévia aprovada.
fn carregar_tema(tema_config: &str) -> Tema {
    if let Ok(texto) = std::fs::read_to_string(arquivo_tema()) {
        if let Some(tema) = Tema::de_nome(&texto) {
            return tema;
        }
    }
    Tema::de_nome(tema_config).unwrap_or(Tema::Claro)
}

fn gravar_tema(tema: Tema) {
    let caminho = arquivo_tema();
    if let Some(pai) = caminho.parent() {
        let _ = std::fs::create_dir_all(pai);
    }
    let _ = std::fs::write(caminho, tema.nome());
}

fn degrade(angulo: f32, de: u32, para: u32) -> gpui::Background {
    linear_gradient(
        angulo,
        linear_color_stop(rgb(de), 0.0),
        linear_color_stop(rgb(para), 1.0),
    )
}

// ----------------------------------------------------------------
// Tipos da casca
// ----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Aba {
    Inicio,
    MeusJogos,
    Ligacao,
    Registro,
    Ajustes,
}

impl Aba {
    fn indice(self) -> u64 {
        match self {
            Aba::Inicio => 0,
            Aba::MeusJogos => 1,
            Aba::Ligacao => 2,
            Aba::Registro => 3,
            Aba::Ajustes => 4,
        }
    }
    fn chave(self) -> &'static str {
        match self {
            Aba::Inicio => "nav.home",
            Aba::MeusJogos => "nav.my_games",
            Aba::Ligacao => "nav.connection",
            Aba::Registro => "nav.log",
            Aba::Ajustes => "nav.settings",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Campo {
    Busca,
    Wifi,
    Nome,
    Id,
    Pasta,
    SavePc,
    Processos,
    Include,
    SaveAndroid,
    PacoteAndroid,
}

enum Dialogo {
    Nenhum,
    Jogo(GameDialog),
    Inicial {
        game_id: String,
    },
    Backups {
        game_id: String,
        nome: String,
        items: Vec<recomp_sync::sync_core::BackupInfo>,
        selecionado: Option<usize>,
        restaurando: bool,
    },
    Wifi {
        texto: String,
        atual: Option<String>,
    },
    Escolher,
    Atualizacao,
    Previa {
        game_id: String,
        nome: String,
        preview: recomp_sync::sync_core::SyncPreview,
    },
    Diagnostico {
        checks: Vec<recomp_sync::service::DiagnosticCheck>,
    },
    Confirmar(ConfirmDialog),
}

#[derive(Debug, Clone)]
struct ConfirmDialog {
    titulo: String,
    corpo: String,
    rotulo: String,
    acao: ConfirmAction,
}

#[derive(Debug, Clone)]
enum ConfirmAction {
    Fechar,
    RemoverJogo {
        game_id: String,
        nome: String,
    },
    RefazerInicial {
        game_id: String,
    },
    RestaurarBackup {
        game_id: String,
        stamp: String,
    },
    ConfirmarCompatESync {
        game_id: String,
        nome: String,
        enabled: bool,
        configured: bool,
        status: String,
    },
    AdicionarNaoVerificado {
        port: recompa::Port,
    },
}

struct GameDialog {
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

fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true;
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

fn fmt_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn agora_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Mensagem de estado pronta do Service, em português técnico,
/// traduzida na interface por mapeamento de textos conhecidos.
/// Mensagem desconhecida aparece como veio, sem inventar.
fn traduzir_mensagem_estado(tr: &Translator, mensagem: &str) -> String {
    let chave = match mensagem.trim() {
        "O jogo está aberto - o sync espera ele fechar."
        | "O jogo está aberto — o sync espera ele fechar." => Some("state.game_open_wait"),
        "Jogo fechado - a enviar o save..." | "Jogo fechado — a enviar o save..." => {
            Some("state.game_closed_sending")
        }
        "Jogo aberto - sync adiado para quando fechar."
        | "Jogo aberto — sync adiado para quando fechar." => Some("state.game_open_deferred"),
        "Escolha de qual aparelho vem o save do primeiro sync." => {
            Some("state.choose_initial_source")
        }
        "Aguardando o save do PC para o primeiro sync." => Some("state.waiting_pc_initial"),
        "Aguardando o save do celular para o primeiro sync." => Some("state.waiting_phone_initial"),
        "jogo não configurado" => Some("msg.game_not_configured"),
        "serviços do jogo não arrancaram" => Some("msg.game_services_not_started"),
        _ => None,
    };
    match chave {
        Some(chave) => tr.tr(chave),
        None => mensagem.to_string(),
    }
}

// Estados assíncronos, thread para interface por canal.
enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(UpdateInfo),
    Failed(String),
}

enum DownloadState {
    Idle,
    Downloading { done: u64, total: Option<u64> },
    Done(PathBuf),
    Failed(String),
}

enum CatalogState {
    Idle,
    Loading,
    Loaded(recompa::Loaded),
}

enum CapaEstado {
    Carregando,
    Pronta(Arc<Image>),
    SemCapa,
    FalhaDefinitiva,
}

enum MensagemUi {
    Capa(String, Option<Arc<Image>>, bool),
    PastaEscolhida(Option<PathBuf>),
    Restaurado(Result<Vec<String>, String>),
    Exportado(Result<(PathBuf, usize, usize), String>),
    InicialFeito(String, bool),
}

struct CacheUi {
    versao: u64,
    cfg: Option<Arc<Config>>,
    entradas: Option<Rc<Vec<ResolvedEntry>>>,
    idioma: String,
    tr: Option<Translator>,
}

pub struct UiApp {
    svc: Arc<Service>,
    aba: Aba,
    geracao: u64,
    tema: Tema,
    vidro: bool,
    // Cache R3 da interface, chaveado pela versao de estado do
    // Service: config, entradas resolvidas e tradutor sao
    // remontados so quando a versao muda, nao a cada quadro nem
    // a cada chamada dentro do mesmo quadro.
    cache: RefCell<CacheUi>,
    demo_ativo: bool,
    dialogo: Dialogo,
    dialogo_fechando_desde: Option<Instant>,
    flash: Option<(String, Instant)>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    dialogo_scroll: ScrollHandle,
    campo_ativo: Option<Campo>,
    cursor: usize,
    marcado: Option<(usize, usize)>,
    busca: String,
    registro_expandido: bool,
    catalogo_mostrados: usize,
    catalogo: Arc<Mutex<CatalogState>>,
    capas: HashMap<String, CapaEstado>,
    msg_tx: Sender<MensagemUi>,
    msg_rx: Receiver<MensagemUi>,
    update_state: Arc<Mutex<UpdateState>>,
    update_checked_once: bool,
    download_state: Arc<Mutex<DownloadState>>,
    tray: Option<Tray>,
    tray_falhou_aviso: bool,
    quit_requested: Arc<std::sync::atomic::AtomicBool>,
    show_rx: Receiver<()>,
    jogo_selecionado: usize,
    autostart: Option<bool>,
    ultima_versao_ui: u64,
    ultimo_flash: bool,
}

impl UiApp {
    fn new(
        cx: &mut Context<Self>,
        svc: Arc<Service>,
        demo: bool,
        start_hidden: bool,
        show_rx: Receiver<()>,
    ) -> Self {
        let cfg_inicial = svc.config_snapshot();
        let tema = carregar_tema(&cfg_inicial.theme);
        let vidro = cfg_inicial.appearance == "glass";
        let (msg_tx, msg_rx) = channel::<MensagemUi>();
        let tr = Translator::new(Some(&cfg_inicial.language));
        let tray = Tray::criar(&tr);
        let tray_falhou = tray.failed;
        if start_hidden && !tray.failed {
            ui_tray::vigia_arranque_escondido();
        }
        UiApp {
            svc,
            aba: Aba::Inicio,
            geracao: 0,
            tema,
            vidro,
            cache: RefCell::new(CacheUi {
                versao: u64::MAX,
                cfg: None,
                entradas: None,
                idioma: String::new(),
                tr: None,
            }),
            demo_ativo: demo,
            dialogo: Dialogo::Nenhum,
            dialogo_fechando_desde: None,
            flash: None,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            dialogo_scroll: ScrollHandle::new(),
            campo_ativo: None,
            cursor: 0,
            marcado: None,
            busca: String::new(),
            registro_expandido: false,
            catalogo_mostrados: CATALOG_PAGE,
            catalogo: Arc::new(Mutex::new(CatalogState::Idle)),
            capas: HashMap::new(),
            msg_tx,
            msg_rx,
            update_state: Arc::new(Mutex::new(UpdateState::Idle)),
            update_checked_once: false,
            download_state: Arc::new(Mutex::new(DownloadState::Idle)),
            tray: Some(tray),
            tray_falhou_aviso: tray_falhou,
            quit_requested: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            show_rx,
            jogo_selecionado: 0,
            autostart: None,
            ultima_versao_ui: 0,
            ultimo_flash: false,
        }
    }

    fn tr(&self) -> Translator {
        // R3: idioma lido sem clonar a config; tradutor em cache
        // ate o idioma mudar.
        let idioma = self.svc.language();
        let mut cache = self.cache.borrow_mut();
        if cache.idioma != idioma || cache.tr.is_none() {
            cache.tr = Some(Translator::new(Some(&idioma)));
            cache.idioma = idioma;
        }
        cache.tr.clone().expect("tradutor em cache")
    }

    fn paleta(&self) -> Paleta {
        self.tema.paleta(self.vidro)
    }

    /// Config em cache por versao de estado (R3). Toda mutacao
    /// de config sobe a versao em Service::update_config, por
    /// isso o cache nunca mostra config velha.
    fn cfg_rc(&self) -> Arc<Config> {
        let versao = self.svc.ui_version();
        let mut cache = self.cache.borrow_mut();
        if cache.versao != versao {
            cache.versao = versao;
            cache.cfg = None;
            cache.entradas = None;
        }
        if cache.cfg.is_none() {
            cache.cfg = Some(self.svc.config_snapshot());
        }
        Arc::clone(cache.cfg.as_ref().expect("config em cache"))
    }

    /// Entradas resolvidas em cache pela mesma versao (R3):
    /// resolver perfil por jogo a cada quadro era clone repetido
    /// do mesmo estado.
    fn entradas_rc(&self) -> Rc<Vec<ResolvedEntry>> {
        let versao = self.svc.ui_version();
        let mut cache = self.cache.borrow_mut();
        if cache.versao != versao {
            cache.versao = versao;
            cache.cfg = None;
            cache.entradas = None;
        }
        if cache.entradas.is_none() {
            cache.entradas = Some(Rc::new(self.svc.game_entries()));
        }
        Rc::clone(cache.entradas.as_ref().expect("entradas em cache"))
    }

    fn flash(&mut self, texto: String) {
        self.flash = Some((texto, Instant::now()));
    }

    /// Fecha painel sobreposto com fade curto (3.0.2): o X, o
    /// Escape e os botões de fechar passam por aqui. O poll
    /// remove o diálogo ao fim da animação.
    fn fechar_dialogo(&mut self) {
        if !matches!(self.dialogo, Dialogo::Nenhum) && self.dialogo_fechando_desde.is_none() {
            self.dialogo_fechando_desde = Some(Instant::now());
            self.campo_ativo = None;
        }
    }

    fn ir_para(&mut self, aba: Aba) {
        if self.aba != aba {
            self.aba = aba;
            self.geracao += 1;
            self.campo_ativo = None;
            self.registro_expandido = false;
        }
    }

    // ------------------------------------------------------------
    // Lógica de estado herdada da casca anterior, sem mudar regra
    // ------------------------------------------------------------

    fn status_text(tr: &Translator, status: &str) -> String {
        let key = match status {
            "synced" => "status.synced",
            "syncing" => "status.syncing",
            "open" => "status.open",
            "pending" => "status.pending",
            "awaiting_initial" => "status.awaiting_initial",
            "wifi_blocked" => "status.wifi_blocked",
            "disabled" => "status.disabled",
            "conflict" => "status.conflict",
            "error" => "status.error",
            _ => "status.never",
        };
        tr.tr(key)
    }

    fn effective_status(status: &str, wifi_blocked: bool) -> &str {
        if wifi_blocked && !matches!(status, "open" | "syncing" | "error") {
            "wifi_blocked"
        } else {
            status
        }
    }

    /// Selo do cartão de jogo da prévia: Em dia ou Aguardando.
    fn selo(tr: &Translator, status: &str) -> String {
        match status {
            "synced" => tr.tr("seal.up_to_date"),
            _ => tr.tr("seal.waiting"),
        }
    }

    fn initial_button(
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

    fn fmt_last_sync(tr: &Translator, when: Option<chrono::NaiveDateTime>) -> String {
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

    fn fmt_last_sync_curto(tr: &Translator, when: Option<chrono::NaiveDateTime>) -> String {
        let Some(when) = when else {
            return tr.tr("card.last_sync_never");
        };
        let today = Local::now().date_naive();
        let day = when.date();
        let hour = when.format("%H:%M").to_string();
        if day == today {
            tr.t("home.last_sync_today", &[("hour", &hour)])
        } else if (today - day).num_days() == 1 {
            tr.t("home.last_sync_yesterday", &[("hour", &hour)])
        } else {
            tr.t(
                "home.last_sync_date",
                &[("date", &when.format("%d/%m").to_string()), ("hour", &hour)],
            )
        }
    }

    fn direction_text(tr: &Translator, direction: Option<&str>) -> String {
        let key = match direction {
            Some("PC") => "dir.pc",
            Some("Celular") => "dir.phone",
            Some("ambos") => "dir.both",
            Some("iguais") => "dir.same",
            _ => return String::new(),
        };
        tr.tr(key)
    }

    fn phone_line(&self, tr: &Translator) -> String {
        match self.svc.phone_last_seen() {
            Some((ip, when)) => {
                let ago = (agora_epoch() - when) as i64;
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

    fn wifi_label(&self, tr: &Translator) -> (String, &'static str) {
        let cfg = self.cfg_rc();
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

    fn run_initial_sync(&mut self, game_id: &str, source: &str) {
        let svc = Arc::clone(&self.svc);
        let gid = game_id.to_string();
        let src = source.to_string();
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            let done = svc.choose_initial_sync(&gid, &src);
            let _ = tx.send(MensagemUi::InicialFeito(src, done));
        });
    }

    fn on_sync_button(
        &mut self,
        gid: &str,
        name: &str,
        enabled: bool,
        configured: bool,
        status: &str,
    ) {
        let tr = self.tr();
        if !self.svc.wifi_ok() {
            self.svc.log(&format!(
                "[ui] sincronização recusada ({name}): fora da Wi-Fi permitida"
            ));
            self.flash(tr.tr("msg.wifi_blocked_sync"));
            return;
        }
        let (state, source) = self.svc.initial_status(gid);
        let (compat, note) = self.svc.compatibility_of(gid);
        if compat == profiles::COMPAT_UNKNOWN
            && !self.svc.is_compat_confirmed(gid)
            && !(state == initial::STATE_AWAITING && source.as_deref() == Some("android"))
        {
            self.svc.log(&format!(
                "[ui] compatibilidade do save não verificada ({name}) - a pedir confirmação"
            ));
            self.dialogo = Dialogo::Confirmar(ConfirmDialog {
                titulo: tr.tr("confirm.compat_title"),
                corpo: tr.t("confirm.compat_body", &[("name", name), ("note", &note)]),
                rotulo: tr.tr("dialog.yes"),
                acao: ConfirmAction::ConfirmarCompatESync {
                    game_id: gid.to_string(),
                    nome: name.to_string(),
                    enabled,
                    configured,
                    status: status.to_string(),
                },
            });
            return;
        }
        match state.as_str() {
            initial::STATE_PENDING => {
                self.dialogo = Dialogo::Inicial {
                    game_id: gid.to_string(),
                };
            }
            initial::STATE_AWAITING if source.as_deref() == Some("pc") => {
                self.svc
                    .log(&format!("[ui] sync inicial (origem: PC) - {name}"));
                self.run_initial_sync(gid, "pc");
            }
            initial::STATE_AWAITING => {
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

    // ------------------------------------------------------------
    // Capas fora da interface (otimização 8 e índice 23)
    // ------------------------------------------------------------

    fn garantir_capa(&mut self, entry: &ResolvedEntry) {
        let game_id = entry.game_id().to_string();
        if self.capas.contains_key(&game_id) {
            return;
        }
        self.capas.insert(game_id.clone(), CapaEstado::Carregando);
        let profile = entry.profile.clone();
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            let resultado = resolver_capa(&profile);
            let _ = tx.send(MensagemUi::Capa(game_id, resultado.0, resultado.1));
        });
    }

    fn capa(&self, game_id: &str) -> Option<Arc<Image>> {
        match self.capas.get(game_id) {
            Some(CapaEstado::Pronta(img)) => Some(Arc::clone(img)),
            _ => None,
        }
    }

    // ------------------------------------------------------------
    // Catálogo e atualização
    // ------------------------------------------------------------

    fn garantir_catalogo(&mut self, forcar: bool) {
        let mut estado = self.catalogo.lock().unwrap();
        if matches!(*estado, CatalogState::Loading) {
            return;
        }
        if matches!(*estado, CatalogState::Loaded(_)) && !forcar {
            return;
        }
        *estado = CatalogState::Loading;
        drop(estado);
        let catalogo = Arc::clone(&self.catalogo);
        std::thread::spawn(move || {
            let loaded = recompa::load(&paths::data_dir().join("catalog"), forcar);
            *catalogo.lock().unwrap() = CatalogState::Loaded(loaded);
        });
    }

    fn start_update_check(&mut self, manual: bool) {
        {
            let mut estado = self.update_state.lock().unwrap();
            if matches!(*estado, UpdateState::Checking) {
                return;
            }
            *estado = UpdateState::Checking;
        }
        if manual {
            self.dialogo = Dialogo::Atualizacao;
        }
        let tr = self.tr();
        let estado = Arc::clone(&self.update_state);
        std::thread::spawn(move || {
            let resultado =
                updater::check_for_update(&tr, recomp_sync::VERSION, Duration::from_secs(15));
            let novo = match resultado {
                Ok(Some(info)) => UpdateState::Available(info),
                Ok(None) => UpdateState::UpToDate,
                Err(e) => UpdateState::Failed(e.to_string()),
            };
            *estado.lock().unwrap() = novo;
        });
    }

    fn start_download(&mut self, info: UpdateInfo) {
        {
            let mut estado = self.download_state.lock().unwrap();
            if matches!(*estado, DownloadState::Downloading { .. }) {
                return;
            }
            *estado = DownloadState::Downloading {
                done: 0,
                total: info.asset_size,
            };
        }
        let tr = self.tr();
        let estado = Arc::clone(&self.download_state);
        std::thread::spawn(move || {
            let estado_cb = Arc::clone(&estado);
            let progresso = move |done: u64, total: Option<u64>| {
                *estado_cb.lock().unwrap() = DownloadState::Downloading { done, total };
            };
            let resultado = updater::download_update(
                &tr,
                &info.download_url,
                None,
                Some(&info.asset_name),
                info.asset_size,
                Some(&progresso),
                Duration::from_secs(120),
            );
            let novo = match resultado {
                Ok(path) => DownloadState::Done(path),
                Err(e) => DownloadState::Failed(e.to_string()),
            };
            *estado.lock().unwrap() = novo;
        });
    }

    // ------------------------------------------------------------
    // Pulso: consome sinais antes da vigia de visibilidade
    // ------------------------------------------------------------

    fn pulso(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let escala = window.scale_factor();
        let mut mudou = false;
        // Segunda abertura e ações da bandeja primeiro, para a
        // vigia não desfazer o clique no atalho.
        if recomp_sync::single_instance::sinal_mostrar_pendente() {
            ui_tray::mostrar_janela(escala);
            mudou = true;
        }
        while self.show_rx.try_recv().is_ok() {
            ui_tray::mostrar_janela(escala);
            mudou = true;
        }
        if let Some(tray) = &self.tray {
            for acao in tray.poll() {
                mudou = true;
                match acao {
                    TrayAction::Show => ui_tray::mostrar_janela(escala),
                    TrayAction::SyncNow => {
                        let svc = Arc::clone(&self.svc);
                        std::thread::spawn(move || {
                            svc.sync_now(None);
                        });
                    }
                    TrayAction::Quit => {
                        self.quit_requested
                            .store(true, std::sync::atomic::Ordering::SeqCst);
                        cx.quit();
                    }
                }
            }
        }
        while let Ok(msg) = self.msg_rx.try_recv() {
            mudou = true;
            self.tratar_mensagem(msg, cx);
        }
        if !self.update_checked_once {
            self.update_checked_once = true;
            self.start_update_check(false);
        }
        if let Some(desde) = self.dialogo_fechando_desde {
            if desde.elapsed() >= Duration::from_millis(160) {
                self.dialogo = Dialogo::Nenhum;
                self.dialogo_fechando_desde = None;
                mudou = true;
            } else {
                mudou = true;
            }
        }
        // Flash expira em 4 segundos.
        let flash_ativo = match &self.flash {
            Some((_, quando)) => quando.elapsed() < Duration::from_secs(4),
            None => false,
        };
        if !flash_ativo && self.flash.is_some() {
            self.flash = None;
            mudou = true;
        }
        if flash_ativo != self.ultimo_flash {
            self.ultimo_flash = flash_ativo;
            mudou = true;
        }
        let versao = self.svc.ui_version();
        if versao != self.ultima_versao_ui {
            self.ultima_versao_ui = versao;
            mudou = true;
        }
        ui_tray::vigia_visibilidade(escala);
        ui_tray::corrigir_area_cliente(escala);
        if mudou || ui_tray::mostrada_recentemente() {
            // Quadro novo garantido ao mostrar: sem isto a
            // janela restaurada da bandeja pode ficar como
            // moldura transparente sem pintar o conteúdo.
            window.refresh();
            cx.notify();
        }
    }

    fn tratar_mensagem(&mut self, msg: MensagemUi, _cx: &mut Context<Self>) {
        let tr = self.tr();
        match msg {
            MensagemUi::Capa(game_id, imagem, definitiva) => {
                let estado = match imagem {
                    Some(img) => CapaEstado::Pronta(img),
                    None if definitiva => CapaEstado::FalhaDefinitiva,
                    None => CapaEstado::SemCapa,
                };
                self.capas.insert(game_id, estado);
            }
            MensagemUi::PastaEscolhida(pasta) => {
                if let (Some(pasta), Dialogo::Jogo(dlg)) = (pasta, &mut self.dialogo) {
                    dlg.game_folder = pasta.to_string_lossy().to_string();
                }
            }
            MensagemUi::Restaurado(resultado) => {
                if let Dialogo::Backups { restaurando, .. } = &mut self.dialogo {
                    *restaurando = false;
                }
                match resultado {
                    Ok(_) => self.flash(tr.tr("backups.restored")),
                    Err(e) => self.flash(format!("{}: {e}", tr.tr("backups.restore_failed"))),
                }
            }
            MensagemUi::Exportado(resultado) => match resultado {
                Ok((path, _, _)) => {
                    self.dialogo = Dialogo::Confirmar(ConfirmDialog {
                        titulo: tr.tr("export.done_title"),
                        corpo: tr.t("confirm.export_body", &[("path", &path.to_string_lossy())]),
                        rotulo: tr.tr("dialog.close"),
                        acao: ConfirmAction::Fechar,
                    });
                }
                Err(e) => {
                    self.dialogo = Dialogo::Confirmar(ConfirmDialog {
                        titulo: tr.tr("export.failed_title"),
                        corpo: tr.t("confirm.export_failed_body", &[("error", &e)]),
                        rotulo: tr.tr("dialog.close"),
                        acao: ConfirmAction::Fechar,
                    });
                }
            },
            MensagemUi::InicialFeito(origem, done) => {
                self.fechar_dialogo();
                if done {
                    if origem == "pc" {
                        self.flash(tr.tr("msg.first_sync_done_pc"));
                    } else {
                        self.flash(tr.tr("msg.first_sync_done_phone"));
                    }
                } else {
                    self.flash(tr.tr("msg.first_sync_waiting"));
                }
            }
        }
    }
}

/// Resolve a capa fora da interface: índice enxuto primeiro,
/// catálogo completo só sem índice fresco, cache em disco ou
/// download, decodificação e miniatura de 768 px na thread.
/// Devolve a imagem pronta e se a falha é definitiva na sessão.
fn resolver_capa(profile: &GameProfile) -> (Option<Arc<Image>>, bool) {
    let catalog_dir = paths::data_dir().join("catalog");
    let url = match recompa::load_cover_index(&catalog_dir) {
        Some(ports) => covers::cover_url_in_ports(profile, &ports),
        None => {
            let loaded = recompa::load(&catalog_dir, false);
            covers::cover_url_for_profile(profile, &loaded)
        }
    };
    let Some(url) = url else {
        return (None, false);
    };
    let path = covers::cache_path_for_url(&url);
    if !path.exists() && covers::download_cover(&url).is_err() {
        return (None, true);
    }
    match miniatura_capa(&path) {
        Some(img) => (Some(img), false),
        None => (None, true),
    }
}

/// Largura mínima da maior palavra: quebra só entre palavras,
/// nunca letra por letra nem no meio de uma palavra. Padrão
/// provado no Perin: com mínimo zero o flex espreme o texto
/// e ele quebra na vertical.
fn largura_maior_palavra(texto: &str, tamanho: f32) -> f32 {
    let maior = texto
        .split(|c: char| c.is_whitespace() || c == '·')
        .map(|p| p.chars().count())
        .max()
        .unwrap_or(0) as f32;
    maior * tamanho * 0.58
}

fn miniatura_capa(path: &std::path::Path) -> Option<Arc<Image>> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path).ok()?;
    let hash = format!("{:x}", Sha256::digest(&bytes));
    let cache = paths::data_dir()
        .join("covers")
        .join("thumbs")
        .join(format!("{}-768.png", &hash[..32]));
    if let Ok(png) = std::fs::read(&cache) {
        if image::load_from_memory(&png).is_ok() {
            return Some(Arc::new(Image::from_bytes(ImageFormat::Png, png)));
        }
    }
    let imagem = image::load_from_memory(&bytes).ok()?;
    // 768 px com Lanczos3: a capa ocupa o cartão inteiro e
    // 144 px esticados ficavam pixelados. Sem ampliar capa
    // menor que isso.
    let mini = if imagem.width() > 768 || imagem.height() > 768 {
        imagem.resize(768, 768, image::imageops::FilterType::Lanczos3)
    } else {
        imagem
    };
    let mut png: Vec<u8> = Vec::new();
    mini.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    if let Some(parent) = cache.parent() {
        let _ = std::fs::create_dir_all(parent);
        let tmp = cache.with_extension("png.tmp");
        if std::fs::write(&tmp, &png).is_ok() {
            let _ = std::fs::rename(tmp, &cache);
        }
    }
    Some(Arc::new(Image::from_bytes(ImageFormat::Png, png)))
}

fn abrir_url(url: &str) {
    let url = url.to_string();
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    });
}

// ----------------------------------------------------------------
// Entrada de texto: foco único, cursor em caracteres, handler do
// sistema para acento e AltGr, atalhos de edição completos.
// ----------------------------------------------------------------

fn byte_pos(texto: &str, chars: usize) -> usize {
    texto
        .char_indices()
        .nth(chars)
        .map(|(i, _)| i)
        .unwrap_or(texto.len())
}

fn chars_para_utf16(texto: &str, chars: usize) -> usize {
    texto.chars().take(chars).map(|c| c.len_utf16()).sum()
}

fn utf16_para_chars(texto: &str, utf16: usize) -> usize {
    let mut acumulado = 0usize;
    for (i, c) in texto.chars().enumerate() {
        if acumulado >= utf16 {
            return i;
        }
        acumulado += c.len_utf16();
    }
    texto.chars().count()
}

impl UiApp {
    fn valor_campo(&self, campo: Campo) -> &str {
        match campo {
            Campo::Busca => &self.busca,
            Campo::Wifi => match &self.dialogo {
                Dialogo::Wifi { texto, .. } => texto,
                _ => "",
            },
            Campo::Nome => match &self.dialogo {
                Dialogo::Jogo(d) => &d.name,
                _ => "",
            },
            Campo::Id => match &self.dialogo {
                Dialogo::Jogo(d) => &d.game_id,
                _ => "",
            },
            Campo::Pasta => match &self.dialogo {
                Dialogo::Jogo(d) => &d.game_folder,
                _ => "",
            },
            Campo::SavePc => match &self.dialogo {
                Dialogo::Jogo(d) => &d.pc_save_rel,
                _ => "",
            },
            Campo::Processos => match &self.dialogo {
                Dialogo::Jogo(d) => &d.pc_process_names,
                _ => "",
            },
            Campo::Include => match &self.dialogo {
                Dialogo::Jogo(d) => &d.include,
                _ => "",
            },
            Campo::SaveAndroid => match &self.dialogo {
                Dialogo::Jogo(d) => &d.android_save_path,
                _ => "",
            },
            Campo::PacoteAndroid => match &self.dialogo {
                Dialogo::Jogo(d) => &d.android_package,
                _ => "",
            },
        }
    }

    fn valor_campo_mut(&mut self, campo: Campo) -> Option<&mut String> {
        match campo {
            Campo::Busca => Some(&mut self.busca),
            Campo::Wifi => match &mut self.dialogo {
                Dialogo::Wifi { texto, .. } => Some(texto),
                _ => None,
            },
            Campo::Nome => match &mut self.dialogo {
                Dialogo::Jogo(d) => Some(&mut d.name),
                _ => None,
            },
            Campo::Id => match &mut self.dialogo {
                Dialogo::Jogo(d) => Some(&mut d.game_id),
                _ => None,
            },
            Campo::Pasta => match &mut self.dialogo {
                Dialogo::Jogo(d) => Some(&mut d.game_folder),
                _ => None,
            },
            Campo::SavePc => match &mut self.dialogo {
                Dialogo::Jogo(d) => Some(&mut d.pc_save_rel),
                _ => None,
            },
            Campo::Processos => match &mut self.dialogo {
                Dialogo::Jogo(d) => Some(&mut d.pc_process_names),
                _ => None,
            },
            Campo::Include => match &mut self.dialogo {
                Dialogo::Jogo(d) => Some(&mut d.include),
                _ => None,
            },
            Campo::SaveAndroid => match &mut self.dialogo {
                Dialogo::Jogo(d) => Some(&mut d.android_save_path),
                _ => None,
            },
            Campo::PacoteAndroid => match &mut self.dialogo {
                Dialogo::Jogo(d) => Some(&mut d.android_package),
                _ => None,
            },
        }
    }

    fn focar_campo(&mut self, campo: Campo) {
        self.campo_ativo = Some(campo);
        self.marcado = None;
        self.cursor = self.valor_campo(campo).chars().count();
    }

    fn campos_visiveis(&self) -> Vec<Campo> {
        match &self.dialogo {
            Dialogo::Escolher => vec![Campo::Busca],
            Dialogo::Wifi { .. } => vec![Campo::Wifi],
            Dialogo::Jogo(_) => vec![
                Campo::Nome,
                Campo::Id,
                Campo::Pasta,
                Campo::SavePc,
                Campo::Processos,
                Campo::Include,
                Campo::SaveAndroid,
                Campo::PacoteAndroid,
            ],
            _ => Vec::new(),
        }
    }

    fn substituir_no_campo(&mut self, range: Option<Range<usize>>, texto: &str, marcar: bool) {
        let Some(campo) = self.campo_ativo else {
            return;
        };
        let atual = self.valor_campo(campo).to_string();
        let total = atual.chars().count();
        let (inicio, fim) = match range {
            Some(r) => (
                utf16_para_chars(&atual, r.start).min(total),
                utf16_para_chars(&atual, r.end).min(total),
            ),
            None => {
                let pos = self.cursor.min(total);
                (pos, pos)
            }
        };
        let limpo: String = texto.chars().filter(|c| *c != '\n' && *c != '\r').collect();
        let byte_inicio = byte_pos(&atual, inicio);
        let byte_fim = byte_pos(&atual, fim.max(inicio));
        if let Some(valor) = self.valor_campo_mut(campo) {
            valor.replace_range(byte_inicio..byte_fim, &limpo);
        }
        let inseridos = limpo.chars().count();
        self.cursor = inicio + inseridos;
        self.marcado = if marcar && inseridos > 0 {
            Some((inicio, inicio + inseridos))
        } else {
            None
        };
        if campo == Campo::Busca {
            self.catalogo_mostrados = CATALOG_PAGE;
        }
    }

    fn tecla(&mut self, evento: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let tecla = &evento.keystroke;
        if tecla.key == "escape" {
            if self.campo_ativo.is_some() {
                self.campo_ativo = None;
            } else if !matches!(self.dialogo, Dialogo::Nenhum) {
                self.fechar_dialogo();
            }
            cx.notify();
            return;
        }
        let Some(campo) = self.campo_ativo else {
            if tecla.key == "tab" {
                if let Some(primeiro) = self.campos_visiveis().first().copied() {
                    self.focar_campo(primeiro);
                    cx.notify();
                }
            }
            return;
        };
        if tecla.key == "tab" {
            let campos = self.campos_visiveis();
            if let Some(pos) = campos.iter().position(|c| *c == campo) {
                let passo = if tecla.modifiers.shift {
                    campos.len() - 1
                } else {
                    1
                };
                let proximo = campos[(pos + passo) % campos.len()];
                self.focar_campo(proximo);
            }
            cx.notify();
            return;
        }
        if tecla.key == "enter" {
            self.acao_enter_campo(campo, cx);
            cx.notify();
            return;
        }
        let total = self.valor_campo(campo).chars().count();
        self.cursor = self.cursor.min(total);
        if tecla.modifiers.control || tecla.modifiers.platform {
            match tecla.key.as_str() {
                "v" => {
                    if let Some(texto) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        let limpo: String =
                            texto.chars().filter(|c| *c != '\n' && *c != '\r').collect();
                        let inseridos = limpo.chars().count();
                        let pos = byte_pos(self.valor_campo(campo), self.cursor);
                        if let Some(valor) = self.valor_campo_mut(campo) {
                            valor.insert_str(pos, &limpo);
                        }
                        self.cursor += inseridos;
                    }
                }
                "c" => {
                    let texto = self.valor_campo(campo).to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(texto));
                }
                "x" => {
                    if let Some(valor) = self.valor_campo_mut(campo) {
                        let texto = std::mem::take(valor);
                        cx.write_to_clipboard(ClipboardItem::new_string(texto));
                    }
                    self.cursor = 0;
                }
                "a" => self.cursor = total,
                "backspace" => {
                    if let Some(valor) = self.valor_campo_mut(campo) {
                        valor.clear();
                    }
                    self.cursor = 0;
                }
                _ => {}
            }
            if campo == Campo::Busca {
                self.catalogo_mostrados = CATALOG_PAGE;
            }
            cx.notify();
            return;
        }
        match tecla.key.as_str() {
            "backspace" => {
                if self.cursor > 0 {
                    let pos = byte_pos(self.valor_campo(campo), self.cursor - 1);
                    if let Some(valor) = self.valor_campo_mut(campo) {
                        valor.remove(pos);
                    }
                    self.cursor -= 1;
                }
            }
            "delete" => {
                if self.cursor < total {
                    let pos = byte_pos(self.valor_campo(campo), self.cursor);
                    if let Some(valor) = self.valor_campo_mut(campo) {
                        valor.remove(pos);
                    }
                }
            }
            "left" => self.cursor = self.cursor.saturating_sub(1),
            "right" => self.cursor = (self.cursor + 1).min(total),
            "home" => self.cursor = 0,
            "end" => self.cursor = total,
            _ => {}
        }
        if campo == Campo::Busca {
            self.catalogo_mostrados = CATALOG_PAGE;
        }
        cx.notify();
    }

    fn acao_enter_campo(&mut self, campo: Campo, cx: &mut Context<Self>) {
        match campo {
            Campo::Wifi => self.salvar_wifi(cx),
            Campo::Nome
            | Campo::Id
            | Campo::Pasta
            | Campo::SavePc
            | Campo::Processos
            | Campo::Include
            | Campo::SaveAndroid
            | Campo::PacoteAndroid => self.salvar_jogo(cx),
            Campo::Busca => {}
        }
    }

    // ------------------------------------------------------------
    // Componentes
    // ------------------------------------------------------------

    fn entrada(&self, indice: u64, conteudo: Div) -> AnyElement {
        let id = ElementId::NamedInteger(
            "entrada".into(),
            self.aba.indice() * 100_000 + self.geracao * 1_000 + indice,
        );
        conteudo
            .w_full()
            .min_w_0()
            .relative()
            .with_animation(
                id,
                Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                |el, delta| el.opacity(0.85 + 0.15 * delta).top(px((1.0 - delta) * 2.0)),
            )
            .into_any_element()
    }

    fn entrada_grade(&self, indice: u64, conteudo: Div) -> AnyElement {
        let id = ElementId::NamedInteger(
            "entrada-grade".into(),
            self.aba.indice() * 100_000 + self.geracao * 1_000 + indice,
        );
        conteudo
            .flex_none()
            .relative()
            .with_animation(
                id,
                Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                |el, delta| el.opacity(0.85 + 0.15 * delta).top(px((1.0 - delta) * 2.0)),
            )
            .into_any_element()
    }

    fn texto(&self, texto: impl Into<SharedString>, tamanho: f32, cor: u32) -> AnyElement {
        let texto = texto.into();
        div()
            // Mínimo é a maior palavra, não zero e sem w_full:
            // com zero o flex espreme e quebra letra por letra.
            .min_w(px(largura_maior_palavra(texto.as_str(), tamanho)))
            .max_w_full()
            .whitespace_normal()
            .line_height(relative(1.45))
            .text_size(px(tamanho))
            .text_color(rgb(cor))
            .child(texto)
            .into_any_element()
    }

    fn texto_forte(&self, texto: impl Into<SharedString>, tamanho: f32, cor: u32) -> AnyElement {
        let texto = texto.into();
        div()
            .min_w(px(largura_maior_palavra(texto.as_str(), tamanho)))
            .max_w_full()
            .whitespace_normal()
            .line_height(relative(1.45))
            .text_size(px(tamanho))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(cor))
            .child(texto)
            .into_any_element()
    }

    /// Título de tela ao lado de ações, sem ocupar a linha toda.
    fn titulo_tela(&self, texto: String) -> AnyElement {
        let p = self.paleta();
        div()
            .flex_none()
            .min_w(px(largura_maior_palavra(&texto, 18.0)))
            .max_w_full()
            .whitespace_normal()
            .line_height(relative(1.45))
            .text_size(px(18.0))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(p.texto))
            .child(SharedString::from(texto))
            .into_any_element()
    }

    fn cartao(&self, filhos: Vec<AnyElement>) -> AnyElement {
        let p = self.paleta();
        div()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .bg(gpui::rgba(p.cartao_rgba))
            .border_1()
            .border_color(gpui::rgba(p.borda_rgba))
            .rounded(px(p.raio_cartao))
            .shadow_md()
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .relative()
            .hover(move |s| s.border_color(rgb(p.borda_hover)).shadow_lg())
            .children(filhos)
            .into_any_element()
    }

    /// Cartão de estado da prévia: branco, raio 16, borda fina,
    /// rótulo, valor grande e nota curta. Valor numérico conta
    /// subindo com animação suave.
    fn cartao_estado(
        &self,
        rotulo: String,
        valor: String,
        numero: Option<u64>,
        notas: Vec<(String, u32)>,
    ) -> AnyElement {
        let p = self.paleta();
        let valor_el: AnyElement = match numero {
            Some(n) => div()
                .min_w(px(largura_maior_palavra(&valor, 24.0)))
                .max_w_full()
                .whitespace_normal()
                .line_height(relative(1.45))
                .text_size(px(24.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.texto))
                .with_animation(
                    ElementId::NamedInteger(
                        SharedString::from(format!("estado-numero-{rotulo}")),
                        n,
                    ),
                    Animation::new(Duration::from_millis(800)).with_easing(ease_out_quint()),
                    move |el, delta| {
                        el.child(SharedString::from(format!(
                            "{}",
                            (n as f32 * delta).round() as u64
                        )))
                    },
                )
                .into_any_element(),
            None => div()
                .min_w(px(largura_maior_palavra(&valor, 20.0)))
                .max_w_full()
                .whitespace_normal()
                .line_height(relative(1.45))
                .text_size(px(20.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.texto))
                .child(SharedString::from(valor))
                .into_any_element(),
        };
        let mut filhos: Vec<AnyElement> = vec![self.texto_forte(rotulo, 13.0, p.suave), valor_el];
        for (nota, cor) in notas {
            if !nota.trim().is_empty() {
                filhos.push(self.texto(nota, 12.0, cor));
            }
        }
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .bg(gpui::rgba(p.cartao_rgba))
            .border_1()
            .border_color(gpui::rgba(p.borda_rgba))
            .rounded(px(p.raio_cartao))
            .shadow_md()
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .relative()
            .hover(move |s| s.border_color(rgb(p.borda_hover)).shadow_lg())
            .children(filhos)
            .into_any_element()
    }

    /// Selo Em dia ou Aguardando, nas cores exatas da prévia.
    fn selo_pilula(&self, texto: String, em_dia: bool) -> AnyElement {
        let p = self.paleta();
        let (bg, fg) = if em_dia {
            (p.ok_bg, p.ok)
        } else {
            (p.aviso_bg, p.aviso)
        };
        div()
            .flex_none()
            .min_w(px(largura_maior_palavra(&texto, 11.0) + 20.0))
            .max_w_full()
            .whitespace_normal()
            .line_height(relative(1.45))
            .rounded_full()
            .px(px(10.0))
            .py(px(3.0))
            .bg(rgb(bg))
            .text_size(px(11.0))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(fg))
            .child(SharedString::from(texto))
            .into_any_element()
    }

    fn botao<F>(
        &self,
        cx: &mut Context<Self>,
        id: SharedString,
        rotulo: impl Into<SharedString>,
        primario: bool,
        desabilitado: bool,
        acao: F,
    ) -> AnyElement
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let p = self.paleta();
        let rotulo = rotulo.into();
        let base = div()
            .id(id)
            .flex_none()
            .min_w(px(largura_maior_palavra(rotulo.as_str(), 13.0) + 32.0))
            .max_w_full()
            .whitespace_normal()
            .line_height(relative(1.45))
            .rounded(px(12.0))
            .px(px(16.0))
            .py(px(10.0))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.0))
            .font_weight(FontWeight::BOLD)
            .child(rotulo);
        let estilizado = if primario {
            base.bg(rgb(p.acento))
                .text_color(rgb(p.sobre_acento))
                .shadow_md()
                .relative()
                .hover(|s| s.shadow_lg().opacity(0.94))
                .active(|s| s.opacity(0.85))
        } else {
            base.bg(gpui::rgba(p.cartao_rgba))
                .border_1()
                .border_color(gpui::rgba(p.borda_rgba))
                .text_color(rgb(p.texto))
                .relative()
                .hover(move |s| {
                    s.bg(rgb(p.pilula_bg))
                        .border_color(rgb(p.borda_hover))
                        .shadow_md()
                })
                .active(|s| s.opacity(0.85))
        };
        if desabilitado {
            estilizado.opacity(0.45).into_any_element()
        } else {
            estilizado
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| acao(this, window, cx)))
                .into_any_element()
        }
    }

    /// Botão grande Sincronizar agora da prévia: largura toda,
    /// raio 15, fundo no acento.
    fn botao_grande<F>(
        &self,
        cx: &mut Context<Self>,
        id: SharedString,
        rotulo: String,
        desabilitado: bool,
        acao: F,
    ) -> AnyElement
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let p = self.paleta();
        let base = div()
            .id(id)
            .min_w(px(largura_maior_palavra(&rotulo, 16.0) + 32.0))
            .max_w_full()
            .whitespace_normal()
            .line_height(relative(1.45))
            .h(px(52.0))
            .rounded(px(15.0))
            .bg(rgb(p.acento))
            .shadow_md()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(16.0))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(p.sobre_acento))
            .child(SharedString::from(rotulo));
        if desabilitado {
            base.opacity(0.45).into_any_element()
        } else {
            base.relative()
                .hover(|s| s.shadow_lg().opacity(0.94))
                .active(|s| s.opacity(0.85))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| acao(this, window, cx)))
                .into_any_element()
        }
    }

    fn botao_pequeno<F>(
        &self,
        cx: &mut Context<Self>,
        id: SharedString,
        rotulo: impl Into<SharedString>,
        primario: bool,
        acao: F,
    ) -> AnyElement
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let p = self.paleta();
        let rotulo = rotulo.into();
        let base = div()
            .id(id)
            .flex_none()
            .min_w(px(largura_maior_palavra(rotulo.as_str(), 12.0) + 22.0))
            .max_w_full()
            .whitespace_normal()
            .line_height(relative(1.45))
            .rounded(px(10.0))
            .px(px(11.0))
            .py(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.0))
            .font_weight(FontWeight::BOLD)
            .child(rotulo);
        let estilizado = if primario {
            base.bg(rgb(p.acento))
                .text_color(rgb(p.sobre_acento))
                .shadow_md()
                .relative()
                .hover(|s| s.shadow_lg().opacity(0.94))
                .active(|s| s.opacity(0.85))
        } else {
            base.bg(gpui::rgba(p.cartao_rgba))
                .border_1()
                .border_color(gpui::rgba(p.borda_rgba))
                .text_color(rgb(p.texto))
                .relative()
                .hover(move |s| {
                    s.bg(rgb(p.pilula_bg))
                        .border_color(rgb(p.borda_hover))
                        .shadow_md()
                })
                .active(|s| s.opacity(0.85))
        };
        estilizado
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| acao(this, window, cx)))
            .into_any_element()
    }

    /// Opção de seleção, tema ou idioma: ativa no fundo e texto
    /// da pílula da prévia, inativa legível nos três temas.
    fn botao_selecao<F>(
        &self,
        cx: &mut Context<Self>,
        id: SharedString,
        rotulo: String,
        selecionado: bool,
        acao: F,
    ) -> AnyElement
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let p = self.paleta();
        div()
            .id(id)
            .flex_none()
            .min_w(px(largura_maior_palavra(&rotulo, 12.0) + 26.0))
            .max_w_full()
            .whitespace_normal()
            .line_height(relative(1.45))
            .rounded_full()
            .px(px(13.0))
            .py(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.0))
            .font_weight(FontWeight::BOLD)
            .bg(if selecionado {
                gpui::Background::from(rgb(p.pilula_bg))
            } else {
                gpui::Background::from(gpui::rgba(p.cartao_rgba))
            })
            .border_1()
            .border_color(if selecionado {
                gpui::Hsla::from(rgb(p.acento))
            } else {
                gpui::Hsla::from(gpui::rgba(p.borda_rgba))
            })
            .text_color(rgb(if selecionado { p.pilula_fg } else { p.suave }))
            .relative()
            .hover(move |s| s.border_color(rgb(p.borda_hover)).shadow_md())
            .active(|s| s.opacity(0.85))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| acao(this, window, cx)))
            .child(SharedString::from(rotulo))
            .into_any_element()
    }

    fn interruptor<F>(
        &self,
        cx: &mut Context<Self>,
        nome: &'static str,
        rotulo: String,
        ligado: bool,
        acao: F,
    ) -> AnyElement
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let p = self.paleta();
        div()
            .id(SharedString::from(format!("interruptor-{nome}")))
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .rounded(px(10.0))
            .px(px(10.0))
            .py(px(9.0))
            .hover(move |s| s.bg(gpui::rgba(p.cartao2_rgba)).shadow_md())
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| acao(this, window, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w(px(largura_maior_palavra(&rotulo, 14.0)))
                    .max_w_full()
                    .whitespace_normal()
                    .line_height(relative(1.45))
                    .text_size(px(14.0))
                    .text_color(rgb(p.texto))
                    .child(SharedString::from(rotulo)),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(46.0))
                    .h(px(26.0))
                    .rounded_full()
                    .bg(rgb(if ligado { p.acento } else { p.trilho }))
                    .shadow_md()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .relative()
                            .w(px(20.0))
                            .h(px(20.0))
                            .rounded_full()
                            .bg(rgb(0xffffff))
                            .shadow_lg()
                            .with_animation(
                                ElementId::NamedInteger(
                                    SharedString::from(format!("interruptor-bola-{nome}")),
                                    u64::from(ligado),
                                ),
                                Animation::new(Duration::from_millis(240))
                                    .with_easing(ease_out_quint()),
                                move |el, delta| {
                                    let destino = if ligado { 23.0 } else { 3.0 };
                                    let origem = if ligado { 3.0 } else { 23.0 };
                                    el.left(px(origem + (destino - origem) * delta))
                                },
                            ),
                    ),
            )
            .into_any_element()
    }

    /// Barra de progresso suave, trilho fino e preenchimento no
    /// gradiente verde-azulado, animada ao entrar.
    fn barra_progresso(&self, indice: u64, fracao: f32) -> AnyElement {
        let p = self.paleta();
        let fracao = fracao.clamp(0.0, 1.0);
        div()
            .w_full()
            .h(px(8.0))
            .rounded_full()
            .bg(rgb(p.trilho))
            .relative()
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(0.0))
                    .h(px(8.0))
                    .rounded_full()
                    .bg(degrade(90.0, p.acento, p.acento2))
                    .with_animation(
                        ElementId::NamedInteger("barra-progresso".into(), indice),
                        Animation::new(Duration::from_millis(700)).with_easing(ease_out_quint()),
                        move |el, delta| el.w(relative(fracao * delta)),
                    ),
            )
            .into_any_element()
    }

    fn campo_texto(
        &self,
        cx: &mut Context<Self>,
        campo: Campo,
        rotulo: String,
        dica: String,
    ) -> AnyElement {
        let p = self.paleta();
        let ativo = self.campo_ativo == Some(campo);
        let valor = self.valor_campo(campo).to_string();
        let cursor = self.cursor.min(valor.chars().count());
        // Janela de caracteres ao redor do cursor para texto longo.
        let chars: Vec<char> = valor.chars().collect();
        let inicio_janela = cursor.saturating_sub(48);
        let fim_janela = (inicio_janela + 96).min(chars.len());
        let antes: String = chars[inicio_janela..cursor.min(fim_janela)]
            .iter()
            .collect();
        let depois: String = if cursor < fim_janela {
            chars[cursor..fim_janela].iter().collect()
        } else {
            String::new()
        };
        let exibido_antes = if valor.is_empty() && !ativo {
            dica.clone()
        } else {
            antes
        };
        let foco = self.focus.clone();
        let entidade = cx.entity();
        let cursor_el: AnyElement = if ativo {
            div()
                .w(px(2.0))
                .h(px(17.0))
                .rounded_full()
                .bg(rgb(p.acento))
                .with_animation(
                    "cursor-campo",
                    Animation::new(Duration::from_millis(1060))
                        .repeat()
                        .with_easing(ease_in_out),
                    |el, delta| {
                        let pulso = 1.0 - (2.0 * delta - 1.0).abs();
                        el.opacity(0.15 + 0.85 * pulso)
                    },
                )
                .into_any_element()
        } else {
            div().into_any_element()
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(
                div()
                    .min_w(px(largura_maior_palavra(&rotulo, 12.0)))
                    .max_w_full()
                    .whitespace_normal()
                    .line_height(relative(1.45))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.suave))
                    .child(SharedString::from(rotulo)),
            )
            .child(
                div()
                    .id(SharedString::from(format!("campo-{campo:?}")))
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(if ativo {
                        gpui::Hsla::from(rgb(p.acento))
                    } else {
                        gpui::Hsla::from(gpui::rgba(p.borda_rgba))
                    })
                    .bg(rgb(p.campo))
                    .px(px(13.0))
                    .py(px(11.0))
                    .text_size(px(14.0))
                    .text_color(rgb(if valor.is_empty() && !ativo {
                        p.suave
                    } else {
                        p.texto
                    }))
                    .shadow_md()
                    .hover(move |s| s.border_color(rgb(p.borda_hover)))
                    .cursor_text()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focar_campo(campo);
                        window.focus(&this.focus);
                        cx.notify();
                    }))
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(1.0))
                    .child(SharedString::from(exibido_antes))
                    .child(cursor_el)
                    .child(SharedString::from(depois))
                    .when(ativo, |el| {
                        el.child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, cx| {
                                    window.handle_input(
                                        &foco,
                                        ElementInputHandler::new(bounds, entidade),
                                        cx,
                                    );
                                },
                            )
                            .absolute()
                            .inset_0(),
                        )
                    }),
            )
            .into_any_element()
    }
}

impl UiApp {
    fn salvar_jogo(&mut self, _cx: &mut Context<Self>) {
        let tr = self.tr();
        let Dialogo::Jogo(dlg) = &mut self.dialogo else {
            return;
        };
        if dlg.name.trim().is_empty() {
            dlg.error = tr.tr("game.name_required");
            return;
        }
        if dlg.game_folder.trim().is_empty() {
            dlg.error = tr.tr("game.folder_required");
            return;
        }
        let profile = dlg.to_profile();
        let nome = profile.name.clone();
        let pasta = dlg.game_folder.trim().to_string();
        self.svc.save_game_profile(profile, &pasta);
        self.fechar_dialogo();
        self.campo_ativo = None;
        self.flash(tr.t("msg.game_saved", &[("name", &nome)]));
    }

    fn salvar_wifi(&mut self, _cx: &mut Context<Self>) {
        let tr = self.tr();
        let Dialogo::Wifi { texto, .. } = &self.dialogo else {
            return;
        };
        let lista: Vec<String> = texto
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        self.svc.set_allowed_wifis(lista);
        self.fechar_dialogo();
        self.campo_ativo = None;
        self.flash(tr.tr("msg.settings_saved"));
    }

    fn executar_confirmacao(&mut self, acao: ConfirmAction, cx: &mut Context<Self>) {
        let tr = self.tr();
        self.dialogo = Dialogo::Nenhum;
        self.dialogo_fechando_desde = None;
        match acao {
            ConfirmAction::Fechar => {}
            ConfirmAction::RemoverJogo { game_id, nome } => {
                self.svc.remove_game(&game_id);
                self.capas.remove(&game_id);
                self.flash(tr.t("msg.game_removed", &[("name", &nome)]));
            }
            ConfirmAction::RefazerInicial { game_id } => {
                self.svc.reset_initial_sync(&game_id);
                self.flash(tr.tr("msg.settings_saved"));
            }
            ConfirmAction::RestaurarBackup { game_id, stamp } => {
                if let Dialogo::Backups { restaurando, .. } = &mut self.dialogo {
                    *restaurando = true;
                }
                let svc = Arc::clone(&self.svc);
                let tx = self.msg_tx.clone();
                std::thread::spawn(move || {
                    let resultado = svc.restore_backup(&game_id, &stamp);
                    let _ = tx.send(MensagemUi::Restaurado(resultado));
                });
            }
            ConfirmAction::ConfirmarCompatESync {
                game_id,
                nome,
                enabled,
                configured,
                status,
            } => {
                self.svc.confirm_compat(&game_id);
                self.on_sync_button(&game_id, &nome, enabled, configured, &status);
            }
            ConfirmAction::AdicionarNaoVerificado { port } => {
                self.dialogo = Dialogo::Jogo(GameDialog::from_port(&port, &self.svc));
            }
        }
        cx.notify();
    }

    fn abrir_backups(&mut self, entry: &ResolvedEntry) {
        let items = self.svc.list_backups(entry.game_id());
        self.dialogo = Dialogo::Backups {
            game_id: entry.game_id().to_string(),
            nome: entry.profile.name.clone(),
            items,
            selecionado: None,
            restaurando: false,
        };
    }

    fn exportar_backup(&mut self) {
        let svc = Arc::clone(&self.svc);
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            let resultado = svc.export_backup();
            let _ = tx.send(MensagemUi::Exportado(resultado));
        });
    }

    fn escolher_pasta(&mut self) {
        let tx = self.msg_tx.clone();
        let hwnd = ui_tray::hwnd_para_dialogo();
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new();
            if let Some(hwnd) = hwnd {
                dialog = dialog.set_parent(&PaiSeletor { hwnd });
            }
            let pasta = dialog.pick_folder();
            let _ = tx.send(MensagemUi::PastaEscolhida(pasta));
        });
    }

    fn suporte(&self, cx: &mut Context<Self>) -> AnyElement {
        let tr = self.tr();
        let p = self.paleta();
        self.cartao(vec![
            self.texto_forte(tr.tr("support.title"), 14.0, p.texto),
            self.texto(tr.tr("support.text"), 13.0, p.suave),
            div()
                .flex()
                .gap(px(10.0))
                .items_center()
                .child(self.botao_pequeno(
                    cx,
                    "support-kofi".into(),
                    tr.tr("support.button"),
                    true,
                    |_, _, _| abrir_url(KOFI_URL),
                ))
                .child(self.texto("ko-fi.com/harleynascimento", 12.0, p.suave))
                .into_any_element(),
        ])
    }
}

/// Pai do seletor de pasta a partir do HWND guardado, para o
/// diálogo do sistema nascer na frente da janela certa.
struct PaiSeletor {
    hwnd: isize,
}

impl raw_window_handle::HasWindowHandle for PaiSeletor {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let hwnd = std::num::NonZeroIsize::new(self.hwnd)
            .ok_or(raw_window_handle::HandleError::Unavailable)?;
        let raw = raw_window_handle::Win32WindowHandle::new(hwnd).into();
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

impl raw_window_handle::HasDisplayHandle for PaiSeletor {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        let raw = raw_window_handle::WindowsDisplayHandle::new().into();
        Ok(unsafe { raw_window_handle::DisplayHandle::borrow_raw(raw) })
    }
}

impl UiApp {
    /// Cartão de jogo da prévia: branco, raio 18, capa grande
    /// arredondada, nome completo, descrição curta e selo Em dia
    /// ou Aguardando. Selecionado ganha contorno no acento e o
    /// clique no cartão do início escolhe o jogo do botão grande.
    fn cartao_jogo(
        &mut self,
        cx: &mut Context<Self>,
        entry: &ResolvedEntry,
        indice: usize,
        completo: bool,
        selecionado: bool,
        largura: f32,
    ) -> AnyElement {
        let tr = self.tr();
        let p = self.paleta();
        self.garantir_capa(entry);
        let game_id = entry.game_id().to_string();
        let nome = entry.profile.name.clone();
        let state: GameState = self.svc.game_state(&game_id).unwrap_or_default();
        let wifi_blocked = !self.svc.wifi_ok();
        let status = Self::effective_status(&state.status, wifi_blocked).to_string();
        let configured = !entry.entry.game_folder.trim().is_empty();
        let enabled = entry.entry.enabled;
        let (initial_state, initial_source) = self.svc.initial_status(&game_id);
        let (botao_texto, botao_ativo) = Self::initial_button(
            &tr,
            enabled,
            configured,
            &state.status,
            &initial_state,
            initial_source.as_deref(),
        );
        let selo = Self::selo(&tr, &status);
        let em_dia = status == "synced";
        let fracao = match status.as_str() {
            "synced" => 1.0,
            "syncing" => 0.6,
            "pending" | "awaiting_initial" => 0.35,
            "never" => 0.1,
            _ => 0.5,
        };
        let capa = self.capa(&game_id);
        let inicial = nome
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        let altura_capa = if completo { 170.0 } else { 150.0 };
        let capa_el: AnyElement = match capa {
            Some(img_capa) => div()
                .flex_none()
                .w_full()
                .h(px(altura_capa))
                .overflow_hidden()
                .rounded(px(14.0))
                .child(img(img_capa).size_full().object_fit(ObjectFit::Cover))
                .into_any_element(),
            None => div()
                .flex_none()
                .w_full()
                .h(px(altura_capa))
                .overflow_hidden()
                .rounded(px(14.0))
                .bg(degrade(135.0, p.acento, p.acento2))
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(largura_maior_palavra(&inicial, 48.0)))
                .whitespace_normal()
                .line_height(relative(1.45))
                .text_size(px(48.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xffffff))
                .child(SharedString::from(inicial))
                .into_any_element(),
        };
        let descricao = format!(
            "{} · {}",
            Self::status_text(&tr, &status),
            Self::fmt_last_sync(&tr, state.last_sync)
        );
        let mut filhos: Vec<AnyElement> = vec![
            capa_el,
            self.texto_forte(nome.clone(), 16.0, p.texto),
            self.texto(descricao, 12.0, p.suave),
            div()
                .flex()
                .gap(px(8.0))
                .items_center()
                .flex_wrap()
                .child(self.selo_pilula(selo, em_dia))
                .into_any_element(),
        ];
        let direcao = Self::direction_text(&tr, state.direction.as_deref());
        if !direcao.is_empty() {
            filhos.push(self.texto(direcao, 12.0, p.suave));
        }
        if !configured {
            filhos.push(self.texto(tr.tr("card.no_folder"), 12.0, p.aviso));
        } else if completo {
            filhos.push(self.texto(entry.entry.game_folder.clone(), 11.0, p.suave));
        }
        if status == "wifi_blocked" {
            filhos.push(self.texto(tr.tr("card.wifi_paused"), 12.0, p.aviso));
        }
        let (compat, compat_note) = self.svc.compatibility_of(&game_id);
        if completo {
            let compat_texto = match compat.as_str() {
                profiles::COMPAT_COMPATIBLE => tr.tr("compat.ok"),
                profiles::COMPAT_PARTIAL => {
                    if compat_note.trim().is_empty() {
                        tr.tr("compat.partial_short")
                    } else {
                        tr.t("compat.partial", &[("note", &compat_note)])
                    }
                }
                _ => tr.tr("compat.unknown"),
            };
            filhos.push(self.texto(compat_texto, 12.0, p.suave));
            if !compat_note.trim().is_empty() {
                filhos.push(self.texto(compat_note, 12.0, p.suave));
            }
            if !state.process_seen && !entry.profile.pc_process_names.is_empty() {
                filhos.push(self.texto(
                    tr.t(
                        "proc.warn",
                        &[("names", &entry.profile.pc_process_names.join(", "))],
                    ),
                    12.0,
                    p.aviso,
                ));
            }
            if initial_state != initial::STATE_DONE {
                let nota = if initial_state == initial::STATE_PENDING {
                    tr.tr("card.initial_pending")
                } else if initial_source.as_deref() == Some("pc") {
                    tr.tr("card.initial_pc")
                } else {
                    tr.tr("card.initial_android")
                };
                filhos.push(self.texto(nota, 12.0, p.aviso));
            }
        }
        if !state.message.trim().is_empty() {
            filhos.push(self.texto(traduzir_mensagem_estado(&tr, &state.message), 12.0, p.suave));
        }
        filhos.push(self.barra_progresso(indice as u64 + 1, fracao));
        // Ações do cartão completo. No início, quem sincroniza é
        // o botão grande do jogo selecionado, como na prévia.
        let gid_sync = game_id.clone();
        let nome_sync = nome.clone();
        let status_sync = state.status.clone();
        let mut acoes = div().flex().gap(px(8.0)).flex_wrap();
        if completo {
            acoes = acoes.child(self.botao_pequeno(
                cx,
                SharedString::from(format!("sync-{game_id}")),
                botao_texto,
                true,
                move |this, _, cx| {
                    if botao_ativo {
                        this.on_sync_button(
                            &gid_sync,
                            &nome_sync,
                            enabled,
                            configured,
                            &status_sync,
                        );
                    }
                    cx.notify();
                },
            ));
        }
        if completo {
            let entry_edit = entry.clone();
            acoes = acoes.child(self.botao_pequeno(
                cx,
                SharedString::from(format!("edit-{game_id}")),
                tr.tr("card.action_edit"),
                false,
                move |this, _, cx| {
                    this.dialogo = Dialogo::Jogo(GameDialog::edit(&entry_edit));
                    cx.notify();
                },
            ));
            let entry_backups = entry.clone();
            acoes = acoes.child(self.botao_pequeno(
                cx,
                SharedString::from(format!("backups-{game_id}")),
                tr.tr("card.action_backups"),
                false,
                move |this, _, cx| {
                    this.abrir_backups(&entry_backups);
                    cx.notify();
                },
            ));
            let gid_preview = game_id.clone();
            let nome_preview = nome.clone();
            acoes = acoes.child(self.botao_pequeno(
                cx,
                SharedString::from(format!("preview-{game_id}")),
                tr.tr("card.action_preview"),
                false,
                move |this, _, cx| {
                    if let Some(preview) = this.svc.preview_game(&gid_preview) {
                        this.dialogo = Dialogo::Previa {
                            game_id: gid_preview.clone(),
                            nome: nome_preview.clone(),
                            preview,
                        };
                    }
                    cx.notify();
                },
            ));
            let gid_toggle = game_id.clone();
            acoes = acoes.child(self.botao_pequeno(
                cx,
                SharedString::from(format!("toggle-{game_id}")),
                if enabled {
                    tr.tr("card.action_disable")
                } else {
                    tr.tr("card.action_enable")
                },
                false,
                move |this, _, cx| {
                    this.svc.set_game_enabled(&gid_toggle, !enabled);
                    let tr2 = this.tr();
                    this.flash(if enabled {
                        tr2.tr("msg.sync_disabled")
                    } else {
                        tr2.tr("msg.sync_enabled")
                    });
                    cx.notify();
                },
            ));
            let gid_reset = game_id.clone();
            let nome_reset = nome.clone();
            acoes = acoes.child(self.botao_pequeno(
                cx,
                SharedString::from(format!("reset-{game_id}")),
                tr.tr("card.action_reset_initial"),
                false,
                move |this, _, cx| {
                    let tr2 = this.tr();
                    this.dialogo = Dialogo::Confirmar(ConfirmDialog {
                        titulo: tr2.tr("confirm.reset_initial_title"),
                        corpo: tr2.t("confirm.reset_initial_body", &[("name", &nome_reset)]),
                        rotulo: tr2.tr("dialog.yes"),
                        acao: ConfirmAction::RefazerInicial {
                            game_id: gid_reset.clone(),
                        },
                    });
                    cx.notify();
                },
            ));
            let gid_remove = game_id.clone();
            let nome_remove = nome.clone();
            acoes = acoes.child(self.botao_pequeno(
                cx,
                SharedString::from(format!("remove-{game_id}")),
                tr.tr("card.action_remove"),
                false,
                move |this, _, cx| {
                    let tr2 = this.tr();
                    this.dialogo = Dialogo::Confirmar(ConfirmDialog {
                        titulo: tr2.tr("confirm.remove_title"),
                        corpo: tr2.t("confirm.remove_body", &[("name", &nome_remove)]),
                        rotulo: tr2.tr("dialog.yes"),
                        acao: ConfirmAction::RemoverJogo {
                            game_id: gid_remove.clone(),
                            nome: nome_remove.clone(),
                        },
                    });
                    cx.notify();
                },
            ));
        }
        if completo {
            filhos.push(acoes.into_any_element());
        }
        let cartao = div()
            .id(SharedString::from(format!("jogo-{game_id}")))
            .w(px(largura))
            .flex_none()
            .min_w_0()
            .overflow_hidden()
            .bg(gpui::rgba(p.cartao_rgba))
            .border_1()
            .border_color(if selecionado {
                gpui::Hsla::from(rgb(p.acento))
            } else {
                gpui::Hsla::from(gpui::rgba(p.borda_rgba))
            })
            .rounded(px(18.0))
            .shadow_md()
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .relative()
            .hover(move |s| {
                s.border_color(rgb(if selecionado { p.acento } else { p.borda_hover }))
                    .shadow_lg()
            })
            .children(filhos);
        if completo {
            cartao.into_any_element()
        } else {
            cartao
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.jogo_selecionado = indice;
                    cx.notify();
                }))
                .into_any_element()
        }
    }

    fn cartao_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let tr = self.tr();
        let p = self.paleta();
        div()
            .w(px(268.0))
            .flex_none()
            .min_w_0()
            .overflow_hidden()
            .bg(gpui::rgba(p.cartao_rgba))
            .border_1()
            .border_color(rgb(p.acento))
            .rounded(px(18.0))
            .shadow_md()
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .relative()
            .hover(move |s| s.shadow_lg())
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .h(px(150.0))
                    .overflow_hidden()
                    .rounded(px(14.0))
                    .bg(degrade(135.0, p.acento, p.acento2))
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w(px(largura_maior_palavra("W", 48.0)))
                    .whitespace_normal()
                    .line_height(relative(1.45))
                    .text_size(px(48.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xffffff))
                    .child("W"),
            )
            .child(self.texto_forte("Wind Waker HD Recomp", 16.0, p.texto))
            .child(self.texto(tr.tr("demo.preview_note"), 12.0, p.suave))
            .child(
                div()
                    .flex()
                    .child(self.selo_pilula(tr.tr("seal.up_to_date"), true))
                    .into_any_element(),
            )
            .child(self.barra_progresso(99, 1.0))
            .child(
                div()
                    .flex()
                    .child(self.botao(
                        cx,
                        "demo-exit".into(),
                        tr.tr("demo.exit"),
                        true,
                        false,
                        |this, _, cx| {
                            this.demo_ativo = false;
                            cx.notify();
                        },
                    ))
                    .into_any_element(),
            )
            .into_any_element()
    }

    fn tela_inicio(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tr = self.tr();
        let p = self.paleta();
        let mut filhos: Vec<AnyElement> = Vec::new();
        // Banner de atualização: nunca só aviso, sempre com ação.
        if let UpdateState::Available(info) = &*self.update_state.lock().unwrap() {
            let info = info.clone();
            filhos.push(self.cartao(vec![
                self.texto_forte(
                    tr.t("update.available", &[("version", &info.version)]),
                    14.0,
                    p.aviso,
                ),
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(self.botao_pequeno(
                        cx,
                        "update-banner".into(),
                        tr.tr("btn.update_available"),
                        true,
                        |this, _, cx| {
                            this.dialogo = Dialogo::Atualizacao;
                            cx.notify();
                        },
                    ))
                    .into_any_element(),
            ]));
        }
        if self.tray_falhou_aviso {
            filhos.push(self.cartao(vec![self.texto(tr.tr("tray.failed"), 13.0, p.aviso)]));
        }
        let cfg = self.cfg_rc();
        let instalados = self.svc.installed_entries();
        let (wifi_texto, wifi_tom) = self.wifi_label(&tr);
        let wifi_cor = match wifi_tom {
            "ok" => p.ok,
            "warn" => p.aviso,
            _ => p.suave,
        };
        let diario = if !cfg.daily_sync_enabled {
            tr.tr("conn.daily_off")
        } else if cfg.last_daily_sync.trim().is_empty() {
            tr.tr("conn.daily_on_never")
        } else {
            tr.t("conn.daily_last", &[("when", &cfg.last_daily_sync)])
        };
        let diario = if cfg.daily_sync_pending {
            format!("{diario}{}", tr.tr("conn.daily_pending"))
        } else {
            diario
        };
        // Quatro cartões de estado da prévia, com dados reais.
        let ultimo_sync = instalados
            .iter()
            .filter_map(|e| self.svc.game_state(e.game_id()).and_then(|g| g.last_sync))
            .max();
        let ativos = instalados.iter().filter(|e| e.entry.enabled).count() as u64;
        let (catalogo_total, catalogo_nota) = {
            let estado = self.catalogo.lock().unwrap();
            match &*estado {
                CatalogState::Loaded(loaded) => {
                    let fonte = match loaded.source {
                        recompa::Source::Network => tr.tr("choose.source_network"),
                        recompa::Source::Cache => tr.tr("choose.source_cache"),
                        recompa::Source::Embedded => tr.tr("choose.source_embedded"),
                    };
                    (loaded.ports.len(), fonte)
                }
                _ => (818, tr.tr("home.stat_catalog_note")),
            }
        };
        filhos.push(
            self.entrada(
                1,
                div()
                    .flex()
                    .gap(px(14.0))
                    .child(self.cartao_estado(
                        tr.tr("home.stat_last_sync"),
                        Self::fmt_last_sync_curto(&tr, ultimo_sync),
                        None,
                        vec![(self.phone_line(&tr), p.suave), (diario, p.suave)],
                    ))
                    .child(self.cartao_estado(
                        tr.tr("home.stat_active_games"),
                        String::new(),
                        Some(ativos),
                        vec![(wifi_texto, wifi_cor)],
                    ))
                    .child(self.cartao_estado(
                        tr.tr("home.stat_catalog"),
                        tr.t(
                            "home.stat_catalog_value",
                            &[("count", &catalogo_total.to_string())],
                        ),
                        None,
                        vec![(catalogo_nota, p.suave)],
                    ))
                    .child(self.cartao_estado(
                        tr.tr("home.stat_backup"),
                        tr.tr("home.stat_backup_value"),
                        None,
                        vec![(tr.tr("home.stat_backup_note"), p.suave)],
                    )),
            ),
        );
        // Home sem jogos: estado, atividade recente e sincronizar.
        // Cartões de jogo só em Meus jogos.
        filhos.push(self.cartao(vec![
            self.texto_forte(tr.tr("home.all_good"), 20.0, p.ok),
            self.texto(tr.tr("home.all_good_body"), 13.0, p.suave),
            self.texto(self.phone_line(&tr), 13.0, p.suave),
        ]));
        filhos.push(self.titulo_tela(tr.tr("home.recent_activity")));
        let recentes: Vec<_> = instalados
            .iter()
            .filter_map(|e| {
                self.svc
                    .game_state(e.game_id())
                    .and_then(|g| g.last_sync)
                    .map(|t| (t, e.profile.name.clone()))
            })
            .collect();
        if recentes.is_empty() {
            filhos.push(self.cartao(vec![self.texto(tr.tr("home.recent_empty"), 13.0, p.suave)]));
        } else {
            let mut linhas: Vec<AnyElement> = Vec::new();
            for (quando, nome) in recentes.iter().take(5) {
                linhas.push(self.texto(
                    format!("{nome} · {}", Self::fmt_last_sync_curto(&tr, Some(*quando))),
                    13.0,
                    p.texto,
                ));
            }
            filhos.push(self.cartao(linhas));
        }
        filhos.push(self.botao_grande(
            cx,
            "sync-now".into(),
            tr.tr("card.sync_now"),
            false,
            move |this, _, cx| {
                let svc = Arc::clone(&this.svc);
                std::thread::spawn(move || {
                    svc.sync_now(None);
                });
                cx.notify();
            },
        ));
        filhos.push(self.texto(tr.tr("home.note"), 12.0, p.suave));
        filhos
    }

    fn tela_meus_jogos(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tr = self.tr();
        let p = self.paleta();
        let mut filhos: Vec<AnyElement> = Vec::new();
        filhos.push(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(self.titulo_tela(tr.tr("nav.my_games")))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(self.botao_pequeno(
                            cx,
                            "games-add".into(),
                            tr.tr("btn.add_game"),
                            true,
                            |this, _, cx| {
                                this.dialogo = Dialogo::Jogo(GameDialog::new_add());
                                cx.notify();
                            },
                        ))
                        .child(self.botao_pequeno(
                            cx,
                            "games-choose".into(),
                            tr.tr("home.choose_game"),
                            false,
                            |this, _, cx| {
                                this.garantir_catalogo(false);
                                this.dialogo = Dialogo::Escolher;
                                cx.notify();
                            },
                        ))
                        .child(self.botao_pequeno(
                            cx,
                            "games-sync-all".into(),
                            tr.tr("home.sync_all"),
                            false,
                            |this, _, cx| {
                                let svc = Arc::clone(&this.svc);
                                std::thread::spawn(move || {
                                    svc.sync_now(None);
                                });
                                cx.notify();
                            },
                        ))
                        .into_any_element(),
                )
                .into_any_element(),
        );
        let entradas = self.entradas_rc();
        if entradas.is_empty() {
            if self.demo_ativo {
                filhos.push(
                    div()
                        .flex()
                        .gap(px(14.0))
                        .flex_wrap()
                        .child(self.cartao_demo(cx))
                        .into_any_element(),
                );
            } else {
                filhos.push(self.cartao(vec![
                    self.texto_forte(tr.tr("card.no_games_title"), 16.0, p.texto),
                    self.texto(tr.tr("card.no_games_body"), 13.0, p.suave),
                ]));
            }
        } else {
            let mut grade = div().w_full().flex().gap(px(14.0)).flex_wrap();
            for (i, entry) in entradas.iter().enumerate() {
                let entry = entry.clone();
                let selecionado = entry.game_id()
                    == self
                        .svc
                        .installed_entries()
                        .get(self.jogo_selecionado)
                        .map(|e| e.game_id().to_string())
                        .unwrap_or_default();
                let cartao = self.cartao_jogo(cx, &entry, i, true, selecionado, 409.0);
                grade = grade.child(self.entrada_grade(10 + i as u64, div().child(cartao)));
            }
            filhos.push(grade.into_any_element());
        }
        filhos.push(self.suporte(cx));
        filhos
    }
}

impl UiApp {
    fn tela_registro(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tr = self.tr();
        let p = self.paleta();
        let linhas = self.svc.log_lines();
        let total = linhas.len();
        let mut filhos: Vec<AnyElement> = Vec::new();
        filhos.push(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(self.titulo_tela(tr.tr("nav.log")))
                .into_any_element(),
        );
        // Número contando: total de linhas do registro.
        filhos.push(self.cartao(vec![
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(
                    div()
                        .flex_none()
                        .min_w(px(largura_maior_palavra(&total.to_string(), 34.0)))
                        .max_w_full()
                        .whitespace_normal()
                        .line_height(relative(1.45))
                        .text_size(px(34.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.acento))
                        .with_animation(
                            ElementId::NamedInteger("registro-numero".into(), total as u64),
                            Animation::new(Duration::from_millis(900))
                                .with_easing(ease_out_quint()),
                            move |el, delta| {
                                el.child(SharedString::from(format!(
                                    "{}",
                                    (total as f32 * delta).round() as usize
                                )))
                            },
                        )
                        .into_any_element(),
                )
                .child(self.texto(tr.tr("log.title"), 13.0, p.suave))
                .into_any_element(),
            div()
                .flex()
                .gap(px(8.0))
                .flex_wrap()
                .child(self.botao_pequeno(
                    cx,
                    "log-export".into(),
                    tr.tr("btn.export_backup"),
                    true,
                    |this, _, cx| {
                        this.exportar_backup();
                        cx.notify();
                    },
                ))
                .child(self.botao_pequeno(
                    cx,
                    "log-copy".into(),
                    tr.tr("log.copy"),
                    false,
                    |this, _, cx| {
                        let texto = this.svc.log_lines().join("\n");
                        cx.write_to_clipboard(ClipboardItem::new_string(texto));
                        let tr2 = this.tr();
                        this.flash(tr2.tr("msg.log_copied"));
                        cx.notify();
                    },
                ))
                .into_any_element(),
        ]));
        if linhas.is_empty() {
            filhos.push(self.cartao(vec![self.texto(tr.tr("log.empty"), 13.0, p.suave)]));
        } else {
            // Abre curto com as últimas linhas. O registro
            // inteiro só aparece ao clicar no botão, e o
            // recolher volta ao resumo. Sem rolagem própria:
            // quem rola é a tela, como nas outras abas.
            const RESUMO: usize = 8;
            let expandido = self.registro_expandido;
            let mostrar = if expandido { total } else { RESUMO.min(total) };
            let mut bloco = div().flex().flex_col().gap(px(3.0));
            for linha in linhas.iter().rev().take(mostrar) {
                bloco = bloco.child(
                    div()
                        .min_w(px(largura_maior_palavra(linha, 12.0)))
                        .max_w_full()
                        .whitespace_normal()
                        .line_height(relative(1.45))
                        .text_size(px(12.0))
                        .text_color(rgb(p.suave))
                        .child(SharedString::from(linha.clone())),
                );
            }
            let mut cartao_linhas: Vec<AnyElement> = vec![bloco.into_any_element()];
            if total > RESUMO {
                let nota = if expandido {
                    tr.t("log.showing_all", &[("total", &total.to_string())])
                } else {
                    tr.t(
                        "log.showing_recent",
                        &[
                            ("shown", &mostrar.to_string()),
                            ("total", &total.to_string()),
                        ],
                    )
                };
                cartao_linhas.push(self.texto(nota, 12.0, p.suave));
                cartao_linhas.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .child(self.botao_pequeno(
                            cx,
                            "log-toggle".into(),
                            if expandido {
                                tr.tr("log.collapse")
                            } else {
                                tr.tr("log.show_full")
                            },
                            true,
                            move |this, _, cx| {
                                this.registro_expandido = !expandido;
                                cx.notify();
                            },
                        ))
                        .into_any_element(),
                );
            }
            filhos.push(self.cartao(cartao_linhas));
        }
        filhos.push(self.suporte(cx));
        filhos
    }

    /// Ligacao no menu lateral (correcao dele em 22/12/2026):
    /// servidor, token, celular e Wi-Fi permitida moram aqui,
    /// nao escondidos nos Ajustes.
    fn tela_ligacao(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tr = self.tr();
        let p = self.paleta();
        let cfg = self.cfg_rc();
        let mut filhos: Vec<AnyElement> = Vec::new();
        filhos.push(self.texto_forte(tr.tr("nav.connection"), 18.0, p.texto));
        let ip = recomp_sync::discovery::local_ip();
        let servidor = tr.t(
            "conn.server",
            &[("ip", &ip), ("port", &cfg.port.to_string())],
        );
        let token = cfg.token.clone();
        let (wifi_texto, wifi_tom) = self.wifi_label(&tr);
        let wifi_cor = match wifi_tom {
            "ok" => p.ok,
            "warn" => p.aviso,
            _ => p.suave,
        };
        filhos.push(self.cartao(vec![
            self.texto_forte(tr.tr("conn.pairing_title"), 15.0, p.texto),
            self.texto(tr.tr("conn.pairing_body"), 13.0, p.suave),
            self.texto(servidor, 13.0, p.texto),
            self.texto(self.phone_line(&tr), 13.0, p.suave),
            self.texto(tr.t("conn.token", &[("token", &token)]), 13.0, p.texto),
            div()
                .flex()
                .gap(px(8.0))
                .flex_wrap()
                .child(self.botao_pequeno(
                    cx,
                    "copy-token".into(),
                    tr.tr("conn.copy_token"),
                    true,
                    move |this, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(token.clone()));
                        let tr2 = this.tr();
                        this.flash(tr2.tr("msg.token_copied"));
                        cx.notify();
                    },
                ))
                .into_any_element(),
            self.texto(wifi_texto, 13.0, wifi_cor),
            div()
                .flex()
                .gap(px(8.0))
                .flex_wrap()
                .child(self.botao_pequeno(
                    cx,
                    "wifi-only-here".into(),
                    tr.tr("btn.wifi_only_here"),
                    false,
                    |this, _, cx| {
                        let tr2 = this.tr();
                        match this.svc.current_ssid_cached(Duration::from_secs(5)) {
                            Some(ssid) => {
                                this.svc.set_allowed_wifis(vec![ssid.clone()]);
                                this.flash(tr2.t("msg.wifi_only_here", &[("ssid", &ssid)]));
                            }
                            None => this.flash(tr2.tr("msg.wifi_read_fail")),
                        }
                        cx.notify();
                    },
                ))
                .child(self.botao_pequeno(
                    cx,
                    "wifi-any".into(),
                    tr.tr("btn.wifi_any"),
                    false,
                    |this, _, cx| {
                        this.svc.set_allowed_wifis(Vec::new());
                        let tr2 = this.tr();
                        this.flash(tr2.tr("msg.wifi_any"));
                        cx.notify();
                    },
                ))
                .child(self.botao_pequeno(
                    cx,
                    "wifi-edit".into(),
                    tr.tr("btn.wifi_edit"),
                    false,
                    |this, _, cx| {
                        let atual = this.svc.current_ssid_cached(Duration::from_secs(60));
                        let texto = this.svc.config_snapshot().allowed_wifis.join(", ");
                        this.dialogo = Dialogo::Wifi { texto, atual };
                        this.focar_campo(Campo::Wifi);
                        cx.notify();
                    },
                ))
                .into_any_element(),
        ]));
        filhos.push(self.cartao(vec![
            self.texto_forte(tr.tr("diag.title"), 15.0, p.texto),
            self.texto(tr.tr("diag.body"), 13.0, p.suave),
            div().flex().child(self.botao_pequeno(
                cx,
                "diagnostics".into(),
                tr.tr("diag.button"),
                true,
                |this, _, cx| {
                    this.dialogo = Dialogo::Diagnostico { checks: this.svc.diagnostics() };
                    cx.notify();
                },
            )).into_any_element(),
        ]));
        filhos
    }

    fn tela_ajustes(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tr = self.tr();
        let p = self.paleta();
        let cfg = self.cfg_rc();
        let mut filhos: Vec<AnyElement> = Vec::new();
        filhos.push(self.texto_forte(tr.tr("nav.settings"), 18.0, p.texto));
        // Idioma: automático, português, inglês, espanhol.
        let mut idiomas = div().flex().gap(px(8.0)).flex_wrap();
        for (codigo, rotulo) in [
            ("auto", tr.tr("settings.language_auto")),
            ("pt", "Português".to_string()),
            ("en", "English".to_string()),
            ("es", "Español".to_string()),
        ] {
            let selecionado = cfg.language == codigo;
            idiomas = idiomas.child(self.botao_selecao(
                cx,
                SharedString::from(format!("idioma-{codigo}")),
                rotulo,
                selecionado,
                move |this, _, cx| {
                    this.svc.set_language(Some(codigo));
                    let tr2 = this.tr();
                    this.flash(tr2.tr("msg.settings_saved"));
                    cx.notify();
                },
            ));
        }
        // Temas da prévia: Claro, Escuro e OLED.
        let temas = self.seletor_tema(cx);
        // Aparencia: Normal ou Vidro (Liquid Glass), escolha
        // ortogonal ao tema e espelhada no Android.
        let mut aparencias = div().flex().gap(px(8.0)).flex_wrap();
        for (codigo, chave) in [
            ("normal", "settings.appearance_normal"),
            ("glass", "settings.appearance_glass"),
        ] {
            let selecionado = cfg.appearance == codigo;
            aparencias = aparencias.child(self.botao_selecao(
                cx,
                SharedString::from(format!("aparencia-{codigo}")),
                tr.tr(chave),
                selecionado,
                move |this, _, cx| {
                    this.vidro = codigo == "glass";
                    this.svc.set_appearance(codigo);
                    let tr2 = this.tr();
                    this.flash(tr2.tr("msg.settings_saved"));
                    cx.notify();
                },
            ));
        }
        if self.autostart.is_none() {
            self.autostart = Some(autostart::get_autostart());
        }
        let autostart_ligado = self.autostart.unwrap_or(false);
        filhos.push(self.cartao(vec![
            self.texto_forte(tr.tr("settings.language"), 14.0, p.texto),
            idiomas.into_any_element(),
            self.texto_forte(tr.tr("settings.theme"), 14.0, p.texto),
            temas.into_any_element(),
            self.texto_forte(tr.tr("settings.appearance"), 14.0, p.texto),
            aparencias.into_any_element(),
            self.interruptor(
                cx,
                "autostart",
                tr.tr("settings.autostart"),
                autostart_ligado,
                move |this, _, cx| {
                    let novo = !autostart_ligado;
                    let comando = std::env::current_exe()
                        .map(|exe| format!("\"{}\" --tray", exe.to_string_lossy()))
                        .unwrap_or_default();
                    let tr2 = this.tr();
                    if autostart::set_autostart(novo, &comando) {
                        this.autostart = Some(novo);
                        this.flash(tr2.tr("msg.settings_saved"));
                    } else {
                        this.flash(tr2.tr("msg.autostart_failed"));
                    }
                    cx.notify();
                },
            ),
            self.interruptor(
                cx,
                "start-minimized",
                tr.tr("settings.start_minimized"),
                cfg.start_minimized,
                move |this, _, cx| {
                    let atual = this.svc.config_snapshot().start_minimized;
                    this.svc.set_start_minimized(!atual);
                    cx.notify();
                },
            ),
            self.interruptor(
                cx,
                "daily-sync",
                tr.tr("settings.daily"),
                cfg.daily_sync_enabled,
                move |this, _, cx| {
                    let atual = this.svc.config_snapshot().daily_sync_enabled;
                    this.svc.set_daily_sync_enabled(!atual);
                    cx.notify();
                },
            ),
        ]));
        // Atualização com ação de download, nunca só aviso.
        filhos.push(self.cartao(vec![
            self.texto_forte(tr.tr("update.title"), 15.0, p.texto),
            self.texto(
                tr.t(
                    "update.current",
                    &[("version", recomp_sync::VERSION)],
                ),
                13.0,
                p.suave,
            ),
            div()
                .flex()
                .gap(px(8.0))
                .child(self.botao(
                    cx,
                    "check-updates".into(),
                    tr.tr("btn.check_updates"),
                    true,
                    false,
                    |this, _, cx| {
                        this.start_update_check(true);
                        cx.notify();
                    },
                ))
                .into_any_element(),
        ]));
        filhos.push(self.suporte(cx));
        filhos
    }
}

impl UiApp {
    /// Invólucro de todo painel sobreposto (3.0.2): X visível
    /// no canto superior direito, rótulo Fechar nos três
    /// idiomas, fecha com fade curto. Vale para Escolher jogo,
    /// confirmar, inicial, Wi-Fi, jogo, backups e atualização.
    fn dialogo_envolucro(
        &self,
        cx: &mut Context<Self>,
        titulo: String,
        filhos: Vec<AnyElement>,
    ) -> AnyElement {
        let p = self.paleta();
        let opacidade = match self.dialogo_fechando_desde {
            Some(desde) => {
                let fracao = (desde.elapsed().as_millis() as f32 / 160.0).min(1.0);
                1.0 - 0.85 * fracao
            }
            None => 1.0,
        };
        let cabecalho = div()
            .flex()
            .items_start()
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.texto_forte(titulo, 18.0, p.texto))
                    .into_any_element(),
            )
            .child(
                div()
                    .id("dialogo-fechar-x")
                    .flex_none()
                    .w(px(36.0))
                    .h(px(36.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(gpui::rgba(p.borda_rgba))
                    .bg(gpui::rgba(p.cartao_rgba))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.suave))
                    .relative()
                    .hover(move |s| {
                        s.bg(rgb(p.pilula_bg))
                            .border_color(rgb(p.borda_hover))
                            .text_color(rgb(p.texto))
                    })
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.fechar_dialogo();
                        cx.notify();
                    }))
                    .child(SharedString::from("\u{2715}"))
                    .into_any_element(),
            )
            .into_any_element();
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x00000099))
            .opacity(opacidade)
            .child(
                div()
                    .id("dialogo-rolagem")
                    .w(px(760.0))
                    .max_h(px(640.0))
                    .overflow_x_hidden()
                    .overflow_y_scroll()
                    .track_scroll(&self.dialogo_scroll)
                    .rounded(px(18.0))
                    .border_1()
                    .border_color(gpui::rgba(p.borda_rgba))
                    .bg(gpui::rgba(p.cartao_rgba))
                    .shadow_xl()
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(cabecalho)
                    .children(filhos)
                    .with_animation(
                        "dialogo-entrada",
                        Animation::new(Duration::from_millis(260)).with_easing(ease_out_quint()),
                        |el, delta| el.opacity(0.3 + 0.7 * delta),
                    ),
            )
            .into_any_element()
    }

    fn render_dialogo(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let tr = self.tr();
        let p = self.paleta();
        match &self.dialogo {
            Dialogo::Nenhum => None,
            Dialogo::Confirmar(confirm) => {
                let confirm = confirm.clone();
                let acao = confirm.acao.clone();
                let filhos = vec![
                    self.texto(confirm.corpo.clone(), 14.0, p.suave),
                    div()
                        .flex()
                        .gap(px(8.0))
                        .justify_end()
                        .child(self.botao(
                            cx,
                            "confirm-cancel".into(),
                            tr.tr("dialog.no"),
                            false,
                            false,
                            |this, _, cx| {
                                this.fechar_dialogo();
                                cx.notify();
                            },
                        ))
                        .child(self.botao(
                            cx,
                            "confirm-ok".into(),
                            confirm.rotulo.clone(),
                            true,
                            false,
                            move |this, _, cx| {
                                this.executar_confirmacao(acao.clone(), cx);
                            },
                        ))
                        .into_any_element(),
                ];
                Some(self.dialogo_envolucro(cx, confirm.titulo.clone(), filhos))
            }
            Dialogo::Inicial { game_id } => {
                let game_id = game_id.clone();
                let nome = self
                    .entradas_rc()
                    .iter()
                    .find(|e| e.game_id() == game_id)
                    .map(|e| e.profile.name.clone())
                    .unwrap_or_else(|| game_id.clone());
                let gid_pc = game_id.clone();
                let gid_android = game_id.clone();
                let titulo = tr.t("initial.title", &[("name", &nome)]);
                let filhos = vec![
                    self.texto_forte(tr.tr("initial.heading"), 15.0, p.texto),
                    self.texto(tr.tr("initial.body"), 13.0, p.suave),
                    div()
                        .flex()
                        .gap(px(8.0))
                        .flex_wrap()
                        .child(self.botao(
                            cx,
                            "initial-pc".into(),
                            tr.tr("initial.from_pc"),
                            true,
                            false,
                            move |this, _, cx| {
                                this.run_initial_sync(&gid_pc, "pc");
                                cx.notify();
                            },
                        ))
                        .child(self.botao(
                            cx,
                            "initial-android".into(),
                            tr.tr("initial.from_android"),
                            false,
                            false,
                            move |this, _, cx| {
                                this.run_initial_sync(&gid_android, "android");
                                cx.notify();
                            },
                        ))
                        .child(self.botao(
                            cx,
                            "initial-cancel".into(),
                            tr.tr("initial.cancel"),
                            false,
                            false,
                            |this, _, cx| {
                                this.fechar_dialogo();
                                cx.notify();
                            },
                        ))
                        .into_any_element(),
                    self.texto(tr.tr("initial.footer"), 12.0, p.suave),
                ];
                Some(self.dialogo_envolucro(cx, titulo, filhos))
            }
            Dialogo::Wifi { atual, .. } => {
                let atual = atual.clone();
                let atual_texto = match &atual {
                    Some(ssid) => tr.t("wifi.current", &[("ssid", ssid)]),
                    None => tr.tr("wifi.current_unknown"),
                };
                let mut filhos = vec![
                    self.texto_forte(tr.tr("wifi.heading"), 15.0, p.texto),
                    self.texto(tr.tr("wifi.body"), 13.0, p.suave),
                    self.texto(atual_texto, 13.0, p.suave),
                    self.campo_texto(cx, Campo::Wifi, tr.tr("wifi.entry_label"), String::new()),
                ];
                let mut botoes = div().flex().gap(px(8.0)).flex_wrap();
                if let Some(ssid) = atual {
                    botoes = botoes.child(self.botao_pequeno(
                        cx,
                        "wifi-use-current".into(),
                        tr.tr("wifi.use_current"),
                        false,
                        move |this, _, cx| {
                            if let Dialogo::Wifi { texto, .. } = &mut this.dialogo {
                                *texto = ssid.clone();
                            }
                            cx.notify();
                        },
                    ));
                }
                botoes = botoes
                    .child(self.botao(
                        cx,
                        "wifi-cancel".into(),
                        tr.tr("wifi.cancel"),
                        false,
                        false,
                        |this, _, cx| {
                            this.fechar_dialogo();
                            this.campo_ativo = None;
                            cx.notify();
                        },
                    ))
                    .child(self.botao(
                        cx,
                        "wifi-save".into(),
                        tr.tr("wifi.save"),
                        true,
                        false,
                        |this, _, cx| {
                            this.salvar_wifi(cx);
                            cx.notify();
                        },
                    ));
                filhos.push(botoes.into_any_element());
                Some(self.dialogo_envolucro(cx, tr.tr("wifi.title"), filhos))
            }
            Dialogo::Jogo(dlg) => {
                let titulo = if dlg.editing.is_some() {
                    tr.tr("game.edit_title")
                } else {
                    tr.tr("game.add_title")
                };
                let erro = dlg.error.clone();
                let mut filhos: Vec<AnyElement> = Vec::new();
                filhos.push(self.texto_forte(tr.tr("game.section_game"), 14.0, p.acento));
                filhos.push(self.campo_texto(cx, Campo::Nome, tr.tr("game.name"), String::new()));
                filhos.push(self.campo_texto(cx, Campo::Id, tr.tr("game.id"), String::new()));
                filhos.push(self.texto_forte(tr.tr("game.section_pc"), 14.0, p.acento));
                filhos.push(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .items_end()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(self.campo_texto(
                                    cx,
                                    Campo::Pasta,
                                    tr.tr("game.folder"),
                                    String::new(),
                                ))
                                .into_any_element(),
                        )
                        .child(self.botao(
                            cx,
                            "game-choose-folder".into(),
                            tr.tr("game.choose_folder"),
                            false,
                            false,
                            |this, _, cx| {
                                this.escolher_pasta();
                                cx.notify();
                            },
                        ))
                        .into_any_element(),
                );
                filhos.push(self.campo_texto(
                    cx,
                    Campo::SavePc,
                    tr.tr("game.pc_save_rel"),
                    String::new(),
                ));
                filhos.push(self.campo_texto(
                    cx,
                    Campo::Processos,
                    tr.tr("game.pc_process_names"),
                    String::new(),
                ));
                filhos.push(self.texto(tr.tr("game.pc_process_hint"), 11.0, p.suave));
                filhos.push(self.campo_texto(
                    cx,
                    Campo::Include,
                    tr.tr("game.include"),
                    String::new(),
                ));
                filhos.push(self.texto_forte(tr.tr("game.section_android"), 14.0, p.acento));
                filhos.push(self.campo_texto(
                    cx,
                    Campo::SaveAndroid,
                    tr.tr("game.android_save_path"),
                    String::new(),
                ));
                filhos.push(self.campo_texto(
                    cx,
                    Campo::PacoteAndroid,
                    tr.tr("game.android_package"),
                    String::new(),
                ));
                if !erro.is_empty() {
                    filhos.push(self.texto(erro, 13.0, p.vermelho));
                }
                filhos.push(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .justify_end()
                        .child(self.botao(
                            cx,
                            "game-cancel".into(),
                            tr.tr("game.cancel"),
                            false,
                            false,
                            |this, _, cx| {
                                this.fechar_dialogo();
                                this.campo_ativo = None;
                                cx.notify();
                            },
                        ))
                        .child(self.botao(
                            cx,
                            "game-save".into(),
                            tr.tr("game.save"),
                            true,
                            false,
                            |this, _, cx| {
                                this.salvar_jogo(cx);
                                cx.notify();
                            },
                        ))
                        .into_any_element(),
                );
                Some(self.dialogo_envolucro(cx, titulo, filhos))
            }
            Dialogo::Backups {
                game_id,
                nome,
                items,
                selecionado,
                restaurando,
            } => {
                let game_id = game_id.clone();
                let nome = nome.clone();
                let items = items.clone();
                let selecionado = *selecionado;
                let restaurando = *restaurando;
                let mut filhos: Vec<AnyElement> =
                    vec![self.texto(tr.tr("backups.intro"), 13.0, p.suave)];
                if items.is_empty() {
                    filhos.push(self.texto(tr.tr("backups.empty"), 13.0, p.suave));
                } else {
                    let mut lista = div().flex().flex_col().gap(px(6.0));
                    for (i, item) in items.iter().enumerate() {
                        let quando = item
                            .date
                            .map(|d| d.format("%d/%m/%Y %H:%M").to_string())
                            .unwrap_or_else(|| item.stamp.clone());
                        let rotulo = tr.t(
                            "backups.row",
                            &[
                                ("when", &quando),
                                ("count", &item.files.to_string()),
                                ("size", &fmt_size(item.size)),
                            ],
                        );
                        lista = lista.child(self.botao_pequeno(
                            cx,
                            SharedString::from(format!("backup-{i}")),
                            rotulo,
                            selecionado == Some(i),
                            move |this, _, cx| {
                                if let Dialogo::Backups { selecionado, .. } = &mut this.dialogo {
                                    *selecionado = Some(i);
                                }
                                cx.notify();
                            },
                        ));
                    }
                    filhos.push(lista.into_any_element());
                }
                let mut botoes = div().flex().gap(px(8.0)).justify_end();
                botoes = botoes.child(self.botao(
                    cx,
                    "backups-close".into(),
                    tr.tr("dialog.close"),
                    false,
                    false,
                    |this, _, cx| {
                        this.fechar_dialogo();
                        cx.notify();
                    },
                ));
                if let Some(i) = selecionado {
                    if let Some(item) = items.get(i) {
                        let stamp = item.stamp.clone();
                        let quando = item
                            .date
                            .map(|d| d.format("%d/%m/%Y %H:%M").to_string())
                            .unwrap_or_else(|| stamp.clone());
                        botoes = botoes.child(self.botao(
                            cx,
                            "backups-restore".into(),
                            tr.tr("backups.restore"),
                            true,
                            restaurando,
                            move |this, _, cx| {
                                let tr2 = this.tr();
                                this.dialogo = Dialogo::Confirmar(ConfirmDialog {
                                    titulo: tr2.tr("backups.restore_title"),
                                    corpo: tr2.t("confirm.restore_body", &[("when", &quando)]),
                                    rotulo: tr2.tr("dialog.yes"),
                                    acao: ConfirmAction::RestaurarBackup {
                                        game_id: game_id.clone(),
                                        stamp: stamp.clone(),
                                    },
                                });
                                cx.notify();
                            },
                        ));
                    }
                }
                filhos.push(botoes.into_any_element());
                Some(self.dialogo_envolucro(cx, tr.t("backups.title", &[("name", &nome)]), filhos))
            }
            Dialogo::Previa {
                game_id,
                nome,
                preview,
            } => {
                let game_id = game_id.clone();
                let nome = nome.clone();
                let preview = preview.clone();
                let mut filhos = vec![self.texto(tr.tr("preview.body"), 13.0, p.suave)];
                if preview.items.is_empty() {
                    filhos.push(self.texto(tr.tr("preview.empty"), 13.0, p.ok));
                }
                for item in preview.items.iter().take(30) {
                    let fmt_when = |mtime: Option<f64>| {
                        mtime
                            .and_then(|v| chrono::DateTime::from_timestamp(v as i64, 0))
                            .map(|dt| {
                                dt.with_timezone(&Local)
                                    .format("%d/%m/%Y %H:%M")
                                    .to_string()
                            })
                            .unwrap_or_else(|| "-".to_string())
                    };
                    let linha = if item.conflict {
                        tr.t(
                            "preview.conflict",
                            &[
                                ("rel", &item.rel),
                                ("pc_size", &fmt_size(item.local_size.unwrap_or(0))),
                                ("pc_when", &fmt_when(item.local_mtime)),
                                ("phone_size", &fmt_size(item.remote_size.unwrap_or(0))),
                                ("phone_when", &fmt_when(item.remote_mtime)),
                            ],
                        )
                    } else if item.direction == "push" {
                        tr.t(
                            "preview.to_phone",
                            &[
                                ("rel", &item.rel),
                                ("size", &fmt_size(item.local_size.unwrap_or(0))),
                            ],
                        )
                    } else {
                        tr.t(
                            "preview.to_pc",
                            &[
                                ("rel", &item.rel),
                                ("size", &fmt_size(item.remote_size.unwrap_or(0))),
                            ],
                        )
                    };
                    filhos.push(self.texto(
                        linha,
                        13.0,
                        if item.conflict { p.aviso } else { p.texto },
                    ));
                }
                filhos.push(self.texto(
                    tr.t("preview.equal", &[("count", &preview.equal.to_string())]),
                    12.0,
                    p.suave,
                ));
                let mut botoes = div().flex().gap(px(8.0)).flex_wrap().justify_end();
                botoes = botoes.child(self.botao(
                    cx,
                    "preview-close".into(),
                    tr.tr("dialog.close"),
                    false,
                    false,
                    |this, _, cx| {
                        this.fechar_dialogo();
                        cx.notify();
                    },
                ));
                if preview.has_conflicts() {
                    let gid_pc = game_id.clone();
                    botoes = botoes.child(self.botao(
                        cx,
                        "preview-use-pc".into(),
                        tr.tr("preview.use_pc"),
                        true,
                        false,
                        move |this, _, cx| {
                            let svc = Arc::clone(&this.svc);
                            let gid = gid_pc.clone();
                            std::thread::spawn(move || {
                                svc.resolve_conflict(&gid, "pc");
                            });
                            this.fechar_dialogo();
                            cx.notify();
                        },
                    ));
                    let gid_phone = game_id.clone();
                    botoes = botoes.child(self.botao(
                        cx,
                        "preview-use-phone".into(),
                        tr.tr("preview.use_phone"),
                        false,
                        false,
                        move |this, _, cx| {
                            let svc = Arc::clone(&this.svc);
                            let gid = gid_phone.clone();
                            std::thread::spawn(move || {
                                svc.resolve_conflict(&gid, "android");
                            });
                            this.fechar_dialogo();
                            cx.notify();
                        },
                    ));
                } else if !preview.items.is_empty() {
                    let gid_sync = game_id.clone();
                    botoes = botoes.child(self.botao(
                        cx,
                        "preview-sync".into(),
                        tr.tr("preview.sync_now"),
                        true,
                        false,
                        move |this, _, cx| {
                            let svc = Arc::clone(&this.svc);
                            let gid = gid_sync.clone();
                            std::thread::spawn(move || {
                                svc.sync_now(Some(&gid));
                            });
                            this.fechar_dialogo();
                            cx.notify();
                        },
                    ));
                }
                filhos.push(botoes.into_any_element());
                Some(self.dialogo_envolucro(cx, tr.t("preview.title", &[("name", &nome)]), filhos))
            }
            Dialogo::Diagnostico { checks } => {
                let checks = checks.clone();
                let mut filhos = vec![self.texto(tr.tr("diag.body"), 13.0, p.suave)];
                for check in &checks {
                    let rotulo = tr.t(&format!("diag.{}", check.key), &[("detail", &check.detail)]);
                    let estado = if check.ok {
                        tr.tr("diag.ok")
                    } else {
                        tr.tr("diag.fail")
                    };
                    filhos.push(self.texto(
                        format!("{estado} · {rotulo}"),
                        13.0,
                        if check.ok { p.ok } else { p.aviso },
                    ));
                }
                filhos.push(
                    div()
                        .flex()
                        .justify_end()
                        .child(self.botao(
                            cx,
                            "diag-close".into(),
                            tr.tr("dialog.close"),
                            true,
                            false,
                            |this, _, cx| {
                                this.fechar_dialogo();
                                cx.notify();
                            },
                        ))
                        .into_any_element(),
                );
                Some(self.dialogo_envolucro(cx, tr.tr("diag.title"), filhos))
            }
            Dialogo::Escolher => Some(self.render_escolher(cx)),
            Dialogo::Atualizacao => Some(self.render_atualizacao(cx)),
        }
    }

    fn render_escolher(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tr = self.tr();
        let p = self.paleta();
        let mut filhos: Vec<AnyElement> = Vec::new();
        filhos.push(self.campo_texto(
            cx,
            Campo::Busca,
            tr.tr("choose.search"),
            tr.tr("choose.search"),
        ));
        let estado = self.catalogo.lock().unwrap();
        match &*estado {
            CatalogState::Idle | CatalogState::Loading => {
                filhos.push(self.texto(tr.tr("choose.loading"), 13.0, p.suave));
            }
            CatalogState::Loaded(loaded) => {
                let fonte = match loaded.source {
                    recompa::Source::Network => tr.tr("choose.source_network"),
                    recompa::Source::Cache => tr.tr("choose.source_cache"),
                    recompa::Source::Embedded => tr.tr("choose.source_embedded"),
                };
                filhos.push(self.texto(fonte, 12.0, p.suave));
                let busca = self.busca.trim().to_lowercase();
                let filtrados: Vec<&recompa::Port> = loaded
                    .ports
                    .iter()
                    .filter(|port| busca.is_empty() || port.search_text.contains(&busca))
                    .collect();
                filhos.push(self.texto(
                    tr.t("choose.count", &[("count", &filtrados.len().to_string())]),
                    12.0,
                    p.suave,
                ));
                if filtrados.is_empty() {
                    filhos.push(self.texto(
                        if busca.is_empty() {
                            tr.tr("choose.empty")
                        } else {
                            tr.tr("choose.no_match")
                        },
                        13.0,
                        p.suave,
                    ));
                }
                let existentes: Vec<String> = self
                    .entradas_rc()
                    .iter()
                    .map(|e| e.game_id().to_string())
                    .collect();
                let mut lista = div().flex().flex_col().gap(px(6.0));
                for port in filtrados.iter().take(self.catalogo_mostrados) {
                    let port = (*port).clone();
                    let ja = port
                        .local_game_id
                        .as_ref()
                        .map(|id| existentes.contains(id))
                        .unwrap_or(false);
                    let selo = if port.verified {
                        tr.tr("recomps.verified")
                    } else {
                        tr.tr("recomps.pending")
                    };
                    let rotulo = format!("{} - {} - {}", port.name, port.game, selo);
                    let port_acao = port.clone();
                    lista = lista.child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(largura_maior_palavra(&rotulo, 13.0)))
                                    .max_w_full()
                                    .whitespace_normal()
                                    .line_height(relative(1.45))
                                    .text_size(px(13.0))
                                    .text_color(rgb(p.texto))
                                    .child(SharedString::from(rotulo)),
                            )
                            .child(self.botao_pequeno(
                                cx,
                                SharedString::from(format!("choose-{}", port.id)),
                                if ja {
                                    tr.tr("choose.already_added")
                                } else {
                                    tr.tr("choose.use_game")
                                },
                                false,
                                move |this, _, cx| {
                                    if port_acao.verified {
                                        this.dialogo = Dialogo::Jogo(GameDialog::from_port(
                                            &port_acao, &this.svc,
                                        ));
                                    } else {
                                        let tr2 = this.tr();
                                        this.dialogo = Dialogo::Confirmar(ConfirmDialog {
                                            titulo: tr2.tr("choose.unverified_title"),
                                            corpo: tr2.t(
                                                "choose.unverified_body",
                                                &[("name", &port_acao.name)],
                                            ),
                                            rotulo: tr2.tr("choose.unverified_confirm"),
                                            acao: ConfirmAction::AdicionarNaoVerificado {
                                                port: port_acao.clone(),
                                            },
                                        });
                                    }
                                    cx.notify();
                                },
                            ))
                            .into_any_element(),
                    );
                }
                filhos.push(lista.into_any_element());
                if filtrados.len() > self.catalogo_mostrados {
                    let restantes = filtrados.len() - self.catalogo_mostrados;
                    filhos.push(
                        div()
                            .flex()
                            .child(self.botao_pequeno(
                                cx,
                                "choose-more".into(),
                                tr.t("choose.show_more", &[("remaining", &restantes.to_string())]),
                                false,
                                |this, _, cx| {
                                    this.catalogo_mostrados += CATALOG_PAGE;
                                    cx.notify();
                                },
                            ))
                            .into_any_element(),
                    );
                }
            }
        }
        drop(estado);
        filhos.push(
            div()
                .flex()
                .gap(px(8.0))
                .justify_end()
                .child(self.botao_pequeno(
                    cx,
                    "choose-refresh".into(),
                    tr.tr("choose.refresh"),
                    false,
                    |this, _, cx| {
                        this.garantir_catalogo(true);
                        cx.notify();
                    },
                ))
                .child(self.botao(
                    cx,
                    "choose-close".into(),
                    tr.tr("dialog.close"),
                    false,
                    false,
                    |this, _, cx| {
                        this.fechar_dialogo();
                        this.campo_ativo = None;
                        cx.notify();
                    },
                ))
                .into_any_element(),
        );
        self.dialogo_envolucro(cx, tr.tr("choose.title"), filhos)
    }

    fn render_atualizacao(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tr = self.tr();
        let p = self.paleta();
        let mut filhos: Vec<AnyElement> = Vec::new();
        let download = self.download_state.lock().unwrap();
        let baixando = matches!(*download, DownloadState::Downloading { .. });
        match &*download {
            DownloadState::Downloading { done, total } => {
                let fracao = match total {
                    Some(total) if *total > 0 => *done as f32 / *total as f32,
                    _ => 0.5,
                };
                let percentual = (fracao * 100.0).round() as u64;
                filhos.push(self.texto(
                    tr.t(
                        "update.progress",
                        &[
                            ("percent", &percentual.to_string()),
                            ("done", &fmt_size(*done)),
                            (
                                "total",
                                &total.map(fmt_size).unwrap_or_else(|| "?".to_string()),
                            ),
                        ],
                    ),
                    13.0,
                    p.texto,
                ));
                filhos.push(self.barra_progresso(777, fracao));
            }
            DownloadState::Done(path) => {
                let path = path.clone();
                filhos.push(self.texto(
                    tr.t("update.downloaded", &[("path", &path.to_string_lossy())]),
                    13.0,
                    p.ok,
                ));
                filhos.push(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(self.botao(
                            cx,
                            "update-open-installer".into(),
                            tr.tr("update.installer_open"),
                            true,
                            false,
                            move |this, _, cx| {
                                let tr2 = this.tr();
                                if updater::launch_installer(&path) {
                                    this.flash(tr2.tr("update.installer_open"));
                                } else {
                                    this.flash(tr2.t(
                                        "update.open_failed",
                                        &[("path", &path.to_string_lossy())],
                                    ));
                                }
                                cx.notify();
                            },
                        ))
                        .into_any_element(),
                );
            }
            DownloadState::Failed(erro) => {
                filhos.push(self.texto(
                    tr.t("update.failed", &[("error", erro)]),
                    13.0,
                    p.vermelho,
                ));
            }
            DownloadState::Idle => {}
        }
        drop(download);
        let estado = self.update_state.lock().unwrap();
        match &*estado {
            UpdateState::Idle | UpdateState::Checking => {
                filhos.push(self.texto(tr.tr("update.checking"), 13.0, p.suave));
            }
            UpdateState::UpToDate => {
                filhos.push(self.texto(
                    tr.t("update.up_to_date", &[("version", recomp_sync::VERSION)]),
                    13.0,
                    p.ok,
                ));
            }
            UpdateState::Failed(erro) => {
                filhos.push(self.texto(
                    tr.t("update.failed", &[("error", erro)]),
                    13.0,
                    p.vermelho,
                ));
                filhos.push(
                    div()
                        .flex()
                        .child(self.botao(
                            cx,
                            "update-retry-check".into(),
                            tr.tr("update.retry"),
                            true,
                            false,
                            |this, _, cx| {
                                this.start_update_check(true);
                                cx.notify();
                            },
                        ))
                        .into_any_element(),
                );
            }
            UpdateState::Available(info) => {
                let info = info.clone();
                filhos.push(self.texto_forte(
                    tr.t("update.available", &[("version", &info.version)]),
                    15.0,
                    p.aviso,
                ));
                if !info.notes.trim().is_empty() {
                    filhos.push(self.texto(tr.tr("update.notes"), 12.0, p.suave));
                    let notas: String = info.notes.chars().take(900).collect();
                    filhos.push(self.texto(notas, 12.0, p.suave));
                }
                if !baixando {
                    let info_download = info.clone();
                    filhos.push(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .flex_wrap()
                            .child(self.botao(
                                cx,
                                "update-download".into(),
                                tr.tr("update.download_install"),
                                true,
                                false,
                                move |this, _, cx| {
                                    this.start_download(info_download.clone());
                                    cx.notify();
                                },
                            ))
                            .child(self.botao(
                                cx,
                                "update-later".into(),
                                tr.tr("update.later"),
                                false,
                                false,
                                |this, _, cx| {
                                    this.fechar_dialogo();
                                    cx.notify();
                                },
                            ))
                            .into_any_element(),
                    );
                }
            }
        }
        drop(estado);
        filhos.push(
            div()
                .flex()
                .justify_end()
                .child(self.botao(
                    cx,
                    "update-close".into(),
                    tr.tr("dialog.close"),
                    false,
                    false,
                    |this, _, cx| {
                        this.fechar_dialogo();
                        cx.notify();
                    },
                ))
                .into_any_element(),
        );
        self.dialogo_envolucro(cx, tr.tr("update.title"), filhos)
    }
}

impl UiApp {
    /// Seletor Claro, Escuro e OLED da prévia, usado no
    /// cabeçalho do início e nos Ajustes.
    fn seletor_tema(&self, cx: &mut Context<Self>) -> AnyElement {
        let tr = self.tr();
        let mut linha = div().flex().gap(px(6.0)).flex_wrap();
        for tema in [Tema::Claro, Tema::Escuro, Tema::Oled] {
            linha = linha.child(self.botao_selecao(
                cx,
                SharedString::from(format!("tema-{}", tema.nome())),
                tr.tr(tema.chave()),
                self.tema == tema,
                move |this, _, cx| {
                    this.tema = tema;
                    gravar_tema(tema);
                    this.svc.set_theme(tema.config());
                    cx.notify();
                },
            ));
        }
        linha.into_any_element()
    }

    /// Cabeçalho do início, idêntico à prévia: logo quadrada
    /// arredondada em gradiente verde-azulado com R branco,
    /// título, subtítulo, pílula PC conectado e os três temas.
    fn cabecalho(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tr = self.tr();
        let p = self.paleta();
        let subtitulo = tr.tr("app.subtitle_home");
        let conectado = tr.tr("conn.pc_connected");
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .flex_wrap()
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex_none()
                            .w(px(54.0))
                            .h(px(54.0))
                            .rounded(px(15.0))
                            .bg(degrade(135.0, p.acento, p.acento2))
                            .shadow_md()
                            .flex()
                            .items_center()
                            .justify_center()
                            .min_w(px(largura_maior_palavra("R", 28.0)))
                            .whitespace_normal()
                            .line_height(relative(1.45))
                            .text_size(px(28.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff))
                            .child("R"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(largura_maior_palavra(&subtitulo, 13.0)
                                .max(largura_maior_palavra("Recomp Save Sync", 24.0))))
                            .max_w_full()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(self.texto_forte("Recomp Save Sync", 24.0, p.texto))
                            .child(self.texto(subtitulo, 13.0, p.suave))
                            .into_any_element(),
                    )
                    .into_any_element(),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(largura_maior_palavra(&conectado, 12.0) + 24.0))
                            .max_w_full()
                            .whitespace_normal()
                            .line_height(relative(1.45))
                            .rounded_full()
                            .px(px(12.0))
                            .py(px(5.0))
                            .bg(rgb(p.pilula_bg))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.pilula_fg))
                            .child(SharedString::from(conectado)),
                    )
                    .child(self.seletor_tema(cx))
                    .into_any_element(),
            )
            .into_any_element()
    }

    /// Menu lateral: Início, Meus jogos, Escolher jogo,
    /// Ligação, Registro e Ajustes, ativa no fundo da pílula, e a
    /// nota da rede local no fim.
    fn menu_lateral(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tr = self.tr();
        let p = self.paleta();
        let item = |id: &'static str, rotulo: String, ativa: bool| {
            div()
                .id(id)
                .min_w(px(largura_maior_palavra(&rotulo, 14.0) + 28.0))
                .max_w_full()
                .whitespace_normal()
                .line_height(relative(1.45))
                .h(px(44.0))
                .rounded(px(12.0))
                .px(px(14.0))
                .flex()
                .items_center()
                .text_size(px(14.0))
                .font_weight(if ativa {
                    FontWeight::BOLD
                } else {
                    FontWeight::NORMAL
                })
                .bg(if ativa {
                    gpui::Background::from(rgb(p.pilula_bg))
                } else {
                    gpui::Background::from(gpui::rgba(p.lateral_rgba))
                })
                .text_color(rgb(if ativa { p.pilula_fg } else { p.texto }))
                .relative()
                .hover(move |s| s.bg(gpui::rgba(p.cartao2_rgba)).shadow_md())
                .active(|s| s.opacity(0.85))
                .cursor_pointer()
                .child(SharedString::from(rotulo))
        };
        let mut menu = div()
            .flex_none()
            .w(px(232.0))
            .h_full()
            .bg(gpui::rgba(p.lateral_rgba))
            .border_r_1()
            .border_color(gpui::rgba(p.borda_rgba))
            .p(px(18.0))
            .flex()
            .flex_col()
            .gap(px(6.0));
        for aba in [Aba::Inicio, Aba::MeusJogos] {
            let ativa = self.aba == aba;
            menu = menu.child(
                item(
                    match aba {
                        Aba::Inicio => "menu-inicio",
                        _ => "menu-meus-jogos",
                    },
                    tr.tr(aba.chave()),
                    ativa,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.ir_para(aba);
                    cx.notify();
                })),
            );
        }
        menu = menu.child(
            item("menu-escolher", tr.tr("nav.choose_game"), false).on_click(cx.listener(
                |this, _, _, cx| {
                    this.garantir_catalogo(false);
                    this.dialogo = Dialogo::Escolher;
                    cx.notify();
                },
            )),
        );
        for aba in [Aba::Ligacao, Aba::Registro, Aba::Ajustes] {
            let ativa = self.aba == aba;
            menu = menu.child(
                item(
                    match aba {
                        Aba::Ligacao => "menu-ligacao",
                        Aba::Registro => "menu-registro",
                        _ => "menu-ajustes",
                    },
                    tr.tr(aba.chave()),
                    ativa,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.ir_para(aba);
                    cx.notify();
                })),
            );
        }
        menu.child(div().flex_1())
            .child(self.texto(tr.tr("home.note"), 12.0, p.suave))
            .child(self.texto(format!("v{}", recomp_sync::VERSION), 12.0, p.suave))
            .into_any_element()
    }
}

impl Render for UiApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.paleta();
        let menu = self.menu_lateral(cx);
        let cabecalho: Option<AnyElement> = if self.aba == Aba::Inicio {
            Some(self.cabecalho(cx))
        } else {
            None
        };
        let conteudo_tela: Vec<AnyElement> = match self.aba {
            Aba::Inicio => self.tela_inicio(cx),
            Aba::MeusJogos => self.tela_meus_jogos(cx),
            Aba::Ligacao => self.tela_ligacao(cx),
            Aba::Registro => self.tela_registro(cx),
            Aba::Ajustes => self.tela_ajustes(cx),
        };
        let dialogo = self.render_dialogo(cx);
        let flash: Option<AnyElement> = self.flash.as_ref().map(|(texto, _)| {
            div()
                .absolute()
                .left(px(260.0))
                .right(px(28.0))
                .bottom(px(18.0))
                .rounded(px(14.0))
                .border_1()
                .border_color(gpui::rgba(p.borda_rgba))
                .bg(gpui::rgba(p.cartao_rgba))
                .shadow_xl()
                .min_w(px(largura_maior_palavra(texto, 13.0) + 32.0))
                .max_w_full()
                .whitespace_normal()
                .line_height(relative(1.45))
                .px(px(16.0))
                .py(px(11.0))
                .text_size(px(13.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.texto))
                .child(SharedString::from(texto.clone()))
                .with_animation(
                    "flash-entrada",
                    Animation::new(Duration::from_millis(300)).with_easing(ease_out_quint()),
                    |el, delta| el.opacity(0.2 + 0.8 * delta),
                )
                .into_any_element()
        });
        let mut conteudo = div().w_full().min_w_0().flex().flex_col().gap(px(18.0));
        if let Some(cabecalho) = cabecalho {
            conteudo = conteudo.child(cabecalho);
        }
        for filho in conteudo_tela {
            conteudo = conteudo.child(filho);
        }
        // Fundo: solido no normal; no vidro, degrade 160 graus
        // da previa com os dois brilhos radiais nos cantos
        // superiores (verde-azulado a esquerda, azul a direita),
        // atras do menu lateral e dos cartoes translucidos.
        let brilhos: Vec<AnyElement> = if p.vidro {
            vec![
                div()
                    .absolute()
                    .top(px(-140.0))
                    .left(px(-100.0))
                    .w(px(420.0))
                    .h(px(420.0))
                    .rounded_full()
                    .bg(degrade(135.0, 0x7ee8d8, p.fundo_de))
                    .opacity(0.55)
                    .into_any_element(),
                div()
                    .absolute()
                    .top(px(-160.0))
                    .right(px(-80.0))
                    .w(px(440.0))
                    .h(px(440.0))
                    .rounded_full()
                    .bg(degrade(225.0, 0x8ec5ff, p.fundo_para))
                    .opacity(0.5)
                    .into_any_element(),
            ]
        } else {
            Vec::new()
        };
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, evento, window, cx| this.tecla(evento, window, cx)))
            .relative()
            .flex()
            .size_full()
            .overflow_hidden()
            .bg(if p.vidro {
                degrade(160.0, p.fundo_de, p.fundo_para)
            } else {
                gpui::Background::from(rgb(p.fundo))
            })
            .font_family("Segoe UI")
            .children(brilhos)
            .child(menu)
            .child(
                div()
                    .id("conteudo-rolagem")
                    .relative()
                    .min_w_0()
                    .flex_1()
                    .min_h_0()
                    .overflow_x_hidden()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p(px(28.0))
                    .child(conteudo),
            )
            .when_some(dialogo, |el, dialogo| el.child(dialogo))
            .when_some(flash, |el, flash| el.child(flash))
    }
}

impl EntityInputHandler for UiApp {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let campo = self.campo_ativo?;
        let atual = self.valor_campo(campo).to_string();
        let inicio = utf16_para_chars(&atual, range.start);
        let fim = utf16_para_chars(&atual, range.end);
        Some(atual.chars().skip(inicio).take(fim - inicio).collect())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let campo = self.campo_ativo?;
        let pos = chars_para_utf16(self.valor_campo(campo), self.cursor);
        Some(UTF16Selection {
            range: pos..pos,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let campo = self.campo_ativo?;
        let (inicio, fim) = self.marcado?;
        let atual = self.valor_campo(campo);
        Some(chars_para_utf16(atual, inicio)..chars_para_utf16(atual, fim))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marcado = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.substituir_no_campo(range, text, false);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.substituir_no_campo(range, new_text, true);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

/// Abre a janela GPUI fixa e roda até sair de verdade. Fechar no
/// X esconde para a bandeja quando há ícone; sem ícone, fechar
/// fecha, para nunca prender a janela sem volta.
pub fn run_gui(
    svc: Arc<Service>,
    demo: bool,
    start_hidden: bool,
    show_rx: Receiver<()>,
) -> Result<(), String> {
    // Sem DirectComposition, antes de criar a aplicação: com ele
    // a janela escondida deixava moldura transparente fantasma.
    std::env::set_var("GPUI_DISABLE_DIRECT_COMPOSITION", "1");
    ui_tray::definir_visibilidade_inicial(!start_hidden);
    ui_tray::iniciar_vigia_permanente();
    ui_tray::registrar_aumid();
    ui_tray::definir_fechar_para_bandeja(true);
    Application::new().run(move |cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(
            None,
            size(px(ui_tray::LARGURA_JANELA), px(ui_tray::ALTURA_JANELA)),
            cx,
        );
        let janela = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(ui_tray::TITULO_JANELA.into()),
                    ..Default::default()
                }),
                focus: !start_hidden,
                show: !start_hidden,
                is_resizable: false,
                is_minimizable: true,
                window_min_size: Some(size(
                    px(ui_tray::LARGURA_JANELA),
                    px(ui_tray::ALTURA_JANELA),
                )),
                ..Default::default()
            },
            |window, cx| {
                guardar_hwnd(window);
                let entidade = cx.new(|cx| UiApp::new(cx, svc, demo, start_hidden, show_rx));
                let quit = Arc::clone(&entidade.read(cx).quit_requested);
                window.on_window_should_close(cx, move |_window, _cx| {
                    if quit.load(std::sync::atomic::Ordering::SeqCst)
                        || !ui_tray::fechar_para_bandeja_ativo()
                    {
                        return true;
                    }
                    ui_tray::esconder_para_bandeja();
                    false
                });
                entidade.update(cx, |app, _cx| {
                    app.focus.focus(window);
                });
                entidade
            },
        );
        if let Ok(handle) = janela {
            let _ = handle.update(cx, |app, window, cx| {
                app.pulso(window, cx);
            });
            cx.spawn(async move |cx| loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                if handle
                    .update(cx, |app, window, cx| app.pulso(window, cx))
                    .is_err()
                {
                    break;
                }
            })
            .detach();
        }
        if !start_hidden {
            cx.activate(true);
        }
    });
    Ok(())
}

fn guardar_hwnd(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(handle) = <Window as HasWindowHandle>::window_handle(window) {
        if let RawWindowHandle::Win32(win) = handle.as_raw() {
            ui_tray::guardar_hwnd(win.hwnd.get());
        }
    }
}

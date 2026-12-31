#![cfg_attr(windows, windows_subsystem = "windows")]
//! Binário `recomp-sync`, CLI e serviço do Windows (3.0).
//!
//! GUI: o exe NÃO abre consola - arranca direto na UI/bandeja
//! (duplo clique, atalho, arranque automático). Por isso nada do
//! serviço escreve no stdout: sem consola, um `println!` faz o Rust
//! entrar em pânico. O log do serviço vive só em memória (ver
//! `crate::log::SharedLog`) e aparece na tela Registro da UI.
//! Os modos CLI (`--help`, `--version`, `--check-update`,
//! `--sync-now`) ligam-se à consola do processo-pai quando existe
//! (ver `attach_parent_console`) e escrevem com `out_line`/
//! `err_line`, que nunca entram em pânico sem consola.
//!
//! A GUI GPUI, idêntica à prévia normal aprovada, corre por cima do `Service`.
//!
//! Uso:
//! - `recomp-sync` - abre a UI (GPUI) por cima do serviço.
//! - `recomp-sync --service` - arranca só o serviço, sem janela
//!   (o `App.start()` do Python; arranque automático / `--tray`).
//! - `recomp-sync --tray` - abre a UI escondida na bandeja do sistema
//!   (o servidor e os watchers correm em segundo plano - sem abrir a
//!   janela ao login; fechar (X) esconde a janela na bandeja).
//! - `recomp-sync --demo` - abre a UI com um cartão de exemplo
//!   (prévia do rebrand, sem jogos configurados).
//! - `recomp-sync --sync-now` - arranca, faz um sync manual de todos
//!   os jogos e sai (o `run_cli(app, sync_now=True)` do Python).
//! - `recomp-sync --sync-now <game_id>` - sync manual de um jogo.
//! - `recomp-sync --config <caminho>` - config noutro sítio (testes).
//! - `recomp-sync --check-update` - verifica se há versão nova e sai.
//! - `recomp-sync --version` - mostra a versão.

use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::Arc;

use recomp_sync::config::Config;
use recomp_sync::i18n::Translator;
use recomp_sync::service::Service;
use recomp_sync::single_instance::SingleInstance;
use recomp_sync::sync_core::VERSION;

// A UI só existe no Windows (o GPUI é dependência só de Windows);
// no Ubuntu do CI o binário continua a compilar sem ela.
#[cfg(windows)]
mod ui_app;
#[cfg(windows)]
mod ui_tray;

/// Escreve uma linha no stdout sem nunca entrar em pânico: sem
/// consola (arranque pela UI/bandeja) a escrita falha e é ignorada.
fn out_line(line: &str) {
    use std::io::Write as _;
    let _ = writeln!(std::io::stdout(), "{line}");
}

/// Escreve uma linha no stderr sem nunca entrar em pânico (ver `out_line`).
fn err_line(line: &str) {
    use std::io::Write as _;
    let _ = writeln!(std::io::stderr(), "{line}");
}

/// Liga-se à consola do processo-pai quando existe (ex.: o app foi
/// corrido a partir do `cmd`), para os modos CLI mostrarem saída.
/// Sem consola-pai (duplo clique, atalho, arranque automático) falha
/// sem efeito e NENHUMA consola é criada - o exe continua GUI.
#[cfg(windows)]
fn attach_parent_console() {
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }
}

fn print_usage(tr: &Translator) {
    out_line(&format!(
        "recomp-sync {VERSION} - Recomp Save Sync (Windows, Rust)"
    ));
    out_line("");
    out_line(&tr.tr("cli.usage_title"));
    for key in [
        "cli.usage_ui",
        "cli.usage_service",
        "cli.usage_tray",
        "cli.usage_demo",
        "cli.usage_sync_now",
        "cli.usage_config",
        "cli.usage_check_update",
        "cli.usage_version",
    ] {
        out_line(&format!("  {}", tr.tr(key)));
    }
}

/// Tradutor da CLI: idioma gravado na config, ou o do sistema.
fn translator_for(config_path: Option<&std::path::Path>) -> Translator {
    let path = config_path
        .map(|p| p.to_path_buf())
        .unwrap_or_else(Config::default_path);
    let cfg = Config::load(&path);
    Translator::new(Some(&cfg.language))
}

fn main() {
    #[cfg(windows)]
    attach_parent_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Idioma da CLI resolvido antes das mensagens, pela config
    // indicada ou pela do sistema.
    let config_pre: Option<PathBuf> = args
        .windows(2)
        .find(|w| w[0] == "--config")
        .map(|w| PathBuf::from(&w[1]));
    let tr = translator_for(config_pre.as_deref());
    let mut config_path: Option<PathBuf> = None;
    let mut sync_now = false;
    let mut sync_game: Option<String> = None;
    let mut check_update = false;
    let mut service_mode = false;
    let mut demo = false;
    let mut tray_mode = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print_usage(&tr);
                return;
            }
            "--version" | "-V" => {
                out_line(&format!("recomp-sync {VERSION}"));
                return;
            }
            "--config" => {
                i += 1;
                if i >= args.len() {
                    err_line(&tr.tr("cli.config_needs_path"));
                    std::process::exit(2);
                }
                config_path = Some(PathBuf::from(&args[i]));
            }
            "--sync-now" => {
                sync_now = true;
                if i + 1 < args.len() && !args[i + 1].starts_with("--") {
                    i += 1;
                    sync_game = Some(args[i].clone());
                }
            }
            "--check-update" => check_update = true,
            "--service" => service_mode = true,
            "--tray" | "--minimized" => tray_mode = true,
            "--demo" => demo = true,
            other => {
                err_line(&tr.t("cli.unknown_arg", &[("arg", other)]));
                print_usage(&tr);
                std::process::exit(2);
            }
        }
        i += 1;
    }

    if check_update {
        match recomp_sync::updater::check_for_update(
            &tr,
            VERSION,
            std::time::Duration::from_secs(15),
        ) {
            Ok(Some(info)) => {
                out_line(&tr.t(
                    "cli.update_available",
                    &[
                        ("version", &info.version),
                        ("tag", &info.tag),
                        ("url", &info.html_url),
                    ],
                ));
            }
            Ok(None) => out_line(&tr.t("cli.up_to_date", &[("version", VERSION)])),
            Err(e) => {
                err_line(&tr.t("cli.update_check_failed", &[("error", &e.to_string())]));
                std::process::exit(1);
            }
        }
        return;
    }

    let config_path = config_path.unwrap_or_else(Config::default_path);

    // Instância única: uma segunda cópia avisa a principal e sai. A
    // principal mostra a janela (se estiver escondida na bandeja) -
    // o pedido chega à UI por este canal (ver `UiApp::update`). O
    // `Sender` vai dentro de um `Mutex` porque o callback do
    // `SingleInstance` corre noutra thread e exige `Send + Sync`.
    let (show_tx, show_rx) = mpsc::channel::<()>();
    let show_tx = Arc::new(std::sync::Mutex::new(show_tx));
    let show_tx2 = Arc::clone(&show_tx);
    let single = SingleInstance::new_with_quiet(
        recomp_sync::single_instance::DEFAULT_PORT,
        Some(Arc::new(move || {
            if let Ok(tx) = show_tx2.lock() {
                let _ = tx.send(());
            }
        })),
        tray_mode || service_mode,
    );
    if !single.acquire() {
        out_line(&tr.tr("cli.already_running"));
        return;
    }

    recomp_sync::autostart::reconcile_autostart();
    let svc = Service::new(config_path);

    // Sem argumentos (ou --demo / --tray): UI GPUI por cima do serviço.
    if !sync_now && !service_mode {
        svc.start();
        #[cfg(windows)]
        {
            let start_hidden = tray_mode || svc.config_snapshot().start_minimized;
            if let Err(e) = ui_app::run_gui(Arc::clone(&svc), demo, start_hidden, show_rx) {
                err_line(&tr.t("cli.ui_open_failed", &[("error", &e.to_string())]));
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(3600));
                }
            }
            svc.stop();
            return;
        }
        #[cfg(not(windows))]
        {
            let _ = (demo, tray_mode, show_rx);
            out_line(&tr.tr("cli.ui_windows_only"));
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
    }

    svc.start();

    if sync_now {
        // `run_cli(app, sync_now=True)` do Python: arranca, sync, sai.
        // O log do sync vive no buffer em memória - despeja-se aqui
        // para a consola-pai (se houver), que é o único sítio onde um
        // modo CLI o pode mostrar.
        let ok = svc.sync_now(sync_game.as_deref());
        for line in svc.log_lines() {
            out_line(&line);
        }
        svc.stop();
        std::process::exit(if ok { 0 } else { 1 });
    }

    out_line(&tr.t("cli.running", &[("version", VERSION)]));
    // Espera até o processo ser terminado (Ctrl-C / fecho). Sem GUI,
    // o serviço vive enquanto o processo viver; a bandeja do sistema
    // (tray) vem com a UI.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

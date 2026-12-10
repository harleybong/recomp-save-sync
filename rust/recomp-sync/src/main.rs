//! Binário `recomp-sync` — CLI/serviço do Windows (2.0).
//!
//! A GUI (nova UI espelho do Android — ver
//! `rust/rebrand-windows-android-mirror.md`) corre por cima do
//! `Service`.
//!
//! Uso:
//! - `recomp-sync` — abre a UI (egui) por cima do serviço.
//! - `recomp-sync --service` — arranca só o serviço, sem janela
//!   (o `App.start()` do Python; arranque automático / `--tray`).
//! - `recomp-sync --tray` — abre a UI escondida na bandeja do sistema
//!   (o servidor e os watchers correm em segundo plano — sem abrir a
//!   janela ao login; fechar (X) esconde a janela na bandeja).
//! - `recomp-sync --demo` — abre a UI com um cartão de exemplo
//!   (prévia do rebrand, sem jogos configurados).
//! - `recomp-sync --sync-now` — arranca, faz um sync manual de todos
//!   os jogos e sai (o `run_cli(app, sync_now=True)` do Python).
//! - `recomp-sync --sync-now <game_id>` — sync manual de um jogo.
//! - `recomp-sync --config <caminho>` — config noutro sítio (testes).
//! - `recomp-sync --check-update` — verifica se há versão nova e sai.
//! - `recomp-sync --version` — mostra a versão.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;

use recomp_sync::config::Config;
use recomp_sync::service::Service;
use recomp_sync::single_instance::SingleInstance;
use recomp_sync::sync_core::VERSION;

// A UI só existe no Windows (o eframe é dependência só de Windows);
// no Ubuntu do CI o binário continua a compilar sem ela.
#[cfg(windows)]
mod ui_app;
#[cfg(windows)]
mod ui_tray;

fn print_usage() {
    println!("recomp-sync {VERSION} — Recomp Save Sync (Windows, Rust)");
    println!();
    println!("Uso:");
    println!("  recomp-sync                  abre a UI (egui)");
    println!("  recomp-sync --service        só o serviço, sem janela");
    println!("  recomp-sync --tray           UI escondida na bandeja");
    println!("  recomp-sync --demo           UI com cartão de exemplo");
    println!("  recomp-sync --sync-now [jogo]  sync manual e sai");
    println!("  recomp-sync --config <caminho> usa outra config.json");
    println!("  recomp-sync --check-update   verifica se há versão nova");
    println!("  recomp-sync --version        mostra a versão");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
                print_usage();
                return;
            }
            "--version" | "-V" => {
                println!("recomp-sync {VERSION}");
                return;
            }
            "--config" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("--config precisa de um caminho");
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
            "--tray" => tray_mode = true,
            "--demo" => demo = true,
            other => {
                eprintln!("argumento desconhecido: {other}");
                print_usage();
                std::process::exit(2);
            }
        }
        i += 1;
    }

    if check_update {
        match recomp_sync::updater::check_for_update(
            VERSION,
            std::time::Duration::from_secs(15),
        ) {
            Ok(Some(info)) => {
                println!(
                    "Atualização disponível: {} ({}) — {}",
                    info.version, info.tag, info.html_url
                );
            }
            Ok(None) => println!("Já está na versão mais recente ({VERSION})."),
            Err(e) => {
                eprintln!("Não consegui verificar atualizações: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    let config_path = config_path.unwrap_or_else(Config::default_path);

    // Instância única: uma segunda cópia avisa a principal e sai. A
    // principal mostra a janela (se estiver escondida na bandeja) —
    // o pedido chega à UI por este canal (ver `UiApp::update`). O
    // `Sender` vai dentro de um `Mutex` porque o callback do
    // `SingleInstance` corre noutra thread e exige `Send + Sync`.
    let (show_tx, show_rx) = mpsc::channel::<()>();
    let show_tx = Arc::new(std::sync::Mutex::new(show_tx));
    let show_tx2 = Arc::clone(&show_tx);
    let single = SingleInstance::new(
        recomp_sync::single_instance::DEFAULT_PORT,
        Some(Arc::new(move || {
            if let Ok(tx) = show_tx2.lock() {
                let _ = tx.send(());
            }
        })),
    );
    if !single.acquire() {
        println!("[app] já há uma instância a correr — a sair.");
        return;
    }

    let svc = Service::new(config_path);

    // Sem argumentos (ou --demo / --tray): UI egui por cima do serviço.
    if !sync_now && !service_mode {
        svc.start();
        #[cfg(windows)]
        {
            if let Err(e) = ui_app::run_gui(Arc::clone(&svc), demo, tray_mode, show_rx) {
                eprintln!("[app] não consegui abrir a UI: {e} — a correr só o serviço.");
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(3600));
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (demo, tray_mode, show_rx);
            println!("[app] UI só no Windows — a correr só o serviço.");
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
        svc.stop();
        return;
    }

    svc.start();

    if sync_now {
        // `run_cli(app, sync_now=True)` do Python: arranca, sync, sai.
        let ok = svc.sync_now(sync_game.as_deref());
        svc.stop();
        std::process::exit(if ok { 0 } else { 1 });
    }

    println!("[app] recomp-sync {VERSION} a correr — Ctrl-C para sair.");
    // Espera até o processo ser terminado (Ctrl-C / fecho). Sem GUI,
    // o serviço vive enquanto o processo viver; a bandeja do sistema
    // (tray) vem com a UI.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

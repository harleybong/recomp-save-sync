//! Recomp Save Sync 2.0 — núcleo Rust do app Windows.
//!
//! Port do Python (`windows/recomp_sync/`) para Rust, mesmo
//! comportamento e mesmo protocolo HTTP/UDP, compatível com o app
//! Android atual (1.1.11). Ver `rust/README.md`.
//!
//! Módulos (mapa Python -> Rust):
//! - `sync_core` <- `sync_core.py`
//! - `server` <- `server.py`
//! - `watcher` <- `watcher.py`
//! - `reconciler` <- `reconciler.py`
//! - `profiles` <- `profiles.py` (+ `recomps.json`)
//! - `initial` <- `initial.py`
//! - `discovery` <- `discovery.py`
//! - `daily` <- `daily.py`
//! - `updater` <- `updater.py`
//! - `i18n` <- `i18n.py`
//! - `wifi` <- `wifi.py`
//! - `paths` <- `paths.py`
//! - `config` <- `app.py` (DEFAULT_CONFIG / load / save)
//! - `autostart` <- `autostart.py`
//! - `single_instance` <- `single_instance.py`
//! - `service` <- `App` (`app.py`, sem GUI)
//! - `log` <- o `log=print` dos módulos Python
//! - `export` <- `build_backup_zip` (`app.py`, "Exportar backup")
//! - `recompa` <- `RecompaCatalog` (Android, 1.1.0) — catálogo online
//!   do Recompa com cache de 24 h e fallback para a base embutida

pub mod autostart;
pub mod config;
pub mod covers;
pub mod daily;
pub mod discovery;
pub mod export;
pub mod i18n;
pub mod initial;
pub mod log;
pub mod paths;
pub mod profiles;
pub mod recompa;
pub mod reconciler;
pub mod server;
pub mod service;
pub mod single_instance;
pub mod sync_core;
pub mod updater;
pub mod watcher;
pub mod wifi;

/// Versão do app (2.0.3 — a do pacote).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

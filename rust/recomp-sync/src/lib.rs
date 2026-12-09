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

pub mod autostart;
pub mod config;
pub mod daily;
pub mod discovery;
pub mod i18n;
pub mod initial;
pub mod log;
pub mod paths;
pub mod profiles;
pub mod reconciler;
pub mod server;
pub mod service;
pub mod single_instance;
pub mod sync_core;
pub mod updater;
pub mod watcher;
pub mod wifi;

/// Versão do app (2.0.0 — a do pacote).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

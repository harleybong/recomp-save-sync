//! Onde vivem os dados graváveis do app — port de
//! `windows/recomp_sync/paths.py` (1.0.1).
//!
//! Regra (bug 1.0.1, crash real no PC do Harley): os dados graváveis
//! NÃO vivem na pasta de instalação (`C:\Program Files\...`, sem
//! escrita para um utilizador normal) — vivem no diretório de dados
//! do utilizador:
//! - Windows: `%APPDATA%\Recomp Save Sync`
//! - macOS: `~/Library/Application Support/Recomp Save Sync`
//! - Linux: `$XDG_CONFIG_HOME/recomp-save-sync` ou `~/.config/recomp-save-sync`
//!
//! Migração: na primeira execução, os dados antigos (config.json,
//! store/, save-backups/) na pasta de instalação são COPIADOS para o
//! novo local — os originais NÃO são apagados e nada do que já exista
//! no AppData é sobrescrito.

use std::fs;
use std::path::{Path, PathBuf};

use crate::log::LogFn;

pub const APP_DATA_DIR_NAME: &str = "Recomp Save Sync";
pub const APP_DATA_DIR_NAME_LINUX: &str = "recomp-save-sync";
pub const CONFIG_FILENAME: &str = "config.json";
pub const LEGACY_ITEMS: &[&str] = &["config.json", "store", "save-backups"];

/// Pasta gravável dos dados do utilizador.
pub fn data_dir() -> PathBuf {
    if cfg!(windows) {
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.is_empty() {
                return PathBuf::from(appdata).join(APP_DATA_DIR_NAME);
            }
        }
        // APPDATA em falta (raro): o Roaming do utilizador atual.
        return home_dir()
            .join("AppData")
            .join("Roaming")
            .join(APP_DATA_DIR_NAME);
    }
    if cfg!(target_os = "macos") {
        return home_dir()
            .join("Library")
            .join("Application Support")
            .join(APP_DATA_DIR_NAME);
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join(APP_DATA_DIR_NAME_LINUX);
        }
    }
    home_dir().join(".config").join(APP_DATA_DIR_NAME_LINUX)
}

fn home_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home);
        }
    }
    if cfg!(windows) {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.is_empty() {
                return PathBuf::from(profile);
            }
        }
    }
    PathBuf::from(".")
}

/// `true` se `path` estiver dentro de `parent` (case-insensitive no
/// Windows, onde `C:\Program Files` e `c:\program files` são a mesma
/// pasta).
fn is_under(path: &Path, parent: &Path) -> bool {
    if cfg!(windows) {
        let norm = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
        let p = norm(path);
        let par = norm(parent);
        let par = par.trim_end_matches('\\');
        p == par || p.starts_with(&format!("{par}\\"))
    } else {
        path.starts_with(parent)
    }
}

/// Reescreve `store_root`/`backup_root` de uma config antiga para o
/// novo diretório de dados. Devolve a config (o mesmo mapa).
///
/// Três casos, todos para `DATA_DIR/<sub>`:
/// 1. em falta/vazio — fica o default do novo local;
/// 2. RELATIVO (ex.: `"store"` / `"save-backups"`) — um caminho
///    relativo resolve-se contra o diretório de trabalho do processo,
///    que é a pasta de instalação quando o app arranca pelo atalho —
///    por isso NÃO pode ficar relativo: aponta para o novo local;
/// 3. absoluto debaixo da pasta de instalação — a migração 1.0.0 -> 1.0.1.
/// Caminhos absolutos fora da instalação ficam como estão.
pub fn remap_legacy_paths(
    cfg: &mut serde_json::Map<String, serde_json::Value>,
    app_dir: &Path,
    new_dir: &Path,
) {
    for (key, sub) in [("store_root", "store"), ("backup_root", "save-backups")] {
        let value = cfg
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if value.is_empty() {
            cfg.insert(
                key.to_string(),
                serde_json::Value::String(new_dir.join(sub).to_string_lossy().into_owned()),
            );
            continue;
        }
        let p = PathBuf::from(&value);
        if !p.is_absolute() {
            cfg.insert(
                key.to_string(),
                serde_json::Value::String(new_dir.join(sub).to_string_lossy().into_owned()),
            );
        } else if is_under(&p, app_dir) {
            cfg.insert(
                key.to_string(),
                serde_json::Value::String(new_dir.join(sub).to_string_lossy().into_owned()),
            );
        }
    }
}

fn copy_missing(src: &Path, dst: &Path, log: &LogFn) -> Vec<String> {
    let mut copied: Vec<String> = Vec::new();
    if src.is_file() {
        if !dst.exists() {
            if let Some(parent) = dst.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if fs::copy(src, dst).is_ok() {
                copied.push(
                    src.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                );
            }
        }
        return copied;
    }
    if src.is_dir() {
        let mut files: Vec<PathBuf> = Vec::new();
        let mut stack = vec![src.to_path_buf()];
        while let Some(dir) = stack.pop() {
            if let Ok(rd) = fs::read_dir(&dir) {
                let mut entries: Vec<_> = rd.flatten().collect();
                entries.sort_by_key(|e| e.path());
                for e in entries {
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.is_file() {
                        files.push(p);
                    }
                }
            }
        }
        files.sort();
        for item in files {
            let Ok(rel) = item.strip_prefix(src) else {
                continue;
            };
            let target = dst.join(rel);
            if target.exists() {
                continue;
            }
            if let Some(parent) = target.parent() {
                let _ = fs::create_dir_all(parent);
            }
            match fs::copy(&item, &target) {
                Ok(_) => copied.push(rel.to_string_lossy().replace('\\', "/")),
                Err(e) => log(&format!(
                    "[migração] não consegui copiar {item}: {e}",
                    item = item.display()
                )),
            }
        }
    }
    copied
}

/// Migra os dados da instalação antiga (1.0.0 e anteriores) para o
/// novo diretório de dados. Devolve a lista de itens migrados;
/// lista vazia se não havia nada para migrar. Nunca apaga os
/// originais nem sobrescreve ficheiros que já existam no destino.
pub fn migrate_legacy_data(app_dir: &Path, new_dir: &Path, log: &LogFn) -> Vec<String> {
    if app_dir == new_dir {
        return Vec::new();
    }
    let mut migrated: Vec<String> = Vec::new();
    for name in LEGACY_ITEMS {
        let src = app_dir.join(name);
        if !src.exists() {
            continue;
        }
        let copied = copy_missing(&src, &new_dir.join(name), log);
        if !copied.is_empty() {
            migrated.push(name.to_string());
            log(&format!(
                "[migração] {name}: {} arquivo(s) copiado(s) de {} para {} (o original foi mantido).",
                copied.len(),
                src.display(),
                new_dir.join(name).display()
            ));
        }
    }
    migrated
}

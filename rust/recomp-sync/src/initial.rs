//! Sync inicial — port de `initial.py` da versão antiga em Python.
//!
//! Escolha da origem do primeiro sync (PC ou celular), em vez de o
//! primeiro sync decidir sozinho pelo mtime mais recente.
//!
//! Modelo (partilhado pelos dois lados; o store do PC é o cofre central):
//! - Estado por jogo: `"pending"` (ainda não escolheu), `"awaiting"`
//!   (escolheu a origem, à espera que o lado de origem execute) ou
//!   `"done"` (sync inicial feito). Depois de `"done"`, os syncs
//!   voltam à regra normal: mais recente por mtime vence.
//! - A escolha é guardada em dois sítios: na config do jogo
//!   (`initial_source` / `initial_done`, em config.json) e num marcador
//!   no store (`store/.initial/<game_id>.json`), que é a fonte de
//!   verdade entre os dois aparelhos — o servidor expõe-no em
//!   GET/POST `/api/initial`. Escolher num lado dispensa escolher no
//!   outro.
//! - Jogos que já sincronizaram alguma vez (`last_sync`) são `"done"`
//!   por migração — nunca lhes é pedido o sync inicial.
//! - Segurança: o lado que NÃO foi escolhido leva backup com timestamp
//!   antes de ser sobrescrito. Nada é apagado sem backup.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const STATE_PENDING: &str = "pending";
pub const STATE_AWAITING: &str = "awaiting";
pub const STATE_DONE: &str = "done";

pub const SOURCE_PC: &str = "pc";
pub const SOURCE_ANDROID: &str = "android";

/// Marcador do sync inicial de um jogo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Marker {
    pub done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

pub fn marker_path(store_root: &Path, game_id: &str) -> PathBuf {
    store_root.join(".initial").join(format!("{game_id}.json"))
}

/// Marcador do store, ou `None` se nunca houve sync inicial.
pub fn read_marker(store_root: &Path, game_id: &str) -> Option<Marker> {
    let p = marker_path(store_root, game_id);
    let text = fs::read_to_string(p).ok()?;
    serde_json::from_str(&text).ok()
}

/// Grava o marcador (`done`/`source`) e devolve-o.
pub fn write_marker(store_root: &Path, game_id: &str, done: bool, source: Option<&str>) -> Marker {
    let data = Marker {
        done,
        source: source.map(|s| s.to_string()),
    };
    let p = marker_path(store_root, game_id);
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(&data) {
        let _ = fs::write(&p, text);
    }
    data
}

/// Apaga o marcador (refazer o sync inicial).
pub fn delete_marker(store_root: &Path, game_id: &str) {
    let _ = fs::remove_file(marker_path(store_root, game_id));
}

/// Estado do sync inicial de um jogo.
///
/// `entry`: item de `"games"` da config (pode ter `initial_source`,
/// `initial_done`, `last_sync`). `marker`: o marcador do store.
/// Devolve `(estado, origem)` — origem é `"pc"`/`"android"`/`None`.
pub fn status(
    entry: Option<&crate::config::GameEntry>,
    marker: Option<&Marker>,
) -> (String, Option<String>) {
    // Já sincronizou alguma vez -> done (migração de jogos antigos).
    if let Some(e) = entry {
        if e.initial_done.unwrap_or(false) || !e.last_sync.as_deref().unwrap_or("").is_empty() {
            return (STATE_DONE.to_string(), e.initial_source.clone());
        }
        if let Some(source) = &e.initial_source {
            if source == SOURCE_PC || source == SOURCE_ANDROID {
                return (STATE_AWAITING.to_string(), Some(source.clone()));
            }
        }
    }
    if let Some(m) = marker {
        if m.done {
            return (STATE_DONE.to_string(), m.source.clone());
        }
        if let Some(source) = &m.source {
            if source == SOURCE_PC || source == SOURCE_ANDROID {
                return (STATE_AWAITING.to_string(), Some(source.clone()));
            }
        }
    }
    (STATE_PENDING.to_string(), None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GameEntry;

    fn entry(done: bool, source: Option<&str>, last_sync: Option<&str>) -> GameEntry {
        GameEntry {
            game_id: "g".to_string(),
            enabled: true,
            game_folder: String::new(),
            initial_source: source.map(|s| s.to_string()),
            initial_done: Some(done),
            last_sync: last_sync.map(|s| s.to_string()),
            last_direction: None,
            process_verified: None,
        }
    }

    #[test]
    fn pending_sem_nada() {
        assert_eq!(status(None, None), (STATE_PENDING.to_string(), None));
    }

    #[test]
    fn done_por_last_sync_migracao() {
        let e = entry(false, None, Some("2026-12-01T10:00:00"));
        assert_eq!(status(Some(&e), None).0, STATE_DONE);
    }

    #[test]
    fn awaiting_pela_config_e_pelo_marcador() {
        let e = entry(false, Some("pc"), None);
        assert_eq!(
            status(Some(&e), None),
            (STATE_AWAITING.to_string(), Some("pc".to_string()))
        );
        let m = Marker {
            done: false,
            source: Some("android".to_string()),
        };
        assert_eq!(
            status(None, Some(&m)),
            (STATE_AWAITING.to_string(), Some("android".to_string()))
        );
    }

    #[test]
    fn marcador_done_vence() {
        let m = Marker {
            done: true,
            source: Some("android".to_string()),
        };
        assert_eq!(
            status(None, Some(&m)),
            (STATE_DONE.to_string(), Some("android".to_string()))
        );
    }

    #[test]
    fn marcador_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("store");
        write_marker(&store, "ww", false, Some("pc"));
        let m = read_marker(&store, "ww").unwrap();
        assert!(!m.done);
        assert_eq!(m.source.as_deref(), Some("pc"));
        delete_marker(&store, "ww");
        assert!(read_marker(&store, "ww").is_none());
    }
}

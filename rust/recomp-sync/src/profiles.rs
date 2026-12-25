//! Perfis de jogo — port de `profiles.py` da versão antiga em Python.
//!
//! O app NÃO é só para o Wind Waker: serve para qualquer jogo
//! recompilado que tenha versão de PC e de Android com save compatível
//! entre as duas. Cada jogo é um perfil configurável: nome, pasta de
//! save no PC, pasta de save no Android, processo no Windows, pacote
//! Android, padrões glob dos arquivos, ativado/desativado.
//!
//! A base de recomps (`recomps.json`, ~818 jogos) é uma base de
//! CONSULTA: só o Wind Waker está verificado — os outros têm os
//! campos a `null`, `verified: false` e compatibilidade `"unknown"`.
//! NÃO inventar valores.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

/// Compatibilidade do formato do save entre PC e Android.
pub const COMPAT_COMPATIBLE: &str = "compatible";
pub const COMPAT_PARTIAL: &str = "partial";
pub const COMPAT_UNKNOWN: &str = "unknown";

pub const COMPAT_UNKNOWN_NOTE: &str =
    "Compatibilidade do save não verificada — não sincronizar sem confirmar o formato do save";

/// Perfil de um jogo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfile {
    pub game_id: String,
    #[serde(default)]
    pub name: String,
    /// Caminho do save no PC, relativo à pasta do jogo ou absoluto.
    #[serde(default)]
    pub pc_save_rel: String,
    /// Caminho ABSOLUTO do save no Android (via Shizuku).
    #[serde(default)]
    pub android_save_path: String,
    /// Pacote Android do jogo.
    #[serde(default)]
    pub android_package: String,
    /// Nomes de processo do jogo no Windows (para o watcher).
    #[serde(default)]
    pub pc_process_names: Vec<String>,
    /// Padrões glob dos arquivos a sincronizar (`"*"` = pasta inteira).
    #[serde(default = "default_include")]
    pub include: Vec<String>,
    /// Sync ativado para este jogo?
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// `"compatible"` | `"partial"` | `"unknown"`.
    #[serde(default = "default_unknown")]
    pub save_compatibility: String,
    #[serde(default)]
    pub compatibility_note: String,
}

fn default_include() -> Vec<String> {
    vec!["*".to_string()]
}

fn default_true() -> bool {
    true
}

fn default_unknown() -> String {
    COMPAT_UNKNOWN.to_string()
}

impl GameProfile {
    /// Resolve a pasta do save no PC (relativa ou absoluta).
    ///
    /// Nota do Python: `Path.is_absolute()` não chega no Windows —
    /// um caminho enraizado como `"/jogos/x/save"` é *drive-relative*
    /// e `is_absolute()` devolve `False`, por isso usa-se o `anchor`:
    /// qualquer caminho enraizado ou com unidade é absoluto.
    pub fn pc_save_folder(&self, game_folder: &Path) -> PathBuf {
        let p = PathBuf::from(&self.pc_save_rel);
        if has_anchor(&p) {
            return p;
        }
        game_folder.join(p)
    }
}

/// `true` se o caminho tem âncora (unidade `C:` ou raiz `/`).
/// Equivalente ao teste de `Path.anchor` do Python. No Linux o
/// `Path::is_absolute()` não reconhece a unidade do Windows
/// (`D:/...`), por isso a letra de unidade é detetada à mão —
/// o teste corre no Linux mas o alvo é o Windows.
fn has_anchor(p: &Path) -> bool {
    if p.is_absolute() {
        return true;
    }
    // Caminho enraizado sem unidade (ex.: `/jogos/x/save` no Windows).
    let s = p.to_string_lossy();
    if s.starts_with('/') || s.starts_with('\\') {
        return true;
    }
    // Unidade do Windows (`D:/...`, `D:\...`, `C:foo`).
    let b = s.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

impl Default for GameProfile {
    fn default() -> Self {
        GameProfile {
            game_id: String::new(),
            name: String::new(),
            pc_save_rel: String::new(),
            android_save_path: String::new(),
            android_package: String::new(),
            pc_process_names: Vec::new(),
            include: vec!["*".to_string()],
            enabled: true,
            save_compatibility: COMPAT_UNKNOWN.to_string(),
            compatibility_note: String::new(),
        }
    }
}

/// Perfis pré-configurados (os mesmos do Python). O primeiro é o jogo
/// do Harley; o BOTW nasce DESATIVADO (o subdiretório exato do save no
/// Android ainda não foi confirmado — sincronizar `files/` inteiro
/// copiaria os dados do jogo, ~16 GB).
pub fn default_games() -> Vec<GameProfile> {
    vec![
        GameProfile {
            game_id: "windwaker-hd".to_string(),
            name: "The Legend of Zelda: The Wind Waker HD Recomp".to_string(),
            pc_save_rel: "data/save/user".to_string(),
            android_save_path: "/storage/emulated/0/Android/data/org.wwhdrecomp.app/files/save/user"
                .to_string(),
            android_package: "org.wwhdrecomp.app".to_string(),
            // `wwhd.exe` é o executável REAL no PC do Harley — tem de
            // estar primeiro. Os outros são palpites antigos.
            pc_process_names: vec![
                "wwhd.exe".to_string(),
                "Wind Waker HD.exe".to_string(),
                "WindWakerHD.exe".to_string(),
                "wind-waker-hd.exe".to_string(),
            ],
            include: vec!["*".to_string()],
            enabled: true,
            save_compatibility: COMPAT_COMPATIBLE.to_string(),
            compatibility_note: "Verificado no primeiro sync (2026-12-05): os mesmos arquivos de save (cking/cking_pic_*) em files/save/user no Android e em data/save/user no PC.".to_string(),
        },
        GameProfile {
            game_id: "breath-of-the-wild".to_string(),
            name: "The Legend of Zelda: Breath of the Wild (Savage Wind Recomp)".to_string(),
            pc_save_rel: "save".to_string(),
            android_save_path:
                "/storage/emulated/0/Android/data/com.botwrecomp.android/files".to_string(),
            android_package: "com.botwrecomp.android".to_string(),
            pc_process_names: vec!["savagewind.exe".to_string()],
            include: vec!["*".to_string()],
            enabled: false,
            save_compatibility: COMPAT_UNKNOWN.to_string(),
            compatibility_note: "Compatibilidade do save não verificada — primeiro teste com backup. Subdiretório exato do save dentro de files/ a confirmar no aparelho.".to_string(),
        },
    ]
}

/// Perfis pré-configurados + personalizados (do config.json / UI).
/// Um perfil personalizado com o mesmo `game_id` substitui o
/// pré-configurado. Entradas inválidas são ignoradas (como no Python).
pub fn all_games(custom_games: &[serde_json::Value]) -> Vec<GameProfile> {
    let mut games: Vec<GameProfile> = default_games();
    for d in custom_games {
        let Ok(g) = GameProfile::deserialize(d) else {
            continue;
        };
        if g.game_id.is_empty() {
            continue;
        }
        if let Some(slot) = games.iter_mut().find(|x| x.game_id == g.game_id) {
            *slot = g;
        } else {
            games.push(g);
        }
    }
    games
}

pub fn get_game(game_id: &str, custom_games: &[serde_json::Value]) -> Option<GameProfile> {
    all_games(custom_games)
        .into_iter()
        .find(|g| g.game_id == game_id)
}

/// `recomps.json` embutido no binário (o mesmo ficheiro que o Python
/// lê ao lado do módulo). A cópia em ficheiro junto ao executável tem
/// prioridade — ver `load_recomps`.
static EMBEDDED_RECOMPS: &str = include_str!("../recomps.json");

/// Caminho do `recomps.json` junto ao executável (se existir).
fn recomps_path_near_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let p = dir.join("recomps.json");
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}

/// Entrada tipada da base para a consulta de compatibilidade,
/// parseada uma vez e guardada em cache (otimização 9).
#[derive(Debug, Clone, Deserialize)]
struct RecompCompat {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    save_compatibility: Option<String>,
    #[serde(default)]
    compatibility_note: Option<String>,
}

/// Base em cache, chaveada por caminho, tamanho e mtime do
/// arquivo. Arquivo trocado ao lado do executável é relido na
/// chamada seguinte; a base embutida parseia uma vez só.
#[derive(PartialEq)]
enum RecompsKey {
    Embedded,
    File(PathBuf, u64, SystemTime),
    Missing(PathBuf),
}

struct CachedRecomps {
    key: RecompsKey,
    entries: Arc<Vec<serde_json::Value>>,
    compat: Arc<Vec<RecompCompat>>,
}

static RECOMPS_CACHE: Mutex<Option<CachedRecomps>> = Mutex::new(None);

fn parse_recomps(text: &str) -> (Vec<serde_json::Value>, Vec<RecompCompat>) {
    let Ok(data) = serde_json::from_str::<serde_json::Value>(text) else {
        return (Vec::new(), Vec::new());
    };
    let serde_json::Value::Array(list) = data else {
        return (Vec::new(), Vec::new());
    };
    let entries: Vec<serde_json::Value> = list
        .into_iter()
        .filter(|e| {
            e.is_object()
                && e.get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| !s.is_empty())
                    .unwrap_or(false)
        })
        .collect();
    let compat = entries
        .iter()
        .filter_map(|e| serde_json::from_value::<RecompCompat>(e.clone()).ok())
        .collect();
    (entries, compat)
}

fn load_recomps_cached(
    path: Option<&Path>,
) -> (Arc<Vec<serde_json::Value>>, Arc<Vec<RecompCompat>>) {
    // Resolve a fonte: caminho pedido, arquivo junto ao executável
    // ou base embutida (chave None).
    let file: Option<PathBuf> = match path {
        Some(p) => Some(p.to_path_buf()),
        None => recomps_path_near_exe(),
    };
    let key = match &file {
        None => RecompsKey::Embedded,
        Some(f) => match fs::metadata(f) {
            Ok(md) => match md.modified() {
                Ok(mtime) => RecompsKey::File(f.clone(), md.len(), mtime),
                Err(_) => RecompsKey::Missing(f.clone()),
            },
            Err(_) => RecompsKey::Missing(f.clone()),
        },
    };
    {
        let cache = RECOMPS_CACHE.lock().unwrap();
        if let Some(cached) = cache.as_ref() {
            if cached.key == key {
                return (Arc::clone(&cached.entries), Arc::clone(&cached.compat));
            }
        }
    }
    let text: Option<String> = match &file {
        Some(f) => fs::read_to_string(f).ok(),
        None => Some(EMBEDDED_RECOMPS.to_string()),
    };
    let (entries, compat) = match text {
        Some(text) => parse_recomps(&text),
        None => (Vec::new(), Vec::new()),
    };
    let entries = Arc::new(entries);
    let compat = Arc::new(compat);
    *RECOMPS_CACHE.lock().unwrap() = Some(CachedRecomps {
        key,
        entries: Arc::clone(&entries),
        compat: Arc::clone(&compat),
    });
    (entries, compat)
}

/// Lê a base de recomps (lista de dicts). Ficheiro em falta ou
/// inválido -> lista vazia (a UI mostra "base indisponível").
pub fn load_recomps(path: Option<&Path>) -> Vec<serde_json::Value> {
    load_recomps_cached(path).0.as_ref().clone()
}

/// `(estado, nota)` da compatibilidade do save de um jogo.
///
/// Fonte de verdade: `recomps.json`, quando o jogo lá está. Senão, o
/// perfil (jogos personalizados guardam `save_compatibility` /
/// `compatibility_note` no config.json). Sem nada: `("unknown", ...)`.
pub fn compatibility_for(game_id: &str, custom_games: &[serde_json::Value]) -> (String, String) {
    for entry in load_recomps_cached(None).1.iter() {
        if entry.id.as_deref() == Some(game_id) {
            let status = entry
                .save_compatibility
                .as_deref()
                .unwrap_or(COMPAT_UNKNOWN);
            let status = match status {
                COMPAT_COMPATIBLE | COMPAT_PARTIAL | COMPAT_UNKNOWN => status,
                _ => COMPAT_UNKNOWN,
            };
            let mut note = entry.compatibility_note.clone().unwrap_or_default();
            if status == COMPAT_UNKNOWN && note.is_empty() {
                note = COMPAT_UNKNOWN_NOTE.to_string();
            }
            return (status.to_string(), note);
        }
    }
    if let Some(profile) = get_game(game_id, custom_games) {
        let status = if profile.save_compatibility.is_empty() {
            COMPAT_UNKNOWN
        } else {
            profile.save_compatibility.as_str()
        };
        let status = match status {
            COMPAT_COMPATIBLE | COMPAT_PARTIAL | COMPAT_UNKNOWN => status,
            _ => COMPAT_UNKNOWN,
        };
        let mut note = profile.compatibility_note.clone();
        if status == COMPAT_UNKNOWN && note.is_empty() {
            note = COMPAT_UNKNOWN_NOTE.to_string();
        }
        return (status.to_string(), note);
    }
    (COMPAT_UNKNOWN.to_string(), COMPAT_UNKNOWN_NOTE.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windwaker_verificado_e_botw_desativado() {
        let games = default_games();
        let ww = &games[0];
        assert_eq!(ww.game_id, "windwaker-hd");
        assert_eq!(ww.save_compatibility, COMPAT_COMPATIBLE);
        assert_eq!(ww.pc_process_names[0], "wwhd.exe");
        assert_eq!(
            ww.pc_save_folder(Path::new("C:/Jogos/WindWakerHD")),
            PathBuf::from("C:/Jogos/WindWakerHD/data/save/user")
        );
        let botw = &games[1];
        assert!(!botw.enabled);
        assert_eq!(botw.save_compatibility, COMPAT_UNKNOWN);
    }

    #[test]
    fn pc_save_rel_absoluto_nao_cola_pasta() {
        let g = GameProfile {
            pc_save_rel: "D:/Saves/jogo".to_string(),
            ..Default::default()
        };
        assert_eq!(
            g.pc_save_folder(Path::new("C:/Jogos/X")),
            PathBuf::from("D:/Saves/jogo")
        );
    }

    #[test]
    fn custom_substitui_pre_configurado() {
        let custom = vec![serde_json::json!({
            "game_id": "windwaker-hd",
            "name": "WW custom",
            "pc_save_rel": "data/save/user",
            "android_save_path": "",
            "android_package": "",
            "pc_process_names": ["wwhd.exe"],
            "include": ["*"],
            "enabled": true
        })];
        let g = get_game("windwaker-hd", &custom).unwrap();
        assert_eq!(g.name, "WW custom");
    }

    #[test]
    fn recomps_cache_rele_arquivo_trocado() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recomps.json");
        std::fs::write(
            &path,
            r#"[{"id":"jogo-a","save_compatibility":"compatible","compatibility_note":""}]"#,
        )
        .unwrap();
        assert_eq!(load_recomps(Some(&path)).len(), 1);
        // Tamanho diferente: a chave do cache muda e relê.
        std::fs::write(
            &path,
            r#"[{"id":"jogo-a","save_compatibility":"partial","compatibility_note":"nota nova e maior"},{"id":"jogo-b"}]"#,
        )
        .unwrap();
        let back = load_recomps(Some(&path));
        assert_eq!(back.len(), 2);
        assert_eq!(back[0]["save_compatibility"], "partial");
    }

    #[test]
    fn recomps_embutido_carrega_e_ww_eh_compatible() {
        let base = load_recomps(None);
        assert!(!base.is_empty(), "a base embutida tem de carregar");
        let (status, _) = compatibility_for("windwaker-hd", &[]);
        assert_eq!(status, COMPAT_COMPATIBLE);
        let (status, _) = compatibility_for("jogo-que-nao-existe", &[]);
        assert_eq!(status, COMPAT_UNKNOWN);
    }
}

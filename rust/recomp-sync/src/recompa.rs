//! Catálogo de jogos recompilados do Recompa — port de `RecompaCatalog`
//! do Android (1.1.0).
//!
//! Fonte: o `index.json` que o próprio launcher Recompa
//! (https://github.com/kalasyan/recompa) baixa — as mesmas 3 URLs, por
//! ordem. A lista é tentada por ordem; a última cópia boa fica em
//! cache no disco (24 h) para a tela abrir sem ligação; sem rede nem
//! cache, cai para a base embutida (`recomps.json`, 23 jogos).
//!
//! IMPORTANTE (como no Android): o Recompa NÃO registra pastas de
//! save nem executáveis de PC — o `index.json` só tem id, nome, jogo,
//! plataforma original e, por fork, repositório, pacote Android e
//! release. NADA de caminho de save é inventado aqui: a camada de
//! save verificado continua a ser a nossa (ver `verified` e
//! `local_game_id` — só o Wind Waker está verificado; o BOTW está
//! marcado como não verificado). Um jogo do catálogo entra sempre
//! DESATIVADO, com a nota "caminho do save a confirmar", até o
//! caminho ser confirmado no aparelho.
//!
//! Leveza (Space task 24): o `index.json` tem ~9 MB / 800+ ports —
//! o parse corre sempre numa thread em segundo plano (a UI é que o
//! chama) e só se guardam os campos que interessam (id, nome, jogo,
//! pacote, repo, capa); a lista na UI é paginada (50 de cada vez)
//! em vez de desenhar as ~818 linhas de uma vez, que era o que
//! congelava a tela ao abrir.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::profiles;

/// Nota dos jogos do catálogo sem caminho de save confirmado — o
/// jogo entra desativado e só sincroniza depois de o caminho ser
/// confirmado na tela de edição (ver `AddGameActivity` no Android).
pub const NOTE_PATH_TO_CONFIRM: &str = "caminho do save a confirmar";

/// URLs do catálogo, por ordem — as mesmas do Recompa.
pub const URLS: &[&str] = &[
    "https://recompa.app/index.json",
    "https://files.recompa.app/index.json",
    "https://recompa-web.recompa.workers.dev/files/index.json",
];

/// O cache vale 24 h sem voltar à rede (a tela pode forçar).
const CACHE_MAX_AGE_SECS: u64 = 24 * 60 * 60;

/// De onde veio a lista (para a UI mostrar a fonte).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Network,
    Cache,
    Embedded,
}

/// Um port do catálogo — só os campos que interessam.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Port {
    pub id: String,
    pub name: String,
    pub game: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub android_package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Capa do jogo (SteamGridDB, via `art.cover` do index.json).
    /// Pode ser nula: nem todo port tem arte, e a base embutida não
    /// tem capa — aí o cartão mostra a inicial do jogo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    /// Save verificado na NOSSA camada (não no Recompa).
    pub verified: bool,
    /// Id do jogo na nossa base (`recomps.json` / perfis), se houver
    /// correspondência pelo pacote Android.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_game_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Loaded {
    pub ports: Vec<Port>,
    pub source: Source,
    pub generated_at: Option<String>,
}

/// Ficheiro de cache do catálogo (`<dir>/index.json`).
pub fn cache_file(cache_dir: &Path) -> PathBuf {
    cache_dir.join("index.json")
}

/// Camada de save verificado — correspondência pelo pacote Android.
/// Só o Wind Waker tem pacote + caminho do save confirmados no
/// aparelho (2026-12-05); o BOTW tem pacote conhecido mas o
/// subdiretório do save ainda NÃO foi confirmado — por isso
/// `verified=false`.
fn verified_layer(pkg: Option<&str>) -> (bool, Option<String>) {
    match pkg {
        Some("org.wwhdrecomp.app") => (true, Some("windwaker-hd".to_string())),
        Some("com.botwrecomp.android") => (false, Some("breath-of-the-wild".to_string())),
        _ => (false, None),
    }
}

/// Carrega o catálogo: rede (salva o cache), cache, ou a base
/// embutida. `force_refresh` ignora a idade do cache. Nunca falha —
/// no pior caso devolve a base embutida.
pub fn load(cache_dir: &Path, force_refresh: bool) -> Loaded {
    let cache = cache_file(cache_dir);
    let fresh = !force_refresh
        && cache.exists()
        && fs::metadata(&cache)
            .and_then(|m| m.modified())
            .map(|t| {
                t.elapsed()
                    .map(|e| e.as_secs() < CACHE_MAX_AGE_SECS)
                    .unwrap_or(false)
            })
            .unwrap_or(false);
    if fresh {
        if let Ok(text) = fs::read_to_string(&cache) {
            if let Some(mut loaded) = parse(&text) {
                loaded.source = Source::Cache;
                return loaded;
            }
        }
    }
    if let Some(text) = download_any() {
        if let Some(mut loaded) = parse(&text) {
            loaded.source = Source::Network;
            let _ = fs::create_dir_all(cache_dir);
            let _ = fs::write(&cache, &text);
            return loaded;
        }
    }
    if cache.exists() {
        if let Ok(text) = fs::read_to_string(&cache) {
            if let Some(mut loaded) = parse(&text) {
                loaded.source = Source::Cache;
                return loaded;
            }
        }
    }
    Loaded {
        ports: embedded(),
        source: Source::Embedded,
        generated_at: None,
    }
}

fn download_any() -> Option<String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(60))
        .build();
    for url in URLS {
        let resp = agent
            .get(url)
            .set(
                "User-Agent",
                &format!("Recomp-Save-Sync/{} (Windows)", crate::VERSION),
            )
            .set("Accept", "application/json")
            .call();
        match resp {
            Ok(r) => {
                if r.status() != 200 {
                    continue;
                }
                if let Ok(text) = r.into_string() {
                    if !text.trim().is_empty() {
                        return Some(text);
                    }
                }
            }
            Err(_) => continue,
        }
    }
    None
}

/// Extrai só os campos que interessam do `index.json`: id, nome,
/// jogo e, do primeiro fork, pacote e repositório. O arquivo tem
/// ~9 MB / 800+ ports.
pub fn parse(text: &str) -> Option<Loaded> {
    let root: serde_json::Value = serde_json::from_str(text).ok()?;
    let generated_at = root
        .get("generated_at")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let arr = root.get("ports")?.as_array()?;
    let mut ports = Vec::with_capacity(arr.len());
    for o in arr {
        let Some(id) = o
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let name = o
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(id)
            .to_string();
        let game = o
            .get("game")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&name)
            .to_string();
        let mut pkg: Option<String> = None;
        let mut repo: Option<String> = None;
        if let Some(forks) = o.get("forks").and_then(|v| v.as_array()) {
            if let Some(fork) = forks.first() {
                pkg = fork
                    .get("package")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string());
                repo = fork
                    .get("repo")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string());
            }
        }
        let (verified, local_game_id) = verified_layer(pkg.as_deref());
        let cover_url = o
            .get("art")
            .and_then(|v| v.get("cover"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        ports.push(Port {
            id: id.to_string(),
            name,
            game,
            android_package: pkg,
            repo,
            cover_url,
            verified,
            local_game_id,
        });
    }
    Some(Loaded {
        ports,
        source: Source::Network,
        generated_at,
    })
}

/// Base embutida como fallback (os jogos de `recomps.json`), no
/// mesmo formato.
fn embedded() -> Vec<Port> {
    profiles::load_recomps(None)
        .into_iter()
        .map(|e| {
            let pkg = e
                .get("android_package")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            let (v, local) = verified_layer(pkg.as_deref());
            let verified_entry = e.get("verified").and_then(|v| v.as_bool()).unwrap_or(false);
            let name = e
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            Port {
                id: e
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                name: name.clone(),
                game: name,
                android_package: pkg,
                repo: e
                    .get("url")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string()),
                cover_url: None,
                verified: v || verified_entry,
                local_game_id: local
                    .or_else(|| e.get("id").and_then(|v| v.as_str()).map(|s| s.to_string())),
            }
        })
        .collect()
}

/// Perfil novo a partir de um jogo do catálogo: sempre DESATIVADO e
/// sem caminho de save — o utilizador confirma o caminho na tela de
/// edição antes de qualquer sync.
pub fn to_game_profile(port: &Port) -> profiles::GameProfile {
    profiles::GameProfile {
        game_id: port
            .local_game_id
            .clone()
            .unwrap_or_else(|| format!("recompa-{}", port.id)),
        name: port.name.clone(),
        android_save_path: String::new(),
        android_package: port.android_package.clone().unwrap_or_default(),
        pc_save_rel: String::new(),
        pc_process_names: Vec::new(),
        include: vec!["*".to_string()],
        enabled: false,
        save_compatibility: profiles::COMPAT_UNKNOWN.to_string(),
        compatibility_note: NOTE_PATH_TO_CONFIRM.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "generated_at": "2026-12-01T00:00:00Z",
        "ports": [
            {"id": "wwhd", "name": "Wind Waker HD Recomp", "game": "The Legend of Zelda: The Wind Waker",
             "forks": [{"package": "org.wwhdrecomp.app", "repo": "https://github.com/x/wwhd"}],
             "art": {"cover": "https://exemplo.com/capa.jpg"}},
            {"id": "outro", "name": "Outro Recomp", "game": "Outro Jogo",
             "forks": [{"package": "com.exemplo.outro", "repo": ""}]},
            {"id": "", "name": "Sem id"},
            {"id": "sem-fork", "name": "Sem Fork", "game": "Sem Fork"}
        ]
    }"#;

    #[test]
    fn parse_amostra() {
        let loaded = parse(SAMPLE).unwrap();
        assert_eq!(loaded.ports.len(), 3);
        assert_eq!(loaded.generated_at.as_deref(), Some("2026-12-01T00:00:00Z"));
        let ww = &loaded.ports[0];
        assert_eq!(ww.id, "wwhd");
        assert!(ww.verified);
        assert_eq!(ww.local_game_id.as_deref(), Some("windwaker-hd"));
        assert_eq!(ww.android_package.as_deref(), Some("org.wwhdrecomp.app"));
        assert_eq!(
            ww.cover_url.as_deref(),
            Some("https://exemplo.com/capa.jpg")
        );
        let outro = &loaded.ports[1];
        assert!(!outro.verified);
        assert!(outro.local_game_id.is_none());
        assert!(outro.repo.is_none());
        let sem_fork = &loaded.ports[2];
        assert!(sem_fork.android_package.is_none());
    }

    #[test]
    fn parse_invalido_da_none() {
        assert!(parse("não é json").is_none());
        assert!(parse(r#"{"ports": "não é lista"}"#).is_none());
    }

    #[test]
    fn embutido_tem_windwaker_verificado() {
        let ports = embedded();
        assert!(!ports.is_empty());
        let ww = ports.iter().find(|p| p.id == "windwaker-hd").unwrap();
        assert!(ww.verified);
        assert_eq!(ww.local_game_id.as_deref(), Some("windwaker-hd"));
    }

    #[test]
    fn perfil_do_catalogo_nasce_desativado_sem_caminhos() {
        let loaded = parse(SAMPLE).unwrap();
        let p = to_game_profile(&loaded.ports[1]);
        assert_eq!(p.game_id, "recompa-outro");
        assert!(!p.enabled);
        assert!(p.pc_save_rel.is_empty());
        assert!(p.android_save_path.is_empty());
        assert_eq!(p.compatibility_note, NOTE_PATH_TO_CONFIRM);
    }

    #[test]
    fn load_com_cache_fresco_usa_cache_sem_rede() {
        // Cache pré-semeado e fresco: `load` nem tenta a rede.
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path()).unwrap();
        fs::write(cache_file(dir.path()), SAMPLE).unwrap();
        let loaded = load(dir.path(), false);
        assert_eq!(loaded.source, Source::Cache);
        assert_eq!(loaded.ports.len(), 3);
    }
}

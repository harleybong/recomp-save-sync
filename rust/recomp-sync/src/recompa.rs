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
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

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
    /// Texto de busca pronto, em minusculas: nome, jogo, id e
    /// pacote separados por quebra de linha. Calculado uma vez no
    /// carregamento para a busca nao realocar milhares de strings
    /// por quadro. Nao vai para o disco nem para a rede.
    #[serde(skip)]
    pub search_text: String,
}

/// Monta o texto de busca de um port, com as mesmas regras da
/// busca antiga: minusculas, sem tirar acentos no Windows.
pub fn make_search_text(name: &str, game: &str, id: &str, pkg: Option<&str>) -> String {
    let mut out = String::with_capacity(name.len() + game.len() + id.len() + 24);
    out.push_str(&name.to_lowercase());
    out.push('\n');
    out.push_str(&game.to_lowercase());
    out.push('\n');
    out.push_str(&id.to_lowercase());
    out.push('\n');
    out.push_str(&pkg.unwrap_or("").to_lowercase());
    out
}

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

fn next_generation() -> u64 {
    NEXT_GENERATION.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone)]
pub struct Loaded {
    pub ports: Vec<Port>,
    pub source: Source,
    pub generated_at: Option<String>,
    /// Numero unico de cada carregamento, para a UI saber quando
    /// o catalogo trocou e refiltrar a busca uma so vez.
    pub generation: u64,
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

/// Validadores HTTP do ultimo download bom, guardados ao lado do
/// cache para pedir o catalogo de forma condicional: se nada mudou,
/// o servidor responde 304 e os cerca de 9 MB nao descem de novo.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Validators {
    url: String,
    etag: Option<String>,
    last_modified: Option<String>,
}

fn validators_file(cache_dir: &Path) -> PathBuf {
    cache_dir.join("index.validators.json")
}

fn read_validators(cache_dir: &Path) -> Option<Validators> {
    let text = fs::read_to_string(validators_file(cache_dir)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Escrita atomica: temporario na mesma pasta e rename por cima,
/// para um corte a meio nunca deixar o cache truncado.
fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

fn touch(path: &Path) {
    if let Ok(file) = fs::OpenOptions::new().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

enum Download {
    Fresh(String, Validators),
    NotModified,
    Failed,
}

/// Carrega o catálogo: rede (salva o cache), cache, ou a base
/// embutida. `force_refresh` ignora a idade do cache, mas continua
/// a pedir de forma condicional quando ha validadores guardados.
/// Nunca falha: no pior caso devolve a base embutida.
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
    let validators = if cache.exists() {
        read_validators(cache_dir)
    } else {
        None
    };
    match download_any(validators.as_ref()) {
        Download::Fresh(text, new_validators) => {
            if let Some(mut loaded) = parse(&text) {
                loaded.source = Source::Network;
                let _ = write_atomic(&cache, &text);
                if let Ok(meta) = serde_json::to_string(&new_validators) {
                    let _ = write_atomic(&validators_file(cache_dir), &meta);
                }
                return loaded;
            }
        }
        Download::NotModified => {
            // O catalogo nao mudou: reaproveita o cache sem baixar
            // nem reparsear a rede, e renova a idade do cache.
            if let Ok(text) = fs::read_to_string(&cache) {
                if let Some(mut loaded) = parse(&text) {
                    touch(&cache);
                    loaded.source = Source::Cache;
                    return loaded;
                }
            }
        }
        Download::Failed => {}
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
        generation: next_generation(),
    }
}

fn download_any(validators: Option<&Validators>) -> Download {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(60))
        .build();
    for url in URLS {
        let mut req = agent
            .get(url)
            .set(
                "User-Agent",
                &format!("Recomp-Save-Sync/{} (Windows)", crate::VERSION),
            )
            .set("Accept", "application/json");
        if let Some(v) = validators.filter(|v| v.url == *url) {
            if let Some(etag) = &v.etag {
                req = req.set("If-None-Match", etag);
            }
            if let Some(when) = &v.last_modified {
                req = req.set("If-Modified-Since", when);
            }
        }
        match req.call() {
            Ok(r) => {
                if r.status() == 304 {
                    return Download::NotModified;
                }
                if r.status() != 200 {
                    continue;
                }
                let new_validators = Validators {
                    url: url.to_string(),
                    etag: r.header("ETag").map(|v| v.to_string()),
                    last_modified: r.header("Last-Modified").map(|v| v.to_string()),
                };
                if let Ok(text) = r.into_string() {
                    if !text.trim().is_empty() {
                        return Download::Fresh(text, new_validators);
                    }
                }
            }
            Err(ureq::Error::Status(304, _)) => return Download::NotModified,
            Err(_) => continue,
        }
    }
    Download::Failed
}

/// Formato minimo do index.json para o parse: so os campos
/// usados. Desserializar direto nestas structs evita montar a
/// arvore JSON completa de cerca de 9 MB em memoria, com releases
/// e outros campos que a tela nunca le.
#[derive(Deserialize)]
struct RawCatalog {
    #[serde(default)]
    generated_at: Option<String>,
    ports: Vec<RawPort>,
}

#[derive(Deserialize)]
struct RawPort {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    game: Option<String>,
    #[serde(default)]
    forks: Option<Vec<RawFork>>,
    #[serde(default)]
    art: Option<RawArt>,
}

#[derive(Deserialize)]
struct RawFork {
    #[serde(default)]
    package: Option<String>,
    #[serde(default)]
    repo: Option<String>,
}

#[derive(Deserialize)]
struct RawArt {
    #[serde(default)]
    cover: Option<String>,
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.is_empty())
}

/// Extrai só os campos que interessam do `index.json`: id, nome,
/// jogo e, do primeiro fork, pacote e repositório. O arquivo tem
/// cerca de 9 MB e mais de 800 ports.
pub fn parse(text: &str) -> Option<Loaded> {
    let root: RawCatalog = serde_json::from_str(text).ok()?;
    let generated_at = non_empty(root.generated_at);
    let mut ports = Vec::with_capacity(root.ports.len());
    for o in root.ports {
        let Some(id) = non_empty(o.id) else {
            continue;
        };
        let name = non_empty(o.name).unwrap_or_else(|| id.clone());
        let game = non_empty(o.game).unwrap_or_else(|| name.clone());
        let mut fork = o.forks.unwrap_or_default().into_iter().next();
        let pkg = fork.as_mut().and_then(|f| non_empty(f.package.take()));
        let repo = fork.and_then(|f| non_empty(f.repo));
        let (verified, local_game_id) = verified_layer(pkg.as_deref());
        let cover_url = o.art.and_then(|art| non_empty(art.cover));
        let search_text = make_search_text(&name, &game, &id, pkg.as_deref());
        ports.push(Port {
            id,
            name,
            game,
            android_package: pkg,
            repo,
            cover_url,
            verified,
            local_game_id,
            search_text,
        });
    }
    Some(Loaded {
        ports,
        source: Source::Network,
        generated_at,
        generation: next_generation(),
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
            let id = e
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let search_text = make_search_text(&name, &name, &id, pkg.as_deref());
            Port {
                id,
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
                search_text,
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
    fn texto_de_busca_pronto_no_parse_e_no_embutido() {
        let loaded = parse(SAMPLE).unwrap();
        let ww = &loaded.ports[0];
        assert!(ww.search_text.contains("wind waker hd recomp"));
        assert!(ww.search_text.contains("org.wwhdrecomp.app"));
        assert!(embedded()
            .iter()
            .all(|p| !p.search_text.is_empty() || p.id.is_empty()));
    }

    #[test]
    fn escrita_atomica_e_validadores() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_file(dir.path());
        write_atomic(&path, "primeiro").unwrap();
        write_atomic(&path, "segundo").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "segundo");
        assert!(!path.with_extension("tmp").exists());
        let v = Validators {
            url: URLS[0].to_string(),
            etag: Some("\"abc\"".to_string()),
            last_modified: None,
        };
        write_atomic(
            &validators_file(dir.path()),
            &serde_json::to_string(&v).unwrap(),
        )
        .unwrap();
        let back = read_validators(dir.path()).unwrap();
        assert_eq!(back.url, URLS[0]);
        assert_eq!(back.etag.as_deref(), Some("\"abc\""));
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

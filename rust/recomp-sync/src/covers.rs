//! Capas dos jogos no Windows — port de
//! `covers.py` da versão antiga em Python (1.1.8).
//!
//! A capa vem do `art.cover` do catálogo Recompa (SteamGridDB), como
//! no Android. O lookup usa o catálogo já carregado
//! (`recompa::Loaded`) — nada de ir à rede só para a URL. O download
//! da imagem corre numa thread em segundo plano (a UI nunca bloqueia)
//! e fica em cache em `<data_dir>/covers/<sha256(url)[:16]>` (bytes
//! originais; a descodificação é feita na UI, que já tem o crate
//! `image` via eframe). Sem rede, sem URL ou sem capa, devolve-se
//! "sem capa" e o cartão mostra a inicial do jogo, como antes.
//!
//! Nada aqui levanta exceção: sem rede ou sem capa, devolve vazio e
//! a UI segue com a inicial. O catálogo em cache vale 24 h (ver
//! `recompa::load`).

use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::paths;
use crate::profiles::GameProfile;
use crate::recompa;
use crate::VERSION;

/// Tempo máximo para baixar uma capa (o Python usa 30 s).
pub const COVER_TIMEOUT_SECS: u64 = 30;

/// Teto do download de uma capa — uma capa do SteamGridDB tem
/// centenas de KB; acima disto é erro ou abuso e não se guarda.
pub const MAX_COVER_BYTES: u64 = 10 * 1024 * 1024;

/// Pasta do cache das capas (`<data_dir>/covers`).
pub fn covers_dir() -> PathBuf {
    paths::data_dir().join("covers")
}

/// Caminho do cache de uma capa: `<covers>/<sha256(url)[:16]>`.
/// O nome vem do hash da URL (o Python faz o mesmo com o pacote /
/// nome) para não depender do nome original do ficheiro, que pode
/// ter caracteres inválidos ou colidir entre jogos.
pub fn cache_path_for_url(url: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    let hex = format!("{:x}", hasher.finalize());
    covers_dir().join(&hex[..16])
}

/// Normalização de nomes para a pesquisa (`_norm` do Python):
/// minúsculas, só `[a-z0-9]` — o resto cai fora.
pub fn norm(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    out.extend(
        text.chars()
            .flat_map(|c| c.to_lowercase())
            .filter(|c| c.is_ascii_alphanumeric()),
    );
    out
}

/// `norm(text) == normalized` sem montar a string normalizada.
/// A procura por nome passa pelo catálogo inteiro, e montar duas
/// strings por port era o custo dominante dessa procura.
fn norm_eq(text: &str, normalized: &str) -> bool {
    let mut want = normalized.chars();
    for c in text
        .chars()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| c.is_ascii_alphanumeric())
    {
        if want.next() != Some(c) {
            return false;
        }
    }
    want.next().is_none()
}

/// URL da capa de um jogo já configurado, a partir do catálogo.
///
/// Ordem (a do Python, mais a camada local que o `recompa.rs` já
/// usa para `local_game_id`):
/// 1. `local_game_id` do port == `game_id` do perfil (só o Wind
///    Waker e o BOTW têm correspondência conhecida);
/// 2. pacote Android do perfil == pacote do port;
/// 3. nome normalizado do perfil == nome (ou jogo) do port.
///
/// `None` sem correspondência ou sem capa no port. A base embutida
/// não tem capa, por isso sem catálogo da rede/cache não há capa.
pub fn cover_url_for_profile(profile: &GameProfile, catalog: &recompa::Loaded) -> Option<String> {
    cover_url_in_ports(profile, &catalog.ports)
}

/// Como `cover_url_for_profile`, sobre uma lista de ports: é o
/// caminho do índice enxuto de capas (otimização 23), que não
/// carrega o catálogo inteiro só para achar a capa da home.
pub fn cover_url_in_ports(profile: &GameProfile, ports: &[recompa::Port]) -> Option<String> {
    let by_id = ports
        .iter()
        .find(|p| p.local_game_id.as_deref() == Some(profile.game_id.as_str()));
    if let Some(port) = by_id {
        if let Some(url) = non_empty_cover(port) {
            return Some(url);
        }
    }
    let pkg = profile.android_package.trim();
    if !pkg.is_empty() {
        if let Some(port) = ports
            .iter()
            .find(|p| p.android_package.as_deref() == Some(pkg))
        {
            if let Some(url) = non_empty_cover(port) {
                return Some(url);
            }
        }
    }
    let name = norm(&profile.name);
    if !name.is_empty() {
        if let Some(port) = ports
            .iter()
            .find(|p| norm_eq(&p.name, &name) || norm_eq(&p.game, &name))
        {
            if let Some(url) = non_empty_cover(port) {
                return Some(url);
            }
        }
    }
    None
}

fn non_empty_cover(port: &recompa::Port) -> Option<String> {
    port.cover_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

/// Baixa a capa de `url` para o cache e devolve o caminho.
///
/// Se o ficheiro já existir, não volta a baixar. O download é
/// atómico (ficheiro temporário + rename) para a UI nunca ler um
/// ficheiro a meio. `Err` sem rede, sem imagem ou com a imagem
/// acima do teto — a UI segue com a inicial.
pub fn download_cover(url: &str) -> Result<PathBuf, String> {
    let path = cache_path_for_url(url);
    if path.exists() {
        return Ok(path);
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(COVER_TIMEOUT_SECS))
        .build();
    let resp = agent
        .get(url)
        .set(
            "User-Agent",
            &format!("Recomp-Save-Sync/{VERSION} (Windows)"),
        )
        .call()
        .map_err(|e| format!("download da capa falhou: {e}"))?;
    if resp.status() != 200 {
        return Err(format!("download da capa: HTTP {}", resp.status()));
    }
    // Rejeitar respostas que não são imagem (ex.: página de erro)
    // quando o servidor diz o que é; sem o cabeçalho, aceita-se e
    // a descodificação na UI decide.
    if let Some(ct) = resp.header("Content-Type") {
        if !ct.trim_start().to_lowercase().starts_with("image/") {
            return Err(format!("download da capa: Content-Type {ct}"));
        }
    }
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(MAX_COVER_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("leitura da capa falhou: {e}"))?;
    if bytes.is_empty() {
        return Err("download da capa: resposta vazia".to_string());
    }
    if bytes.len() as u64 > MAX_COVER_BYTES {
        return Err(format!(
            "download da capa: {} bytes acima do teto",
            bytes.len()
        ));
    }
    fs::create_dir_all(covers_dir())
        .map_err(|e| format!("não consegui criar a pasta de capas: {e}"))?;
    let tmp = covers_dir().join(format!(
        "{}.tmp-{}-{:?}",
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        std::process::id(),
        std::thread::current().id()
    ));
    fs::write(&tmp, &bytes).map_err(|e| format!("não consegui guardar a capa: {e}"))?;
    if let Err(e) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("não consegui guardar a capa: {e}"));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recompa::{Loaded, Port, Source};

    fn port(
        id: &str,
        name: &str,
        pkg: Option<&str>,
        cover: Option<&str>,
        local_game_id: Option<&str>,
    ) -> Port {
        Port {
            id: id.to_string(),
            name: name.to_string(),
            game: name.to_string(),
            android_package: pkg.map(|s| s.to_string()),
            repo: None,
            cover_url: cover.map(|s| s.to_string()),
            verified: false,
            local_game_id: local_game_id.map(|s| s.to_string()),
            search_text: crate::recompa::make_search_text(name, name, id, pkg),
        }
    }

    fn profile(game_id: &str, name: &str, pkg: &str) -> GameProfile {
        GameProfile {
            game_id: game_id.to_string(),
            name: name.to_string(),
            pc_save_rel: String::new(),
            android_save_path: String::new(),
            android_package: pkg.to_string(),
            pc_process_names: Vec::new(),
            include: vec!["*".to_string()],
            enabled: true,
            save_compatibility: "unknown".to_string(),
            compatibility_note: String::new(),
        }
    }

    fn loaded(ports: Vec<Port>) -> Loaded {
        Loaded {
            ports,
            source: Source::Embedded,
            generated_at: None,
            generation: 0,
        }
    }

    #[test]
    fn norm_tira_pontuacao_e_minusculas() {
        assert_eq!(
            norm("The Legend of Zelda: The Wind Waker!"),
            "thelegendofzeldathewindwaker"
        );
        assert_eq!(norm("  Wind-Waker_HD 2 "), "windwakerhd2");
    }

    #[test]
    fn cache_path_e_deterministico() {
        let a = cache_path_for_url("https://exemplo.com/capa.jpg");
        let b = cache_path_for_url("https://exemplo.com/capa.jpg");
        let c = cache_path_for_url("https://exemplo.com/outra.png");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.starts_with(covers_dir()));
    }

    #[test]
    fn cover_url_por_local_game_id() {
        let cat = loaded(vec![port(
            "wwhd",
            "The Legend of Zelda: The Wind Waker HD",
            Some("org.wwhdrecomp.app"),
            Some("https://exemplo.com/wwhd.jpg"),
            Some("windwaker-hd"),
        )]);
        let p = profile(
            "windwaker-hd",
            "The Legend of Zelda: The Wind Waker HD Recomp",
            "",
        );
        assert_eq!(
            cover_url_for_profile(&p, &cat).as_deref(),
            Some("https://exemplo.com/wwhd.jpg")
        );
    }

    #[test]
    fn cover_url_por_pacote() {
        let cat = loaded(vec![port(
            "wwhd",
            "The Legend of Zelda: The Wind Waker HD",
            Some("org.wwhdrecomp.app"),
            Some("https://exemplo.com/wwhd.jpg"),
            None,
        )]);
        let p = profile("outro-id", "Outro Nome", "org.wwhdrecomp.app");
        assert_eq!(
            cover_url_for_profile(&p, &cat).as_deref(),
            Some("https://exemplo.com/wwhd.jpg")
        );
    }

    #[test]
    fn cover_url_por_nome() {
        let cat = loaded(vec![port(
            "foo",
            "Foo Bar",
            None,
            Some("https://exemplo.com/foo.png"),
            None,
        )]);
        let p = profile("foo-bar", "Foo Bar", "");
        assert_eq!(
            cover_url_for_profile(&p, &cat).as_deref(),
            Some("https://exemplo.com/foo.png")
        );
    }

    #[test]
    fn cover_url_sem_correspondencia_ou_sem_capa() {
        let cat = loaded(vec![
            port("foo", "Foo Bar", None, None, None),
            port(
                "baz",
                "Baz",
                None,
                Some("https://exemplo.com/baz.png"),
                None,
            ),
        ]);
        let p = profile("foo-bar", "Foo Bar", "");
        assert_eq!(cover_url_for_profile(&p, &cat), None);
        let q = profile("nada", "Nada Aqui", "");
        assert_eq!(cover_url_for_profile(&q, &cat), None);
    }
}

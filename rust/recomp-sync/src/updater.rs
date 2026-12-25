//! Atualização automática - port de `updater.py` da versão antiga em Python (1.1).
//!
//! Verifica novas versões nas releases do próprio repo
//! (`harleybong/recomp-save-sync`) pela API pública do GitHub - sem
//! credencial, sem token. A UI oferece "Verificar atualizações"
//! (manual) e avisa quando há versão nova; ao confirmar, baixa o
//! Setup.exe da release e executa-o - o instalador pede a confirmação
//! do utilizador e trata da atualização (a pasta de dados em %APPDATA%
//! é preservada).
//!
//! Nada é instalado em silêncio: `launch_installer` só lança o Setup
//! (que pede confirmação). Em Rust, o download usa `ureq` (HTTPS);
//! sem rede, `check_for_update`/`download_update` devolvem
//! `UpdateError` - a UI distingue "não há atualização" (`None`) de
//! "não consegui verificar" (erro).

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::i18n::Translator;

pub const REPO: &str = "harleybong/recomp-save-sync";
pub const API_LATEST_URL: &str =
    "https://api.github.com/repos/harleybong/recomp-save-sync/releases/latest";
pub const USER_AGENT: &str = "Recomp-Save-Sync-Updater";

/// Falha ao verificar/baixar a atualização (rede, API, formato).
#[derive(Debug)]
pub struct UpdateError(pub String);

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UpdateError {}

/// Informação de uma atualização disponível.
#[derive(Debug, Clone)]
pub struct UpdateInfo {
    /// ex.: `"1.1.0"` (sem o `"v"` da tag).
    pub version: String,
    /// ex.: `"v1.1.0"`.
    pub tag: String,
    /// Título da release.
    pub name: String,
    /// Página da release no GitHub.
    pub html_url: String,
    /// `browser_download_url` do Setup.exe.
    pub download_url: String,
    /// Nome do ficheiro do Setup.exe.
    pub asset_name: String,
    /// Tamanho do instalador segundo o GitHub, quando vem. A UI
    /// confere o baixado contra ele e mostra progresso mesmo sem
    /// Content-Length.
    pub asset_size: Option<u64>,
    /// Corpo da release (changelog).
    pub notes: String,
    pub published_at: String,
}

/// `'v1.1.0'` -> `(1, 1, 0)`; `'1.0.2'` -> `(1, 0, 2)`; inválido -> `()`.
/// Só a parte numérica conta: `'v1.1.0-beta'` -> `(1, 1, 0)`.
pub fn parse_version(text: &str) -> Vec<u64> {
    // Primeiro grupo de dígitos com pontos (o Python usa o regex
    // `(\d+(?:\.\d+)*)`).
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let mut num = text[start..i].trim_end_matches('.').to_string();
            // Evita apanhar um `.` inicial ou duplo.
            while num.starts_with('.') {
                num.remove(0);
            }
            if !num.is_empty()
                && num
                    .chars()
                    .next()
                    .map(|c| c.is_ascii_digit())
                    .unwrap_or(false)
            {
                let parts: Result<Vec<u64>, _> = num.split('.').map(|p| p.parse::<u64>()).collect();
                if let Ok(parts) = parts {
                    if !parts.is_empty() {
                        return parts;
                    }
                }
            }
        } else {
            i += 1;
        }
    }
    Vec::new()
}

fn padded(version: &[u64], length: usize) -> Vec<u64> {
    let mut v = version.to_vec();
    v.resize(length, 0);
    v
}

/// `true` se `latest` for uma versão mais recente que `current`.
/// Versão inválida nunca é "mais recente".
pub fn is_newer(latest: &str, current: &str) -> bool {
    let latest_v = parse_version(latest);
    let current_v = parse_version(current);
    if latest_v.is_empty() || current_v.is_empty() {
        return false;
    }
    let n = latest_v.len().max(current_v.len());
    padded(&latest_v, n) > padded(&current_v, n)
}

/// O asset do instalador Windows de uma release (dict da API).
/// 1. Nome do Setup oficial (`Recomp-Save-Sync-Setup-*.exe`).
/// 2. Se não houver, qualquer asset `.exe`.
/// 3. Sem `.exe` nenhum -> `None`.
pub fn find_setup_asset(release: &serde_json::Value) -> Option<serde_json::Value> {
    let assets = release.get("assets")?.as_array()?;
    for asset in assets {
        let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let lower = name.to_lowercase();
        if lower.starts_with("recomp-save-sync-setup-") && lower.ends_with(".exe") {
            return Some(asset.clone());
        }
    }
    for asset in assets {
        let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if name.to_lowercase().ends_with(".exe") {
            return Some(asset.clone());
        }
    }
    None
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(timeout).build()
}

/// Devolve a atualização disponível, ou `None` se já se está na versão
/// mais recente. Lança `UpdateError` se a verificação falhar.
pub fn check_for_update(
    tr: &Translator,
    current_version: &str,
    timeout: Duration,
) -> Result<Option<UpdateInfo>, UpdateError> {
    let resp = agent(timeout)
        .get(API_LATEST_URL)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call();
    let resp = match resp {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => {
            return Err(UpdateError(
                tr.t("update.error_github_http", &[("code", &code.to_string())]),
            ));
        }
        Err(ureq::Error::Transport(e)) => {
            return Err(UpdateError(
                tr.t("update.error_no_connection", &[("error", &e.to_string())]),
            ));
        }
    };
    let payload: serde_json::Value = serde_json::from_reader(resp.into_reader()).map_err(|e| {
        UpdateError(tr.t("update.error_read_response", &[("error", &e.to_string())]))
    })?;
    let tag = payload
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let version = parse_version(&tag)
        .iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(".");
    let version = if version.is_empty() {
        tag.clone()
    } else {
        version
    };
    if !is_newer(&tag, current_version) {
        return Ok(None);
    }
    let asset = find_setup_asset(&payload)
        .ok_or_else(|| UpdateError(tr.t("update.error_no_installer", &[("version", &version)])))?;
    Ok(Some(UpdateInfo {
        version,
        tag: tag.clone(),
        name: payload
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(&tag)
            .to_string(),
        html_url: payload
            .get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        download_url: asset
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        asset_name: asset
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        asset_size: asset.get("size").and_then(|v| v.as_u64()),
        notes: payload
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        published_at: payload
            .get("published_at")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    }))
}

/// Pasta de Downloads do utilizador; sem ela, a pasta temporária.
pub fn default_download_dir() -> PathBuf {
    let downloads = home_dir().join("Downloads");
    if downloads.is_dir() {
        return downloads;
    }
    std::env::temp_dir()
}

fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

/// Baixa o instalador para `dest_dir` (Downloads por omissão).
///
/// Escreve primeiro para `<nome>.part` e só no fim renomeia - um
/// download a meio nunca passa por instalador completo. `progress_cb`
/// recebe (bytes_baixados, total_ou_None). Devolve o caminho final.
pub fn download_update(
    tr: &Translator,
    url: &str,
    dest_dir: Option<&Path>,
    filename: Option<&str>,
    expected_size: Option<u64>,
    progress_cb: Option<&dyn Fn(u64, Option<u64>)>,
    timeout: Duration,
) -> Result<PathBuf, UpdateError> {
    let dest_dir = dest_dir
        .map(|p| p.to_path_buf())
        .unwrap_or_else(default_download_dir);
    fs::create_dir_all(&dest_dir).map_err(|e| {
        UpdateError(tr.t(
            "update.error_create_download_folder",
            &[("error", &e.to_string())],
        ))
    })?;
    let name = filename
        .map(|s| s.to_string())
        .or_else(|| url.rsplit('/').next().map(|s| s.to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Recomp-Save-Sync-Setup.exe".to_string());
    let final_path = dest_dir.join(&name);
    let tmp = dest_dir.join(format!("{name}.part"));
    let resp = agent(timeout)
        .get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => {
                UpdateError(tr.t("update.error_github_http", &[("code", &code.to_string())]))
            }
            ureq::Error::Transport(e) => UpdateError(tr.t(
                "update.error_download_installer",
                &[("error", &e.to_string())],
            )),
        })?;
    let total: Option<u64> = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .or(expected_size);
    let mut reader = resp.into_reader();
    let mut file = fs::File::create(&tmp).map_err(|e| {
        UpdateError(tr.t("update.error_write_installer", &[("error", &e.to_string())]))
    })?;
    let mut downloaded: u64 = 0;
    let mut buf = [0u8; 256 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| {
            UpdateError(tr.t(
                "update.error_download_installer",
                &[("error", &e.to_string())],
            ))
        })?;
        if n == 0 {
            break;
        }
        use io::Write;
        file.write_all(&buf[..n]).map_err(|e| {
            UpdateError(tr.t("update.error_write_installer", &[("error", &e.to_string())]))
        })?;
        downloaded += n as u64;
        if let Some(cb) = progress_cb {
            cb(downloaded, total);
        }
    }
    drop(file);
    if let Some(cb) = progress_cb {
        cb(downloaded, total);
    }
    // Tamanho conferido: download cortado não vira instalador.
    if let Some(expected) = total {
        if downloaded != expected {
            let _ = fs::remove_file(&tmp);
            return Err(UpdateError(tr.tr("update.size_mismatch").to_string()));
        }
    }
    fs::rename(&tmp, &final_path).map_err(|e| {
        UpdateError(tr.t("update.error_save_installer", &[("error", &e.to_string())]))
    })?;
    Ok(final_path)
}

/// Executa o Setup.exe - o instalador pede a confirmação ao
/// utilizador (nada é instalado em silêncio). Devolve `true` se
/// lançou, `false` se o ficheiro não existir.
/// Escopo da instalacao atual, para a atualizacao respeitar o
/// escopo ja instalado sem trocar em silencio nem duplicar:
/// chave de desinstalacao em HKLM e todos os usuarios, em HKCU e
/// so o usuario atual. Sem chave (exe solto), nenhum argumento e
/// o instalador pergunta como numa instalacao nova.
#[cfg(windows)]
fn argumento_escopo() -> Option<&'static str> {
    use winreg::enums::*;
    use winreg::RegKey;
    const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{EC050B95-FD92-4BE0-9AF8-AEC28832A100}_is1";
    let exe_dir = std::env::current_exe()
        .ok()?
        .parent()?
        .to_string_lossy()
        .to_lowercase();
    for (root, arg) in [
        (HKEY_LOCAL_MACHINE, "/ALLUSERS"),
        (HKEY_CURRENT_USER, "/CURRENTUSER"),
    ] {
        if let Ok(key) = RegKey::predef(root).open_subkey_with_flags(UNINSTALL_KEY, KEY_READ) {
            if let Ok(dir) = key.get_value::<String, _>("InstallLocation") {
                if dir.trim_end_matches('\\').to_lowercase() == exe_dir.trim_end_matches('\\') {
                    return Some(arg);
                }
            }
        }
    }
    None
}

pub fn launch_installer(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(windows)]
    {
        // `os.startfile` do Python = abrir como duplo clique.
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", "start", "", &path.to_string_lossy()]);
        if let Some(escopo) = argumento_escopo() {
            cmd.arg(escopo);
        }
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new(path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_version_basico() {
        assert_eq!(parse_version("v1.1.0"), vec![1, 1, 0]);
        assert_eq!(parse_version("1.0.2"), vec![1, 0, 2]);
        assert_eq!(parse_version("v1.1.0-beta"), vec![1, 1, 0]);
        assert!(parse_version("sem-versao").is_empty());
    }

    #[test]
    fn is_newer_compara_com_zeros() {
        assert!(is_newer("v1.1.0", "1.0.9"));
        assert!(is_newer("v1.10.0", "v1.9.9"));
        assert!(!is_newer("v1.1.0", "1.1.0"));
        assert!(!is_newer("v1.1", "1.1.0"));
        assert!(!is_newer("lixo", "1.0.0"));
        assert!(!is_newer("v2.0.0", "lixo"));
    }

    #[test]
    fn find_setup_asset_prefere_o_setup() {
        let release = serde_json::json!({
            "assets": [
                {"name": "outro.exe", "browser_download_url": "u1"},
                {"name": "Recomp-Save-Sync-Setup-1.1.0.exe", "browser_download_url": "u2"}
            ]
        });
        let asset = find_setup_asset(&release).unwrap();
        assert_eq!(asset["browser_download_url"], "u2");
        let release2 = serde_json::json!({"assets": [{"name": "readme.txt"}]});
        assert!(find_setup_asset(&release2).is_none());
    }
}

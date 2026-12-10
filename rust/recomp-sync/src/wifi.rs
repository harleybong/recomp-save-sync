//! Wi-Fi permitida — port de `windows/recomp_sync/wifi.py`.
//!
//! O utilizador pode limitar o sync a uma ou mais redes Wi-Fi (ex.: só
//! a Wi-Fi de casa). Regras (ver `app.py`):
//! - `allowed_wifis` vazio = qualquer rede (comportamento de sempre).
//! - Com redes permitidas configuradas, a app lê o SSID atual no
//!   Windows com `netsh wlan show interfaces` (só biblioteca padrão,
//!   com `CREATE_NO_WINDOW` para não piscar nenhuma janela de cmd) e
//!   bloqueia: descoberta na rede (o PC nem responde ao broadcast do
//!   celular), sync manual (aviso, não corre) e sync diário (fica
//!   pendente). O sync local jogo <-> store (watcher ao fechar,
//!   reconciler por mudança de arquivo) NÃO é bloqueado: é só cópia
//!   dentro do PC; o celular só recebe o save quando voltar à rede
//!   permitida.
//! - Sem SSID legível (Ethernet/cabo, ou o netsh falhou): NÃO bloqueia
//!   — um PC ligado por cabo não tem SSID e não pode ficar sem sync.

#[cfg(windows)]
use std::process::Command;

/// SSID da interface Wi-Fi ligada, a partir do texto do
/// `netsh wlan show interfaces`. `None` se nenhuma interface estiver
/// ligada (ou se não houver SSID nenhum no texto).
///
/// Função pura (testável sem Windows): o netsh em pt-BR escreve
/// `"Estado : conectado"` e `"SSID : <nome>"`; em inglês, `"State : connected"`.
/// Sem informação de estado, usa-se o primeiro SSID encontrado.
pub fn parse_netsh_ssid(text: &str) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    // O netsh separa as interfaces por linhas em branco.
    let mut fallback: Option<String> = None;
    for block in text.split("\n\n") {
        let ssid = parse_ssid_line(block)?;
        if fallback.is_none() {
            fallback = Some(ssid.clone());
        }
        if let Some(state) = parse_state_line(block) {
            let state = state.trim().to_lowercase();
            if state == "conectado" || state == "connected" {
                return Some(ssid);
            }
        }
    }
    fallback
}

fn parse_ssid_line(block: &str) -> Option<String> {
    for line in block.lines() {
        let line = line.trim();
        // `"SSID : MinhaRede"` — a chave é igual em pt-BR e EN.
        if let Some(rest) = line.strip_prefix("SSID") {
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix(':') {
                let ssid = rest.trim().to_string();
                if !ssid.is_empty() {
                    return Some(ssid);
                }
            }
        }
    }
    None
}

fn parse_state_line(block: &str) -> Option<String> {
    for line in block.lines() {
        let line = line.trim();
        for key in ["Estado", "State"] {
            if let Some(rest) = line.strip_prefix(key) {
                let rest = rest.trim_start();
                if let Some(rest) = rest.strip_prefix(':') {
                    return Some(rest.trim().to_string());
                }
            }
        }
    }
    None
}

/// SSID da Wi-Fi atual no Windows, ou `None` (sem Wi-Fi, cabo, netsh
/// em falta/falhou, ou outro SO).
///
/// A saída do netsh vem na codepage da consola (cp850/cp1252 em pt-BR),
/// por isso tenta-se utf-8, depois cp850 e cp1252. O Rust `std` não
/// decodifica cp850/cp1252 sem dependência externa: aqui tenta-se
/// UTF-8 e depois latin-1 (cp1252 é um superconjunto prático do
/// latin-1 para os caracteres de SSID usuais; ver pendente no README).
pub fn current_ssid() -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = Command::new("netsh")
            .args(["wlan", "show", "interfaces"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        if !out.status.success() && out.stdout.is_empty() {
            return None;
        }
        let text = decode_netsh(&out.stdout);
        return parse_netsh_ssid(&text);
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
fn decode_netsh(raw: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(raw) {
        return text.to_string();
    }
    // latin-1 como aproximação de cp1252 (ver docstring de `current_ssid`).
    raw.iter().map(|&b| b as char).collect()
}

/// Limpa a lista de SSIDs permitidos: tira espaços, vazios e
/// duplicados (a comparação é exata — SSIDs distinguem maiúsculas de
/// minúsculas). Aceita lista ou string separada por vírgulas.
pub fn normalize_allowed_wifis(value: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in value {
        for part in item.split(',') {
            let ssid = part.trim().to_string();
            if !ssid.is_empty() && !out.contains(&ssid) {
                out.push(ssid);
            }
        }
    }
    out
}

/// `true` se o sync pode correr nesta rede.
///
/// - Lista vazia = qualquer rede (comportamento atual).
/// - SSID atual desconhecido (`None`: cabo, netsh falhou) = permite —
///   sem SSID não se pode bloquear um PC ligado por cabo.
pub fn wifi_allowed(allowed_wifis: &[String], current: Option<&str>) -> bool {
    let allowed = normalize_allowed_wifis(allowed_wifis);
    if allowed.is_empty() {
        return true;
    }
    let Some(current) = current else {
        return true;
    };
    allowed.iter().any(|s| s == current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_netsh_pt_br() {
        let text = "Nome                   : Wi-Fi\nEstado                 : conectado\nSSID                   : MinhaRede\n\nNome                   : Wi-Fi 2\nEstado                 : desconectado\nSSID                   : OutraRede\n";
        assert_eq!(parse_netsh_ssid(text).as_deref(), Some("MinhaRede"));
    }

    #[test]
    fn parse_netsh_en() {
        let text = "Name                   : Wi-Fi\nState                  : connected\nSSID                   : MyNetwork\n";
        assert_eq!(parse_netsh_ssid(text).as_deref(), Some("MyNetwork"));
    }

    #[test]
    fn parse_netsh_sem_estado_usa_primeiro() {
        let text = "SSID                   : SoUm\n";
        assert_eq!(parse_netsh_ssid(text).as_deref(), Some("SoUm"));
        assert_eq!(parse_netsh_ssid(""), None);
        assert_eq!(parse_netsh_ssid("nada aqui"), None);
    }

    #[test]
    fn wifi_allowed_regras() {
        assert!(wifi_allowed(&[], Some("Qualquer")));
        assert!(wifi_allowed(&[], None));
        let allowed = vec!["Casa".to_string()];
        assert!(wifi_allowed(&allowed, None)); // cabo: não bloqueia
        assert!(wifi_allowed(&allowed, Some("Casa")));
        assert!(!wifi_allowed(&allowed, Some("Vizinha")));
        // Case-sensitive: SSIDs distinguem maiúsculas de minúsculas.
        assert!(!wifi_allowed(&allowed, Some("casa")));
    }

    #[test]
    fn normalize_tira_espacos_e_duplicados() {
        let v = vec![" Casa , Casa ,Vizinha ".to_string(), "Casa".to_string()];
        assert_eq!(normalize_allowed_wifis(&v), vec!["Casa", "Vizinha"]);
    }
}

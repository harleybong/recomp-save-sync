//! Configuração — port da config do `app.py` da versão antiga em Python (1.1.11).
//!
//! A config vive em `config.json` no diretório de dados (ver
//! `paths::data_dir()`), nunca na pasta de instalação. O token é
//! gerado na primeira execução (`secrets.token_hex(16)` no Python =
//! 16 bytes aleatórios em hex) e copiado para o celular.
//!
//! Divergência conhecida: o modo "só sincronizar manualmente"
//! (1.1.9) e o intervalo de visita do PC são do lado ANDROID
//! (`Settings` do app Android) — não existem na config do Windows
//! Python e por isso não existem aqui. Ver pendente no README.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths;

/// Porta HTTP do servidor (igual ao Python: `PORT = 8765`).
pub const DEFAULT_PORT: u16 = 8765;

/// Nome da chave Run do Windows para o arranque automático (ver
/// `autostart.rs`).
pub const AUTOSTART_APP_NAME: &str = "RecompSaveSync";

/// Um jogo configurado: pasta do jogo no PC + sync ativado ou não.
/// Pode ainda ter `initial_source` / `initial_done` / `last_sync`
/// (ver `initial::status`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameEntry {
    pub game_id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub game_folder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_done: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sync: Option<String>,
    /// Última direção do sync (`"PC"` | `"Celular"` | `"ambos"` | `"iguais"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_direction: Option<String>,
    /// `true` quando um dos processos do jogo já foi visto a rodar
    /// (o nome está confirmado — ver `check_process_names`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_verified: Option<bool>,
}

fn default_true() -> bool {
    true
}

/// Configuração completa (`config.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Um item por jogo: pasta do jogo no PC + sync ativado ou não.
    #[serde(default)]
    pub games: Vec<GameEntry>,
    /// Perfis personalizados (criados pela UI). Ver `profiles.rs`.
    #[serde(default)]
    pub custom_games: Vec<serde_json::Value>,
    #[serde(default = "default_port")]
    pub port: u16,
    /// Token de autenticação (gerado na primeira execução se vazio).
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub store_root: String,
    #[serde(default)]
    pub backup_root: String,
    /// Tema da UI: `"dark"` (por omissão) ou `"light"`.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Aparência da UI: `"normal"` (por omissão) ou `"glass"`
    /// (Liquid Glass). Ortogonal ao tema Claro, Escuro e OLED e
    /// espelhada no Android, onde a escolha tem os mesmos nomes.
    #[serde(default = "default_appearance")]
    pub appearance: String,
    /// Idioma da UI: `"auto"` (seguir o sistema), `"pt"`, `"en"` ou `"es"`.
    #[serde(default = "default_language")]
    pub language: String,
    /// Sync diário das 06:00 (hora local do PC).
    #[serde(default = "default_true")]
    pub daily_sync_enabled: bool,
    /// ISO local da última execução do sync diário.
    #[serde(default)]
    pub last_daily_sync: String,
    /// Sync diário por fazer (06:00 perdido): dispara sozinho na
    /// próxima descoberta do celular na rede.
    #[serde(default)]
    pub daily_sync_pending: bool,
    /// Arrancar minimizado: com o arranque normal (sem `--tray`), a
    /// janela abre escondida na bandeja (ver `main.rs`).
    #[serde(default)]
    pub start_minimized: bool,
    /// Wi-Fi permitida (lista de SSIDs): vazia = qualquer rede.
    #[serde(default)]
    pub allowed_wifis: Vec<String>,
    /// Jogos cuja compatibilidade de save (não verificada) o
    /// utilizador já confirmou uma vez.
    #[serde(default)]
    pub compat_confirmed: Vec<String>,
}

fn default_port() -> u16 {
    DEFAULT_PORT
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_language() -> String {
    "auto".to_string()
}

fn default_appearance() -> String {
    "normal".to_string()
}

impl Default for Config {
    fn default() -> Self {
        let data_dir = paths::data_dir();
        Config {
            games: vec![GameEntry {
                game_id: "windwaker-hd".to_string(),
                enabled: true,
                game_folder: String::new(),
                initial_source: None,
                initial_done: None,
                last_sync: None,
                last_direction: None,
                process_verified: None,
            }],
            custom_games: Vec::new(),
            port: DEFAULT_PORT,
            token: String::new(),
            store_root: data_dir.join("store").to_string_lossy().into_owned(),
            backup_root: data_dir.join("save-backups").to_string_lossy().into_owned(),
            theme: "dark".to_string(),
            appearance: "normal".to_string(),
            language: "auto".to_string(),
            daily_sync_enabled: true,
            last_daily_sync: String::new(),
            daily_sync_pending: false,
            start_minimized: false,
            allowed_wifis: Vec::new(),
            compat_confirmed: Vec::new(),
        }
    }
}

impl Config {
    /// Caminho por omissão da config (`DATA_DIR/config.json`).
    pub fn default_path() -> PathBuf {
        paths::data_dir().join(paths::CONFIG_FILENAME)
    }

    /// Lê a config de `path`; ficheiro em falta ou inválido = config
    /// por omissão (o Python devolve `{}` e o `App` completa com os
    /// defaults — mesmo resultado).
    pub fn load(path: &Path) -> Config {
        let Ok(text) = fs::read_to_string(path) else {
            return Config::default();
        };
        let mut cfg: Config = serde_json::from_str(&text).unwrap_or_default();
        // O Python faz `{**DEFAULT_CONFIG, **load_config(...)}`: as
        // chaves em falta ficam com o default — o `#[serde(default)]`
        // dá string vazia, por isso repõem-se aqui os defaults de
        // caminhos e de campos simples quando vêm vazios.
        cfg.fill_defaults();
        cfg.migrate();
        cfg
    }

    /// Repõe os defaults dos campos que vieram vazios do JSON (ver
    /// `load`: o Python completa sempre com `DEFAULT_CONFIG`).
    fn fill_defaults(&mut self) {
        let def = Config::default();
        if self.store_root.is_empty() {
            self.store_root = def.store_root;
        }
        if self.backup_root.is_empty() {
            self.backup_root = def.backup_root;
        }
        if self.theme.is_empty() {
            self.theme = def.theme;
        }
        if self.appearance != "glass" {
            // Vazio, em falta ou valor desconhecido: normal.
            self.appearance = def.appearance;
        }
        if self.language.is_empty() {
            self.language = def.language;
        }
        if self.port == 0 {
            self.port = def.port;
        }
    }

    /// Migração de config antiga (um só jogo) -> formato multi-jogo
    /// (port de `_migrate_config` do `app.py`).
    pub fn migrate(&mut self) {
        if self.games.is_empty() {
            self.games = Config::default().games;
        }
    }

    /// Migração a partir de um JSON bruto (para o formato antigo com
    /// `game_id` / `game_folder` no topo, anterior ao multi-jogo).
    pub fn load_legacy_json(text: &str) -> Config {
        let mut cfg: Config = serde_json::from_str(text).unwrap_or_default();
        if let Ok(raw) = serde_json::from_str::<serde_json::Value>(text) {
            if raw.get("games").is_none() {
                let game_id = raw
                    .get("game_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("windwaker-hd")
                    .to_string();
                let game_folder = raw
                    .get("game_folder")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                cfg.games = vec![GameEntry {
                    game_id,
                    enabled: true,
                    game_folder,
                    initial_source: None,
                    initial_done: None,
                    last_sync: None,
                    last_direction: None,
                    process_verified: None,
                }];
            }
        }
        cfg.fill_defaults();
        cfg.migrate();
        cfg
    }

    /// Grava a config (JSON com indentação de 2 espaços, como o Python:
    /// `json.dumps(cfg, indent=2, ensure_ascii=False)`).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, text)
    }

    /// Gera o token se estiver vazio (16 bytes aleatórios em hex,
    /// como `secrets.token_hex(16)`). Devolve `true` se gerou um novo.
    pub fn ensure_token(&mut self) -> bool {
        if !self.token.is_empty() {
            return false;
        }
        let mut bytes = [0u8; 16];
        if getrandom::getrandom(&mut bytes).is_err() {
            // Sem aleatoriedade do SO: não inventar um token fraco em
            // silêncio — o chamador decide (ver `service.rs`).
            return false;
        }
        self.token = bytes.iter().map(|b| format!("{b:02x}")).collect();
        true
    }

    /// Entrada de um jogo na config, ou `None` se não configurado.
    pub fn entry(&self, game_id: &str) -> Option<&GameEntry> {
        self.games.iter().find(|e| e.game_id == game_id)
    }

    /// Entrada mutável de um jogo na config.
    pub fn entry_mut(&mut self, game_id: &str) -> Option<&mut GameEntry> {
        self.games.iter_mut().find(|e| e.game_id == game_id)
    }

    /// Jogos ativados e com pasta configurada (o `enabled_entries()`
    /// do `App` — a pasta vazia é filtrada por quem chama, como no
    /// Python, onde `enabled_entries` exige pasta; ver `service.rs`).
    pub fn enabled_entries(&self) -> Vec<&GameEntry> {
        self.games
            .iter()
            .filter(|e| e.enabled && !e.game_folder.is_empty())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_iguais_ao_python() {
        let cfg = Config::default();
        assert_eq!(cfg.port, 8765);
        assert_eq!(cfg.theme, "dark");
        assert_eq!(cfg.appearance, "normal");
        assert_eq!(cfg.language, "auto");
        assert!(cfg.daily_sync_enabled);
        assert_eq!(cfg.games.len(), 1);
        assert_eq!(cfg.games[0].game_id, "windwaker-hd");
        assert!(cfg.token.is_empty());
        assert!(cfg.store_root.ends_with("store"));
        assert!(cfg.backup_root.ends_with("save-backups"));
    }

    #[test]
    fn ensure_token_gera_32_hex() {
        let mut cfg = Config::default();
        assert!(cfg.ensure_token());
        assert_eq!(cfg.token.len(), 32);
        assert!(cfg.token.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(!cfg.ensure_token());
    }

    #[test]
    fn load_ficheiro_em_falta_da_defaults() {
        let cfg = Config::load(Path::new("/caminho/que/nao/existe/config.json"));
        assert_eq!(cfg.port, 8765);
    }

    #[test]
    fn save_e_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let cfg = Config {
            token: "abc".to_string(),
            ..Default::default()
        };
        cfg.save(&path).unwrap();
        let back = Config::load(&path);
        assert_eq!(back.token, "abc");
        assert_eq!(back.games[0].game_id, "windwaker-hd");
    }

    #[test]
    fn appearance_glass_persiste_e_desconhecida_vira_normal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let cfg = Config {
            appearance: "glass".to_string(),
            ..Default::default()
        };
        cfg.save(&path).unwrap();
        assert_eq!(Config::load(&path).appearance, "glass");
        // Config antiga, sem o campo, nasce normal.
        std::fs::write(&path, r#"{"port": 8765}"#).unwrap();
        assert_eq!(Config::load(&path).appearance, "normal");
        std::fs::write(&path, r#"{"appearance": "vidro"}"#).unwrap();
        assert_eq!(Config::load(&path).appearance, "normal");
    }

    #[test]
    fn legacy_single_game_migrado() {
        let cfg = Config::load_legacy_json(
            r#"{"game_id": "breath-of-the-wild", "game_folder": "C:/Jogos/BOTW", "port": 8765}"#,
        );
        assert_eq!(cfg.games.len(), 1);
        assert_eq!(cfg.games[0].game_id, "breath-of-the-wild");
        assert_eq!(cfg.games[0].game_folder, "C:/Jogos/BOTW");
    }
}

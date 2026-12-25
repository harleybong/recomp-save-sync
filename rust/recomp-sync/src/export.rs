//! Exportar backup — port de `build_backup_zip` do `app.py` da versão antiga em Python (1.0).
//!
//! O botão "Exportar backup" (tela Log) guarda num zip em Downloads:
//! `config.json`, o índice do store (`store-index.json`: por jogo,
//! ficheiros com tamanho, mtime e SHA-256 + marcador do sync inicial)
//! e os marcadores do sync inicial (`store/.initial/*.json`). Os
//! ficheiros de save em si NÃO vão no zip — ficam em `store/`, que o
//! instalador e o desinstalador preservam. O índice serve para
//! confirmar o que estava no store, e os marcadores repõem o estado
//! do sync inicial ao restaurar a config.
//!
//! Escritor ZIP mínimo, só com entradas "stored" (sem compressão) —
//! sem dependência nova; qualquer leitor de zip lê entradas stored.
//! O Python usa DEFLATED; o formato é o mesmo para quem lê.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use chrono::Local;

use crate::initial;
use crate::sync_core;

/// CRC-32 (polinómio 0xEDB88320, o do ZIP) — tabela construída uma
/// vez. Vetor conhecido: `crc32(b"123456789") == 0xCBF43926`.
fn crc32(data: &[u8]) -> u32 {
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
            *slot = c;
        }
        t
    });
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// (data, hora) DOS a partir de "agora" (o ZIP não guarda segundos
/// ímpares — `sec / 2`).
fn dos_datetime() -> (u16, u16) {
    use chrono::{Datelike, Timelike};
    let now = Local::now();
    let date = (((now.year() as u16).saturating_sub(1980)) << 9)
        | ((now.month() as u16) << 5)
        | (now.day() as u16);
    let time =
        ((now.hour() as u16) << 11) | ((now.minute() as u16) << 5) | ((now.second() as u16) / 2);
    (date, time)
}

struct CentralEntry {
    name: String,
    crc: u32,
    size: u32,
    offset: u32,
    dos_time: u16,
    dos_date: u16,
}

/// Escritor ZIP (só `stored`). `finish()` escreve o diretório
/// central e o registo final — sem ele o ficheiro fica inválido.
struct ZipWriter<W: Write> {
    w: W,
    offset: u32,
    entries: Vec<CentralEntry>,
}

impl<W: Write> ZipWriter<W> {
    fn new(w: W) -> Self {
        ZipWriter {
            w,
            offset: 0,
            entries: Vec::new(),
        }
    }

    fn add(&mut self, name: &str, data: &[u8]) -> io::Result<()> {
        let (dos_date, dos_time) = dos_datetime();
        let crc = crc32(data);
        let size = data.len() as u32;
        let name_bytes = name.as_bytes();
        let mut head = Vec::with_capacity(30);
        head.extend_from_slice(&0x0403_4b50u32.to_le_bytes()); // PK\x03\x04
        head.extend_from_slice(&20u16.to_le_bytes()); // versão para extrair
        head.extend_from_slice(&0u16.to_le_bytes()); // flags
        head.extend_from_slice(&0u16.to_le_bytes()); // método: stored
        head.extend_from_slice(&dos_time.to_le_bytes());
        head.extend_from_slice(&dos_date.to_le_bytes());
        head.extend_from_slice(&crc.to_le_bytes());
        head.extend_from_slice(&size.to_le_bytes()); // comprimido
        head.extend_from_slice(&size.to_le_bytes()); // original
        head.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        head.extend_from_slice(&0u16.to_le_bytes()); // extra
        let entry_offset = self.offset;
        self.w.write_all(&head)?;
        self.w.write_all(name_bytes)?;
        self.w.write_all(data)?;
        self.offset += (head.len() + name_bytes.len() + data.len()) as u32;
        self.entries.push(CentralEntry {
            name: name.to_string(),
            crc,
            size,
            offset: entry_offset,
            dos_time,
            dos_date,
        });
        Ok(())
    }

    fn finish(mut self) -> io::Result<()> {
        let cd_offset = self.offset;
        let mut cd_size: u32 = 0;
        for e in &self.entries {
            let name_bytes = e.name.as_bytes();
            let mut head = Vec::with_capacity(46);
            head.extend_from_slice(&0x0201_4b50u32.to_le_bytes()); // PK\x01\x02
            head.extend_from_slice(&20u16.to_le_bytes()); // versão feita por
            head.extend_from_slice(&20u16.to_le_bytes()); // versão para extrair
            head.extend_from_slice(&0u16.to_le_bytes()); // flags
            head.extend_from_slice(&0u16.to_le_bytes()); // método: stored
            head.extend_from_slice(&e.dos_time.to_le_bytes());
            head.extend_from_slice(&e.dos_date.to_le_bytes());
            head.extend_from_slice(&e.crc.to_le_bytes());
            head.extend_from_slice(&e.size.to_le_bytes());
            head.extend_from_slice(&e.size.to_le_bytes());
            head.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            head.extend_from_slice(&0u16.to_le_bytes()); // extra
            head.extend_from_slice(&0u16.to_le_bytes()); // comentário
            head.extend_from_slice(&0u16.to_le_bytes()); // disco
            head.extend_from_slice(&0u16.to_le_bytes()); // attrs internos
            head.extend_from_slice(&0u32.to_le_bytes()); // attrs externos
            head.extend_from_slice(&e.offset.to_le_bytes());
            self.w.write_all(&head)?;
            self.w.write_all(name_bytes)?;
            cd_size += (head.len() + name_bytes.len()) as u32;
        }
        let mut end = Vec::with_capacity(22);
        end.extend_from_slice(&0x0605_4b50u32.to_le_bytes()); // PK\x05\x06
        end.extend_from_slice(&0u16.to_le_bytes()); // disco
        end.extend_from_slice(&0u16.to_le_bytes()); // disco do dir. central
        end.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        end.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        end.extend_from_slice(&cd_size.to_le_bytes());
        end.extend_from_slice(&cd_offset.to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes()); // comentário
        self.w.write_all(&end)?;
        self.w.flush()?;
        Ok(())
    }
}

/// Exporta config + índice do store + marcadores do sync inicial
/// para `Recomp-Save-Sync-backup-<stamp>.zip` em `dest_dir`.
/// Devolve `(caminho do zip, nº de jogos, nº de arquivos no índice)`.
/// Não altera nada na origem.
pub fn build_backup_zip(
    config_path: &Path,
    store_root: &Path,
    dest_dir: &Path,
    app_version: &str,
) -> io::Result<(PathBuf, usize, usize)> {
    fs::create_dir_all(dest_dir)?;
    let stamp = Local::now().format("%Y%m%d_%H%M%S").to_string();
    let zip_path = dest_dir.join(format!("Recomp-Save-Sync-backup-{stamp}.zip"));
    let config_data: serde_json::Value = fs::read_to_string(config_path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(serde_json::json!({}));

    let mut games = serde_json::Map::new();
    let mut n_files = 0usize;
    if store_root.is_dir() {
        if let Ok(rd) = fs::read_dir(store_root) {
            let mut dirs: Vec<_> = rd
                .flatten()
                .filter(|e| e.path().is_dir() && e.file_name() != ".initial")
                .collect();
            dirs.sort_by_key(|e| e.path());
            for game_dir in dirs {
                let name = game_dir.file_name().to_string_lossy().into_owned();
                let files = sync_core::manifest(&game_dir.path(), None);
                n_files += files.len();
                let marker = initial::read_marker(store_root, &name);
                games.insert(name, serde_json::json!({"files": files, "initial": marker}));
            }
        }
    }
    let index = serde_json::json!({
        "app": "Recomp Save Sync",
        "version": app_version,
        "exported_at": Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
        "games": games,
    });

    let mut markers: Vec<(String, Vec<u8>)> = Vec::new();
    let initial_dir = store_root.join(".initial");
    if initial_dir.is_dir() {
        if let Ok(rd) = fs::read_dir(&initial_dir) {
            let mut files: Vec<_> = rd
                .flatten()
                .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
                .collect();
            files.sort_by_key(|e| e.path());
            for m in files {
                if let Ok(data) = fs::read(m.path()) {
                    markers.push((m.file_name().to_string_lossy().into_owned(), data));
                }
            }
        }
    }

    let file = fs::File::create(&zip_path)?;
    let mut zw = ZipWriter::new(file);
    zw.add(
        "config.json",
        serde_json::to_string_pretty(&config_data)
            .unwrap_or_default()
            .as_bytes(),
    )?;
    zw.add(
        "store-index.json",
        serde_json::to_string_pretty(&index)
            .unwrap_or_default()
            .as_bytes(),
    )?;
    for (name, data) in &markers {
        zw.add(&format!("store/.initial/{name}"), data)?;
    }
    zw.finish()?;
    Ok((zip_path, games.len(), n_files))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn crc32_vetor_conhecido() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    /// Lê os nomes das entradas locais de um zip (só cabeçalhos).
    fn local_names(zip: &[u8]) -> Vec<String> {
        let mut names = Vec::new();
        let mut i = 0usize;
        while i + 30 <= zip.len() {
            let sig = u32::from_le_bytes(zip[i..i + 4].try_into().unwrap());
            if sig != 0x0403_4b50 {
                break;
            }
            let nlen = u16::from_le_bytes(zip[i + 26..i + 28].try_into().unwrap()) as usize;
            let elen = u16::from_le_bytes(zip[i + 28..i + 30].try_into().unwrap()) as usize;
            let size = u32::from_le_bytes(zip[i + 18..i + 22].try_into().unwrap()) as usize;
            names.push(String::from_utf8_lossy(&zip[i + 30..i + 30 + nlen]).into_owned());
            i += 30 + nlen + elen + size;
        }
        names
    }

    #[test]
    fn zip_roundtrip_com_config_e_marcador() {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("config.json");
        fs::write(&config_path, r#"{"port": 8765}"#).unwrap();
        let store = dir.path().join("store");
        let game = store.join("windwaker-hd");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("save.dat"), b"1234567890").unwrap();
        let initial_dir = store.join(".initial");
        fs::create_dir_all(&initial_dir).unwrap();
        fs::write(
            initial_dir.join("windwaker-hd.json"),
            r#"{"done":true,"source":"pc"}"#,
        )
        .unwrap();
        let dest = dir.path().join("out");
        let (zip_path, n_games, n_files) =
            build_backup_zip(&config_path, &store, &dest, "2.0.0").unwrap();
        assert_eq!((n_games, n_files), (1, 1));
        let mut buf = Vec::new();
        fs::File::open(&zip_path)
            .unwrap()
            .read_to_end(&mut buf)
            .unwrap();
        assert_eq!(
            local_names(&buf),
            vec![
                "config.json",
                "store-index.json",
                "store/.initial/windwaker-hd.json"
            ]
        );
        // O registo final (EOCD) existe no fim.
        assert_eq!(
            &buf[buf.len() - 22..buf.len() - 18],
            &[0x50, 0x4b, 0x05, 0x06]
        );
        // E o CRC da entrada `config.json` bate com o cabeçalho local
        // (a config é guardada com indentação, como o `to_string_pretty`).
        let crc_stored = u32::from_le_bytes(buf[14..18].try_into().unwrap());
        let pretty = serde_json::to_string_pretty(&serde_json::json!({"port": 8765})).unwrap();
        assert_eq!(crc_stored, crc32(pretty.as_bytes()));
    }
}

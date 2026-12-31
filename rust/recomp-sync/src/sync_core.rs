//! Núcleo de sincronização — puro, sem rede e sem GUI.
//!
//! Port de `sync_core.py` da versão antiga em Python (1.1.11).
//!
//! Regras (iguais às do Python):
//! - Sincroniza a pasta inteira do save, não um arquivo só.
//! - Se o hash SHA-256 for igual, não faz nada.
//! - Se diferir, vence o mais recente por mtime.
//! - Antes de sobrescrever qualquer arquivo, faz backup com timestamp.
//! - Nunca apaga arquivo do outro lado por conta própria.
//!
//! Nota de fidelidade (decisão do Harley, 2026-12-09): a docstring do
//! Python fala em "tolerância de 2 s" no mtime, mas o código compara o
//! mtime exato (`==` -> aplica o remoto; `>` -> push; `<` -> pull).
//! Mantém-se o código — SEM tolerância — como ele pediu.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

use chrono::Local;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Versão do app (a do pacote; o `VERSION = "1.1.2"` do `sync_core.py`
/// estava desatualizado face à 1.1.11 — aqui a versão é a do crate).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Quantos backups manter por jogo (igual ao Python: `keep=20`).
pub const KEEP_BACKUPS: usize = 20;

/// Uma entrada do manifesto de uma pasta de save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileEntry {
    /// Caminho relativo dentro da pasta do save, com `/`.
    pub rel: String,
    pub size: u64,
    /// Epoch em segundos (float, como o `st_mtime` do Python).
    pub mtime: f64,
    pub sha256: String,
}

impl FileEntry {
    pub fn new(rel: String, size: u64, mtime: f64, sha256: String) -> Self {
        FileEntry {
            rel,
            size,
            mtime,
            sha256,
        }
    }
}

/// SHA-256 de um arquivo, lido em blocos de 64 KiB. O bloco era de
/// 1 MiB na pilha (como no Python), mas inicializar 1 MiB a zeros a
/// cada arquivo custava mais do que o hash dos saves pequenos, que
/// são o caso comum; 64 KiB mantém as leituras grandes rápidas e
/// usa pouca pilha nas threads do Android (JNI).
pub fn sha256_of(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        use io::Read;
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

// ---------------------------------------------------------------------------
// Cache de hashes (port do `_HASH_CACHE` do Python, 1.1).
//
// A chave é (caminho, tamanho, mtime_ns): se nenhum mudou, o conteúdo
// não mudou. Limite de 2048 entradas (FIFO): o cache não cresce sem
// fim em pastas com muitos arquivos.
// ---------------------------------------------------------------------------
const HASH_CACHE_MAX: usize = 2048;

struct HashCache {
    map: HashMap<(String, u64, u128), String>,
    order: VecDeque<(String, u64, u128)>,
}

static HASH_CACHE: LazyLock<Mutex<HashCache>> = LazyLock::new(|| {
    Mutex::new(HashCache {
        map: HashMap::new(),
        order: VecDeque::new(),
    })
});

fn cached_sha256(path: &Path, size: u64, mtime_ns: u128) -> io::Result<String> {
    let key = (path.to_string_lossy().into_owned(), size, mtime_ns);
    {
        let cache = HASH_CACHE.lock().unwrap();
        if let Some(digest) = cache.map.get(&key) {
            return Ok(digest.clone());
        }
    }
    let digest = sha256_of(path)?;
    let mut cache = HASH_CACHE.lock().unwrap();
    if cache.map.len() >= HASH_CACHE_MAX {
        if let Some(old) = cache.order.pop_front() {
            cache.map.remove(&old);
        }
    }
    cache.map.insert(key.clone(), digest.clone());
    cache.order.push_back(key);
    Ok(digest)
}

/// Limpa o cache de hashes (testes; em execução normal o limite de
/// 2048 entradas trata do crescimento).
pub fn clear_hash_cache() {
    let mut cache = HASH_CACHE.lock().unwrap();
    cache.map.clear();
    cache.order.clear();
}

/// `true` se a pasta existir e tiver pelo menos um item (só o primeiro
/// nível — chega para "tem alguma coisa?" sem varrer a árvore toda).
pub fn dir_non_empty(folder: &Path) -> bool {
    if !folder.is_dir() {
        return false;
    }
    match fs::read_dir(folder) {
        Ok(mut it) => it.next().is_some(),
        Err(_) => false,
    }
}

// ---------------------------------------------------------------------------
// Glob estilo `fnmatch` do Python (`*`, `?`, `[seq]`, `[!seq]`).
// No `fnmatch`, `*` casa com tudo, incluindo `/`.
// ---------------------------------------------------------------------------
fn glob_match(pattern: &[char], text: &[char]) -> bool {
    if pattern.is_empty() {
        return text.is_empty();
    }
    match pattern[0] {
        '*' => {
            // `*` casa com zero ou mais caracteres (incluindo `/`).
            for skip in 0..=text.len() {
                if glob_match(&pattern[1..], &text[skip..]) {
                    return true;
                }
            }
            false
        }
        '?' => !text.is_empty() && glob_match(&pattern[1..], &text[1..]),
        '[' => {
            if text.is_empty() {
                return false;
            }
            // Lê a classe até `]` (com `!` inicial = negação).
            let mut i = 1;
            let negate = i < pattern.len() && pattern[i] == '!';
            if negate {
                i += 1;
            }
            // Um `]` logo no início é literal (regra do fnmatch).
            if i < pattern.len() && pattern[i] == ']' {
                i += 1;
            }
            let mut matched = false;
            let mut closed = false;
            while i < pattern.len() {
                if pattern[i] == ']' {
                    closed = true;
                    break;
                }
                if i + 2 < pattern.len() && pattern[i + 1] == '-' && pattern[i + 2] != ']' {
                    if pattern[i] <= text[0] && text[0] <= pattern[i + 2] {
                        matched = true;
                    }
                    i += 3;
                } else {
                    if pattern[i] == text[0] {
                        matched = true;
                    }
                    i += 1;
                }
            }
            if !closed {
                // `[` sem fechar: trata como literal.
                return text[0] == '[' && glob_match(&pattern[1..], &text[1..]);
            }
            if matched != negate {
                glob_match(&pattern[i + 1..], &text[1..])
            } else {
                false
            }
        }
        c => !text.is_empty() && text[0] == c && glob_match(&pattern[1..], &text[1..]),
    }
}

/// Casa `text` com um padrão glob estilo `fnmatch` (case-sensitive,
/// como no Python em Windows via `fnmatch.fnmatch` — ver nota no
/// `matches_include`).
pub fn fnmatch_case(pattern: &str, text: &str) -> bool {
    // Atalhos sem alocação para os padrões comuns. O resultado é o
    // mesmo do `glob_match`: `*` casa com qualquer texto, padrão sem
    // metacaracteres só casa consigo mesmo, `*` inicial com resto
    // literal é um sufixo e `*` final com início literal é um prefixo.
    if pattern == "*" {
        return true;
    }
    let has_meta = |s: &str| s.bytes().any(|b| matches!(b, b'*' | b'?' | b'['));
    if !has_meta(pattern) {
        return pattern == text;
    }
    if let Some(suffix) = pattern.strip_prefix('*') {
        if !has_meta(suffix) {
            return text.ends_with(suffix);
        }
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        if !has_meta(prefix) {
            return text.starts_with(prefix);
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    glob_match(&p, &t)
}

/// Padrões glob do perfil: `"*"` = tudo; `"*.sav"` = só `.sav`, etc.
///
/// Port de `_matches()`: casa com o caminho relativo completo, com o
/// caminho sem a `/` inicial, ou só com o nome do arquivo. O Python
/// usa `fnmatch.fnmatch`, que no Windows normaliza a caixa (case
/// insensitive); aqui casa-se sem normalizar a caixa — ver pendente no
/// README (normalização por SO).
pub fn matches_include(rel: &str, include: Option<&[String]>) -> bool {
    let Some(include) = include else {
        return true;
    };
    if include.is_empty() || (include.len() == 1 && include[0] == "*") {
        return true;
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let rel_no_slash = rel.strip_prefix('/').unwrap_or(rel);
    include.iter().any(|pat| {
        fnmatch_case(pat, rel) || fnmatch_case(pat, rel_no_slash) || fnmatch_case(pat, name)
    })
}

fn is_match_all(include: Option<&[String]>) -> bool {
    match include {
        None => true,
        Some(list) => list.is_empty() || (list.len() == 1 && list[0] == "*"),
    }
}

/// Devolve `{rel: FileEntry}` de todos os arquivos sob `folder`,
/// filtrados pelos padrões `include` do perfil do jogo.
///
/// Um só `stat()` por arquivo e hash em cache por (tamanho, mtime_ns)
/// — um scan sem mudanças não volta a ler nenhum arquivo. Arquivos
/// cujo nome começa com `.` são ignorados (igual ao Python).
pub fn scan_folder(folder: &Path, include: Option<&[String]>) -> HashMap<String, FileEntry> {
    let mut out: HashMap<String, FileEntry> = HashMap::new();
    if !folder.is_dir() {
        return out;
    }
    let match_all = is_match_all(include);
    let mut stack: Vec<PathBuf> = vec![folder.to_path_buf()];
    // Sem vetor intermediário de arquivos (otimização 3): cada
    // arquivo é processado na própria travessia, com um só stat.
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_dir() {
                // Desce-se também em pastas ocultas: o Python faz
                // `rglob("*")` e só salta o item cujo NOME começa
                // com `.`.
                stack.push(entry.path());
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let p = entry.path();
            let Ok(md) = entry.metadata() else {
                continue;
            };
            if !md.is_file() {
                continue;
            }
            let Ok(rel) = p.strip_prefix(folder) else {
                continue;
            };
            let rel_lossy = rel.to_string_lossy();
            let rel = if rel_lossy.contains('\\') {
                rel_lossy.replace('\\', "/")
            } else {
                rel_lossy.into_owned()
            };
            if !match_all && !matches_include(&rel, include) {
                continue;
            }
            let mtime_ns = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let mtime = mtime_ns as f64 / 1_000_000_000.0;
            let Ok(digest) = cached_sha256(&p, md.len(), mtime_ns) else {
                continue;
            };
            out.insert(rel.clone(), FileEntry::new(rel, md.len(), mtime, digest));
        }
    }
    out
}

/// Manifesto de uma pasta: lista de `FileEntry` (ordem de varredura).
pub fn manifest(folder: &Path, include: Option<&[String]>) -> Vec<FileEntry> {
    let mut entries: Vec<FileEntry> = scan_folder(folder, include).into_values().collect();
    entries.sort_unstable_by(|a, b| a.rel.cmp(&b.rel));
    entries
}

/// Timestamp local `YYYYMMDD-HHMMSS` (igual ao `datetime.now()` do Python).
pub fn timestamp_now() -> String {
    Local::now().format("%Y%m%d-%H%M%S").to_string()
}

/// Copia `src` para `backup_root/game_id/YYYYMMDD-HHMMSS/<nome>`.
/// Devolve o caminho do backup, ou `None` se o arquivo não existir.
pub fn backup_file(src: &Path, backup_root: &Path, game_id: &str) -> Option<PathBuf> {
    if !src.is_file() {
        return None;
    }
    let name = src.file_name()?;
    let dest = backup_root.join(game_id).join(timestamp_now()).join(name);
    fs::create_dir_all(dest.parent()?).ok()?;
    copy2(src, &dest).ok()?;
    Some(dest)
}

fn filetime_set(path: &Path, mtime: SystemTime) -> io::Result<()> {
    // Repõe o mtime (o `shutil.copy2` do Python preserva-o; o
    // `fs::copy` do Rust não). O atime fica o da cópia.
    // (`filetime::set_file_times` está depreciado desde o Rust 1.99;
    // o std já tem `fs::set_times`.)
    let times = std::fs::FileTimes::new()
        .set_accessed(SystemTime::now())
        .set_modified(mtime);
    std::fs::set_times(path, times)
}

/// Copia preservando o mtime (`shutil.copy2` do Python).
fn copy2(src: &Path, dest: &Path) -> io::Result<u64> {
    let n = fs::copy(src, dest)?;
    if let Ok(md) = fs::metadata(src) {
        if let Ok(mtime) = md.modified() {
            let _ = filetime_set(dest, mtime);
        }
    }
    Ok(n)
}

/// Backup de todos os arquivos de `folder` (filtrado por `include`).
/// Devolve a pasta do backup. Se já existir um backup no mesmo
/// segundo, ganha um sufixo (`-2`, `-3`…) para nunca misturar dois
/// backups.
pub fn backup_folder(
    folder: &Path,
    backup_root: &Path,
    game_id: &str,
    include: Option<&[String]>,
) -> Option<PathBuf> {
    let entries = scan_folder(folder, include);
    if entries.is_empty() {
        return None;
    }
    let stamp = timestamp_now();
    let mut dest_root = backup_root.join(game_id).join(&stamp);
    let mut n = 2;
    while dest_root.exists() {
        dest_root = backup_root.join(game_id).join(format!("{stamp}-{n}"));
        n += 1;
    }
    for rel in entries.keys() {
        let src = folder.join(rel);
        let dest = dest_root.join(rel);
        if let Some(parent) = dest.parent() {
            if fs::create_dir_all(parent).is_err() {
                continue;
            }
        }
        let _ = copy2(&src, &dest);
    }
    Some(dest_root)
}

/// Escreve via arquivo temporário + rename (não deixa arquivo a meio).
pub fn write_atomic(data: &[u8], dest: &Path) -> io::Result<()> {
    write_atomic_stream(&mut io::Cursor::new(data), dest).map(|_| ())
}

/// Como `write_atomic`, em fluxo com buffer de 64 KiB (otimização
/// 5): arquivo grande nunca mora inteiro na memória. Se a leitura
/// falhar a meio, o temporário é apagado e o destino antigo fica
/// intacto. Devolve os bytes escritos.
pub fn write_atomic_stream(reader: &mut dyn io::Read, dest: &Path) -> io::Result<u64> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_name = format!(
        "{}.tmp",
        dest.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_string())
    );
    let tmp = dest.with_file_name(tmp_name);
    let resultado = (|| -> io::Result<u64> {
        let mut file = fs::File::create(&tmp)?;
        let mut buf = [0u8; 64 * 1024];
        let mut total: u64 = 0;
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            io::Write::write_all(&mut file, &buf[..n])?;
            total += n as u64;
        }
        drop(file);
        fs::rename(&tmp, dest)?;
        Ok(total)
    })();
    if resultado.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    resultado
}

/// Copia TODOS os arquivos de `src_folder` para `dst_folder`, sem
/// olhar para o mtime — é o sync inicial com origem escolhida.
///
/// O lado de destino leva primeiro um backup com timestamp da pasta
/// inteira (se tiver arquivos), por isso o save do lado não escolhido
/// nunca se perde. Devolve os arquivos copiados (relativos). Se a
/// origem estiver vazia, não copia nada e devolve `[]`.
pub fn force_copy_folder(
    src_folder: &Path,
    dst_folder: &Path,
    backup_root: &Path,
    game_id: &str,
    include: Option<&[String]>,
    log: &crate::log::LogFn,
) -> Vec<String> {
    let entries = scan_folder(src_folder, include);
    if entries.is_empty() {
        return Vec::new();
    }
    if dir_non_empty(dst_folder) {
        if let Some(b) = backup_folder(dst_folder, backup_root, game_id, include) {
            log(&format!("  backup do lado substituído em {}", b.display()));
        }
    }
    let mut changed: Vec<String> = Vec::new();
    let mut rels: Vec<&String> = entries.keys().collect();
    rels.sort_unstable();
    for rel in rels {
        let src = src_folder.join(rel);
        let dest = dst_folder.join(rel);
        if let Some(parent) = dest.parent() {
            if fs::create_dir_all(parent).is_err() {
                continue;
            }
        }
        if copy2(&src, &dest).is_ok() {
            changed.push(rel.clone());
        }
    }
    changed
}

/// Uma ação de sync decidida por `plan_sync`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncAction {
    pub rel: String,
    /// `"pull"` (outro -> local) ou `"push"` (local -> outro).
    pub direction: String,
    pub reason: String,
}

/// Plano de sync: ações + quantos arquivos já estavam iguais.
#[derive(Debug, Clone, Default)]
pub struct SyncPlan {
    pub actions: Vec<SyncAction>,
    pub skipped_equal: usize,
}

impl SyncPlan {
    pub fn has_changes(&self) -> bool {
        !self.actions.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PreviewItem {
    pub rel: String,
    pub direction: String,
    pub local_size: Option<u64>,
    pub remote_size: Option<u64>,
    pub local_mtime: Option<f64>,
    pub remote_mtime: Option<f64>,
    pub conflict: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SyncPreview {
    pub items: Vec<PreviewItem>,
    pub equal: usize,
}

impl SyncPreview {
    pub fn conflicts(&self) -> Vec<&PreviewItem> {
        self.items.iter().filter(|i| i.conflict).collect()
    }
    pub fn has_conflicts(&self) -> bool {
        self.items.iter().any(|i| i.conflict)
    }
}

/// Previa sem gravar nada. Conflito e o mesmo arquivo diferente nos
/// dois lados, com os dois mtimes depois do ultimo sync conhecido.
/// Sem ultimo sync nao se inventa conflito: vale o plano normal e o
/// sync inicial continua a mandar na primeira escolha.
pub fn preview_sync(
    local: &HashMap<String, FileEntry>,
    remote: &HashMap<String, FileEntry>,
    last_sync_epoch: Option<f64>,
) -> SyncPreview {
    let plan = plan_sync(local, remote);
    let items = plan
        .actions
        .iter()
        .map(|action| {
            let a = local.get(&action.rel);
            let b = remote.get(&action.rel);
            let conflict = match (a, b, last_sync_epoch) {
                (Some(a), Some(b), Some(last)) => {
                    a.sha256 != b.sha256 && a.mtime > last && b.mtime > last
                }
                _ => false,
            };
            PreviewItem {
                rel: action.rel.clone(),
                direction: action.direction.clone(),
                local_size: a.map(|e| e.size),
                remote_size: b.map(|e| e.size),
                local_mtime: a.map(|e| e.mtime),
                remote_mtime: b.map(|e| e.mtime),
                conflict,
            }
        })
        .collect();
    SyncPreview {
        items,
        equal: plan.skipped_equal,
    }
}

/// Compara manifesto local com remoto e decide o que copiar.
/// newest-wins por mtime; hash igual = nada a fazer.
pub fn plan_sync(
    local: &HashMap<String, FileEntry>,
    remote: &HashMap<String, FileEntry>,
) -> SyncPlan {
    let mut plan = SyncPlan::default();
    let mut rels: Vec<&String> = local.keys().chain(remote.keys()).collect();
    rels.sort_unstable();
    rels.dedup();
    for rel in rels {
        let a = local.get(rel);
        let b = remote.get(rel);
        match (a, b) {
            (Some(a), Some(b)) => {
                if a.sha256 == b.sha256 {
                    plan.skipped_equal += 1;
                    continue;
                }
                if a.mtime == b.mtime {
                    // mtime exatamente igual mas conteúdo diferente: não
                    // dá para saber qual é o mais recente. Aplica o
                    // remoto e o backup protege o arquivo local (ver
                    // `apply_plan_local`).
                    plan.actions.push(SyncAction {
                        rel: rel.clone(),
                        direction: "pull".to_string(),
                        reason: "conteúdo diferente, mtime exatamente igual — remoto aplicado, local preservado em backup".to_string(),
                    });
                } else if a.mtime > b.mtime {
                    plan.actions.push(SyncAction {
                        rel: rel.clone(),
                        direction: "push".to_string(),
                        reason: format!("local mais recente ({:.0} > {:.0})", a.mtime, b.mtime),
                    });
                } else {
                    plan.actions.push(SyncAction {
                        rel: rel.clone(),
                        direction: "pull".to_string(),
                        reason: format!("remoto mais recente ({:.0} > {:.0})", b.mtime, a.mtime),
                    });
                }
            }
            (Some(_), None) => plan.actions.push(SyncAction {
                rel: rel.clone(),
                direction: "push".to_string(),
                reason: "só existe no local".to_string(),
            }),
            (None, Some(_)) => plan.actions.push(SyncAction {
                rel: rel.clone(),
                direction: "pull".to_string(),
                reason: "só existe no remoto".to_string(),
            }),
            (None, None) => {}
        }
    }
    plan
}

/// Entrada de manifesto com hash opcional — o caso do Android.
///
/// No Android o hash lê o arquivo via Shizuku, o que é caro; por isso
/// o manifesto local chega sem hash (`sha256: None`) e só se calcula
/// quando o tamanho/mtime diferem (a otimização 1.0.1 do
/// `SyncEngine` Kotlin: mesmo tamanho E mesmo mtime = nada a fazer,
/// sem ler o arquivo). O manifesto remoto (servidor) traz sempre o
/// hash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaybeHashedEntry {
    pub rel: String,
    pub size: u64,
    pub mtime: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

/// Plano "preguiçoso": como o `SyncPlan`, mais a lista de arquivos
/// cujo hash local ainda falta para decidir.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LazyPlan {
    pub actions: Vec<SyncAction>,
    /// `rel`s com tamanho/mtime diferentes e hash local em falta (e
    /// hash remoto presente): o chamador calcula o hash local e volta
    /// a chamar `plan_sync_lazy` com ele preenchido. Sem hash remoto
    /// também não há o que comparar — aí decide-se pelo mtime.
    pub need_hash: Vec<String>,
    pub skipped_equal: usize,
}

impl LazyPlan {
    pub fn has_changes(&self) -> bool {
        !self.actions.is_empty() || !self.need_hash.is_empty()
    }
}

/// Como `plan_sync`, mas sem exigir o hash dos dois lados.
///
/// Regras (as mesmas do `SyncEngine.sync` do Kotlin):
/// - mesmo tamanho E mesmo mtime: igual, sem ler o arquivo;
/// - hashes presentes e iguais: igual;
/// - hash local em falta (e remoto presente) com tamanho/mtime
///   diferentes: vai para `need_hash` — o chamador calcula-o e
///   repete a chamada;
/// - no resto, vence o mais recente por mtime (mtime igual com
///   conteúdo diferente: aplica-se o remoto; o backup protege o
///   local, como em `plan_sync`);
/// - só existe de um lado: copia-se para o outro.
///   Os dois manifestos já vêm filtrados — ou passam-se os padrões
///   `include` do perfil e a filtragem é feita aqui.
pub fn plan_sync_lazy(
    local: &HashMap<String, MaybeHashedEntry>,
    remote: &HashMap<String, MaybeHashedEntry>,
    include: Option<&[String]>,
) -> LazyPlan {
    let mut plan = LazyPlan::default();
    let mut rels: Vec<&String> = local
        .keys()
        .chain(remote.keys())
        .filter(|rel| matches_include(rel, include))
        .collect();
    rels.sort_unstable();
    rels.dedup();
    for rel in rels {
        let a = local.get(rel);
        let b = remote.get(rel);
        match (a, b) {
            (Some(a), Some(b)) => {
                // Hashes conhecidos dos dois lados decidem primeiro:
                // se forem iguais, o conteúdo é igual; se diferirem,
                // o conteúdo difere mesmo com tamanho e mtime iguais
                // (nesse caso cai na decisão por mtime abaixo, como o
                // `plan_sync` — remoto aplicado, local em backup).
                if let (Some(ah), Some(bh)) = (&a.sha256, &b.sha256) {
                    if ah == bh {
                        plan.skipped_equal += 1;
                        continue;
                    }
                } else {
                    // Otimização 1.0.1 do Android: mesmo tamanho E mesmo
                    // mtime — não vale a pena ler o arquivo nem calcular
                    // o SHA-256. Só vale quando não se sabe que o
                    // conteúdo difere (ver o ramo acima).
                    if a.size == b.size && a.mtime == b.mtime {
                        plan.skipped_equal += 1;
                        continue;
                    }
                    if a.sha256.is_none() && b.sha256.is_some() {
                        plan.need_hash.push(rel.clone());
                        continue;
                    }
                }
                if a.mtime == b.mtime {
                    plan.actions.push(SyncAction {
                        rel: rel.clone(),
                        direction: "pull".to_string(),
                        reason: "conteúdo diferente, mtime exatamente igual — remoto aplicado, local preservado em backup".to_string(),
                    });
                } else if a.mtime > b.mtime {
                    plan.actions.push(SyncAction {
                        rel: rel.clone(),
                        direction: "push".to_string(),
                        reason: format!("local mais recente ({:.0} > {:.0})", a.mtime, b.mtime),
                    });
                } else {
                    plan.actions.push(SyncAction {
                        rel: rel.clone(),
                        direction: "pull".to_string(),
                        reason: format!("remoto mais recente ({:.0} > {:.0})", b.mtime, a.mtime),
                    });
                }
            }
            (Some(_), None) => plan.actions.push(SyncAction {
                rel: rel.clone(),
                direction: "push".to_string(),
                reason: "só existe no local".to_string(),
            }),
            (None, Some(_)) => plan.actions.push(SyncAction {
                rel: rel.clone(),
                direction: "pull".to_string(),
                reason: "só existe no remoto".to_string(),
            }),
            (None, None) => {}
        }
    }
    plan
}

/// Aplica um plano copiando entre duas pastas locais.
///
/// Usado no Windows entre a pasta do jogo e o store do servidor.
/// Antes de sobrescrever um arquivo local, faz backup dele (um backup
/// da pasta inteira por sync basta — timestamp único). Devolve a lista
/// de arquivos alterados (`"push rel (motivo)"` / `"pull rel (motivo)"`).
pub fn apply_plan_local(
    plan: &SyncPlan,
    local_folder: &Path,
    remote_folder: &Path,
    backup_root: &Path,
    game_id: &str,
    log: &crate::log::LogFn,
    include: Option<&[String]>,
) -> Vec<String> {
    let mut changed: Vec<String> = Vec::new();
    let mut backed_up = false;
    for action in &plan.actions {
        let (src, dest) = if action.direction == "pull" {
            (
                remote_folder.join(&action.rel),
                local_folder.join(&action.rel),
            )
        } else {
            (
                local_folder.join(&action.rel),
                remote_folder.join(&action.rel),
            )
        };
        if !src.is_file() {
            continue;
        }
        if dest.is_file() {
            if let Ok(md) = fs::metadata(&dest) {
                if md.len() > 0 && !backed_up {
                    // Um backup da pasta inteira por sync basta.
                    let folder_to_back_up = if action.direction == "pull" {
                        local_folder
                    } else {
                        remote_folder
                    };
                    if let Some(b) = backup_folder(folder_to_back_up, backup_root, game_id, include)
                    {
                        log(&format!("  backup em {}", b.display()));
                    }
                    backed_up = true;
                }
            }
        }
        if let Some(parent) = dest.parent() {
            if fs::create_dir_all(parent).is_err() {
                continue;
            }
        }
        if copy2(&src, &dest).is_err() {
            continue;
        }
        changed.push(format!(
            "{} {} ({})",
            action.direction, action.rel, action.reason
        ));
        log(&format!(
            "  {} {} — {}",
            action.direction, action.rel, action.reason
        ));
    }
    changed
}

/// Mantém só os `keep` backups mais recentes de um jogo.
pub fn prune_backups(backup_root: &Path, game_id: &str, keep: usize) {
    let root = backup_root.join(game_id);
    let Ok(entries) = fs::read_dir(&root) else {
        return;
    };
    let mut stamps: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    stamps.sort();
    if stamps.len() <= keep {
        return;
    }
    for old in &stamps[..stamps.len() - keep] {
        let _ = fs::remove_dir_all(old);
    }
}

/// Um backup listado para a UI.
#[derive(Debug, Clone)]
pub struct BackupInfo {
    pub stamp: String,
    pub path: PathBuf,
    pub files: usize,
    pub size: u64,
    /// Data do backup (do nome da pasta), ou `None` se o nome não for
    /// um timestamp.
    pub date: Option<chrono::NaiveDateTime>,
}

/// Backups de um jogo, do mais recente ao mais antigo.
///
/// Cada item: stamp, path, nº de arquivos, tamanho, data — pronto para
/// a UI (lista de backups com restaurar).
pub fn list_backups(backup_root: &Path, game_id: &str) -> Vec<BackupInfo> {
    let root = backup_root.join(game_id);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs.reverse();
    let mut out = Vec::new();
    for d in dirs {
        let stamp = d
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut files = 0usize;
        let mut size = 0u64;
        let mut stack = vec![d.clone()];
        while let Some(dir) = stack.pop() {
            if let Ok(rd) = fs::read_dir(&dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if let Ok(md) = fs::metadata(&p) {
                        files += 1;
                        size += md.len();
                    }
                }
            }
        }
        // O nome pode ter sufixo `-2`, `-3` (ver `backup_folder`).
        let base = strip_backup_suffix(&stamp);
        let date = chrono::NaiveDateTime::parse_from_str(base, "%Y%m%d-%H%M%S").ok();
        out.push(BackupInfo {
            stamp,
            path: d,
            files,
            size,
            date,
        });
    }
    out
}

/// Tira o sufixo `-N` de um nome de backup (`"20261209-101500-2"` ->
/// `"20261209-101500"`). Port do `re.sub(r"^(\d{8}-\d{6})-\d+$", ...)`
/// do Python.
fn strip_backup_suffix(stamp: &str) -> &str {
    let bytes = stamp.as_bytes();
    if bytes.len() > 16 && bytes[8] == b'-' {
        if let Some(pos) = stamp.rfind('-') {
            let suffix = &stamp[pos + 1..];
            if !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()) && pos == 15 {
                return &stamp[..pos];
            }
        }
    }
    stamp
}

/// Restaura um backup para a pasta do save.
///
/// Antes de sobrescrever, faz backup do save atual (o restore nunca
/// destrói nada sem deixar uma cópia). Devolve os arquivos restaurados.
pub fn restore_backup(
    backup_dir: &Path,
    dest_folder: &Path,
    backup_root: &Path,
    game_id: &str,
    include: Option<&[String]>,
) -> io::Result<Vec<String>> {
    if !backup_dir.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("backup não encontrado: {}", backup_dir.display()),
        ));
    }
    if dir_non_empty(dest_folder) {
        let _ = backup_folder(dest_folder, backup_root, game_id, include);
    }
    let mut restored: Vec<String> = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();
    let mut stack = vec![backup_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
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
    files.sort();
    for src in files {
        let Ok(rel) = src.strip_prefix(backup_dir) else {
            continue;
        };
        let rel_posix = rel.to_string_lossy().replace('\\', "/");
        if let Some(include) = include {
            if !matches_include(&rel_posix, Some(include)) {
                continue;
            }
        }
        let dst = dest_folder.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        copy2(&src, &dst)?;
        restored.push(rel_posix);
    }
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_file(path: &Path, content: &[u8]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let mut f = fs::File::create(path).unwrap();
        f.write_all(content).unwrap();
    }

    #[test]
    fn sha256_conhecido() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.txt");
        write_file(&p, b"hello");
        assert_eq!(
            sha256_of(&p).unwrap(),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn scan_ignora_ocultos_e_usa_include() {
        let dir = tempfile::tempdir().unwrap();
        write_file(&dir.path().join("a.sav"), b"1");
        write_file(&dir.path().join(".oculto"), b"x");
        write_file(&dir.path().join("sub/b.txt"), b"2");
        // Como o Python (`rglob`): um arquivo DENTRO de uma pasta
        // oculta entra — só o item com nome a começar por `.` é saltado.
        write_file(&dir.path().join(".pasta/dentro.sav"), b"3");
        let all = scan_folder(dir.path(), None);
        assert_eq!(all.len(), 3);
        assert!(!all.contains_key(".oculto"));
        assert!(all.contains_key(".pasta/dentro.sav"));
        let only_sav = scan_folder(dir.path(), Some(&["*.sav".to_string()]));
        assert_eq!(only_sav.len(), 2);
        assert!(only_sav.contains_key("a.sav"));
    }

    #[test]
    fn plan_sync_newest_wins_e_hash_igual() {
        let mk = |rel: &str, mtime: f64, sha: &str| {
            FileEntry::new(rel.to_string(), 1, mtime, sha.to_string())
        };
        let mut local = HashMap::new();
        let mut remote = HashMap::new();
        local.insert("a".into(), mk("a", 100.0, "aaaa"));
        remote.insert("a".into(), mk("a", 100.0, "aaaa")); // igual
        local.insert("b".into(), mk("b", 200.0, "bbbb"));
        remote.insert("b".into(), mk("b", 100.0, "cccc")); // local mais recente
        local.insert("c".into(), mk("c", 100.0, "dddd"));
        remote.insert("c".into(), mk("c", 100.0, "eeee")); // mtime igual, conteúdo dif.
        local.insert("d".into(), mk("d", 100.0, "ffff")); // só local
        remote.insert("e".into(), mk("e", 100.0, "gggg")); // só remoto
        let plan = plan_sync(&local, &remote);
        assert_eq!(plan.skipped_equal, 1);
        assert_eq!(plan.actions.len(), 4);
        let by_rel: HashMap<&str, &str> = plan
            .actions
            .iter()
            .map(|a| (a.rel.as_str(), a.direction.as_str()))
            .collect();
        assert_eq!(by_rel["b"], "push");
        assert_eq!(by_rel["c"], "pull");
        assert_eq!(by_rel["d"], "push");
        assert_eq!(by_rel["e"], "pull");
    }

    #[test]
    fn backup_folder_e_restore() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("save");
        write_file(&src.join("a.sav"), b"v1");
        let backups = dir.path().join("backups");
        let b = backup_folder(&src, &backups, "jogo", None).unwrap();
        assert!(b.join("a.sav").is_file());
        write_file(&src.join("a.sav"), b"v2");
        let restored = restore_backup(&b, &src, &backups, "jogo", None).unwrap();
        assert_eq!(restored, vec!["a.sav".to_string()]);
        assert_eq!(fs::read(src.join("a.sav")).unwrap(), b"v1");
        // O restore fez backup do estado v2 antes de restaurar.
        assert_eq!(list_backups(&backups, "jogo").len(), 2);
    }

    #[test]
    fn write_atomic_stream_grande_e_interrompido() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("save.bin");
        // 32 MiB em fluxo, ida e volta com checksum.
        let dados = vec![7u8; 32 * 1024 * 1024];
        let n = write_atomic_stream(&mut io::Cursor::new(&dados), &dest).unwrap();
        assert_eq!(n, dados.len() as u64);
        assert_eq!(sha256_of(&dest).unwrap(), {
            let mut h = Sha256::new();
            h.update(&dados);
            format!("{:x}", h.finalize())
        });
        // Leitura que falha a meio não substitui o arquivo bom.
        struct FalhaApos(usize);
        impl io::Read for FalhaApos {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if self.0 == 0 {
                    return Err(io::Error::other("cortado"));
                }
                let n = self.0.min(buf.len());
                buf[..n].fill(9);
                self.0 -= n;
                Ok(n)
            }
        }
        assert!(write_atomic_stream(&mut FalhaApos(1000), &dest).is_err());
        assert_eq!(fs::metadata(&dest).unwrap().len(), dados.len() as u64);
        assert!(!dir.path().join("save.bin.tmp").exists());
    }

    #[test]
    fn write_atomic_nao_deixa_a_meio() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("sub").join("f.bin");
        write_atomic(b"abc", &dest).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"abc");
        assert!(!dir.path().join("sub").join("f.bin.tmp").exists());
    }

    #[test]
    fn fnmatch_basico() {
        assert!(fnmatch_case("*", "a/b/c.sav"));
        assert!(fnmatch_case("*.sav", "sub/x.sav"));
        assert!(!fnmatch_case("*.sav", "sub/x.txt"));
        assert!(fnmatch_case("profile*.jkr", "profile1.jkr"));
        assert!(fnmatch_case("a?c", "abc"));
        assert!(!fnmatch_case("a?c", "ac"));
    }

    #[test]
    fn plan_sync_lazy_sem_hash() {
        // Manifesto do Android: local sem hash, remoto com hash.
        let mk = |rel: &str, size: u64, mtime: f64, sha: Option<&str>| MaybeHashedEntry {
            rel: rel.to_string(),
            size,
            mtime,
            sha256: sha.map(|s| s.to_string()),
        };
        let mut local = HashMap::new();
        let mut remote = HashMap::new();
        // a: mesmo tamanho e mtime — igual sem hash.
        local.insert("a".into(), mk("a", 10, 100.0, None));
        remote.insert("a".into(), mk("a", 10, 100.0, Some("aaaa")));
        // b: mtime diferente, hash local em falta — precisa do hash.
        local.insert("b".into(), mk("b", 10, 200.0, None));
        remote.insert("b".into(), mk("b", 10, 100.0, Some("bbbb")));
        // c: mtime diferente, hash local presente e igual — igual.
        local.insert("c".into(), mk("c", 10, 200.0, Some("cccc")));
        remote.insert("c".into(), mk("c", 10, 100.0, Some("cccc")));
        // d: hashes diferentes, local mais recente — push.
        local.insert("d".into(), mk("d", 10, 200.0, Some("dddd")));
        remote.insert("d".into(), mk("d", 10, 100.0, Some("eeee")));
        // e: hashes diferentes, remoto mais recente — pull.
        local.insert("e".into(), mk("e", 10, 100.0, Some("ffff")));
        remote.insert("e".into(), mk("e", 10, 200.0, Some("gggg")));
        // f: só local; g: só remoto.
        local.insert("f".into(), mk("f", 10, 100.0, None));
        remote.insert("g".into(), mk("g", 10, 100.0, Some("hhhh")));
        let plan = plan_sync_lazy(&local, &remote, None);
        assert_eq!(plan.skipped_equal, 2); // a e c
        assert_eq!(plan.need_hash, vec!["b".to_string()]);
        let by_rel: HashMap<&str, &str> = plan
            .actions
            .iter()
            .map(|a| (a.rel.as_str(), a.direction.as_str()))
            .collect();
        assert_eq!(plan.actions.len(), 4);
        assert_eq!(by_rel["d"], "push");
        assert_eq!(by_rel["e"], "pull");
        assert_eq!(by_rel["f"], "push");
        assert_eq!(by_rel["g"], "pull");
        // Segunda chamada com o hash de b preenchido: b decide-se.
        local.insert("b".into(), mk("b", 10, 200.0, Some("bbbb")));
        let plan2 = plan_sync_lazy(&local, &remote, None);
        assert!(plan2.need_hash.is_empty());
        assert_eq!(plan2.skipped_equal, 3); // a, b e c
    }

    #[test]
    fn plan_sync_lazy_include_e_mtime_igual() {
        let mk = |rel: &str, mtime: f64, sha: Option<&str>| MaybeHashedEntry {
            rel: rel.to_string(),
            size: 10,
            mtime,
            sha256: sha.map(|s| s.to_string()),
        };
        let mut local = HashMap::new();
        let mut remote = HashMap::new();
        // a.sav: mtime igual, conteúdo diferente — pull (remoto aplica).
        local.insert("a.sav".into(), mk("a.sav", 100.0, Some("aaaa")));
        remote.insert("a.sav".into(), mk("a.sav", 100.0, Some("bbbb")));
        // b.txt: fora do include — ignorado.
        local.insert("b.txt".into(), mk("b.txt", 200.0, None));
        remote.insert("b.txt".into(), mk("b.txt", 100.0, Some("cccc")));
        // c.sav: sem hash em nenhum dos lados, mtime diferente —
        // decide-se pelo mtime (não há hash para comparar).
        local.insert("c.sav".into(), mk("c.sav", 200.0, None));
        remote.insert("c.sav".into(), mk("c.sav", 100.0, None));
        let include = ["*.sav".to_string()];
        let plan = plan_sync_lazy(&local, &remote, Some(&include));
        assert!(plan.need_hash.is_empty());
        assert_eq!(plan.actions.len(), 2);
        let by_rel: HashMap<&str, &str> = plan
            .actions
            .iter()
            .map(|a| (a.rel.as_str(), a.direction.as_str()))
            .collect();
        assert_eq!(by_rel["a.sav"], "pull");
        assert_eq!(by_rel["c.sav"], "push");
    }
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    fn entry(rel: &str, mtime: f64, hash: &str) -> FileEntry {
        FileEntry::new(rel.into(), 10, mtime, hash.into())
    }
    #[test]
    fn previa_marca_conflito_so_quando_os_dois_mudaram() {
        let local = HashMap::from([("save.dat".into(), entry("save.dat", 200.0, "a"))]);
        let remote = HashMap::from([("save.dat".into(), entry("save.dat", 210.0, "b"))]);
        assert!(preview_sync(&local, &remote, Some(100.0)).has_conflicts());
        assert!(!preview_sync(&local, &remote, Some(205.0)).has_conflicts());
        assert!(!preview_sync(&local, &remote, None).has_conflicts());
    }
}

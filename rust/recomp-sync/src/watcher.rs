//! Watcher do jogo no PC — port de `watcher.py` da versão antiga em Python.
//!
//! Regra de ouro (correção do Harley, 2026-12-05): NUNCA sincronizar
//! enquanto o jogo estiver aberto/rodando. Por isso este watcher:
//! - parado -> rodando = jogo ABRIU: NÃO faz nada (só registra).
//! - rodando -> parado = jogo FECHOU: copia pasta do jogo -> store
//!   (se a pasta do jogo for mais recente). Antes, espera 2 s: o jogo
//!   pode ainda estar escrevendo o save.
//! - Em ambos os casos, backup antes de sobrescrever (sync_core).
//!
//! A sincronização no outro sentido (store -> pasta do jogo, com o
//! save que veio do celular) é feita pelo reconciler, em segundo plano
//! e SÓ com o jogo fechado — ver `reconciler.rs`. O watcher nunca
//! copia nada enquanto o jogo está rodando.
//!
//! Deteção de processo: o Python prefere `psutil` e cai para
//! `tasklist` no Windows (sempre com `CREATE_NO_WINDOW`, para não
//! piscar uma janela de cmd a cada poll — bug relatado pelo Harley).
//! Em Rust não há `psutil`: no Windows usa-se o snapshot Toolhelp32
//! (otimização 1 da 3.0, sem nascer processo a cada poll), com o
//! `tasklist` como reserva se o snapshot falhar; `/proc` no Linux e
//! `pgrep` no macOS. A comparação continua por nome exato sem caixa.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;
use std::time::Instant;

use crate::initial;
use crate::log::LogFn;
use crate::sync_core;

pub type LastSyncFn = Arc<dyn Fn() -> Option<f64> + Send + Sync>;

/// `true` se algum dos processos `names` estiver a correr.
///
/// A comparação é por nome exato em minúsculas (o Python compara o
/// nome do processo com o conjunto `wanted`; no fallback `tasklist`
/// ele procura a substring na saída — aqui usa-se o nome exato, que é
/// o comportamento do `psutil` e evita falsos positivos como
/// `wwhd.exe` casar com `wwhd.exe.bak`).
pub fn is_process_running(names: &[String]) -> bool {
    let wanted: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    is_process_running_lower(&wanted)
}

/// Como `is_process_running`, com os nomes já em minúsculas. O
/// watcher guarda essa lista pronta e não a refaz a cada poll.
fn is_process_running_lower(wanted: &[String]) -> bool {
    if wanted.is_empty() {
        return false;
    }
    // Uma enumeracao partilhada por todos os watchers dentro da
    // mesma janela de poll. O prazo curto mantem a deteccao de
    // fechar dentro do poll de 2 s de cada jogo.
    type ProcessCache = Mutex<Option<(Instant, Arc<HashSet<String>>)>>;
    static CACHE: OnceLock<ProcessCache> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let names = {
        let mut guard = cache.lock().unwrap();
        if let Some((at, names)) = guard.as_ref() {
            if at.elapsed() < Duration::from_millis(1500) {
                Arc::clone(names)
            } else {
                let fresh = Arc::new(process_names_snapshot());
                *guard = Some((Instant::now(), Arc::clone(&fresh)));
                fresh
            }
        } else {
            let fresh = Arc::new(process_names_snapshot());
            *guard = Some((Instant::now(), Arc::clone(&fresh)));
            fresh
        }
    };
    wanted.iter().any(|w| names.contains(w))
}

fn process_names_snapshot() -> HashSet<String> {
    #[cfg(windows)]
    {
        process_names_toolhelp().unwrap_or_else(process_names_tasklist)
    }
    #[cfg(target_os = "linux")]
    {
        process_names_proc()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        process_names_ps()
    }
}

/// Nome de processo casa com algum dos procurados (já em
/// minúsculas)? Comparação exata sem caixa: ASCII compara direto,
/// fora do ASCII baixa os dois lados.
#[cfg(test)]
fn process_name_matches(wanted: &[String], candidate: &str) -> bool {
    wanted.iter().any(|w| {
        if w.is_ascii() && candidate.is_ascii() {
            w.eq_ignore_ascii_case(candidate)
        } else {
            w == &candidate.to_lowercase()
        }
    })
}

/// Deteção por snapshot Toolhelp32, sem nascer processo nenhum.
/// `None` se o snapshot falhar, para quem chama cair no tasklist.
/// O nome no snapshot é o do executável, truncado em 260
/// caracteres pelo próprio Windows, igual ao que o tasklist mostra.
#[cfg(windows)]
fn process_names_toolhelp() -> Option<HashSet<String>> {
    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> isize;
        fn Process32FirstW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE_VALUE: isize = -1;
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot == 0 {
            return None;
        }
        let mut entry = ProcessEntry32W {
            dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };
        let mut names = HashSet::new();
        let mut ok = Process32FirstW(snapshot, &mut entry);
        if ok == 0 {
            CloseHandle(snapshot);
            return None;
        }
        while ok != 0 {
            let len = entry
                .sz_exe_file
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(entry.sz_exe_file.len());
            let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
            names.insert(name.to_lowercase());
            ok = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        Some(names)
    }
}

#[cfg(windows)]
fn process_names_tasklist() -> HashSet<String> {
    use std::os::windows::process::CommandExt;
    // 0x08000000 = CREATE_NO_WINDOW: sem isto o Windows pisca uma
    // janela de cmd a cada poll (2 s).
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(out) = out else {
        return HashSet::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    // O CSV do tasklist traz o nome do processo entre aspas no início
    // de cada linha: `"wwhd.exe","1234",...`. Comparar sem baixar a
    // saída inteira para minúsculas a cada poll: nomes só com ASCII
    // comparam sem caixa direto, e qualquer nome com caractere fora
    // do ASCII cai na comparação antiga, com minúsculas dos dois
    // lados (`wanted` já vem em minúsculas).
    text.lines()
        .filter_map(|line| line.split(',').next())
        .map(|name| name.trim_matches('"').to_lowercase())
        .collect()
}

#[cfg(target_os = "linux")]
fn process_names_proc() -> HashSet<String> {
    let mut names = HashSet::new();
    let Ok(rd) = std::fs::read_dir("/proc") else {
        return names;
    };
    for entry in rd.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        // `comm` tem o nome curto do processo; `cmdline` tem a linha
        // completa (o Python lê o `cmdline`).
        if let Ok(cmdline) = std::fs::read(format!("/proc/{name}/cmdline")) {
            let cmd = String::from_utf8_lossy(&cmdline)
                .replace('\0', " ")
                .to_lowercase();
            for part in cmd.split_whitespace() {
                names.insert(part.rsplit('/').next().unwrap_or(part).to_string());
                names.insert(part.rsplit('\\').next().unwrap_or(part).to_string());
            }
        }
    }
    names
}

#[cfg(not(any(windows, target_os = "linux")))]
fn process_names_ps() -> HashSet<String> {
    let Ok(out) = std::process::Command::new("ps")
        .args(["-axo", "comm="])
        .output()
    else {
        return HashSet::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| {
            line.trim()
                .rsplit('/')
                .next()
                .unwrap_or(line.trim())
                .to_lowercase()
        })
        .collect()
}

/// Eventos do watcher (o `on_event(game_id, event, detail)` do Python):
/// `"game_opened"` | `"game_closed"` | `"synced"` | `"sync_error"` |
/// `"awaiting_initial"` | `"initial_done"`.
pub type WatcherEventFn = Arc<dyn Fn(&str, &str, serde_json::Value) + Send + Sync>;

/// Estado do sync inicial, como o `initial_mode()` do Python:
/// devolve `(estado, origem)` — ver `initial::status`.
pub type InitialModeFn = Arc<dyn Fn() -> (String, Option<String>) + Send + Sync>;

/// Vigia de um jogo: poll de 2 s ao estado do processo, sync ao fechar.
pub struct GameWatcher {
    pub game_id: String,
    pub game_folder: PathBuf,
    pub store_dir: PathBuf,
    pub backup_root: PathBuf,
    pub process_names: Vec<String>,
    process_names_lower: Vec<String>,
    pub poll_s: Duration,
    pub include: Option<Vec<String>>,
    pub log: LogFn,
    pub on_event: WatcherEventFn,
    pub initial_mode: InitialModeFn,
    stop: Arc<(Mutex<bool>, Condvar)>,
    running: Arc<Mutex<bool>>,
    last_sync_epoch: Mutex<Option<LastSyncFn>>,
}

impl GameWatcher {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        game_id: String,
        game_folder: PathBuf,
        store_dir: PathBuf,
        backup_root: PathBuf,
        process_names: Vec<String>,
        poll_s: Duration,
        include: Option<Vec<String>>,
        log: LogFn,
        on_event: WatcherEventFn,
        initial_mode: InitialModeFn,
    ) -> Arc<Self> {
        let process_names_lower: Vec<String> =
            process_names.iter().map(|n| n.to_lowercase()).collect();
        Arc::new(GameWatcher {
            game_id,
            game_folder,
            store_dir,
            backup_root,
            process_names,
            process_names_lower,
            poll_s,
            include,
            log,
            on_event,
            initial_mode,
            stop: Arc::new((Mutex::new(false), Condvar::new())),
            running: Arc::new(Mutex::new(false)),
            last_sync_epoch: Mutex::new(None),
        })
    }

    pub fn set_last_sync_epoch(&self, f: Arc<dyn Fn() -> Option<f64> + Send + Sync>) {
        *self.last_sync_epoch.lock().unwrap() = Some(f);
    }

    /// Estado atual conhecido (atualizado a cada poll).
    pub fn game_is_running(&self) -> bool {
        *self.running.lock().unwrap()
    }

    pub fn sync_game_to_store(&self, why: &str) {
        self.sync(&self.game_folder, &self.store_dir, why, "jogo -> store");
    }

    pub fn sync_store_to_game(&self, why: &str) {
        self.sync(&self.store_dir, &self.game_folder, why, "store -> jogo");
    }

    fn sync(&self, src: &Path, dst: &Path, why: &str, label: &str) {
        let last = self
            .last_sync_epoch
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|f| f());
        let preview = sync_core::preview_sync(
            &sync_core::scan_folder(&self.game_folder, self.include.as_deref()),
            &sync_core::scan_folder(&self.store_dir, self.include.as_deref()),
            last,
        );
        if preview.has_conflicts() {
            (self.log)("[sync] CONFLITO: PC e celular mudaram desde o ultimo sync. Nada foi sobrescrito; escolha o lado na previa.");
            (self.on_event)(&self.game_id, "conflict", serde_json::json!({}));
            return;
        }
        (self.log)(&format!("[sync] {label} ({why})"));
        // `plan_sync(local=dst, remote=src)`: "pull" = src -> dst.
        let plan = sync_core::plan_sync(
            &sync_core::scan_folder(dst, self.include.as_deref()),
            &sync_core::scan_folder(src, self.include.as_deref()),
        );
        let pulls = plan
            .actions
            .iter()
            .filter(|a| a.direction == "pull")
            .count();
        let pushes = plan
            .actions
            .iter()
            .filter(|a| a.direction == "push")
            .count();
        let changed = sync_core::apply_plan_local(
            &plan,
            dst,
            src,
            &self.backup_root,
            &self.game_id,
            &self.log,
            self.include.as_deref(),
        );
        if changed.is_empty() {
            (self.log)("[sync] nada a fazer (saves iguais)");
        }
        sync_core::prune_backups(&self.backup_root, &self.game_id, sync_core::KEEP_BACKUPS);
        // Qual lado tinha o save mais recente (para a UI mostrar).
        let direction = if plan.actions.is_empty() {
            "iguais"
        } else if pulls > 0 && pushes == 0 {
            if src == self.game_folder {
                "PC"
            } else {
                "Celular"
            }
        } else if pushes > 0 && pulls == 0 {
            if src == self.game_folder {
                "Celular"
            } else {
                "PC"
            }
        } else {
            "ambos"
        };
        (self.on_event)(
            &self.game_id,
            "synced",
            serde_json::json!({"direction": direction, "changed": changed.len(), "why": why}),
        );
    }

    /// Uma iteração. Devolve `"started"` / `"stopped"` / `"awaiting"` / `None`.
    pub fn poll_once(&self) -> Option<String> {
        let now = is_process_running_lower(&self.process_names_lower);
        let mut running = self.running.lock().unwrap();
        if now && !*running {
            *running = true;
            drop(running);
            // Ao ABRIR não se sincroniza nada. O save certo já tem de
            // estar na pasta (veio no fecho anterior ou na descoberta
            // na rede, via reconciler).
            (self.log)("[watcher] jogo ABRIU — sem sync (só sincroniza ao fechar)");
            (self.on_event)(&self.game_id, "game_opened", serde_json::json!({}));
            return Some("started".to_string());
        }
        if !now && *running {
            *running = false;
            drop(running);
            (self.log)("[watcher] jogo FECHOU — a enviar save");
            (self.on_event)(&self.game_id, "game_closed", serde_json::json!({}));
            // Pequena espera: o jogo pode ainda estar a escrever o save.
            std::thread::sleep(Duration::from_secs(2));
            // Sync inicial: sem escolha, não se sincroniza nada. Se a
            // origem escolhida for o celular, o PC também não empurra
            // o seu save para o store. Se a origem for o PC, o fecho
            // executa o sync inicial forçado (PC -> store, com backup).
            let (state, source) = (self.initial_mode)();
            if state == initial::STATE_PENDING {
                (self.log)("[watcher] sync inicial por escolher — sem sync");
                (self.on_event)(&self.game_id, "awaiting_initial", serde_json::json!({}));
                return Some("awaiting".to_string());
            }
            if state == initial::STATE_AWAITING
                && source.as_deref() == Some(initial::SOURCE_ANDROID)
            {
                (self.log)("[watcher] sync inicial à espera do celular — sem sync");
                (self.on_event)(&self.game_id, "awaiting_initial", serde_json::json!({}));
                return Some("awaiting".to_string());
            }
            if state == initial::STATE_AWAITING && source.as_deref() == Some(initial::SOURCE_PC) {
                self.sync_initial_pc();
                return Some("stopped".to_string());
            }
            self.sync_game_to_store("jogo fechou");
            return Some("stopped".to_string());
        }
        None
    }

    /// Sync inicial forçado com origem no PC: PC -> store, com backup
    /// do store primeiro. Depois marca o sync inicial como feito (o
    /// marcador é atualizado por quem gere o estado — ver `service.rs`;
    /// aqui emite-se o evento, como o Python).
    fn sync_initial_pc(&self) {
        (self.log)("[sync] sync inicial (origem: PC) — PC -> store");
        let changed = sync_core::force_copy_folder(
            &self.game_folder,
            &self.store_dir,
            &self.backup_root,
            &self.game_id,
            self.include.as_deref(),
            &self.log,
        );
        sync_core::prune_backups(&self.backup_root, &self.game_id, sync_core::KEEP_BACKUPS);
        (self.on_event)(
            &self.game_id,
            "initial_done",
            serde_json::json!({"source": "pc"}),
        );
        (self.on_event)(
            &self.game_id,
            "synced",
            serde_json::json!({"direction": "PC", "changed": changed.len(), "why": "sync inicial"}),
        );
    }

    /// Arranca o poll numa thread (daemon, como o Python).
    pub fn start(self: &Arc<Self>) -> std::thread::JoinHandle<()> {
        let this = Arc::clone(self);
        std::thread::Builder::new()
            .name(format!("watcher-{}", this.game_id))
            .spawn(move || {
                (this.log)(&format!("[watcher] a vigiar {:?}", this.process_names));
                loop {
                    if *this.stop.0.lock().unwrap() {
                        break;
                    }
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        this.poll_once();
                    }));
                    if let Err(e) = r {
                        (this.log)(&format!("[watcher] erro: {e:?}"));
                        (this.on_event)(
                            &this.game_id,
                            "sync_error",
                            serde_json::json!({"message": format!("{e:?}")}),
                        );
                    }
                    // Espera com Condvar e prazo (otimização 2):
                    // dorme o poll inteiro sem acordar de 100 em
                    // 100 ms, e o stop acorda na hora.
                    let guard = this.stop.0.lock().unwrap();
                    if !*guard {
                        let _ = this.stop.1.wait_timeout(guard, this.poll_s);
                    }
                }
            })
            .expect("não consegui arrancar a thread do watcher")
    }

    pub fn stop(&self) {
        *self.stop.0.lock().unwrap() = true;
        self.stop.1.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_de_processo_exato_sem_caixa() {
        let wanted = vec!["wwhd.exe".to_string()];
        assert!(process_name_matches(&wanted, "WWHD.EXE"));
        assert!(!process_name_matches(&wanted, "wwhd.exe.bak"));
        assert!(!process_name_matches(&wanted, "xwwhd.exe"));
    }

    #[cfg(windows)]
    #[test]
    fn toolhelp_ve_o_proprio_executavel() {
        let exe = std::env::current_exe().unwrap();
        let name = exe.file_name().unwrap().to_string_lossy().into_owned();
        assert!(is_process_running(&[name]));
    }

    #[test]
    fn processo_inexistente_nao_esta_a_correr() {
        assert!(!is_process_running(&[
            "processo-que-nao-existe-xyz.exe".to_string()
        ]));
        assert!(!is_process_running(&[]));
    }
}

//! Watcher do jogo no PC — port de `windows/recomp_sync/watcher.py`.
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
//! Em Rust não há `psutil`: usa-se o `tasklist` diretamente (via
//! `std::os::windows::process::CommandExt`, com a mesma flag
//! `CREATE_NO_WINDOW`) e `/proc` no Linux / `pgrep` no macOS. Ver
//! pendente no README: deteção por API do Windows (Toolhelp32) como
//! refinamento futuro — o `tasklist` é o fallback documentado do
//! Python e comporta-se igual.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::initial;
use crate::log::LogFn;
use crate::sync_core;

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
    #[cfg(windows)]
    {
        is_process_running_tasklist(wanted)
    }
    #[cfg(target_os = "linux")]
    {
        is_process_running_proc(wanted)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        is_process_running_pgrep(wanted)
    }
}

#[cfg(windows)]
fn is_process_running_tasklist(wanted: &[String]) -> bool {
    use std::os::windows::process::CommandExt;
    // 0x08000000 = CREATE_NO_WINDOW: sem isto o Windows pisca uma
    // janela de cmd a cada poll (2 s).
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(out) = out else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    // O CSV do tasklist traz o nome do processo entre aspas no início
    // de cada linha: `"wwhd.exe","1234",...`. Comparar sem baixar a
    // saída inteira para minúsculas a cada poll: nomes só com ASCII
    // comparam sem caixa direto, e qualquer nome com caractere fora
    // do ASCII cai na comparação antiga, com minúsculas dos dois
    // lados (`wanted` já vem em minúsculas).
    for line in text.lines() {
        let first = line.split(',').next().unwrap_or("").trim_matches('"');
        let matches = wanted.iter().any(|w| {
            if w.is_ascii() && first.is_ascii() {
                w.eq_ignore_ascii_case(first)
            } else {
                w == &first.to_lowercase()
            }
        });
        if matches {
            return true;
        }
    }
    false
}

#[cfg(target_os = "linux")]
fn is_process_running_proc(wanted: &[String]) -> bool {
    let Ok(rd) = std::fs::read_dir("/proc") else {
        return false;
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
            if wanted.iter().any(|w| {
                cmd.split_whitespace().any(|part| {
                    part.rsplit('/').next().unwrap_or(part) == w
                        || part.rsplit('\\').next().unwrap_or(part) == w
                })
            }) {
                return true;
            }
        }
    }
    false
}

#[cfg(not(any(windows, target_os = "linux")))]
fn is_process_running_pgrep(wanted: &[String]) -> bool {
    for name in wanted {
        let out = std::process::Command::new("pgrep")
            .args(["-x", name])
            .output();
        if let Ok(out) = out {
            if out.status.success() {
                return true;
            }
        }
    }
    false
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
    stop: Arc<Mutex<bool>>,
    running: Arc<Mutex<bool>>,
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
            stop: Arc::new(Mutex::new(false)),
            running: Arc::new(Mutex::new(false)),
        })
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
                    if *this.stop.lock().unwrap() {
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
                    // Espera interrompível (o Python usa `Event.wait`).
                    let deadline = std::time::Instant::now() + this.poll_s;
                    loop {
                        if *this.stop.lock().unwrap() || std::time::Instant::now() >= deadline {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            })
            .expect("não consegui arrancar a thread do watcher")
    }

    pub fn stop(&self) {
        *self.stop.lock().unwrap() = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processo_inexistente_nao_esta_a_correr() {
        assert!(!is_process_running(&[
            "processo-que-nao-existe-xyz.exe".to_string()
        ]));
        assert!(!is_process_running(&[]));
    }
}

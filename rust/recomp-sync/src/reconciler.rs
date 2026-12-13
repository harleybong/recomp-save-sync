//! Reconciler do PC — port de `windows/recomp_sync/reconciler.py`.
//!
//! Gatilho 2 — arquivo novo/alterado na pasta do save:
//! verifica a pasta do save a cada 5 s (tamanho + mtime, sem hash a
//! cada poll). Se algo mudou, espera o arquivo parar de mudar
//! (debounce de 5 s sem nenhuma alteração) e, SÓ com o jogo fechado,
//! sincroniza pasta do jogo -> store.
//!
//! Gatilho 3 — aparelhos se reconheceram na rede:
//! quando o celular descobre o PC (broadcast UDP) ou no tick
//! periódico, reconcilia store <-> pasta do jogo, SÓ com o jogo
//! fechado. É assim que o save que veio do celular chega à pasta do
//! jogo ANTES de o usuário abrir o jogo — sem nenhum sync na abertura.
//!
//! Desempenho: o tick periódico NÃO é fixo — quando nada muda, o
//! intervalo dobra a cada reconciliação sem alterações (30 s -> 60 s
//! -> 120 s -> 240 s, teto de 300 s); qualquer mudança, ou uma
//! descoberta na rede, repõe os 30 s.
//!
//! Regra de ouro: se o jogo estiver rodando, NÃO copia nada em nenhum
//! sentido. O reconcile é adiado para a próxima verificação.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::initial;
use crate::log::LogFn;
use crate::sync_core::{self, KEEP_BACKUPS};

/// `{rel: (tamanho, mtime)}` — barato, sem hash; basta para detectar mudança.
pub fn fingerprint(folder: &Path, include: Option<&[String]>) -> HashMap<String, (u64, f64)> {
    let mut out: HashMap<String, (u64, f64)> = HashMap::new();
    if !folder.is_dir() {
        return out;
    }
    let match_all = include.is_none()
        || include
            .map(|l| l.is_empty() || (l.len() == 1 && l[0] == "*"))
            .unwrap_or(true);
    let mut stack = vec![folder.to_path_buf()];
    let mut files: Vec<(PathBuf, std::fs::Metadata)> = Vec::new();
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            // Um só `metadata` por entrada, seguindo ligações
            // simbólicas como `is_dir` e `is_file` faziam. Antes
            // eram até três consultas ao disco por arquivo, a cada
            // poll de 5 s. Sem ordenar: o resultado é um mapa.
            let Ok(md) = std::fs::metadata(&p) else {
                continue;
            };
            if md.is_dir() {
                stack.push(p);
            } else if md.is_file() {
                files.push((p, md));
            }
        }
    }
    for (p, md) in files {
        let Ok(rel) = p.strip_prefix(folder) else {
            continue;
        };
        let rel_lossy = rel.to_string_lossy();
        let rel = if rel_lossy.contains('\\') {
            rel_lossy.replace('\\', "/")
        } else {
            rel_lossy.into_owned()
        };
        if !match_all && !sync_core::matches_include(&rel, include) {
            continue;
        }
        let mtime = md
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        out.insert(rel, (md.len(), mtime));
    }
    out
}

pub type GameIsRunningFn = Arc<dyn Fn() -> bool + Send + Sync>;
pub type ReconcilerEventFn = Arc<dyn Fn(&str, &str, serde_json::Value) + Send + Sync>;
pub type InitialModeFn = Arc<dyn Fn() -> (String, Option<String>) + Send + Sync>;

/// Estado interno mutável do reconciler.
struct State {
    last_fp: HashMap<String, (u64, f64)>,
    changed_since: Option<Instant>,
    last_reconcile: Instant,
    idle_reconciles: u32,
    last_sync_had_changes: Option<bool>,
    last_log_key: Option<String>,
    trigger: bool,
}

/// Reconciler de um jogo.
pub struct Reconciler {
    pub game_id: String,
    pub game_folder: PathBuf,
    pub store_dir: PathBuf,
    pub backup_root: PathBuf,
    pub game_is_running: GameIsRunningFn,
    pub poll_s: Duration,
    pub debounce_s: Duration,
    pub reconcile_s: Duration,
    pub reconcile_max_s: Duration,
    pub include: Option<Vec<String>>,
    pub log: LogFn,
    pub on_event: ReconcilerEventFn,
    pub initial_mode: InitialModeFn,
    stop: Arc<Mutex<bool>>,
    state: Mutex<State>,
}

impl Reconciler {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        game_id: String,
        game_folder: PathBuf,
        store_dir: PathBuf,
        backup_root: PathBuf,
        game_is_running: GameIsRunningFn,
        poll_s: Duration,
        debounce_s: Duration,
        reconcile_s: Duration,
        reconcile_max_s: Duration,
        include: Option<Vec<String>>,
        log: LogFn,
        on_event: ReconcilerEventFn,
        initial_mode: InitialModeFn,
    ) -> Arc<Self> {
        let last_fp = fingerprint(&game_folder, include.as_deref());
        Arc::new(Reconciler {
            game_id,
            game_folder,
            store_dir,
            backup_root,
            game_is_running,
            poll_s,
            debounce_s,
            reconcile_s,
            reconcile_max_s,
            include,
            log,
            on_event,
            initial_mode,
            stop: Arc::new(Mutex::new(false)),
            state: Mutex::new(State {
                last_fp,
                changed_since: None,
                last_reconcile: Instant::now(),
                idle_reconciles: 0,
                last_sync_had_changes: None,
                last_log_key: None,
                trigger: false,
            }),
        })
    }

    /// Chamado quando o celular descobre o PC na rede (gatilho 3).
    pub fn trigger_discovery(&self) {
        let mut st = self.state.lock().unwrap();
        st.trigger = true;
        // Uma descoberta é atividade: o tick periódico volta ao
        // intervalo base (a próxima reconciliação é já esta).
        st.idle_reconciles = 0;
    }

    /// Intervalo atual do tick periódico: dobra a cada reconciliação
    /// sem alterações, até ao teto.
    fn reconcile_interval(&self, idle: u32) -> Duration {
        let mult = 2u32.saturating_pow(idle);
        let secs = self.reconcile_s.as_secs_f64() * mult as f64;
        Duration::from_secs_f64(secs.min(self.reconcile_max_s.as_secs_f64()))
    }

    fn log_once(&self, key: &str, msg: &str) {
        let mut st = self.state.lock().unwrap();
        if st.last_log_key.as_deref() != Some(key) {
            st.last_log_key = Some(key.to_string());
            drop(st);
            (self.log)(msg);
        }
    }

    /// Reconcilia store <-> pasta do jogo. SÓ chamar com o jogo fechado.
    fn sync_both_ways(&self, why: &str) {
        if (self.game_is_running)() {
            self.log_once(
                "deferred-running",
                &format!("[reconciler] jogo rodando — sync adiado ({why})"),
            );
            (self.on_event)(&self.game_id, "deferred", serde_json::json!({"why": why}));
            return;
        }
        // Sync inicial: sem escolha, não se sincroniza nada. Com a
        // escolha feita, o sync é forçado na direção escolhida (nunca
        // pelo mtime) e só depois volta à regra normal.
        let (state, source) = (self.initial_mode)();
        if state == initial::STATE_PENDING {
            self.log_once(
                "deferred-initial",
                "[reconciler] sync inicial por escolher — sem sync",
            );
            (self.on_event)(&self.game_id, "awaiting_initial", serde_json::json!({}));
            return;
        }
        if state == initial::STATE_AWAITING {
            match source.as_deref() {
                Some("pc") => {
                    self.sync_initial("pc", why);
                }
                Some("android") => {
                    if sync_core::dir_non_empty(&self.store_dir) {
                        self.sync_initial("android", why);
                    } else {
                        self.log_once(
                            "deferred-initial-android",
                            "[reconciler] sync inicial à espera do celular enviar o save — sem sync",
                        );
                        (self.on_event)(&self.game_id, "awaiting_initial", serde_json::json!({}));
                    }
                }
                _ => {}
            }
            return;
        }
        {
            let mut st = self.state.lock().unwrap();
            st.last_log_key = None; // um sync real limpa o "só uma vez"
        }
        // local = pasta do jogo (PC); remote = store (veio do celular).
        // "pull" = Celular mais recente; "push" = PC mais recente.
        let plan = sync_core::plan_sync(
            &sync_core::scan_folder(&self.game_folder, self.include.as_deref()),
            &sync_core::scan_folder(&self.store_dir, self.include.as_deref()),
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
            &self.game_folder,
            &self.store_dir,
            &self.backup_root,
            &self.game_id,
            &self.log,
            self.include.as_deref(),
        );
        let had_changes = !changed.is_empty();
        {
            let mut st = self.state.lock().unwrap();
            if had_changes {
                (self.log)(&format!(
                    "[reconciler] sincronizado ({why}): {} arquivo(s)",
                    changed.len()
                ));
                st.idle_reconciles = 0;
            } else {
                // "nada a fazer" só se regista na primeira vez e na
                // mudança de estado (de "houve sync" para "nada a fazer").
                if st.last_sync_had_changes != Some(false) {
                    (self.log)(&format!("[reconciler] nada a fazer ({why})"));
                }
                st.idle_reconciles += 1;
            }
            st.last_sync_had_changes = Some(had_changes);
            st.last_fp = fingerprint(&self.game_folder, self.include.as_deref());
            st.changed_since = None;
            st.last_reconcile = Instant::now();
        }
        sync_core::prune_backups(&self.backup_root, &self.game_id, KEEP_BACKUPS);
        let direction = if plan.actions.is_empty() {
            "iguais"
        } else if pulls > 0 && pushes == 0 {
            "Celular"
        } else if pushes > 0 && pulls == 0 {
            "PC"
        } else {
            "ambos"
        };
        (self.on_event)(
            &self.game_id,
            "synced",
            serde_json::json!({"direction": direction, "changed": changed.len(), "why": why}),
        );
    }

    /// Sync inicial forçado na direção escolhida, com backup do lado
    /// substituído. Depois marca o sync inicial como feito (o marcador
    /// é atualizado por quem gere o estado — ver `service.rs`).
    fn sync_initial(&self, source: &str, why: &str) {
        {
            let mut st = self.state.lock().unwrap();
            st.last_log_key = None;
        }
        let (changed, direction) = if source == "pc" {
            (self.log)(&format!(
                "[reconciler] sync inicial (origem: PC) — PC -> store ({why})"
            ));
            let changed = sync_core::force_copy_folder(
                &self.game_folder,
                &self.store_dir,
                &self.backup_root,
                &self.game_id,
                self.include.as_deref(),
                &self.log,
            );
            (changed, "PC")
        } else {
            (self.log)(&format!(
                "[reconciler] sync inicial (origem: celular) — store -> PC ({why})"
            ));
            let changed = sync_core::force_copy_folder(
                &self.store_dir,
                &self.game_folder,
                &self.backup_root,
                &self.game_id,
                self.include.as_deref(),
                &self.log,
            );
            (changed, "Celular")
        };
        sync_core::prune_backups(&self.backup_root, &self.game_id, KEEP_BACKUPS);
        (self.on_event)(
            &self.game_id,
            "initial_done",
            serde_json::json!({"source": source}),
        );
        (self.on_event)(
            &self.game_id,
            "synced",
            serde_json::json!({"direction": direction, "changed": changed.len(), "why": "sync inicial"}),
        );
        let mut st = self.state.lock().unwrap();
        st.last_fp = fingerprint(&self.game_folder, self.include.as_deref());
        st.changed_since = None;
        st.last_reconcile = Instant::now();
    }

    /// Uma iteração do poll.
    pub fn poll_once(&self) {
        let now = Instant::now();
        let (was_discovery, due, interval) = {
            let mut st = self.state.lock().unwrap();
            let was = st.trigger;
            let interval = self.reconcile_interval(st.idle_reconciles);
            let due = now.duration_since(st.last_reconcile) >= interval;
            if was || due {
                st.trigger = false;
            }
            (was, due, interval)
        };
        let _ = interval;
        // Gatilho 3: descoberta na rede (ou tick periódico, com
        // intervalo adaptativo).
        if was_discovery || due {
            self.sync_both_ways(if was_discovery {
                "dispositivo descoberto na rede"
            } else {
                "verificação periódica"
            });
            return;
        }
        // Gatilho 2: arquivo novo/alterado na pasta do save.
        let fp = fingerprint(&self.game_folder, self.include.as_deref());
        let mut st = self.state.lock().unwrap();
        if fp != st.last_fp {
            if st.changed_since.is_none() {
                (self.log)("[reconciler] mudança na pasta do save — a aguardar estabilizar");
                st.changed_since = Some(now);
            }
            st.last_fp = fp;
            return;
        }
        if let Some(since) = st.changed_since {
            if now.duration_since(since) >= self.debounce_s {
                drop(st);
                (self.log)("[reconciler] pasta do save estável — a sincronizar");
                self.sync_both_ways("arquivo novo/alterado no save");
            }
        }
    }

    /// Arranca o poll numa thread (daemon, como o Python).
    pub fn start(self: &Arc<Self>) -> std::thread::JoinHandle<()> {
        let this = Arc::clone(self);
        std::thread::Builder::new()
            .name(format!("reconciler-{}", this.game_id))
            .spawn(move || {
                (this.log)("[reconciler] ativo: vigia pasta do save + reconcilia com o store");
                loop {
                    if *this.stop.lock().unwrap() {
                        break;
                    }
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        this.poll_once();
                    }));
                    if let Err(e) = r {
                        (this.log)(&format!("[reconciler] erro: {e:?}"));
                        (this.on_event)(
                            &this.game_id,
                            "sync_error",
                            serde_json::json!({"message": format!("{e:?}")}),
                        );
                    }
                    let deadline = std::time::Instant::now() + this.poll_s;
                    loop {
                        if *this.stop.lock().unwrap() || std::time::Instant::now() >= deadline {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            })
            .expect("não consegui arrancar a thread do reconciler")
    }

    pub fn stop(&self) {
        *self.stop.lock().unwrap() = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn fingerprint_detecta_mudanca_sem_hash() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.sav");
        let mut file = std::fs::File::create(&f).unwrap();
        file.write_all(b"v1").unwrap();
        drop(file);
        let fp1 = fingerprint(dir.path(), None);
        assert_eq!(fp1.len(), 1);
        std::fs::write(&f, b"v2-maior").unwrap();
        let fp2 = fingerprint(dir.path(), None);
        assert_ne!(fp1, fp2);
    }

    #[test]
    fn intervalo_adaptativo_dobra_ate_ao_teto() {
        let dir = tempfile::tempdir().unwrap();
        let r = Reconciler::new(
            "g".to_string(),
            dir.path().to_path_buf(),
            dir.path().join("store"),
            dir.path().join("backups"),
            Arc::new(|| false),
            Duration::from_secs(5),
            Duration::from_secs(5),
            Duration::from_secs(30),
            Duration::from_secs(300),
            None,
            crate::log::null_log(),
            Arc::new(|_, _, _| {}),
            Arc::new(|| ("done".to_string(), None)),
        );
        assert_eq!(r.reconcile_interval(0), Duration::from_secs(30));
        assert_eq!(r.reconcile_interval(1), Duration::from_secs(60));
        assert_eq!(r.reconcile_interval(3), Duration::from_secs(240));
        assert_eq!(r.reconcile_interval(10), Duration::from_secs(300));
    }
}

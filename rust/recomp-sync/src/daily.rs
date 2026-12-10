//! Sync diário das 06:00 — port de `windows/recomp_sync/daily.py`.
//!
//! Uma thread verifica, a cada minuto, a hora local do PC e corre um
//! sync normal de todos os jogos ativados às 06:00 — sem janela, sem
//! popup às 6 da manhã (só fica no Registro). Se o PC estiver
//! desligado ou suspenso às 06:00, o sync corre uma vez no próximo
//! arranque (ou ao acordar), desde que o sync diário de hoje ainda não
//! tenha sido feito.
//!
//! Fuso horário: usa a HORA LOCAL do PC — o PC do Harley está em
//! America/Sao_Paulo, por isso as 06:00 são as 06:00 dele. Não há
//! conversão de fuso horário.
//!
//! Sync diário perdido: se às 06:00 o sync não puder correr para todos
//! os jogos (jogo aberto, Wi-Fi fora da permitida, ou o celular nunca
//! visto na rede), o dia NÃO se perde: fica marcado
//! `"daily_sync_pending"` e o sync dispara sozinho na próxima
//! descoberta bem-sucedida do celular (gatilho 3).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDateTime, Timelike};

use crate::config::Config;
use crate::log::LogFn;

/// 06:00, hora local do PC.
pub const DAILY_HOUR: u32 = 6;
pub const DAILY_MINUTE: u32 = 0;

fn parse_dt(value: &str) -> Option<NaiveDateTime> {
    if value.is_empty() {
        return None;
    }
    NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S").ok()
}

/// Função pura (testável): já é hora do sync diário?
///
/// `last_run`: data/hora do último sync diário (ou `None`, se nunca
/// houve). `now`: "agora", hora local do PC. Devolve `true` quando já
/// passaram as 06:00 de hoje E o último sync diário não foi hoje —
/// isto é, corre uma vez por dia, às 06:00 ou no próximo arranque
/// depois das 06:00 se o PC estava desligado. Antes das 06:00, nunca
/// corre.
pub fn should_run_daily(last_run: Option<NaiveDateTime>, now: NaiveDateTime) -> bool {
    if now.hour() < DAILY_HOUR || (now.hour() == DAILY_HOUR && now.minute() < DAILY_MINUTE) {
        return false;
    }
    let Some(last) = last_run else {
        return true;
    };
    if last > now {
        // Relógio andou para trás (ou data inválida): não correr.
        return false;
    }
    last.date() != now.date()
}

/// `true` se há um sync diário por fazer.
pub fn is_daily_pending(cfg: &Config) -> bool {
    cfg.daily_sync_pending
}

/// Marca/desmarca o sync diário pendente na config (em memória; quem
/// chama grava com `Config::save`).
pub fn set_daily_pending(cfg: &mut Config, pending: bool) {
    cfg.daily_sync_pending = pending;
}

/// O que o scheduler precisa do app: ler a config e correr o sync
/// diário. (No Python o scheduler recebe o `App` inteiro.)
pub trait DailyApp: Send + Sync {
    fn daily_sync_enabled(&self) -> bool;
    fn last_daily_sync(&self) -> Option<NaiveDateTime>;
    fn run_daily_sync(&self);
}

/// Thread do sync diário: verifica a cada minuto e dispara o sync.
/// A primeira verificação é imediata ao arrancar — é assim que um
/// 06:00 perdido (PC desligado/suspenso) corre no próximo arranque.
pub struct DailySyncScheduler {
    pub check_interval: Duration,
    pub log: LogFn,
    stop: Arc<Mutex<bool>>,
}

impl DailySyncScheduler {
    pub fn new(check_interval: Duration, log: LogFn) -> Arc<Self> {
        Arc::new(DailySyncScheduler {
            check_interval,
            log,
            stop: Arc::new(Mutex::new(false)),
        })
    }

    /// Uma verificação: `true` se o sync diário correu agora.
    pub fn check_once(&self, app: &dyn DailyApp, now: NaiveDateTime) -> bool {
        if !app.daily_sync_enabled() {
            return false;
        }
        if should_run_daily(app.last_daily_sync(), now) {
            app.run_daily_sync();
            return true;
        }
        false
    }

    pub fn start(self: &Arc<Self>, app: Arc<dyn DailyApp>) -> std::thread::JoinHandle<()> {
        let this = Arc::clone(self);
        std::thread::Builder::new()
            .name("daily-sync".to_string())
            .spawn(move || {
                this.log("[sync diário] ativo: sync todos os dias às 06:00 (hora local do PC)");
                loop {
                    if *this.stop.lock().unwrap() {
                        break;
                    }
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        this.check_once(app.as_ref(), Local::now().naive_local());
                    }));
                    if let Err(e) = r {
                        this.log(&format!("[sync diário] erro: {e:?}"));
                    }
                    let deadline = std::time::Instant::now() + this.check_interval;
                    loop {
                        if *this.stop.lock().unwrap() || std::time::Instant::now() >= deadline {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
            })
            .expect("não consegui arrancar a thread do sync diário")
    }

    pub fn stop(&self) {
        *self.stop.lock().unwrap() = true;
    }
}

/// Último sync diário guardado na config, como `NaiveDateTime`.
pub fn last_daily_sync_of(cfg: &Config) -> Option<NaiveDateTime> {
    parse_dt(&cfg.last_daily_sync)
}

/// Hoje, em data local (para o log "Último sync diário: ...").
pub fn today_local() -> chrono::NaiveDate {
    Local::now().date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").unwrap()
    }

    #[test]
    fn antes_das_6_nunca_corre() {
        assert!(!should_run_daily(None, dt("2026-12-09T05:59:00")));
        assert!(!should_run_daily(
            Some(dt("2026-12-08T06:00:00")),
            dt("2026-12-09T05:00:00")
        ));
    }

    #[test]
    fn depois_das_6_corre_se_nao_foi_hoje() {
        assert!(should_run_daily(None, dt("2026-12-09T06:00:00")));
        assert!(should_run_daily(
            Some(dt("2026-12-08T06:05:00")),
            dt("2026-12-09T07:30:00")
        ));
        assert!(!should_run_daily(
            Some(dt("2026-12-09T06:05:00")),
            dt("2026-12-09T07:30:00")
        ));
    }

    #[test]
    fn relogio_para_tras_nao_corre() {
        assert!(!should_run_daily(
            Some(dt("2026-12-09T08:00:00")),
            dt("2026-12-09T07:00:00")
        ));
    }

    #[test]
    fn parse_dt_invalido_da_none() {
        assert!(parse_dt("").is_none());
        assert!(parse_dt("lixo").is_none());
        assert!(parse_dt("2026-12-09T06:00:00").is_some());
    }
}

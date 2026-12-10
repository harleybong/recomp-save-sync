//! Log — port do `log=print` dos módulos Python.
//!
//! No Python cada classe/módulo recebe um `log` (por omissão `print`);
//! a UI do PC recolhe as linhas numa fila (`App.log_q`). Aqui o log é
//! um `Arc<dyn Fn(&str)>` partilhável entre threads; o serviço usa o
//! `SharedLog` (só memória, lido pela tela Registro da UI) e os testes
//! podem injetar um coletor. O Registro técnico continua em português.
//!
//! Nada do serviço escreve no stdout: o exe do Windows é GUI (sem
//! consola) e um `println!` sem consola faz o Rust entrar em pânico
//! ("failed printing to stdout"). O `print_log()` fica só para
//! depuração em contextos com consola — nunca como log do serviço.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// Função de log partilhável entre threads.
pub type LogFn = Arc<dyn Fn(&str) + Send + Sync>;

/// Callback de descoberta na rede local (o celular encontrou o PC).
pub type OnDiscoverFn = Option<Arc<dyn Fn(&str) + Send + Sync>>;

/// Callback de verificação de Wi-Fi permitida.
pub type WifiOkFn = Option<Arc<dyn Fn() -> bool + Send + Sync>>;

/// Callback de mudança no marcador de sync inicial.
pub type OnMarkerFn = Option<Arc<dyn Fn(&str) + Send + Sync>>;

/// Teto de linhas guardadas em memória (o `log_q` do Python).
pub const LOG_CAP: usize = 300;

/// Log em memória partilhado entre threads: cada linha escrita pela
/// `LogFn` vai para um buffer com teto, lido pela tela Registro.
/// É o destino de TODAS as linhas do serviço (servidor, watchers,
/// reconciliadores, descoberta, sync) — nunca o stdout.
pub struct SharedLog {
    lines: Mutex<VecDeque<String>>,
}

impl SharedLog {
    /// Cria o buffer partilhado.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            lines: Mutex::new(VecDeque::new()),
        })
    }

    /// Função de log (`LogFn`) que guarda cada linha no buffer.
    pub fn log_fn(self: &Arc<Self>) -> LogFn {
        let shared = Arc::clone(self);
        Arc::new(move |line: &str| shared.push(line))
    }

    /// Guarda uma linha, descartando as mais antigas além do teto.
    pub fn push(&self, line: &str) {
        let mut lines = self.lines.lock().unwrap();
        lines.push_back(line.to_string());
        while lines.len() > LOG_CAP {
            lines.pop_front();
        }
    }

    /// Últimas linhas (para a tela Registro da UI).
    pub fn lines(&self) -> Vec<String> {
        self.lines.lock().unwrap().iter().cloned().collect()
    }
}

/// Log para o stdout (comportamento por omissão, como o `print` do Python).
///
/// Só para depuração com consola. NÃO usar como log do serviço: sem
/// consola, o `println!` entra em pânico e mata o processo.
pub fn print_log() -> LogFn {
    Arc::new(|line: &str| println!("{line}"))
}

/// Log que não faz nada (para testes silenciosos).
pub fn null_log() -> LogFn {
    Arc::new(|_| {})
}

//! Log — port do `log=print` dos módulos Python.
//!
//! No Python cada classe/módulo recebe um `log` (por omissão `print`);
//! a UI do PC recolhe as linhas numa fila (`App.log_q`). Aqui o log é
//! um `Arc<dyn Fn(&str)>` partilhável entre threads; o binário usa
//! `print_log()` (escreve no stdout) e os testes podem injetar um
//! coletor. O Registro técnico continua em português.

use std::sync::Arc;

/// Função de log partilhável entre threads.
pub type LogFn = Arc<dyn Fn(&str) + Send + Sync>;

/// Callback de descoberta na rede local (o celular encontrou o PC).
pub type OnDiscoverFn = Option<Arc<dyn Fn(&str) + Send + Sync>>;

/// Callback de verificação de Wi-Fi permitida.
pub type WifiOkFn = Option<Arc<dyn Fn() -> bool + Send + Sync>>;

/// Callback de mudança no marcador de sync inicial.
pub type OnMarkerFn = Option<Arc<dyn Fn(&str) + Send + Sync>>;

/// Log para o stdout (comportamento por omissão, como o `print` do Python).
pub fn print_log() -> LogFn {
    Arc::new(|line: &str| println!("{line}"))
}

/// Log que não faz nada (para testes silenciosos).
pub fn null_log() -> LogFn {
    Arc::new(|_| {})
}

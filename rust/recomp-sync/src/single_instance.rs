//! Instância única — port de `windows/recomp_sync/single_instance.py`.
//!
//! Porquê: o app vive em segundo plano (bandeja do sistema). Se o
//! utilizador clicar no atalho do Menu Iniciar com o app já a correr,
//! não pode arrancar uma segunda cópia (dois servidores na mesma
//! porta, dois watchers) — tem de trazer a janela que já existe para
//! a frente.
//!
//! Como: no Python, um mutex nomeado do Win32 (CreateMutex) diz se já
//! há uma instância; noutros sistemas, um socket em 127.0.0.1. A
//! instância principal também escuta nesse socket: a segunda instância
//! liga-se, manda `"show"` e sai logo.
//!
//! Em Rust, usa-se SÓ o socket (127.0.0.1:18765) em todos os sistemas:
//! a primeira instância fica com o porto; a segunda liga-se, manda
//! `"show"` e sai. O comportamento observável é o mesmo do Python e
//! evita FFI ao Win32 nesta fase. Ver pendente no README: mutex
//! nomeado no Windows como camada extra (o Python usa os dois).

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 18765;
pub const MUTEX_NAME: &str = "RecompSaveSyncSingleInstance";

/// Garante uma só instância. `acquire()` devolve `true` se esta é a
/// primeira (principal) ou `false` se já havia outra (que foi avisada
/// para mostrar a janela). `on_show` é chamado na principal quando
/// outra instância pede para mostrar a janela.
pub struct SingleInstance {
    pub port: u16,
    pub on_show: Option<Arc<dyn Fn() + Send + Sync>>,
    listener: Mutex<Option<TcpListener>>,
    stop: Arc<Mutex<bool>>,
    handle: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl SingleInstance {
    pub fn new(port: u16, on_show: Option<Arc<dyn Fn() + Send + Sync>>) -> Arc<Self> {
        Arc::new(SingleInstance {
            port,
            on_show,
            listener: Mutex::new(None),
            stop: Arc::new(Mutex::new(false)),
            handle: Mutex::new(None),
        })
    }

    /// Tenta ficar com a instância principal. `false` = já havia outra
    /// (avisada com `"show"`).
    pub fn acquire(self: &Arc<Self>) -> bool {
        match TcpListener::bind(("127.0.0.1", self.port)) {
            Ok(listener) => {
                let _ = listener.set_nonblocking(true);
                *self.listener.lock().unwrap() = Some(listener);
                self.spawn_listener();
                true
            }
            Err(_) => {
                // Já há uma principal: avisa-a e sai.
                if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", self.port)) {
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                    let _ = stream.write_all(b"show");
                }
                false
            }
        }
    }

    fn spawn_listener(self: &Arc<Self>) {
        let this = Arc::clone(self);
        let handle = std::thread::Builder::new()
            .name("recomp-single-instance".to_string())
            .spawn(move || loop {
                if *this.stop.lock().unwrap() {
                    break;
                }
                let stream = {
                    let guard = this.listener.lock().unwrap();
                    match guard.as_ref() {
                        Some(l) => l.accept(),
                        None => break,
                    }
                };
                match stream {
                    Ok((mut s, _)) => {
                        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut buf = [0u8; 16];
                        if let Ok(n) = s.read(&mut buf) {
                            if &buf[..n] == b"show" {
                                if let Some(cb) = &this.on_show {
                                    cb();
                                }
                            }
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    Err(_) => break,
                }
            });
        if let Ok(handle) = handle {
            *self.handle.lock().unwrap() = Some(handle);
        }
    }

    pub fn release(&self) {
        *self.stop.lock().unwrap() = true;
        *self.listener.lock().unwrap() = None;
    }
}

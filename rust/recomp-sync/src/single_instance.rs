//! Instância única: segunda abertura nunca abre processo novo,
//! sinaliza a existente para mostrar a janela e encerra.
//!
//! Dois canais, os dois provados: o socket em 127.0.0.1 (todas as
//! plataformas, e é o que uma versão antiga em execução entende) e,
//! no Windows, o mutex e o evento nomeados do padrão do Perin. Quem
//! mostra a janela é sempre o processo existente, pelo caminho
//! completo de visibilidade desejada da bandeja, nunca a segunda
//! abertura com ShowWindow direto, que ressuscitava a janela sem
//! estilo de barra de tarefas e com a moldura fantasma junto.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 18765;
pub const MUTEX_NAME: &str = "RecompSaveSyncSingleInstance";

/// Título estável da janela principal. O FindWindowW da segunda
/// abertura depende dele, por isso ele não muda com a versão.
pub const WINDOW_TITLE: &str = "Recomp Save Sync";

#[cfg(windows)]
static EVENTO_MOSTRAR: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

#[cfg(windows)]
mod win {
    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateMutexW(attrs: *const u8, owner: i32, name: *const u16) -> isize;
        pub fn CreateEventW(
            attrs: *const u8,
            manual_reset: i32,
            initial_state: i32,
            name: *const u16,
        ) -> isize;
        pub fn SetEvent(handle: isize) -> i32;
        pub fn WaitForSingleObject(handle: isize, millis: u32) -> u32;
        pub fn GetLastError() -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        pub fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        pub fn IsWindowVisible(hwnd: isize) -> i32;
        pub fn IsIconic(hwnd: isize) -> i32;
        pub fn SetForegroundWindow(hwnd: isize) -> i32;
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Cria o evento nomeado e os mutexes. Devolve `true` se já havia
/// outra instância com mutex. Os handles ficam abertos de
/// propósito durante a vida do processo: são eles que marcam a
/// instância e recebem o sinal da segunda abertura.
#[cfg(windows)]
fn criar_mutex_e_evento() -> bool {
    unsafe {
        let evento_nome = wide("RecompSaveSync-mostrar-janela");
        let evento = win::CreateEventW(std::ptr::null(), 0, 0, evento_nome.as_ptr());
        EVENTO_MOSTRAR.store(evento, std::sync::atomic::Ordering::SeqCst);
        let mut ja_existe = false;
        for nome_mutex in ["RecompSaveSync-instancia-unica", MUTEX_NAME] {
            let nome = wide(nome_mutex);
            win::CreateMutexW(std::ptr::null(), 0, nome.as_ptr());
            if win::GetLastError() == 183 {
                ja_existe = true;
            }
        }
        ja_existe
    }
}

/// Sinal da segunda abertura pendente? Esperar com prazo zero
/// consome o evento de reinício automático. O pulso da interface
/// chama isto antes da vigia de visibilidade, para a vigia não
/// desfazer o clique no atalho.
pub fn sinal_mostrar_pendente() -> bool {
    #[cfg(windows)]
    {
        let evento = EVENTO_MOSTRAR.load(std::sync::atomic::Ordering::SeqCst);
        if evento == 0 {
            return false;
        }
        unsafe { win::WaitForSingleObject(evento, 0) == 0 }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Segunda abertura no Windows: sinaliza o evento e espera ver a
/// janela visível e não minimizada antes de encerrar. Se a
/// primeira instância estiver só em serviço, sem janela, o prazo
/// acaba e esta abertura encerra na mesma, sem abrir segundo
/// serviço nem segundo servidor.
#[cfg(windows)]
fn sinalizar_e_esperar_janela() {
    let evento = EVENTO_MOSTRAR.load(std::sync::atomic::Ordering::SeqCst);
    for _ in 0..40 {
        unsafe {
            if evento != 0 {
                win::SetEvent(evento);
            }
            let titulo = wide(WINDOW_TITLE);
            let hwnd = win::FindWindowW(std::ptr::null(), titulo.as_ptr());
            if hwnd != 0 && win::IsWindowVisible(hwnd) != 0 && win::IsIconic(hwnd) == 0 {
                win::SetForegroundWindow(hwnd);
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Garante uma só instância. `acquire()` devolve `true` se esta é a
/// primeira (principal) ou `false` se já havia outra (que foi
/// avisada para mostrar a janela). `on_show` é chamado na principal
/// quando outra instância pede para mostrar a janela.
pub struct SingleInstance {
    pub port: u16,
    pub on_show: Option<Arc<dyn Fn() + Send + Sync>>,
    quiet_second_launch: bool,
    stop: Arc<Mutex<bool>>,
    handle: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl SingleInstance {
    pub fn new(port: u16, on_show: Option<Arc<dyn Fn() + Send + Sync>>) -> Arc<Self> {
        Self::new_with_quiet(port, on_show, false)
    }

    pub fn new_with_quiet(
        port: u16,
        on_show: Option<Arc<dyn Fn() + Send + Sync>>,
        quiet_second_launch: bool,
    ) -> Arc<Self> {
        Arc::new(SingleInstance {
            port,
            on_show,
            quiet_second_launch,
            stop: Arc::new(Mutex::new(false)),
            handle: Mutex::new(None),
        })
    }

    /// Tenta ficar com a instância principal. `false` = já havia
    /// outra, avisada pelo socket e, no Windows, pelo evento
    /// nomeado.
    pub fn acquire(self: &Arc<Self>) -> bool {
        #[cfg(windows)]
        let mutex_existente = criar_mutex_e_evento();
        #[cfg(not(windows))]
        let mutex_existente = false;
        match TcpListener::bind(("127.0.0.1", self.port)) {
            Ok(listener) if !mutex_existente => {
                self.spawn_listener(listener);
                true
            }
            _ => {
                if self.quiet_second_launch {
                    return false;
                }
                if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", self.port)) {
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                    let _ = stream.write_all(b"show");
                }
                #[cfg(windows)]
                sinalizar_e_esperar_janela();
                false
            }
        }
    }

    fn spawn_listener(self: &Arc<Self>, listener: TcpListener) {
        let this = Arc::clone(self);
        // Accept bloqueado, sem sondagem: o release acorda com uma
        // ligação própria.
        let handle = std::thread::Builder::new()
            .name("recomp-single-instance".to_string())
            .spawn(move || loop {
                let stream = listener.accept();
                if *this.stop.lock().unwrap() {
                    break;
                }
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
                    Err(_) => break,
                }
            });
        if let Ok(handle) = handle {
            *self.handle.lock().unwrap() = Some(handle);
        }
    }

    pub fn release(&self) {
        *self.stop.lock().unwrap() = true;
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn segunda_instancia_avisa_e_nao_adquire() {
        let port = 18799;
        let shows = Arc::new(AtomicUsize::new(0));
        let shows2 = Arc::clone(&shows);
        let first = SingleInstance::new(
            port,
            Some(Arc::new(move || {
                shows2.fetch_add(1, Ordering::SeqCst);
            })),
        );
        assert!(first.acquire());
        let second = SingleInstance::new(port, None);
        assert!(!second.acquire());
        for _ in 0..50 {
            if shows.load(Ordering::SeqCst) > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(shows.load(Ordering::SeqCst), 1);
        let quiet = SingleInstance::new_with_quiet(port, None, true);
        assert!(!quiet.acquire());
        std::thread::sleep(Duration::from_millis(80));
        assert_eq!(shows.load(Ordering::SeqCst), 1);
        first.release();
    }
}

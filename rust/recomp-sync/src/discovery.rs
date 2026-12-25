//! Descoberta na rede local (UDP broadcast) — port de
//! `discovery.py` da versão antiga em Python.
//!
//! Protocolo (UDP, porta 8766):
//! - celular -> broadcast `"RECOMP-SAVE-SYNC-DISCOVER"`
//! - PC -> unicast JSON `{"app": "recomp-save-sync", "host": <ip>,
//!   "port": 8765, "device": <nome-do-pc>, "games": [...]}`
//!
//! Com fallback manual: o app Android também aceita digitar o IP do PC.

use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::log::{LogFn, OnDiscoverFn, WifiOkFn};

pub const DISCOVERY_PORT: u16 = 8766;
pub const DISCOVER_MSG: &[u8] = b"RECOMP-SAVE-SYNC-DISCOVER";

/// Cache do IP local (port do Python, 1.1): `local_ip()` abria um
/// socket UDP a CADA chamada; o IP local muda pouco — 60 s chegam.
const LOCAL_IP_TTL: Duration = Duration::from_secs(60);

static LOCAL_IP_CACHE: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// IP da interface usada para sair à rede local (sem enviar nada).
pub fn local_ip() -> String {
    {
        let cache = LOCAL_IP_CACHE.lock().unwrap();
        if let Some((ip, when)) = cache.as_ref() {
            if when.elapsed() < LOCAL_IP_TTL {
                return ip.clone();
            }
        }
    }
    let ip = match UdpSocket::bind("0.0.0.0:0") {
        Ok(sock) => {
            // `connect` num socket UDP não envia nada — só escolhe a
            // interface de saída (igual ao Python).
            match sock.connect("8.8.8.8:80") {
                Ok(_) => sock
                    .local_addr()
                    .map(|a| a.ip().to_string())
                    .unwrap_or_else(|_| "127.0.0.1".to_string()),
                Err(_) => "127.0.0.1".to_string(),
            }
        }
        Err(_) => "127.0.0.1".to_string(),
    };
    let mut cache = LOCAL_IP_CACHE.lock().unwrap();
    *cache = Some((ip.clone(), Instant::now()));
    ip
}

/// Resposta de descoberta (o JSON que o PC manda ao celular).
pub fn discovery_payload(host: &str, port: u16, device: &str, games: &[String]) -> String {
    serde_json::json!({
        "app": "recomp-save-sync",
        "host": host,
        "port": port,
        "device": device,
        "games": games,
    })
    .to_string()
}

/// Ouve broadcasts e responde com os dados do servidor. Roda no PC.
///
/// `on_discover`: chamado quando um celular descobre o PC — é o
/// gatilho 3 (aparelhos se reconheceram na rede): o app chama o
/// reconciler para comparar os saves, SÓ com o jogo fechado.
///
/// `wifi_ok`: opcional, `Fn() -> bool` (ver `service.rs`). Fora da
/// Wi-Fi permitida o PC NEM RESPONDE ao broadcast: o celular não
/// encontra o PC e nenhum sync de rede acontece. O bloqueio é
/// registado uma só vez por mudança de estado, não a cada broadcast.
pub struct DiscoveryResponder {
    pub port: u16,
    pub games: Vec<String>,
    pub device: String,
    pub log: LogFn,
    pub on_discover: OnDiscoverFn,
    pub wifi_ok: WifiOkFn,
    stop: Arc<Mutex<bool>>,
}

impl DiscoveryResponder {
    pub fn new(
        port: u16,
        games: Vec<String>,
        device: Option<String>,
        log: LogFn,
        on_discover: OnDiscoverFn,
        wifi_ok: WifiOkFn,
    ) -> Arc<Self> {
        Arc::new(DiscoveryResponder {
            port,
            games,
            device: device.unwrap_or_else(hostname),
            log,
            on_discover,
            wifi_ok,
            stop: Arc::new(Mutex::new(false)),
        })
    }

    /// Arranca a escuta numa thread (daemon, como o Python).
    pub fn start(self: &Arc<Self>) -> io::Result<std::thread::JoinHandle<()>> {
        let this = Arc::clone(self);
        let handle = std::thread::Builder::new()
            .name("recomp-discovery".to_string())
            .spawn(move || this.run())?;
        Ok(handle)
    }

    fn run(&self) {
        let sock = match UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)) {
            Ok(s) => s,
            Err(e) => {
                (self.log)(&format!(
                    "[discovery] não consegui ouvir UDP {DISCOVERY_PORT}: {e}"
                ));
                return;
            }
        };
        let _ = sock.set_broadcast(true);
        // Bloqueio sem timeout (otimização 2): o stop acorda a
        // escuta com um datagrama para si próprio, em vez de o
        // socket acordar de segundo em segundo para conferir.
        (self.log)(&format!("[discovery] a ouvir UDP {DISCOVERY_PORT}"));
        let mut buf = [0u8; 1024];
        let mut wifi_blocked_logged = false;
        loop {
            if *self.stop.lock().unwrap() {
                break;
            }
            let (n, addr) = match sock.recv_from(&mut buf) {
                Ok(v) => v,
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                Err(ref e) if e.kind() == io::ErrorKind::TimedOut => continue,
                Err(_) => break,
            };
            if buf[..n].trim_ascii() != DISCOVER_MSG {
                continue;
            }
            if let Some(wifi_ok) = &self.wifi_ok {
                if !wifi_ok() {
                    // Fora da Wi-Fi permitida: não responder (nem
                    // chamar on_discover). Só se regista a mudança
                    // de estado.
                    if !wifi_blocked_logged {
                        wifi_blocked_logged = true;
                        (self.log)(
                            "[discovery] fora da Wi-Fi permitida — a ignorar broadcasts até voltar à rede permitida",
                        );
                    }
                    continue;
                }
            }
            if wifi_blocked_logged {
                wifi_blocked_logged = false;
                (self.log)("[discovery] de volta à Wi-Fi permitida");
            }
            let payload = discovery_payload(&local_ip(), self.port, &self.device, &self.games);
            let _ = sock.send_to(payload.as_bytes(), addr);
            (self.log)(&format!("[discovery] respondido a {}", addr.ip()));
            if let Some(cb) = &self.on_discover {
                let ip = addr.ip().to_string();
                if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cb(&ip))) {
                    (self.log)(&format!("[discovery] erro no callback: {e:?}"));
                }
            }
        }
    }

    pub fn stop(&self) {
        *self.stop.lock().unwrap() = true;
        // Acorda o recv_from bloqueado. O conteúdo não é a
        // mensagem de descoberta, e o laço confere o stop antes
        // de tratar qualquer datagrama.
        if let Ok(sock) = UdpSocket::bind("127.0.0.1:0") {
            let _ = sock.send_to(b"stop", ("127.0.0.1", DISCOVERY_PORT));
        }
    }
}

/// Nome do PC (o Python usa `socket.gethostname()`).
pub fn hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "pc".to_string())
}

/// Procura PCs com recomp-save-sync na rede local. Devolve lista de infos.
pub fn discover(timeout: Duration) -> Vec<serde_json::Value> {
    let sock = match UdpSocket::bind("0.0.0.0:0") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(timeout));
    let mut found: Vec<serde_json::Value> = Vec::new();
    if sock
        .send_to(DISCOVER_MSG, ("255.255.255.255", DISCOVERY_PORT))
        .is_err()
    {
        return found;
    }
    let mut buf = [0u8; 4096];
    while let Ok((n, _addr)) = sock.recv_from(&mut buf) {
        let Ok(info) = serde_json::from_slice::<serde_json::Value>(&buf[..n]) else {
            continue;
        };
        if info.get("app").and_then(|v| v.as_str()) == Some("recomp-save-sync")
            && !found.contains(&info)
        {
            found.push(info);
        }
    }
    found
}

/// Endereço de broadcast usado na descoberta (para testes).
pub fn discover_addr() -> SocketAddr {
    SocketAddr::from(([255, 255, 255, 255], DISCOVERY_PORT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_tem_os_campos_do_protocolo() {
        let p = discovery_payload(
            "192.168.0.10",
            8765,
            "PC-do-Harley",
            &["windwaker-hd".to_string()],
        );
        let v: serde_json::Value = serde_json::from_str(&p).unwrap();
        assert_eq!(v["app"], "recomp-save-sync");
        assert_eq!(v["host"], "192.168.0.10");
        assert_eq!(v["port"], 8765);
        assert_eq!(v["device"], "PC-do-Harley");
        assert_eq!(v["games"][0], "windwaker-hd");
    }

    #[test]
    fn local_ip_nao_e_vazio() {
        assert!(!local_ip().is_empty());
    }
}

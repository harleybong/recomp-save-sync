//! Servidor HTTP do sync — port de `server.py` da versão antiga em Python.
//!
//! O servidor é o "cofre" central: guarda a cópia mais recente de cada
//! save em `store/<game_id>/` e um histórico de versões em
//! `store/<game_id>/.versions/`. Ele NÃO toca na pasta do jogo
//! diretamente; quem copia entre a pasta do jogo e o store é o watcher
//! / sync manual (ver `sync_core::apply_plan_local`).
//!
//! Endpoints (JSON, exceto download que devolve bytes):
//! - `GET  /api/ping` -> `{"ok": true, "app": ..., "games": [...]}`
//! - `GET  /api/manifest?game=<id>` -> `{"files": [FileEntry...]}`
//! - `GET  /api/download?game=<id>&file=<rel>` -> bytes do arquivo
//! - `POST /api/upload?game=<id>&file=<rel>` -> body = bytes; guarda versão antiga
//! - `GET  /api/versions?game=<id>` -> lista de versões guardadas
//! - `GET  /api/restore?game=<id>&version=<ts>&file=<rel>` -> bytes de uma versão
//! - `GET  /api/initial?game=<id>` -> `{"done": bool, "source": ...}`
//! - `POST /api/initial?game=<id>` -> body JSON `{"done": bool, "source": ...}`
//!
//! Autenticação: se `token` estiver configurado, o cliente tem de
//! mandar o header `X-Sync-Token: <token>`; sem ele, qualquer pedido
//! é recusado com 401 — incluindo `/api/ping`, como no Python (o
//! `do_GET`/`do_POST` verificam a autenticação antes de qualquer rota).

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use tiny_http::{Header, Method, Response, Server};

use crate::initial;
use crate::log::{LogFn, OnMarkerFn};
use crate::sync_core::{self, VERSION};

/// Porta HTTP do servidor.
pub const PORT: u16 = 8765;

/// Rejeita `..` e caminhos absolutos — nunca sair da pasta do jogo.
pub fn safe_rel(rel: &str) -> Option<String> {
    if rel.is_empty() || rel.starts_with('/') || rel.starts_with('\\') {
        return None;
    }
    if rel.split(['/', '\\']).any(|part| part == "..") {
        return None;
    }
    if rel.contains('\\') {
        Some(rel.replace('\\', "/"))
    } else {
        Some(rel.to_string())
    }
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn json_response(code: u16, obj: &serde_json::Value) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(obj).unwrap_or_else(|_| b"{}".to_vec());
    Response::from_data(body)
        .with_status_code(code)
        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap())
}

/// Resposta com o arquivo em fluxo (otimização 5): o tiny_http lê
/// do disco em blocos, sem o arquivo inteiro na memória. O tamanho
/// vai no Content-Length a partir do metadata.
fn file_response(code: u16, file: fs::File) -> Response<fs::File> {
    Response::from_file(file)
        .with_status_code(code)
        .with_header(
            Header::from_bytes(&b"Content-Type"[..], &b"application/octet-stream"[..]).unwrap(),
        )
}

/// Estado partilhado do servidor (o `SyncServer` do Python).
pub struct SyncServer {
    pub store_root: PathBuf,
    pub token: String,
    pub games: Vec<String>,
    pub log: LogFn,
    /// `on_marker(game_id)`: chamado quando o celular publica/apaga a
    /// escolha do sync inicial (POST /api/initial) — a UI do PC
    /// atualiza o cartão logo, sem esperar pelo tick do reconciler.
    pub on_marker: OnMarkerFn,
    server: Mutex<Option<Arc<Server>>>,
    stop: Mutex<bool>,
}

impl SyncServer {
    pub fn new(
        store_root: PathBuf,
        token: String,
        games: Vec<String>,
        log: LogFn,
        on_marker: OnMarkerFn,
    ) -> Arc<Self> {
        Arc::new(SyncServer {
            store_root,
            token,
            games,
            log,
            on_marker,
            server: Mutex::new(None),
            stop: Mutex::new(false),
        })
    }

    pub fn game_dir(&self, game_id: &str) -> PathBuf {
        self.store_root.join(game_id)
    }

    fn check_auth(&self, req: &tiny_http::Request) -> bool {
        if self.token.is_empty() {
            return true;
        }
        req.headers()
            .iter()
            .any(|h| h.field.equiv("X-Sync-Token") && h.value.as_str() == self.token)
    }

    /// Arranca o servidor numa thread (como `start_thread` do Python).
    /// Bloqueia a thread atual com `serve_forever` se chamado
    /// diretamente — ver `serve`.
    pub fn start(
        self: &Arc<Self>,
        host: &str,
        port: u16,
    ) -> std::io::Result<std::thread::JoinHandle<()>> {
        let server = Server::http(format!("{host}:{port}"))
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let server = Arc::new(server);
        *self.server.lock().unwrap() = Some(server.clone());
        (self.log)(&format!(
            "[server] a ouvir em {host}:{port} (store: {})",
            self.store_root.display()
        ));
        let this = Arc::clone(self);
        let handle = std::thread::Builder::new()
            .name("recomp-server".to_string())
            .spawn(move || this.serve_loop(server))?;
        Ok(handle)
    }

    fn serve_loop(&self, server: Arc<Server>) {
        for req in server.incoming_requests() {
            if *self.stop.lock().unwrap() {
                break;
            }
            self.handle(req);
        }
    }

    /// Para o servidor (como `stop()` do Python).
    pub fn stop(&self) {
        *self.stop.lock().unwrap() = true;
        if let Some(server) = self.server.lock().unwrap().take() {
            server.unblock();
        }
    }

    fn handle(&self, mut req: tiny_http::Request) {
        let method = req.method().clone();
        let url = req.url().to_string();
        let (path, query) = match url.split_once('?') {
            Some((p, q)) => (p.to_string(), q.to_string()),
            None => (url.clone(), String::new()),
        };
        let params = parse_query(&query);
        let game = params.get("game").cloned().unwrap_or_default();

        // O Python verifica a autenticação ANTES de qualquer rota
        // (incluindo /api/ping).
        if !self.check_auth(&req) {
            let _ = req.respond(json_response(
                401,
                &serde_json::json!({"error": "token inválido"}),
            ));
            return;
        }

        match (method, path.as_str()) {
            (Method::Get, "/api/ping") => {
                let _ = req.respond(json_response(
                    200,
                    &serde_json::json!({
                        "ok": true,
                        "app": "recomp-save-sync",
                        "version": VERSION,
                        "games": self.games,
                        "time": now_secs(),
                    }),
                ));
            }
            (Method::Get, "/api/initial") => {
                if !self.games.contains(&game) {
                    let _ = req.respond(json_response(
                        404,
                        &serde_json::json!({"error": "jogo desconhecido"}),
                    ));
                    return;
                }
                match initial::read_marker(&self.store_root, &game) {
                    None => {
                        let _ = req.respond(json_response(
                            200,
                            &serde_json::json!({"done": false, "source": null}),
                        ));
                    }
                    Some(m) => {
                        let _ = req.respond(json_response(
                            200,
                            &serde_json::json!({"done": m.done, "source": m.source}),
                        ));
                    }
                }
            }
            (Method::Get, "/api/manifest") => {
                if !self.games.contains(&game) {
                    let _ = req.respond(json_response(
                        404,
                        &serde_json::json!({"error": "jogo desconhecido"}),
                    ));
                    return;
                }
                let files = sync_core::manifest(&self.game_dir(&game), None);
                let _ = req.respond(json_response(200, &serde_json::json!({"files": files})));
            }
            (Method::Get, "/api/download") => {
                if !self.games.contains(&game) {
                    let _ = req.respond(json_response(
                        404,
                        &serde_json::json!({"error": "jogo desconhecido"}),
                    ));
                    return;
                }
                let rel = match params.get("file").and_then(|f| safe_rel(f)) {
                    Some(r) => r,
                    None => {
                        let _ = req.respond(json_response(
                            400,
                            &serde_json::json!({"error": "file inválido"}),
                        ));
                        return;
                    }
                };
                let f = self.game_dir(&game).join(&rel);
                match fs::File::open(&f) {
                    Ok(file) => {
                        let _ = req.respond(file_response(200, file));
                    }
                    Err(_) => {
                        let _ = req.respond(json_response(
                            404,
                            &serde_json::json!({"error": "arquivo não encontrado"}),
                        ));
                    }
                }
            }
            (Method::Get, "/api/versions") => {
                if !self.games.contains(&game) {
                    let _ = req.respond(json_response(
                        404,
                        &serde_json::json!({"error": "jogo desconhecido"}),
                    ));
                    return;
                }
                let vdir = self.game_dir(&game).join(".versions");
                let mut versions: Vec<String> = Vec::new();
                if let Ok(rd) = fs::read_dir(&vdir) {
                    for e in rd.flatten() {
                        if e.path().is_dir() {
                            versions.push(e.file_name().to_string_lossy().into_owned());
                        }
                    }
                }
                versions.sort();
                versions.reverse();
                let _ = req.respond(json_response(
                    200,
                    &serde_json::json!({"versions": versions}),
                ));
            }
            (Method::Get, "/api/restore") => {
                if !self.games.contains(&game) {
                    let _ = req.respond(json_response(
                        404,
                        &serde_json::json!({"error": "jogo desconhecido"}),
                    ));
                    return;
                }
                let rel = params.get("file").and_then(|f| safe_rel(f));
                let ver = params.get("version").cloned().unwrap_or_default();
                let (Some(rel), true) = (rel, !ver.is_empty()) else {
                    let _ = req.respond(json_response(
                        400,
                        &serde_json::json!({"error": "parâmetros inválidos"}),
                    ));
                    return;
                };
                let f = self.game_dir(&game).join(".versions").join(&ver).join(&rel);
                match fs::File::open(&f) {
                    Ok(file) => {
                        let _ = req.respond(file_response(200, file));
                    }
                    Err(_) => {
                        let _ = req.respond(json_response(
                            404,
                            &serde_json::json!({"error": "versão não encontrada"}),
                        ));
                    }
                }
            }
            (Method::Post, "/api/initial") => {
                if !self.games.contains(&game) {
                    let _ = req.respond(json_response(
                        404,
                        &serde_json::json!({"error": "jogo desconhecido"}),
                    ));
                    return;
                }
                let mut raw = Vec::new();
                if req.as_reader().read_to_end(&mut raw).is_err() {
                    let _ = req.respond(json_response(
                        400,
                        &serde_json::json!({"error": "JSON inválido"}),
                    ));
                    return;
                }
                let body: serde_json::Value =
                    serde_json::from_slice(&raw).unwrap_or(serde_json::json!({}));
                let source = body.get("source").and_then(|v| v.as_str());
                match source {
                    None => {
                        initial::delete_marker(&self.store_root, &game);
                        if let Some(cb) = &self.on_marker {
                            cb(&game);
                        }
                        let _ = req.respond(json_response(
                            200,
                            &serde_json::json!({"ok": true, "done": false, "source": null}),
                        ));
                    }
                    Some(src) if src != "pc" && src != "android" => {
                        let _ = req.respond(json_response(
                            400,
                            &serde_json::json!({"error": "source inválido"}),
                        ));
                    }
                    Some(src) => {
                        let m = initial::write_marker(
                            &self.store_root,
                            &game,
                            body.get("done").and_then(|v| v.as_bool()).unwrap_or(false),
                            Some(src),
                        );
                        if let Some(cb) = &self.on_marker {
                            cb(&game);
                        }
                        let _ = req.respond(json_response(
                            200,
                            &serde_json::json!({"ok": true, "done": m.done, "source": m.source}),
                        ));
                    }
                }
            }
            (Method::Post, "/api/upload") => {
                if !self.games.contains(&game) {
                    let _ = req.respond(json_response(
                        404,
                        &serde_json::json!({"error": "jogo desconhecido"}),
                    ));
                    return;
                }
                let rel = match params.get("file").and_then(|f| safe_rel(f)) {
                    Some(r) => r,
                    None => {
                        let _ = req.respond(json_response(
                            400,
                            &serde_json::json!({"error": "file inválido"}),
                        ));
                        return;
                    }
                };
                // Upload em fluxo (otimização 5): grava em
                // temporário com buffer de 64 KiB, guarda a versão
                // antiga e só então renomeia. Upload cortado a
                // meio nunca substitui o arquivo bom.
                let esperado = req.body_length();
                let gdir = self.game_dir(&game);
                let dest = gdir.join(&rel);
                if let Some(parent) = dest.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let tmp = dest.with_file_name(format!(
                    "{}.upload-tmp",
                    dest.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "file".to_string())
                ));
                let gravado = (|| -> std::io::Result<u64> {
                    use std::io::Write as _;
                    let leitor = req.as_reader();
                    let mut arquivo = fs::File::create(&tmp)?;
                    let mut buf = [0u8; 64 * 1024];
                    let mut total: u64 = 0;
                    loop {
                        let n = leitor.read(&mut buf)?;
                        if n == 0 {
                            break;
                        }
                        arquivo.write_all(&buf[..n])?;
                        total += n as u64;
                    }
                    drop(arquivo);
                    if let Some(esperado) = esperado {
                        if total != esperado as u64 {
                            return Err(std::io::Error::new(
                                std::io::ErrorKind::UnexpectedEof,
                                "upload cortado",
                            ));
                        }
                    }
                    Ok(total)
                })();
                let resultado = gravado.and_then(|total| {
                    if dest.is_file() {
                        // Guarda a versão antiga antes de sobrescrever.
                        let stamp = sync_core::timestamp_now();
                        let vdest = gdir.join(".versions").join(stamp).join(&rel);
                        if let Some(parent) = vdest.parent() {
                            let _ = fs::create_dir_all(parent);
                        }
                        let _ = fs::copy(&dest, &vdest);
                    }
                    fs::rename(&tmp, &dest)?;
                    Ok(total)
                });
                match resultado {
                    Ok(total) => {
                        (self.log)(&format!("[http] upload {game}/{rel} ({total} bytes)"));
                        if let Some(m) = initial::read_marker(&self.store_root, &game) {
                            if m.source.as_deref() == Some("android") && !m.done {
                                (self.log)(&format!(
                                    "[http] upload inicial do celular recebido ({game}/{rel}) — o reconciler copia para a pasta do jogo"
                                ));
                            }
                        }
                        let _ = req.respond(json_response(
                            200,
                            &serde_json::json!({"ok": true, "rel": rel, "size": total}),
                        ));
                    }
                    Err(e) => {
                        let _ = fs::remove_file(&tmp);
                        let _ = req.respond(json_response(
                            500,
                            &serde_json::json!({"error": format!("não consegui guardar: {e}")}),
                        ));
                    }
                }
            }
            _ => {
                let _ = req.respond(json_response(
                    404,
                    &serde_json::json!({"error": "rota desconhecida"}),
                ));
            }
        }
    }
}

/// Parse simples de query string (`a=1&b=2`), com percent-decoding
/// mínimo (o Python usa `parse_qs`; aqui chega o essencial para
/// `game`, `file` e `version`).
fn parse_query(query: &str) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        out.insert(url_decode(k), url_decode(v));
    }
    out
}

fn url_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b as char);
                    i += 3;
                    continue;
                }
                out.push('%');
                i += 1;
            }
            b'+' => {
                out.push(' ');
                i += 1;
            }
            b => {
                out.push(b as char);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_rel_rejeita_fuga() {
        assert_eq!(safe_rel("a/b.sav").as_deref(), Some("a/b.sav"));
        assert!(safe_rel("../fora").is_none());
        assert!(safe_rel("a/../../fora").is_none());
        assert!(safe_rel("/absoluto").is_none());
        assert!(safe_rel("").is_none());
        assert_eq!(safe_rel("a\\b.sav").as_deref(), Some("a/b.sav"));
    }

    #[test]
    fn parse_query_basico() {
        let q = parse_query("game=windwaker-hd&file=a%2Fb.sav&version=20261209-101500");
        assert_eq!(q["game"], "windwaker-hd");
        assert_eq!(q["file"], "a/b.sav");
        assert_eq!(q["version"], "20261209-101500");
    }
}

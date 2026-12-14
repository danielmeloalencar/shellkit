//! Protocolo `shell://` — a ponte JS↔Rust (SPEC 6.1, spike S2).
//!
//! Rotas:
//! - `GET  shell://app/...`  → serve o bundle (diretório em dev).
//! - `POST shell://rpc/<ns>.<método>` → corpo JSON, resposta envelope
//!   `{ok:true,result}` / `{ok:false,error:{code,message}}`. Exige token de
//!   capacidade (header `x-shellkit-token`), exceto `shell.hello` (o
//!   handshake É quem entrega o token). Sem token → HTTP 403.
//! - `GET  shell://events?since=<seq>` → long-poll: segura até haver
//!   eventos ou 100 ms, devolve os eventos com `seq > since` como array
//!   JSON. Sem token → 403.
//!
//! O token NUNCA é logado; o corpo de `session.authenticate` também não.
//!
//! Fontes (ledger "S2 reconferência", servo@b58f3fe6):
//! - trait/tipos: `servo::protocol_handler` (components/servo/lib.rs:142-153)
//! - template handler: `components/net/protocols/data.rs`
//! - dreno do corpo: `components/net/fetch/methods.rs` (`handle_allowcert_request`)
//! - status: `components/shared/net/http_status.rs` (`new_raw`)

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::future::Future;
use std::path::{Component, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use http::HeaderValue;
use net_traits::request::{BodyChunkRequest, BodyChunkResponse};
use servo::protocol_handler::{
    DoneChannel, FetchContext, HttpStatus, ProtocolHandler, Request, ResourceFetchTiming, Response,
    ResponseBody,
};
use shellkit_protocol::{
    errors, methods, HelloResult, RpcErr, RpcOk, ShellEvent, PROTOCOL_VERSION,
};
use zeroize::Zeroize;

pub type RpcResult = Result<serde_json::Value, RpcErr>;
type RpcFn = Arc<dyn Fn(&ShellState, serde_json::Value) -> RpcResult + Send + Sync>;

const TOKEN_HEADER: &str = "x-shellkit-token";
/// Limite do long-poll: devolve o que houver após isto (array possivelmente
/// vazio; o JS refaz o poll).
const EVENTS_POLL_DEADLINE: Duration = Duration::from_millis(100);
/// Tick do long-poll.
const EVENTS_POLL_TICK: Duration = Duration::from_millis(5);
/// Teto da fila de eventos do spike (sem trim; 60 ev/s × 30 s = 1800).
const EVENTS_QUEUE_CAP: usize = 100_000;

/// Estado compartilhado da ponte: assets, seq, tokens, snapshot, eventos e
/// tabela de métodos RPC. `Clone` por `Arc`.
pub struct ShellState {
    assets_dir: PathBuf,
    embedded_index: Option<&'static str>,
    seq: AtomicU64,
    tokens: Mutex<HashSet<String>>,
    snapshot: Mutex<serde_json::Value>,
    expected_password: String,
    events: Mutex<VecDeque<ShellEvent>>,
    events_overflow: AtomicU64,
    rpc_methods: Mutex<BTreeMap<String, RpcFn>>,
}

impl ShellState {
    pub fn new(assets_dir: impl Into<PathBuf>, expected_password: &str) -> Arc<Self> {
        Self::with_assets(assets_dir.into(), None, expected_password)
    }

    /// Assets estáticos embutidos no binário: somente `/` e `/index.html` são
    /// servidos, sem fallback para um diretório de desenvolvimento.
    pub fn new_embedded(index: &'static str, expected_password: &str) -> Arc<Self> {
        Self::with_assets(PathBuf::new(), Some(index), expected_password)
    }

    fn with_assets(
        assets_dir: PathBuf,
        embedded_index: Option<&'static str>,
        expected_password: &str,
    ) -> Arc<Self> {
        let state = Arc::new(Self {
            assets_dir,
            embedded_index,
            seq: AtomicU64::new(0),
            tokens: Mutex::new(HashSet::new()),
            snapshot: Mutex::new(serde_json::json!({})),
            expected_password: expected_password.to_string(),
            events: Mutex::new(VecDeque::new()),
            events_overflow: AtomicU64::new(0),
            rpc_methods: Mutex::new(BTreeMap::new()),
        });
        state.register_default_methods();
        state
    }

    pub fn register_method(&self, name: &str, f: RpcFn) {
        self.rpc_methods.lock().unwrap().insert(name.to_string(), f);
    }

    fn register_default_methods(&self) {
        // shell.hello: handshake; entrega token de capacidade.
        self.register_method(
            methods::HELLO,
            Arc::new(|state: &ShellState, _params| {
                let token = state.new_token_registered();
                let hello = HelloResult {
                    protocol_version: PROTOCOL_VERSION.to_string(),
                    seq: state.seq.load(Ordering::Relaxed),
                    snapshot: state.snapshot.lock().unwrap().clone(),
                    token,
                };
                Ok(serde_json::to_value(hello).unwrap())
            }),
        );
        // session.authenticate: recebe/usa/zera a senha; corpo nunca logado.
        self.register_method(
            methods::AUTHENTICATE,
            Arc::new(|state: &ShellState, params| {
                let mut password = params
                    .get("password")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let ok = password == state.expected_password;
                password.zeroize();
                if ok {
                    Ok(serde_json::json!({ "authenticated": true }))
                } else {
                    Err(RpcErr::new(errors::UNAUTHORIZED, "senha incorreta"))
                }
            }),
        );
    }

    fn new_token(&self) -> String {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).expect("getrandom disponível no Linux");
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn token_valid(&self, token: &str) -> bool {
        self.tokens.lock().unwrap().contains(token)
    }

    fn new_token_registered(&self) -> String {
        let token = self.new_token();
        self.tokens.lock().unwrap().insert(token.clone());
        token
    }

    pub fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Empurra um evento (chamado pelo lado Rust/harness).
    pub fn push_event(&self, kind: &str, payload: serde_json::Value) -> ShellEvent {
        let event = ShellEvent {
            seq: self.next_seq(),
            kind: kind.to_string(),
            payload,
        };
        let mut queue = self.events.lock().unwrap();
        if queue.len() >= EVENTS_QUEUE_CAP {
            self.events_overflow.fetch_add(1, Ordering::Relaxed);
            queue.pop_front();
        }
        queue.push_back(event.clone());
        event
    }

    pub fn events_overflow(&self) -> u64 {
        self.events_overflow.load(Ordering::Relaxed)
    }

    /// Eventos com `seq > since`, em ordem.
    pub fn events_since(&self, since: u64) -> Vec<ShellEvent> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| e.seq > since)
            .cloned()
            .collect()
    }

    pub fn set_snapshot(&self, snapshot: serde_json::Value) {
        *self.snapshot.lock().unwrap() = snapshot;
    }

    /// Cópia do snapshot compartilhado (leituras e RPCs de serviço, M5).
    pub fn snapshot(&self) -> serde_json::Value {
        self.snapshot.lock().unwrap().clone()
    }

    /// Despacha um método RPC já com o token validado pelo chamador.
    pub fn dispatch(&self, name: &str, params: serde_json::Value) -> RpcResult {
        let f = self.rpc_methods.lock().unwrap().get(name).cloned();
        match f {
            Some(f) => f(self, params),
            None => Err(RpcErr::new(
                errors::NOT_FOUND,
                format!("método RPC desconhecido: {name}"),
            )),
        }
    }
}

/// Drena o corpo IPC de um POST (padrão `handle_allowcert_request`,
/// methods.rs:1061-1098, em loop até `Done`).
fn drain_body(request: &mut Request) -> Vec<u8> {
    let Some(body) = request.body.as_ref() else {
        return Vec::new();
    };
    let stream = body.clone_stream();
    let mut stream = stream.lock();
    let Some(requester) = stream.as_mut() else {
        return Vec::new();
    };
    let (tx, rx) = ipc_channel::ipc::channel().expect("canal IPC local");
    if requester.send(BodyChunkRequest::Connect(tx)).is_err() {
        return Vec::new();
    }
    if requester.send(BodyChunkRequest::Chunk).is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    loop {
        let message = match rx.recv() {
            Ok(m) => m,
            Err(_) => break,
        };
        match message {
            BodyChunkResponse::Chunk(bytes) => {
                out.extend_from_slice(&bytes);
                // O protocolo pede UM chunk por pedido (fetch spec:
                // transmit body): pedir o próximo (ou o Done) senão trava.
                if requester.send(BodyChunkRequest::Chunk).is_err() {
                    break;
                }
            }
            BodyChunkResponse::Done | BodyChunkResponse::Error => break,
        }
    }
    out
}

fn json_response(
    url: servo::ServoUrl,
    timing: ResourceFetchTiming,
    body: serde_json::Value,
) -> Response {
    let mut response = Response::new(url, timing);
    response.status = HttpStatus::default();
    response.headers.insert(
        http::header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    *response.body.lock() =
        ResponseBody::Done(serde_json::to_vec(&body).unwrap_or_else(|_| b"{}".to_vec()));
    response
}

fn error_response(
    url: servo::ServoUrl,
    timing: ResourceFetchTiming,
    status: u16,
    code: &str,
    message: impl Into<String>,
) -> Response {
    let mut response = Response::new(url, timing);
    response.status = HttpStatus::new_raw(status, b"error".to_vec());
    response.headers.insert(
        http::header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    *response.body.lock() =
        ResponseBody::Done(serde_json::to_vec(&RpcErr::new(code, message)).unwrap());
    response
}

fn mime_for(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// Handler do protocolo `shell://`.
#[derive(Clone)]
pub struct ShellProtocolHandler {
    pub state: Arc<ShellState>,
}

impl ProtocolHandler for ShellProtocolHandler {
    fn is_fetchable(&self) -> bool {
        true
    }

    fn load<'a>(
        &'a self,
        request: &'a mut Request,
        _done_chan: &mut DoneChannel,
        _context: &FetchContext,
    ) -> Pin<Box<dyn Future<Output = Response> + Send + 'a>> {
        let url = request.current_url();
        let timing = ResourceFetchTiming::new(request.timing_type());
        let host = url.host_str().unwrap_or("").to_string();
        let path = url.path().to_string();
        let query = url.query().map(str::to_string);
        let method = request.method.as_str().to_string();
        let token = request
            .headers
            .get(TOKEN_HEADER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        match (method.as_str(), host.as_str()) {
            ("GET", "app") => {
                if let Some(index) = self.state.embedded_index {
                    if path == "/" || path == "/index.html" {
                        let mut response = Response::new(url, timing);
                        response.status = HttpStatus::default();
                        response.headers.insert(
                            http::header::CONTENT_TYPE,
                            HeaderValue::from_static("text/html; charset=utf-8"),
                        );
                        *response.body.lock() = ResponseBody::Done(index.as_bytes().to_vec());
                        return Box::pin(std::future::ready(response));
                    }
                    return Box::pin(std::future::ready(error_response(
                        url,
                        timing,
                        404,
                        errors::NOT_FOUND,
                        "o desktop embutido só possui index.html",
                    )));
                }
                let file_path = self.resolve_asset(&path);
                match file_path {
                    Some(file) => match std::fs::read(&file) {
                        Ok(bytes) => {
                            let mut response = Response::new(url, timing);
                            response.status = HttpStatus::default();
                            response.headers.insert(
                                http::header::CONTENT_TYPE,
                                HeaderValue::from_str(mime_for(&file))
                                    .expect("MIME estático válido"),
                            );
                            *response.body.lock() = ResponseBody::Done(bytes);
                            Box::pin(std::future::ready(response))
                        }
                        Err(_) => Box::pin(std::future::ready(error_response(
                            url,
                            timing,
                            404,
                            errors::NOT_FOUND,
                            "arquivo não encontrado",
                        ))),
                    },
                    None => Box::pin(std::future::ready(error_response(
                        url,
                        timing,
                        404,
                        errors::NOT_FOUND,
                        "recurso não encontrado",
                    ))),
                }
            }
            ("POST", "rpc") => {
                // A URL é shell://rpc/<ns>.<método>: o host "rpc" não entra
                // no path; o método é o path sem a barra inicial.
                let name = path.trim_start_matches('/').to_string();
                // Handshake isento de token (é ele quem o emite).
                if name != methods::HELLO {
                    let Some(token) = token.filter(|t| self.state.token_valid(t)) else {
                        return Box::pin(std::future::ready(error_response(
                            url,
                            timing,
                            403,
                            errors::UNAUTHORIZED,
                            "token de capacidade ausente ou inválido",
                        )));
                    };
                    let _ = token;
                }
                let body = drain_body(request);
                let params: serde_json::Value = if body.is_empty() {
                    serde_json::json!({})
                } else {
                    serde_json::from_slice(&body).unwrap_or_else(|_| serde_json::json!({}))
                };
                let state = self.state.clone();
                Box::pin(async move {
                    match state.dispatch(&name, params) {
                        Ok(result) => json_response(
                            url,
                            timing,
                            serde_json::to_value(RpcOk::new(result)).unwrap(),
                        ),
                        Err(err) => {
                            let status = if err.error.code == errors::UNAUTHORIZED {
                                403
                            } else {
                                200
                            };
                            let mut response = Response::new(url, timing);
                            response.status = HttpStatus::new_raw(status, b"error".to_vec());
                            response.headers.insert(
                                http::header::CONTENT_TYPE,
                                HeaderValue::from_static("application/json"),
                            );
                            *response.body.lock() =
                                ResponseBody::Done(serde_json::to_vec(&err).unwrap());
                            response
                        }
                    }
                })
            }
            ("GET", "events") => {
                let Some(token) = token.filter(|t| self.state.token_valid(t)) else {
                    return Box::pin(std::future::ready(error_response(
                        url,
                        timing,
                        403,
                        errors::UNAUTHORIZED,
                        "token de capacidade ausente ou inválido",
                    )));
                };
                let _ = token;
                let since: u64 = query
                    .as_deref()
                    .and_then(|q| {
                        q.split('&').find_map(|pair| {
                            let (k, v) = pair.split_once('=')?;
                            if k == "since" {
                                v.parse().ok()
                            } else {
                                None
                            }
                        })
                    })
                    .unwrap_or(0);
                let state = self.state.clone();
                Box::pin(async move {
                    let deadline = Instant::now() + EVENTS_POLL_DEADLINE;
                    loop {
                        let events = state.events_since(since);
                        if !events.is_empty() || Instant::now() >= deadline {
                            return json_response(url, timing, serde_json::json!(events));
                        }
                        tokio::time::sleep(EVENTS_POLL_TICK).await;
                    }
                })
            }
            _ => Box::pin(std::future::ready(error_response(
                url,
                timing,
                404,
                errors::NOT_FOUND,
                format!("rota shell:// desconhecida: {method} {host}{path}"),
            ))),
        }
    }
}

impl ShellProtocolHandler {
    /// Resolve `shell://app/<path>` contra o diretório de assets, sem
    /// path traversal. `""` ou `"/"` ⇒ `index.html`.
    fn resolve_asset(&self, path: &str) -> Option<PathBuf> {
        let mut candidate = PathBuf::new();
        for component in PathBuf::from(path).components() {
            match component {
                Component::Normal(part) => candidate.push(part),
                // A raiz da URL ("/") não vira componente de disco; ignorar.
                Component::RootDir | Component::CurDir => {}
                // Recusa ParentDir/Prefix: sem path traversal.
                _ => return None,
            }
        }
        if candidate.as_os_str().is_empty() {
            candidate.push("index.html");
        }
        let full = self.state.assets_dir.join(candidate);
        if full.is_file() {
            Some(full)
        } else {
            None
        }
    }
}

/// Escapa U+2028/U+2029 para embutir JSON em script (SPEC 6.1): esses
/// códigos são quebra de linha em JS mas não em JSON.
pub fn escape_js_line_separators(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for ch in json.chars() {
        match ch {
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_separadores_de_linha() {
        let json = r#"{"a":"x y z"}"#;
        let escaped = escape_js_line_separators(json);
        assert!(escaped.contains("\\u2028"));
        assert!(escaped.contains("\\u2029"));
        assert!(!escaped.contains('\u{2028}'));
    }

    #[test]
    fn eventos_sem_perda_e_seq_monotonico() {
        let state = ShellState::new("/tmp", "x");
        for i in 0..10 {
            state.push_event("tick", serde_json::json!(i));
        }
        let evs = state.events_since(5);
        assert_eq!(evs.len(), 5);
        assert_eq!(evs[0].seq, 6);
        assert_eq!(state.events_overflow(), 0);
    }

    #[test]
    fn token_invalido_e_negado() {
        let state = ShellState::new("/tmp", "x");
        assert!(!state.token_valid("abc"));
    }
}

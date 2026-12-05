//! Tipos da ponte JS↔Rust do shellkit — fonte única de verdade (SPEC 6.1).
//!
//! Definidos uma vez em Rust; os tipos TypeScript são gerados por ts-rs
//! (`cargo test -p shellkit-protocol` com `TS_RS_EXPORT_DIR` aponta para
//! `packages/core/src/generated/`). O core JS recusa `protocolVersion` com
//! major diferente.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Versão semântica do protocolo da ponte. O core JS recusa major diferente.
pub const PROTOCOL_VERSION: &str = "1.0.0";

/// Nomes de método RPC (namespace.método), SPEC 6.1.
pub mod methods {
    /// Handshake: devolve `{protocolVersion, seq, snapshot, token}`.
    pub const HELLO: &str = "shell.hello";
    /// Segredo: recebe/usa/zera a senha; corpo nunca logado.
    pub const AUTHENTICATE: &str = "session.authenticate";
}

/// Códigos de erro estáveis da ponte (o TS depende deles).
pub mod errors {
    pub const UNAUTHORIZED: &str = "unauthorized";
    pub const NOT_FOUND: &str = "not_found";
    pub const INVALID_PARAMS: &str = "invalid_params";
    pub const INTERNAL: &str = "internal";
}

/// Resultado do handshake `shell.hello`.
#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[ts(export, export_to = "protocol.ts")]
pub struct HelloResult {
    pub protocol_version: String,
    #[ts(type = "number")]
    pub seq: u64,
    pub snapshot: serde_json::Value,
    /// Token de capacidade por WebView (SPEC 4.5); acompanha toda requisição
    /// seguinte; nunca vai para log.
    pub token: String,
}

/// Erro RPC com código estável.
#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[ts(export, export_to = "protocol.ts")]
pub struct RpcError {
    pub code: String,
    pub message: String,
}

/// Resposta RPC de sucesso: `{ok: true, result}`.
#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[ts(export, export_to = "protocol.ts")]
pub struct RpcOk {
    pub ok: bool,
    pub result: serde_json::Value,
}

/// Resposta RPC de falha: `{ok: false, error: {code, message}}`.
#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[ts(export, export_to = "protocol.ts")]
pub struct RpcErr {
    pub ok: bool,
    pub error: RpcError,
}

impl RpcOk {
    pub fn new(result: serde_json::Value) -> Self {
        Self { ok: true, result }
    }
}

impl RpcErr {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: RpcError {
                code: code.to_string(),
                message: message.into(),
            },
        }
    }
}

/// Evento Rust→JS com número de sequência (lacuna de seq ⇒ novo snapshot).
#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[ts(export, export_to = "protocol.ts")]
pub struct ShellEvent {
    /// Sequência monotônica. Em JSON viaja como number (seguro até 2^53);
    /// o override `#[ts(type = "number")]` evita o `bigint` que ts-rs gera
    /// por padrão para u64 (mentiria em runtime: `JSON.parse` devolve number).
    #[ts(type = "number")]
    pub seq: u64,
    pub kind: String,
    pub payload: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_serializa_no_formato_da_spec() {
        let ok = serde_json::to_value(RpcOk::new(serde_json::json!({"a": 1}))).unwrap();
        assert_eq!(ok, serde_json::json!({"ok": true, "result": {"a": 1}}));
        let err = serde_json::to_value(RpcErr::new(errors::UNAUTHORIZED, "sem token")).unwrap();
        assert_eq!(
            err,
            serde_json::json!({"ok": false, "error": {"code": "unauthorized", "message": "sem token"}})
        );
    }

    #[test]
    fn hello_roundtrip() {
        let hello = HelloResult {
            protocol_version: PROTOCOL_VERSION.to_string(),
            seq: 42,
            snapshot: serde_json::json!({"volume": 50}),
            token: "abc".to_string(),
        };
        let json = serde_json::to_string(&hello).unwrap();
        let back: HelloResult = serde_json::from_str(&json).unwrap();
        assert_eq!(back.seq, 42);
        assert_eq!(back.protocol_version, "1.0.0");
    }
}

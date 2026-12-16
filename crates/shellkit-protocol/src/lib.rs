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

/// Tipos de domínio do catálogo de capacidades do SDK-DX v2 §3 (A–I; [P] fica
/// fora até novo ADR). Fonte única: o Rust publica o snapshot com estas formas;
/// o TS é gerado por ts-rs (`cargo test -p shellkit-protocol` com
/// `TS_RS_EXPORT_DIR`). Domínio ausente no snapshot = `None` ⇒ o hook devolve
/// `status: 'unavailable'` / `supported: false` (SPEC 7.3, nunca lança).
pub mod domain {
    use serde::{Deserialize, Serialize};
    use std::collections::BTreeMap;
    use ts_rs::TS;

    // --- A. Apps e lançamento ---
    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct AppEntry {
        pub id: String,
        pub name: String,
        pub description: Option<String>,
        pub icon: Option<String>,
        pub categories: Vec<String>,
        pub exec: String,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct AppsState {
        pub all: Vec<AppEntry>,
        pub by_category: BTreeMap<String, Vec<String>>,
        pub recent: Vec<String>,
        pub running: Vec<String>,
        pub pinned: Vec<String>,
    }

    // --- B. Janelas e workspaces ---
    #[derive(Clone, Copy, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct WindowGeometry {
        pub x: f64,
        pub y: f64,
        pub width: f64,
        pub height: f64,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct WindowSnapshot {
        pub id: String,
        pub title: Option<String>,
        #[serde(rename = "appId")]
        #[ts(rename = "appId")]
        pub app_id: Option<String>,
        pub workspace: String,
        pub output: String,
        pub geometry: WindowGeometry,
        pub focused: bool,
        pub minimized: bool,
        pub maximized: bool,
        pub fullscreen: bool,
        pub urgency: bool,
        #[ts(type = "number | null")]
        pub pid: Option<u32>,
        pub icon: Option<String>,
        #[ts(type = "number")]
        pub z: u64,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct WorkspaceEntry {
        pub id: String,
        pub name: String,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct WorkspacesState {
        pub list: Vec<WorkspaceEntry>,
        pub active: String,
    }

    // --- C. Monitores, brilho, night light, tema, wallpaper ---
    #[derive(Clone, Copy, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct OutputMode {
        pub width: i32,
        pub height: i32,
        pub refresh_mhz: i32,
    }

    #[derive(Clone, Copy, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct OutputPosition {
        pub x: i32,
        pub y: i32,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct OutputInfo {
        pub id: String,
        pub make: String,
        pub model: String,
        pub modes: Vec<OutputMode>,
        pub current_mode: Option<OutputMode>,
        pub scale: f64,
        pub position: OutputPosition,
        pub active: bool,
        pub primary: bool,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct OutputsState {
        pub list: Vec<OutputInfo>,
        pub layout: String,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct BrightnessState {
        pub supported: bool,
        pub value: f64,
        pub outputs: BTreeMap<String, f64>,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct NightLightState {
        pub supported: bool,
        pub enabled: bool,
        pub temperature: u32,
        pub schedule: Option<String>,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct ThemeState {
        pub scheme: String,
        pub follow_system: bool,
        pub accent: Option<String>,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct WallpaperState {
        pub path: Option<String>,
        pub mode: String,
        pub outputs: BTreeMap<String, String>,
    }

    // --- D. Rede ---
    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct ConnectivityState {
        pub online: bool,
        pub level: String,
        #[serde(rename = "type")]
        #[ts(rename = "type")]
        pub kind: String,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct WifiNetwork {
        pub ssid: String,
        pub signal: u8,
        pub security: String,
        pub known: bool,
        pub active: bool,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct WifiState {
        pub present: bool,
        pub enabled: bool,
        pub networks: Vec<WifiNetwork>,
        pub active: Option<String>,
        pub saved: Vec<String>,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct EthernetDevice {
        pub id: String,
        pub connected: bool,
        pub carrier: bool,
        pub speed_mbps: Option<u32>,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct EthernetState {
        pub present: bool,
        pub devices: Vec<EthernetDevice>,
    }

    // --- E. Bluetooth ---
    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct BluetoothDevice {
        pub id: String,
        pub name: String,
        pub kind: String,
        pub paired: bool,
        pub connected: bool,
        pub battery: Option<u8>,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct BluetoothPairingState {
        pub device: String,
        // Código como string para não perder zeros à esquerda.
        pub passkey: Option<String>,
        pub response_required: bool,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct BluetoothState {
        pub present: bool,
        pub powered: bool,
        pub discovering: bool,
        pub devices: Vec<BluetoothDevice>,
        // Solicitação pendente do agente do shell; exige resposta do usuário.
        pub pairing: Option<BluetoothPairingState>,
    }

    // --- F. Áudio ---
    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct AudioNode {
        pub id: String,
        pub name: String,
        pub kind: String,
        pub volume: f64,
        pub muted: bool,
        pub default: bool,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct AudioStream {
        pub id: String,
        pub app_id: Option<String>,
        pub name: String,
        pub volume: f64,
        pub muted: bool,
        pub node_id: String,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct AudioState {
        pub present: bool,
        pub nodes: Vec<AudioNode>,
        pub streams: Vec<AudioStream>,
    }

    // --- G. Energia ---
    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct BatteryState {
        pub present: bool,
        pub percent: Option<f64>,
        pub state: Option<String>,
        pub time_to_empty_min: Option<u32>,
        pub time_to_full_min: Option<u32>,
        pub ac_online: bool,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct PowerState {
        pub battery: BatteryState,
        pub profile: String,
        pub profiles: Vec<String>,
    }

    // --- H. Notificações, tray, clipboard ---
    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct NotificationAction {
        pub id: String,
        pub label: String,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct Notification {
        pub id: u32,
        pub app_name: String,
        pub title: String,
        pub body: String,
        pub icon: Option<String>,
        pub actions: Vec<NotificationAction>,
        #[ts(type = "number")]
        pub time: u64,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct NotificationsState {
        pub list: Vec<Notification>,
        pub dnd: bool,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct TrayMenuEntry {
        pub id: String,
        pub label: String,
        pub enabled: bool,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct TrayItem {
        pub id: String,
        pub title: String,
        pub icon: Option<String>,
        pub menu: Vec<TrayMenuEntry>,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct TrayState {
        pub items: Vec<TrayItem>,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct ClipboardState {
        pub mimetypes: Vec<String>,
        pub content: Option<String>,
    }

    // --- I. Sessão, idle, input, atalhos ---
    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct UserInfo {
        pub name: String,
        pub real_name: Option<String>,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct SessionSnapshot {
        pub state: String,
        pub user: Option<UserInfo>,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct IdleState {
        pub idle: bool,
        pub inhibited: bool,
        #[ts(type = "number")]
        pub since_ms: u64,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct KeyboardLayout {
        pub id: String,
        pub name: String,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct InputState {
        pub layouts: Vec<KeyboardLayout>,
        pub active_layout: String,
        pub repeat_delay_ms: i32,
        pub repeat_rate: i32,
        pub pointer_speed: f64,
        pub natural_scroll: bool,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct ShortcutBinding {
        pub chord: String,
        pub action_id: String,
    }

    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct ShortcutsState {
        pub registered: Vec<ShortcutBinding>,
    }

    // --- Raiz do snapshot ---
    /// Raiz publicada pelo shellkitd / MockDesktop. `None` = domínio
    /// indisponível nesta sessão (hardware ausente ou serviço não implementado).
    #[derive(Clone, Debug, Deserialize, Serialize, TS)]
    #[ts(export, export_to = "protocol.ts")]
    pub struct ShellSnapshot {
        pub windows: BTreeMap<String, WindowSnapshot>,
        pub apps: AppsState,
        pub session: SessionSnapshot,
        pub workspaces: Option<WorkspacesState>,
        pub outputs: Option<OutputsState>,
        pub brightness: Option<BrightnessState>,
        pub night_light: Option<NightLightState>,
        pub theme: Option<ThemeState>,
        pub wallpaper: Option<WallpaperState>,
        pub connectivity: Option<ConnectivityState>,
        pub wifi: Option<WifiState>,
        pub ethernet: Option<EthernetState>,
        pub bluetooth: Option<BluetoothState>,
        pub audio: Option<AudioState>,
        pub power: Option<PowerState>,
        pub notifications: Option<NotificationsState>,
        pub tray: Option<TrayState>,
        pub clipboard: Option<ClipboardState>,
        pub idle: Option<IdleState>,
        pub input: Option<InputState>,
        pub shortcuts: Option<ShortcutsState>,
    }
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

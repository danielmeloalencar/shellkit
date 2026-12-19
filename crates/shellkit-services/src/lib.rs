//! Read-only system service snapshots.
//!
//! Scope and verdict criteria: `docs/spikes/S5/PLAN.md`.
//! APIs used here are listed in `docs/API-LEDGER.md` (section S5) and were
//! verified against the zbus 6.6.0 source vendorized from `Cargo.lock` (R1/R9).

pub mod audio;
pub mod bluetooth;
pub mod notifications;
pub mod portals;
pub mod screenshot;
pub mod settings_portal;
pub mod tray;

pub use audio::{
    AudioActionError, AudioNodeReading, AudioSnapshot, AudioStreamReading, move_audio_stream,
    read_audio, set_audio_default_input, set_audio_default_output, set_audio_mute,
    set_audio_stream_mute, set_audio_stream_volume, set_audio_volume, start_audio_watcher,
};
pub use bluetooth::{
    AGENT_CAPABILITY as BLUETOOTH_AGENT_CAPABILITY, AGENT_PATH as BLUETOOTH_AGENT_PATH,
    BluetoothPairingAgent, BluetoothPairingRequest,
};
pub use notifications::{
    NOTIFICATIONS_NAME, NOTIFICATIONS_PATH, NotificationChangeListener, NotificationRecord,
    NotificationsServer, NotificationsService, serve as serve_notifications, spawn_emit_action,
    spawn_emit_closed, start_notifications_service,
};
pub use portals::{
    BACKEND_NAME, CaptureRequest, FileAnswer, FileChooser, FileChooserMode, FileChooserRequest,
    FileFilter, OBJECT_PATH, PortalQueue, PortalRequest, PortalService, start_portal_service,
    start_portal_service_with_capture,
};
pub use screenshot::Screenshot;
pub use settings_portal::{SettingsPortal, update_settings, update_settings_async};

/// Posse estrita de nome well-known (padrão do bloco de portais, ADR-0023):
/// `DO_NOT_QUEUE` (nunca toma o nome de ninguém) e somente `PrimaryOwner`
/// significa `owned=true`. O default do zbus é permissivo
/// (`ALLOW_REPLACEMENT|REPLACE_EXISTING|DO_NOT_QUEUE`, vendor
/// fdo/dbus.rs:91-94) e respostas `InQueue`/`Exists` NÃO são posse.
pub async fn request_owned_name(conn: &Connection, name: &str) -> zbus::Result<bool> {
    let reply = conn
        .request_name_with_flags(name, zbus::fdo::RequestNameFlags::DO_NOT_QUEUE)
        .await;
    match reply {
        Ok(zbus::fdo::RequestNameReply::PrimaryOwner) => Ok(true),
        Ok(_) => Ok(false),
        Err(zbus::Error::NameTaken) => Ok(false),
        Err(error) => Err(error),
    }
}
pub use tray::{
    TrayItemRecord, TrayMenuEntryRecord, TrayService, TrayWatcher, WATCHER_NAME, start_tray_service,
};

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use zbus::proxy::{Builder, CacheProperties};
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Proxy, Variant};

const NM: &str = "org.freedesktop.NetworkManager";
const NM_ROOT: &str = "/org/freedesktop/NetworkManager";
const NM_DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const NM_WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const NM_AP: &str = "org.freedesktop.NetworkManager.AccessPoint";
const NM_SETTINGS: &str = "org.freedesktop.NetworkManager.Settings";
const NM_SETTINGS_PATH: &str = "/org/freedesktop/NetworkManager/Settings";
const NM_SETTINGS_CONNECTION: &str = "org.freedesktop.NetworkManager.Settings.Connection";
/// `NM_DEVICE_TYPE_WIFI` (domicile `networkmanager-wifi.ts:39`).
const NM_DEVICE_TYPE_WIFI: u32 = 2;
const BLUEZ: &str = "org.bluez";
const BLUEZ_ADAPTER: &str = "org.bluez.Adapter1";
const BLUEZ_DEVICE: &str = "org.bluez.Device1";
const BLUEZ_BATTERY: &str = "org.bluez.Battery1";
const BLUEZ_AGENT_MANAGER: &str = "org.bluez.AgentManager1";
const DBUS_OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";
const UPOWER: &str = "org.freedesktop.UPower";
const UPOWER_ROOT: &str = "/org/freedesktop/UPower";
const UPOWER_DEVICE: &str = "org.freedesktop.UPower.Device";

/// `status` from SPEC 7.3: absent hardware is never an error to the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceStatus {
    Loading,
    Ready,
    Unavailable,
}

/// One service's reading. `supported: false` comes with a reason, never a throw.
#[derive(Debug, Clone, Serialize)]
pub struct Service<T> {
    pub status: ServiceStatus,
    pub supported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl<T> Service<T> {
    fn ready(data: T) -> Self {
        Self {
            status: ServiceStatus::Ready,
            supported: true,
            data: Some(data),
            reason: None,
        }
    }

    fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            status: ServiceStatus::Unavailable,
            supported: false,
            data: None,
            reason: Some(reason.into()),
        }
    }
}

fn failed<T>(what: &str, error: impl std::fmt::Display) -> Service<T> {
    Service::unavailable(format!("{what}: {error}"))
}

#[derive(Debug, Clone, Serialize)]
pub struct WifiNetworkReading {
    pub ssid: String,
    /// 0 through 100, straight from `Strength`.
    pub signal: u8,
    pub secured: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct WifiReading {
    /// False when NetworkManager has no Wi-Fi device (`DeviceType == 2`).
    pub present: bool,
    pub enabled: bool,
    pub networks: Vec<WifiNetworkReading>,
    pub active: Option<String>,
    /// SSIDs de perfis salvos no NetworkManager, lidos sem expor segredos.
    pub saved: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkSnapshot {
    /// NM connectivity state: unknown, none, portal, limited, full.
    pub connectivity: &'static str,
    pub state: u32,
    pub networking_enabled: bool,
    pub wireless_enabled: bool,
    /// None when the device/access-point objects could not be read.
    pub wifi: Option<WifiReading>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BluetoothDeviceReading {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub paired: bool,
    pub connected: bool,
    pub battery: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BluetoothSnapshot {
    /// `org.bluez` has a name owner on the system bus but is not activated here.
    pub present: bool,
    pub powered: bool,
    pub discovering: bool,
    pub devices: Vec<BluetoothDeviceReading>,
    /// Pergunta pendente do NOSSO agente; nunca é preenchida por suposição.
    pub pairing: Option<BluetoothPairingRequest>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatteryReading {
    /// UPower `Type`/`State` 0 mean unknown (no battery on this machine).
    pub present: bool,
    pub percent: Option<f64>,
    pub state: &'static str,
    pub time_to_empty_min: Option<u32>,
    pub time_to_full_min: Option<u32>,
    pub ac_online: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PowerSnapshot {
    pub on_battery: bool,
    pub lid_is_closed: bool,
    pub upower_version: String,
    pub active_profile: Option<String>,
    /// None when the UPower display device could not be read.
    pub battery: Option<BatteryReading>,
    /// Profiles list is not read yet; a profile id is, via `ActiveProfile`.
    pub profiles: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrightnessSnapshot {
    pub device: String,
    pub kind: String,
    pub level: f64,
}

/// Night light lido de `org.gnome.SettingsDaemon.Color` (session bus).
/// `schedule` fica de fora até haver leitura real do esquema de agendamento.
#[derive(Debug, Clone, Serialize)]
pub struct NightLightSnapshot {
    pub active: bool,
    pub temperature: u32,
}

/// Preferência de tema do sistema (gsettings). `scheme` usa os mesmos valores
/// da ação `theme.setScheme`: `light`, `dark` ou `auto`.
#[derive(Debug, Clone, Serialize)]
pub struct ThemeSnapshot {
    pub scheme: String,
    pub follow_system: bool,
    pub accent: Option<String>,
}

/// Converte o valor bruto de `color-scheme` sem inventar preferência.
fn theme_scheme(value: &str, accent: Option<String>) -> ThemeSnapshot {
    let (scheme, follow_system) = match value {
        "prefer-dark" => ("dark", false),
        "prefer-light" => ("light", false),
        // `default` (e qualquer valor desconhecido) segue o sistema — nunca
        // vira "dark" por palpite.
        _ => ("auto", true),
    };
    ThemeSnapshot {
        scheme: scheme.into(),
        follow_system,
        accent,
    }
}

/// Lê uma chave gsettings; erro vira `supported: false` com razão, não throw.
fn gsettings(schema: &str, key: &str) -> Result<String, String> {
    let output = std::process::Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .map_err(|error| format!("gsettings {schema} {key}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "gsettings {schema} {key}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim()
        .trim_matches('\'')
        .to_string())
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionSnapshot {
    pub handle_lid_switch: String,
    pub block_inhibited: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct NotificationSnapshot {
    /// Current owner of `org.freedesktop.Notifications`, e.g. `:1.38`.
    pub owner: String,
    /// The compositor owns this name only in its own session (M5, not S5).
    pub owned_by_shellkit: bool,
    /// Ativas no NOSSO servidor; vazio quando não somos o dono (a lista de
    /// outra sessão nunca é publicada).
    pub list: Vec<notifications::NotificationRecord>,
    pub dnd: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TraySnapshot {
    /// `org.freedesktop.StatusNotifierWatcher` is not running in this session.
    pub watcher_present: bool,
    /// Verdadeiro somente quando o NOSSO watcher tem o nome da sessão.
    pub owned_by_shellkit: bool,
    /// Itens lidos do NOSSO watcher; vazio quando não somos o dono.
    pub items: Vec<tray::TrayItemRecord>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppsSnapshot {
    pub count: usize,
    pub sample: Vec<String>,
}

/// Every service, read in one pass. Serialize this directly for evidence.
#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub network: Service<NetworkSnapshot>,
    pub bluetooth: Service<BluetoothSnapshot>,
    pub power: Service<PowerSnapshot>,
    pub brightness: Service<BrightnessSnapshot>,
    pub night_light: Service<NightLightSnapshot>,
    pub theme: Service<ThemeSnapshot>,
    pub session: Service<SessionSnapshot>,
    pub notifications: Service<NotificationSnapshot>,
    pub tray: Service<TraySnapshot>,
    pub audio: Service<AudioSnapshot>,
    pub apps: Service<AppsSnapshot>,
}

impl Snapshot {
    /// Snapshot inicial com todos os serviços indisponíveis — usado no
    /// boot para não bloquear o loop principal em `collect()` síncrono.
    /// A thread de serviços preenche com dados reais logo depois.
    pub fn loading() -> Self {
        Self {
            network: Service::unavailable("não carregado"),
            bluetooth: Service::unavailable("não carregado"),
            power: Service::unavailable("não carregado"),
            brightness: Service::unavailable("não carregado"),
            night_light: Service::unavailable("não carregado"),
            theme: Service::unavailable("não carregado"),
            session: Service::unavailable("não carregado"),
            notifications: Service::unavailable("não carregado"),
            tray: Service::unavailable("não carregado"),
            audio: Service::unavailable("não carregado"),
            apps: Service::unavailable("não carregado"),
        }
    }
}

/// Uma leitura de domínio pronta para publicação imediata (Fase 1d/M5).
/// Cada variante carrega o `Service<T>` real; a web recebe `state.set` por
/// domínio assim que a leitura termina, sem esperar o snapshot inteiro.
#[derive(Debug, Clone, Serialize)]
pub enum ServiceUpdate {
    Network(Service<NetworkSnapshot>),
    Bluetooth(Service<BluetoothSnapshot>),
    Power(Service<PowerSnapshot>),
    Brightness(Service<BrightnessSnapshot>),
    NightLight(Service<NightLightSnapshot>),
    Theme(Service<ThemeSnapshot>),
    Session(Service<SessionSnapshot>),
    Notifications(Service<NotificationSnapshot>),
    Tray(Service<TraySnapshot>),
    Audio(Service<AudioSnapshot>),
    Apps(Service<AppsSnapshot>),
}

impl ServiceUpdate {
    /// Domínios do contrato que esta leitura alimenta. `network` alimenta
    /// `connectivity` **e** `wifi`; `session`/`apps` não são domínios da ponte
    /// (são do compositor/catálogo) e por isso não geram `state.set`.
    pub fn domains(&self) -> &'static [&'static str] {
        match self {
            Self::Network(_) => &["connectivity", "wifi"],
            Self::Bluetooth(_) => &["bluetooth"],
            Self::Power(_) => &["power"],
            Self::Brightness(_) => &["brightness"],
            Self::NightLight(_) => &["night_light"],
            Self::Theme(_) => &["theme"],
            Self::Session(_) | Self::Apps(_) => &[],
            Self::Notifications(_) => &["notifications"],
            Self::Tray(_) => &["tray"],
            Self::Audio(_) => &["audio"],
        }
    }

    /// Publica a leitura no snapshot autoritativo do Rust.
    pub fn apply(&self, snapshot: &mut Snapshot) {
        match self {
            Self::Network(value) => snapshot.network = value.clone(),
            Self::Bluetooth(value) => snapshot.bluetooth = value.clone(),
            Self::Power(value) => snapshot.power = value.clone(),
            Self::Brightness(value) => snapshot.brightness = value.clone(),
            Self::NightLight(value) => snapshot.night_light = value.clone(),
            Self::Theme(value) => snapshot.theme = value.clone(),
            Self::Session(value) => snapshot.session = value.clone(),
            Self::Notifications(value) => snapshot.notifications = value.clone(),
            Self::Tray(value) => snapshot.tray = value.clone(),
            Self::Audio(value) => snapshot.audio = value.clone(),
            Self::Apps(value) => snapshot.apps = value.clone(),
        }
    }

    /// Notificação em tempo real (Fase 1e): monta o domínio a partir do
    /// estado REAL do nosso servidor, sem copiar lista de outra sessão.
    pub fn notifications(owner: String, list: Vec<NotificationRecord>, dnd: bool) -> Self {
        Self::Notifications(Service {
            status: ServiceStatus::Ready,
            supported: true,
            data: Some(NotificationSnapshot {
                owner,
                owned_by_shellkit: true,
                list,
                dnd,
            }),
            reason: None,
        })
    }
}

/// Build an uncached proxy: cached properties would freeze values from a
/// service that does not emit `PropertiesChanged` (domicile decision, S5 plan).
async fn uncached<'a>(
    conn: &'a Connection,
    destination: &'a str,
    path: &'a str,
    interface: &'a str,
) -> zbus::Result<Proxy<'a>> {
    Builder::new(conn)
        .destination(destination)
        .path(path)
        .interface(interface)
        .cache_properties(CacheProperties::No)
        .build()
        .await
}

/// Names currently on the bus. Checking a name here does not activate a service.
async fn list_names(conn: &Connection) -> zbus::Result<Vec<String>> {
    let dbus = uncached(
        conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await?;
    dbus.call("ListNames", &()).await
}

/// Guarda de presença: `ListNames` não ativa serviço. Chamada antes de qualquer
/// método em um nome que pode estar ausente (Fase 1a/M5).
async fn name_present(conn: &Connection, name: &str) -> zbus::Result<bool> {
    Ok(list_names(conn).await?.iter().any(|entry| entry == name))
}

/// Connectivity value from `NMConnectivityState` (domicile `connectivityOf`).
pub fn connectivity_label(value: u32) -> &'static str {
    match value {
        0 => "unknown",
        1 => "none",
        2 => "portal",
        3 => "limited",
        4 => "full",
        _ => "unknown",
    }
}

async fn read_network(conn: &Result<Connection, zbus::Error>) -> Service<NetworkSnapshot> {
    let conn = match conn {
        Ok(conn) => conn,
        Err(error) => return failed("system bus", error),
    };
    match name_present(conn, NM).await {
        Ok(true) => {}
        Ok(false) => return Service::unavailable("NetworkManager ausente no system bus"),
        Err(error) => return failed("ListNames", error),
    }
    let proxy = match uncached(conn, NM, NM_ROOT, NM).await {
        Ok(proxy) => proxy,
        Err(error) => return failed("NetworkManager proxy", error),
    };
    let (connectivity, state, networking, wireless) = read_network_properties(&proxy).await;
    match (connectivity, state, networking, wireless) {
        (Ok(connectivity), Ok(state), Ok(networking), Ok(wireless)) => {
            let wifi = read_wifi(conn, &proxy, wireless).await;
            Service::ready(NetworkSnapshot {
                connectivity: connectivity_label(connectivity),
                state,
                networking_enabled: networking,
                wireless_enabled: wireless,
                wifi,
            })
        }
        (Err(error), ..) => failed("Connectivity", error),
        (_, Err(error), ..) => failed("State", error),
        (_, _, Err(error), ..) => failed("NetworkingEnabled", error),
        (_, _, _, Err(error)) => failed("WirelessEnabled", error),
    }
}

/// Four property reads, kept in one place so error attribution stays explicit.
async fn read_network_properties(
    proxy: &Proxy<'_>,
) -> (
    zbus::Result<u32>,
    zbus::Result<u32>,
    zbus::Result<bool>,
    zbus::Result<bool>,
) {
    (
        proxy.get_property("Connectivity").await,
        proxy.get_property("State").await,
        proxy.get_property("NetworkingEnabled").await,
        proxy.get_property("WirelessEnabled").await,
    )
}

/// Saved Wi-Fi profiles, without reading secrets. A hotspot that this machine
/// serves (`mode=ap`) is not a network to join or forget as a client.
async fn saved_wifi_entries(
    conn: &Connection,
) -> Result<Vec<(OwnedObjectPath, String)>, zbus::Error> {
    let settings = uncached(conn, NM, NM_SETTINGS_PATH, NM_SETTINGS).await?;
    let profiles: Vec<OwnedObjectPath> = settings.call("ListConnections", &()).await?;
    let mut entries = Vec::new();
    for profile in profiles {
        let connection = uncached(conn, NM, profile.as_str(), NM_SETTINGS_CONNECTION).await?;
        let raw: HashMap<String, HashMap<String, zbus::OwnedVariant>> =
            connection.call("GetSettings", &()).await?;
        let Some(wireless) = raw.get("802-11-wireless") else {
            continue;
        };
        let Some(variant) = wireless.get("ssid") else {
            continue;
        };
        let Ok(bytes) = Vec::<u8>::try_from(variant.clone()) else {
            continue;
        };
        let ssid = String::from_utf8_lossy(&bytes).into_owned();
        if ssid.is_empty() {
            continue;
        }
        if let Some(mode) = wireless.get("mode")
            && String::try_from(mode.clone()).unwrap_or_default() == "ap"
        {
            continue;
        }
        entries.push((profile, ssid));
    }
    Ok(entries)
}

/// Wi-Fi device and access points, following domicile's NetworkManager
/// reading (`networkmanager-wifi.ts:243-347`). No scan or write is issued.
async fn read_wifi(conn: &Connection, root: &Proxy<'_>, enabled: bool) -> Option<WifiReading> {
    let saved = saved_wifi_entries(conn)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|(_, ssid)| ssid)
        .collect::<Vec<_>>();
    let devices: Vec<OwnedObjectPath> = root.call("GetDevices", &()).await.ok()?;
    let mut wifi_device: Option<OwnedObjectPath> = None;
    for path in devices {
        let device = uncached(conn, NM, path.as_str(), NM_DEVICE).await.ok()?;
        let device_type: u32 = device.get_property("DeviceType").await.ok()?;
        if device_type == NM_DEVICE_TYPE_WIFI {
            wifi_device = Some(path);
            break;
        }
    }
    let Some(device) = wifi_device else {
        return Some(WifiReading {
            present: false,
            enabled,
            networks: Vec::new(),
            active: None,
            saved,
        });
    };
    let wireless = uncached(conn, NM, device.as_str(), NM_WIRELESS)
        .await
        .ok()?;
    let points: Vec<OwnedObjectPath> = wireless.get_property("AccessPoints").await.ok()?;
    let active_ap: OwnedObjectPath = wireless.get_property("ActiveAccessPoint").await.ok()?;
    let mut networks = Vec::new();
    for point in points {
        // NetworkManager pode remover o AP entre a lista e cada Get. O objeto
        // obsoleto é ignorado; os demais continuam publicados (prova real com
        // AccessPoint/11 e /12 desaparecendo, 2026-12-15).
        let Ok(proxy) = uncached(conn, NM, point.as_str(), NM_AP).await else {
            continue;
        };
        let (Ok(ssid), Ok(strength), Ok(flags), Ok(wpa), Ok(rsn)) = (
            proxy.get_property::<Vec<u8>>("Ssid").await,
            proxy.get_property::<u8>("Strength").await,
            proxy.get_property::<u32>("Flags").await,
            proxy.get_property::<u32>("WpaFlags").await,
            proxy.get_property::<u32>("RsnFlags").await,
        ) else {
            continue;
        };
        let name = String::from_utf8_lossy(&ssid).into_owned();
        if name.is_empty() {
            continue; // hidden network: no honest name to publish
        }
        networks.push(WifiNetworkReading {
            active: point == active_ap,
            ssid: name,
            signal: strength.min(100),
            secured: (flags & 1) != 0 || wpa != 0 || rsn != 0,
        });
    }
    let active = networks
        .iter()
        .find(|network| network.active)
        .map(|network| network.ssid.clone());
    Some(WifiReading {
        present: true,
        enabled,
        networks,
        active,
        saved,
    })
}

/// Falha de uma ação de rede. `NoWirelessDevice` é separado para o RPC
/// responder `not_found` em vez de transformar hardware ausente em sucesso.
#[derive(Debug)]
pub enum NetworkActionError {
    Unavailable(String),
    NoWirelessDevice,
    NoBluetoothAdapter,
    NoBluetoothDevice(String),
    NoPairingRequest(String),
    NoActiveConnection,
    NoSavedProfile(String),
    PasswordRequired(String),
    Rejected(String),
}

/// Grava o rádio lógico no NetworkManager do sistema. A propriedade existe
/// mesmo sem placa Wi-Fi; escrever o valor atual é uma prova idempotente.
pub async fn set_wifi_enabled(enabled: bool) -> Result<bool, NetworkActionError> {
    let conn = Connection::system()
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let root = uncached(&conn, NM, NM_ROOT, NM)
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    root.set_property("WirelessEnabled", enabled)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    // O valor publicado é o que o daemon tem após a escrita, nunca um
    // otimismo da UI ou a suposição de que o pedido foi aplicado.
    root.get_property("WirelessEnabled")
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))
}

async fn first_wifi_device(
    conn: &Connection,
) -> Result<Option<OwnedObjectPath>, NetworkActionError> {
    let root = uncached(conn, NM, NM_ROOT, NM)
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let devices: Vec<OwnedObjectPath> = root
        .call("GetDevices", &())
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    for path in devices {
        let device = uncached(conn, NM, path.as_str(), NM_DEVICE)
            .await
            .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
        let device_type: u32 = device
            .get_property("DeviceType")
            .await
            .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
        if device_type == NM_DEVICE_TYPE_WIFI {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

/// Solicita uma varredura ao primeiro dispositivo Wi-Fi real. O retorno só
/// confirma que `RequestScan` foi aceito; conclusão é sinalizada por LastScan.
pub async fn request_wifi_scan() -> Result<(), NetworkActionError> {
    let conn = Connection::system()
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let Some(device) = first_wifi_device(&conn).await? else {
        return Err(NetworkActionError::NoWirelessDevice);
    };
    let wireless = uncached(&conn, NM, device.as_str(), NM_WIRELESS)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let options = std::collections::HashMap::<String, zbus::OwnedVariant>::new();
    wireless
        .call("RequestScan", &(options,))
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))
}

pub fn set_wifi_enabled_blocking(enabled: bool) -> Result<bool, NetworkActionError> {
    zbus::block_on(set_wifi_enabled(enabled))
}

pub fn request_wifi_scan_blocking() -> Result<(), NetworkActionError> {
    zbus::block_on(request_wifi_scan())
}

/// Sai da rede Wi-Fi atual pelo método `Disconnect` do dispositivo real.
pub async fn disconnect_wifi() -> Result<(), NetworkActionError> {
    let conn = Connection::system()
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let Some(device) = first_wifi_device(&conn).await? else {
        return Err(NetworkActionError::NoWirelessDevice);
    };
    let wireless = uncached(&conn, NM, device.as_str(), NM_WIRELESS)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let active: OwnedObjectPath = wireless
        .get_property("ActiveAccessPoint")
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    if active.as_str() == "/" {
        return Err(NetworkActionError::NoActiveConnection);
    }
    // `Disconnect` pertence a Device, não a Device.Wireless.
    let device_proxy = uncached(&conn, NM, device.as_str(), NM_DEVICE)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    device_proxy
        .call("Disconnect", &())
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))
}

async fn wifi_access_point(
    conn: &Connection,
    device: &OwnedObjectPath,
    ssid: &str,
) -> Result<Option<(OwnedObjectPath, bool)>, NetworkActionError> {
    let wireless = uncached(conn, NM, device.as_str(), NM_WIRELESS)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let points: Vec<OwnedObjectPath> = wireless
        .get_property("AccessPoints")
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    for point in points {
        let proxy = uncached(conn, NM, point.as_str(), NM_AP)
            .await
            .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
        let bytes = Vec::<u8>::try_from(
            proxy
                .get_property::<zbus::OwnedVariant>("Ssid")
                .await
                .map_err(|error| NetworkActionError::Rejected(error.to_string()))?,
        )
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
        if String::from_utf8_lossy(&bytes) != ssid {
            continue;
        }
        let flags: u32 = proxy
            .get_property("Flags")
            .await
            .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
        let wpa: u32 = proxy
            .get_property("WpaFlags")
            .await
            .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
        let rsn: u32 = proxy
            .get_property("RsnFlags")
            .await
            .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
        return Ok(Some((point, (flags & 1) != 0 || wpa != 0 || rsn != 0)));
    }
    Ok(None)
}

/// Ativa um perfil salvo; se não houver, usa AddAndActivateConnection com o
/// AP real. A senha existe apenas nesta chamada D-Bus: nunca é logada.
pub async fn connect_wifi(
    ssid: &str,
    password: Option<&str>,
) -> Result<OwnedObjectPath, NetworkActionError> {
    let conn = Connection::system()
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let Some(device) = first_wifi_device(&conn).await? else {
        return Err(NetworkActionError::NoWirelessDevice);
    };
    let profiles = saved_wifi_entries(&conn)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let root = uncached(&conn, NM, NM_ROOT, NM)
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let none = zbus::ObjectPath::from_static_str("/")
        .expect("caminho / é válido")
        .to_owned();
    for (profile, actual) in profiles {
        if actual != ssid {
            continue;
        }
        let active: OwnedObjectPath = root
            .call("ActivateConnection", &(profile, device, none))
            .await
            .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
        return Ok(active);
    }
    let Some((access_point, secured)) = wifi_access_point(&conn, &device, ssid).await? else {
        return Err(NetworkActionError::NoSavedProfile(ssid.to_owned()));
    };
    if secured && password.is_none_or(|value| value.is_empty()) {
        return Err(NetworkActionError::PasswordRequired(ssid.to_owned()));
    }
    let mut settings: HashMap<String, HashMap<String, OwnedVariant>> = HashMap::new();
    if secured {
        let mut security = HashMap::new();
        security.insert(
            "key-mgmt".to_string(),
            OwnedVariant::try_from(Variant::from("wpa-psk")).expect("variante de string sem fds"),
        );
        security.insert(
            "psk".to_string(),
            OwnedVariant::try_from(Variant::from(password.unwrap_or_default()))
                .expect("variante de string sem fds"),
        );
        settings.insert("802-11-wireless-security".to_string(), security);
    }
    let root = uncached(&conn, NM, NM_ROOT, NM)
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let (active, _profile): (OwnedObjectPath, OwnedObjectPath) = root
        .call(
            "AddAndActivateConnection",
            &(settings, device, access_point),
        )
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    Ok(active)
}

pub fn disconnect_wifi_blocking() -> Result<(), NetworkActionError> {
    zbus::block_on(disconnect_wifi())
}

pub fn connect_wifi_blocking(
    ssid: &str,
    password: Option<&str>,
) -> Result<OwnedObjectPath, NetworkActionError> {
    zbus::block_on(connect_wifi(ssid, password))
}

/// Apaga o perfil salvo de `ssid` no NetworkManager. Não lê nem retorna
/// segredos; `NoSavedProfile` é propagado como `not_found` pelo RPC.
pub async fn forget_wifi(ssid: &str) -> Result<(), NetworkActionError> {
    let conn = Connection::system()
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let profiles = saved_wifi_entries(&conn)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let Some(profile) = profiles
        .into_iter()
        .find(|(_, name)| name == ssid)
        .map(|(path, _)| path)
    else {
        return Err(NetworkActionError::NoSavedProfile(ssid.to_owned()));
    };
    let connection = uncached(&conn, NM, profile.as_str(), NM_SETTINGS_CONNECTION)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    connection
        .call("Delete", &())
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))
}

pub fn forget_wifi_blocking(ssid: &str) -> Result<(), NetworkActionError> {
    zbus::block_on(forget_wifi(ssid))
}

/// UPower device state (`org.freedesktop.UPower.Device.State`).
pub fn battery_state_label(value: u32) -> &'static str {
    match value {
        0 => "unknown",
        1 => "charging",
        2 => "discharging",
        3 => "empty",
        4 => "full",
        5 => "pending-charge",
        6 => "pending-discharge",
        _ => "unknown",
    }
}

/// UPower display device; `GetDisplayDevices` does not exist in 1.90.9.
async fn read_battery(conn: &Connection, on_battery: bool) -> Option<BatteryReading> {
    let root = uncached(conn, UPOWER, UPOWER_ROOT, UPOWER).await.ok()?;
    let display: OwnedObjectPath = root.call("GetDisplayDevice", &()).await.ok()?;
    let device = uncached(conn, UPOWER, display.as_str(), UPOWER_DEVICE)
        .await
        .ok()?;
    let kind: u32 = device.get_property("Type").await.ok()?;
    let state: u32 = device.get_property("State").await.ok()?;
    let percent: f64 = device.get_property("Percentage").await.ok()?;
    let to_empty: i64 = device.get_property("TimeToEmpty").await.ok()?;
    let to_full: i64 = device.get_property("TimeToFull").await.ok()?;
    // Type/State 0 mean "unknown" — no battery, not a 0% battery.
    let present = kind != 0 && state != 0;
    Some(BatteryReading {
        present,
        percent: present.then_some(percent),
        state: battery_state_label(state),
        time_to_empty_min: (to_empty > 0).then_some(to_empty as u32),
        time_to_full_min: (to_full > 0).then_some(to_full as u32),
        ac_online: !on_battery,
    })
}

type BluetoothObjects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedVariant>>>;

/// BlueZ vincula StartDiscovery ao cliente D-Bus que o chamou. Se essa conexão
/// fecha, o daemon encerra a descoberta; por isso ela vive até o fim do processo.
static BLUETOOTH_CONNECTION: OnceLock<Connection> = OnceLock::new();
static BLUETOOTH_INIT: Mutex<()> = Mutex::new(());
static BLUETOOTH_AGENT: OnceLock<BluetoothPairingAgent> = OnceLock::new();
static BLUETOOTH_AGENT_ERROR: OnceLock<String> = OnceLock::new();

#[allow(clippy::await_holding_lock)] // somente a inicialização; threads de serviço/RPC, nunca a UI
async fn bluetooth_connection() -> zbus::Result<&'static Connection> {
    if let Some(conn) = BLUETOOTH_CONNECTION.get() {
        return Ok(conn);
    }
    let _initializing = BLUETOOTH_INIT.lock().expect("inicialização Bluetooth");
    if let Some(conn) = BLUETOOTH_CONNECTION.get() {
        return Ok(conn);
    }
    let conn = Connection::system().await?;
    // Fase 1a: `RegisterAgent` em um nome ausente custa 25 s de ativação D-Bus
    // (`Exec=/bin/false`). `ListNames` não ativa — falha imediata e honesta.
    match name_present(&conn, BLUEZ).await {
        Ok(true) => {}
        Ok(false) => {
            return Err(zbus::Error::Failure(format!(
                "{BLUEZ} ausente no system bus"
            )));
        }
        Err(error) => return Err(error),
    }
    let agent = BluetoothPairingAgent::default();
    let agent_path = OwnedObjectPath::try_from(BLUETOOTH_AGENT_PATH).expect("path fixo válido");
    let registration = async {
        conn.object_server()
            .at(BLUETOOTH_AGENT_PATH, agent.clone())
            .await?;
        let manager = uncached(&conn, BLUEZ, "/org/bluez", BLUEZ_AGENT_MANAGER).await?;
        let _: () = manager
            .call("RegisterAgent", &(agent_path, BLUETOOTH_AGENT_CAPABILITY))
            .await?;
        Ok::<(), zbus::Error>(())
    }
    .await;
    // A descoberta não depende do agente. Pair informa o erro real se o
    // registro falhou; não cai silenciosamente no agente de outro desktop.
    match registration {
        Ok(()) => {
            let _ = BLUETOOTH_AGENT.set(agent);
        }
        Err(error) => {
            let _ = BLUETOOTH_AGENT_ERROR.set(error.to_string());
        }
    }
    // O cadeado acima garante que conexão e agente publicados sejam do mesmo
    // cliente; a segunda chamada reutiliza o valor antes de abrir outro socket.
    Ok(BLUETOOTH_CONNECTION.get_or_init(|| conn))
}

fn bluetooth_pairing_agent() -> Result<&'static BluetoothPairingAgent, NetworkActionError> {
    if let Some(error) = BLUETOOTH_AGENT_ERROR.get() {
        return Err(NetworkActionError::Unavailable(format!(
            "agente Bluetooth do Shellkit indisponível: {error}"
        )));
    }
    BLUETOOTH_AGENT.get().ok_or_else(|| {
        NetworkActionError::Unavailable("agente Bluetooth do Shellkit não registrado".to_owned())
    })
}

async fn bluetooth_objects() -> zbus::Result<BluetoothObjects> {
    let conn = bluetooth_connection().await?;
    let proxy = uncached(conn, BLUEZ, "/", DBUS_OBJECT_MANAGER).await?;
    proxy.call("GetManagedObjects", &()).await
}

fn bool_variant(value: &OwnedVariant) -> Option<bool> {
    bool::try_from(value.clone()).ok()
}

fn string_variant(value: &OwnedVariant) -> Option<String> {
    String::try_from(value.clone()).ok()
}

fn first_bluetooth_adapter(objects: &BluetoothObjects) -> Option<OwnedObjectPath> {
    objects
        .iter()
        .find(|(_, interfaces)| interfaces.contains_key(BLUEZ_ADAPTER))
        .map(|(path, _)| path.clone())
}

fn bluetooth_device(
    objects: &BluetoothObjects,
    id: &str,
) -> Result<OwnedObjectPath, NetworkActionError> {
    objects
        .iter()
        .find(|(path, interfaces)| path.as_str() == id && interfaces.contains_key(BLUEZ_DEVICE))
        .map(|(path, _)| path.clone())
        .ok_or_else(|| NetworkActionError::NoBluetoothDevice(id.to_owned()))
}

async fn read_bluetooth(conn: &Result<Connection, zbus::Error>) -> Service<BluetoothSnapshot> {
    let conn = match conn {
        Ok(conn) => conn,
        Err(error) => return failed("system bus", error),
    };
    match name_present(conn, BLUEZ).await {
        Ok(true) => {}
        Ok(false) => return Service::unavailable("org.bluez ausente no system bus"),
        Err(error) => return failed("ListNames", error),
    }
    let objects = match bluetooth_objects().await {
        Ok(objects) => objects,
        Err(error) => return failed("BlueZ ObjectManager", error),
    };
    let adapter = first_bluetooth_adapter(&objects);
    let (powered, discovering) = adapter
        .as_ref()
        .and_then(|path| objects.get(path))
        .and_then(|interfaces| interfaces.get(BLUEZ_ADAPTER))
        .map(|adapter| {
            (
                adapter
                    .get("Powered")
                    .and_then(bool_variant)
                    .unwrap_or(false),
                adapter
                    .get("Discovering")
                    .and_then(bool_variant)
                    .unwrap_or(false),
            )
        })
        .unwrap_or((false, false));
    let mut devices = Vec::new();
    for (path, interfaces) in &objects {
        let Some(device) = interfaces.get(BLUEZ_DEVICE) else {
            continue;
        };
        let paired = device.get("Paired").and_then(bool_variant).unwrap_or(false);
        let name = device
            .get("Alias")
            .or_else(|| device.get("Name"))
            .and_then(string_variant);
        // Um aparelho recém-descoberto pode ainda não ter nome resolvido.
        // O objeto Device1 é real; mostramos seu caminho até o nome chegar.
        devices.push(BluetoothDeviceReading {
            id: path.as_str().to_owned(),
            name: name.unwrap_or_else(|| path.as_str().to_owned()),
            // BlueZ não oferece um rótulo amigável de categoria aqui.
            kind: "unknown".to_owned(),
            paired,
            connected: device
                .get("Connected")
                .and_then(bool_variant)
                .unwrap_or(false),
            battery: interfaces
                .get(BLUEZ_BATTERY)
                .and_then(|battery| battery.get("Percentage"))
                .and_then(|value| u8::try_from(value.clone()).ok()),
        });
    }
    Service::ready(BluetoothSnapshot {
        present: true,
        powered,
        discovering,
        devices,
        pairing: BLUETOOTH_AGENT.get().and_then(|agent| agent.pending()),
    })
}

async fn bluetooth_adapter_action(method: &str) -> Result<bool, NetworkActionError> {
    let conn = bluetooth_connection()
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let objects = bluetooth_objects()
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let Some(adapter) = first_bluetooth_adapter(&objects) else {
        return Err(NetworkActionError::NoBluetoothAdapter);
    };
    let proxy = uncached(conn, BLUEZ, adapter.as_str(), BLUEZ_ADAPTER)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let _: () = proxy
        .call(method, &())
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    proxy
        .get_property("Discovering")
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))
}

pub async fn set_bluetooth_powered(powered: bool) -> Result<bool, NetworkActionError> {
    let conn = bluetooth_connection()
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let objects = bluetooth_objects()
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let Some(adapter) = first_bluetooth_adapter(&objects) else {
        return Err(NetworkActionError::NoBluetoothAdapter);
    };
    let proxy = uncached(conn, BLUEZ, adapter.as_str(), BLUEZ_ADAPTER)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    proxy
        .set_property("Powered", powered)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    proxy
        .get_property("Powered")
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))
}

pub async fn start_bluetooth_discovery() -> Result<bool, NetworkActionError> {
    bluetooth_adapter_action("StartDiscovery").await
}

pub async fn stop_bluetooth_discovery() -> Result<bool, NetworkActionError> {
    bluetooth_adapter_action("StopDiscovery").await
}

/// Inicia Pair somente num Device1 presente no ObjectManager. A chamada espera
/// o agente e o BlueZ; a confirmação chega por `respond_bluetooth_pairing`.
pub async fn pair_bluetooth_device(id: &str) -> Result<bool, NetworkActionError> {
    let conn = bluetooth_connection()
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let agent = bluetooth_pairing_agent()?;
    let objects = bluetooth_objects()
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let device = bluetooth_device(&objects, id)?;
    let proxy = uncached(conn, BLUEZ, device.as_str(), BLUEZ_DEVICE)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let result: zbus::Result<()> = proxy.call("Pair", &()).await;
    agent.clear(id);
    result.map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    proxy
        .get_property("Paired")
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))
}

/// Responde à pergunta do nosso Agent1; não chama Pair uma segunda vez.
pub async fn respond_bluetooth_pairing(id: &str, accepted: bool) -> Result<(), NetworkActionError> {
    bluetooth_connection()
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    if bluetooth_pairing_agent()?.respond(id, accepted) {
        Ok(())
    } else {
        Err(NetworkActionError::NoPairingRequest(id.to_owned()))
    }
}

/// Remove o Device1 do adaptador dono do path, apagando o bonding no BlueZ.
/// A operação só acontece por chamada explícita de `bluetooth.forget`.
pub async fn forget_bluetooth_device(id: &str) -> Result<(), NetworkActionError> {
    let conn = bluetooth_connection()
        .await
        .map_err(|error| NetworkActionError::Unavailable(error.to_string()))?;
    let objects = bluetooth_objects()
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let device = bluetooth_device(&objects, id)?;
    let adapter = device
        .as_str()
        .rsplit_once("/dev_")
        .and_then(|(adapter, _)| OwnedObjectPath::try_from(adapter).ok())
        .ok_or_else(|| NetworkActionError::NoBluetoothDevice(id.to_owned()))?;
    let proxy = uncached(conn, BLUEZ, adapter.as_str(), BLUEZ_ADAPTER)
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    let _: () = proxy
        .call("RemoveDevice", &(device,))
        .await
        .map_err(|error| NetworkActionError::Rejected(error.to_string()))?;
    Ok(())
}

pub fn set_bluetooth_powered_blocking(powered: bool) -> Result<bool, NetworkActionError> {
    zbus::block_on(set_bluetooth_powered(powered))
}

pub fn start_bluetooth_discovery_blocking() -> Result<bool, NetworkActionError> {
    zbus::block_on(start_bluetooth_discovery())
}

pub fn stop_bluetooth_discovery_blocking() -> Result<bool, NetworkActionError> {
    zbus::block_on(stop_bluetooth_discovery())
}

pub fn pair_bluetooth_device_blocking(id: &str) -> Result<bool, NetworkActionError> {
    zbus::block_on(pair_bluetooth_device(id))
}

pub fn respond_bluetooth_pairing_blocking(
    id: &str,
    accepted: bool,
) -> Result<(), NetworkActionError> {
    zbus::block_on(respond_bluetooth_pairing(id, accepted))
}

pub fn forget_bluetooth_device_blocking(id: &str) -> Result<(), NetworkActionError> {
    zbus::block_on(forget_bluetooth_device(id))
}

async fn read_power(conn: &Result<Connection, zbus::Error>) -> Service<PowerSnapshot> {
    let conn = match conn {
        Ok(conn) => conn,
        Err(error) => return failed("system bus", error),
    };
    match name_present(conn, UPOWER).await {
        Ok(true) => {}
        Ok(false) => return Service::unavailable("UPower ausente no system bus"),
        Err(error) => return failed("ListNames", error),
    }
    let upower = match uncached(
        conn,
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower",
        "org.freedesktop.UPower",
    )
    .await
    {
        Ok(proxy) => proxy,
        Err(error) => return failed("UPower proxy", error),
    };
    let on_battery: bool = match upower.get_property("OnBattery").await {
        Ok(value) => value,
        Err(error) => return failed("OnBattery", error),
    };
    let lid_is_closed: bool = match upower.get_property("LidIsClosed").await {
        Ok(value) => value,
        Err(error) => return failed("LidIsClosed", error),
    };
    let version: String = match upower.get_property("DaemonVersion").await {
        Ok(value) => value,
        Err(error) => return failed("DaemonVersion", error),
    };
    let profiles = match name_present(conn, "net.hadess.PowerProfiles").await {
        Ok(true) => uncached(
            conn,
            "net.hadess.PowerProfiles",
            "/net/hadess/PowerProfiles",
            "net.hadess.PowerProfiles",
        )
        .await
        .ok(),
        Ok(false) => None, // perfil é opcional; ausência não invalida a leitura
        Err(_) => None,
    };
    let (active_profile, available_profiles) = match profiles {
        Some(proxy) => {
            let active = proxy.get_property("ActiveProfile").await.ok();
            let entries: Vec<HashMap<String, OwnedVariant>> =
                proxy.get_property("Profiles").await.unwrap_or_default();
            let names = entries
                .iter()
                .filter_map(|entry| entry.get("Profile"))
                .filter_map(string_variant)
                .collect();
            (active, names)
        }
        None => (None, Vec::new()),
    };
    Service::ready(PowerSnapshot {
        on_battery,
        lid_is_closed,
        upower_version: version,
        active_profile,
        battery: read_battery(conn, on_battery).await,
        profiles: available_profiles,
    })
}

/// Erro de perfil de energia: daemon inalcançável (não existe na sessão, bus
/// falhou) versus daemon alcançável que recusou o valor.
#[derive(Debug)]
pub enum PowerProfileError {
    Unavailable(String),
    Refused(String),
}

/// Perfil ativo em `net.hadess.PowerProfiles.ActiveProfile` no system bus,
/// o mesmo usado pela leitura agregada. Ausência do daemon vira erro tipado.
pub async fn active_power_profile() -> Result<Option<String>, PowerProfileError> {
    let conn = Connection::system()
        .await
        .map_err(|error| PowerProfileError::Unavailable(error.to_string()))?;
    let proxy = zbus::Proxy::new(
        &conn,
        "net.hadess.PowerProfiles",
        "/net/hadess/PowerProfiles",
        "net.hadess.PowerProfiles",
    )
    .await
    .map_err(|error| PowerProfileError::Unavailable(error.to_string()))?;
    match proxy.get_property::<String>("ActiveProfile").await {
        Ok(profile) => Ok(Some(profile)),
        Err(error) => Err(PowerProfileError::Unavailable(error.to_string())),
    }
}

/// Define `ActiveProfile` no system bus e relê o valor. O daemon é a fonte de
/// verdade: nome desconhecido é recusado por ele; sucesso só após confirmação.
pub async fn set_power_profile(profile: &str) -> Result<String, PowerProfileError> {
    let conn = Connection::system()
        .await
        .map_err(|error| PowerProfileError::Unavailable(error.to_string()))?;
    let proxy = zbus::Proxy::new(
        &conn,
        "net.hadess.PowerProfiles",
        "/net/hadess/PowerProfiles",
        "net.hadess.PowerProfiles",
    )
    .await
    .map_err(|error| PowerProfileError::Unavailable(error.to_string()))?;
    proxy
        .set_property("ActiveProfile", profile.to_owned())
        .await
        .map_err(|error| match error {
            zbus::fdo::Error::InvalidArgs(message) | zbus::fdo::Error::Failed(message) => {
                PowerProfileError::Refused(message)
            }
            other => PowerProfileError::Unavailable(other.to_string()),
        })?;
    let applied: String = proxy
        .get_property("ActiveProfile")
        .await
        .map_err(|error| PowerProfileError::Unavailable(error.to_string()))?;
    if applied == profile {
        Ok(applied)
    } else {
        Err(PowerProfileError::Refused(format!(
            "daemon confirmou '{applied}' em vez de '{profile}'"
        )))
    }
}

/// Variantes bloqueantes para chamadores fora de runtime async (loop
/// principal do `shellkitd` e testes): no máximo 1–2 idas e voltas D-Bus,
/// disparadas por ação do usuário.
pub fn set_power_profile_blocking(profile: &str) -> Result<String, PowerProfileError> {
    zbus::block_on(set_power_profile(profile))
}

pub fn active_power_profile_blocking() -> Result<Option<String>, PowerProfileError> {
    zbus::block_on(active_power_profile())
}

/// One backlight device, with raw values kept for an honest level.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BacklightDevice {
    name: String,
    kind: String,
    raw: u64,
    max: u64,
}

/// Preference from domicile's `read-backlight.ts:17`: firmware, platform, raw.
const BACKLIGHT_KINDS: [&str; 3] = ["firmware", "platform", "raw"];

/// Parse one device. Invalid or zero-max devices are skipped, as in domicile.
fn read_backlight_device(dir: &Path) -> Option<BacklightDevice> {
    let name = dir.file_name()?.to_str()?.to_owned();
    let read = |file: &str| {
        fs::read_to_string(dir.join(file))
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()
    };
    let kind = fs::read_to_string(dir.join("type")).ok()?.trim().to_owned();
    let max = read("max_brightness")?;
    let raw = read("brightness")?;
    if max == 0 || raw > max {
        return None;
    }
    Some(BacklightDevice {
        name,
        kind,
        raw,
        max,
    })
}

/// Pick the preferred kind, breaking ties by stable device name.
fn pick_backlight(mut devices: Vec<BacklightDevice>) -> Option<BacklightDevice> {
    devices.sort_by(|a, b| a.name.cmp(&b.name));
    BACKLIGHT_KINDS
        .iter()
        .find_map(|kind| devices.iter().find(|device| device.kind == *kind).cloned())
}

fn read_brightness() -> Service<BrightnessSnapshot> {
    const ROOT: &str = "/sys/class/backlight";
    let entries = match fs::read_dir(ROOT) {
        Ok(entries) => entries,
        Err(error) => return failed("no backlight", error),
    };
    let devices: Vec<_> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| read_backlight_device(&entry.path()))
        .collect();
    match pick_backlight(devices) {
        Some(device) => Service::ready(BrightnessSnapshot {
            device: device.name,
            kind: device.kind,
            level: device.raw as f64 / device.max as f64,
        }),
        None => Service::unavailable("no usable /sys/class/backlight device"),
    }
}

/// gsd-color publica o estado real do night light; sem o serviço na sessão,
/// `supported: false` com a razão — nunca `enabled: true` inventado.
async fn read_night_light(conn: &Result<Connection, zbus::Error>) -> Service<NightLightSnapshot> {
    const NAME: &str = "org.gnome.SettingsDaemon.Color";
    const PATH: &str = "/org/gnome/SettingsDaemon/Color";
    let conn = match conn {
        Ok(conn) => conn,
        Err(error) => return failed("session bus", error),
    };
    let names = match list_names(conn).await {
        Ok(names) => names,
        Err(error) => return failed("ListNames", error),
    };
    if !names.iter().any(|name| name == NAME) {
        return Service::unavailable("gsd-color ausente na sessão");
    }
    let proxy = match uncached(conn, NAME, PATH, NAME).await {
        Ok(proxy) => proxy,
        Err(error) => return failed("gsd-color proxy", error),
    };
    let active: bool = match proxy.get_property("NightLightActive").await {
        Ok(value) => value,
        Err(error) => return failed("NightLightActive", error),
    };
    let temperature: u32 = match proxy.get_property("Temperature").await {
        Ok(value) => value,
        Err(error) => return failed("Temperature", error),
    };
    Service::ready(NightLightSnapshot {
        active,
        temperature,
    })
}

/// Tema: somente leitura da preferência do sistema. Escrita (`setScheme`)
/// continua `unsupported` — a aparência do shell é política da web.
pub fn read_theme() -> Service<ThemeSnapshot> {
    let scheme = match gsettings("org.gnome.desktop.interface", "color-scheme") {
        Ok(value) => value,
        Err(error) => return failed("color-scheme", error),
    };
    // `accent-color` é opcional: ausência não invalida o esquema lido.
    let accent = gsettings("org.gnome.desktop.interface", "accent-color")
        .ok()
        .filter(|value| !value.is_empty());
    Service::ready(theme_scheme(&scheme, accent))
}

async fn read_session(conn: &Result<Connection, zbus::Error>) -> Service<SessionSnapshot> {
    let conn = match conn {
        Ok(conn) => conn,
        Err(error) => return failed("system bus", error),
    };
    match name_present(conn, "org.freedesktop.login1").await {
        Ok(true) => {}
        Ok(false) => return Service::unavailable("logind ausente no system bus"),
        Err(error) => return failed("ListNames", error),
    }
    let proxy = match uncached(
        conn,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .await
    {
        Ok(proxy) => proxy,
        Err(error) => return failed("logind proxy", error),
    };
    match (
        proxy.get_property("HandleLidSwitch").await,
        proxy.get_property("BlockInhibited").await,
    ) {
        (Ok(handle_lid_switch), Ok(block_inhibited)) => Service::ready(SessionSnapshot {
            handle_lid_switch,
            block_inhibited,
        }),
        (Err(error), _) => failed("HandleLidSwitch", error),
        (_, Err(error)) => failed("BlockInhibited", error),
    }
}

async fn read_notifications(
    conn: &Result<Connection, zbus::Error>,
) -> Service<NotificationSnapshot> {
    let conn = match conn {
        Ok(conn) => conn,
        Err(error) => return failed("session bus", error),
    };
    let dbus = match uncached(
        conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    {
        Ok(proxy) => proxy,
        Err(error) => return failed("DBus proxy", error),
    };
    let owner: zbus::Result<String> = dbus
        .call("GetNameOwner", &("org.freedesktop.Notifications",))
        .await;
    match owner {
        Ok(owner) => Service::ready(NotificationSnapshot {
            owner,
            owned_by_shellkit: false,
            list: Vec::new(),
            dnd: false,
        }),
        Err(error) => failed("GetNameOwner(Notifications)", error),
    }
}

async fn read_tray(conn: &Result<Connection, zbus::Error>) -> Service<TraySnapshot> {
    let conn = match conn {
        Ok(conn) => conn,
        Err(error) => return failed("session bus", error),
    };
    match list_names(conn).await {
        Ok(names) => {
            let watcher_present = names.iter().any(|name| name == tray::WATCHER_NAME);
            if watcher_present {
                Service::ready(TraySnapshot {
                    watcher_present,
                    owned_by_shellkit: false,
                    items: Vec::new(),
                })
            } else {
                Service::unavailable("no org.kde.StatusNotifierWatcher in this session")
            }
        }
        Err(error) => failed("ListNames", error),
    }
}

fn read_apps() -> Service<AppsSnapshot> {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut dirs = vec![Path::new("/usr/share/applications").to_path_buf()];
    if !home.is_empty() {
        dirs.push(Path::new(&home).join(".local/share/applications"));
    }
    let mut names = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            if let Some(name) = text.lines().find_map(|line| line.strip_prefix("Name=")) {
                names.push(name.trim().to_owned());
            }
        }
    }
    names.sort();
    names.dedup();
    if names.is_empty() {
        Service::unavailable("no XDG desktop entries found")
    } else {
        let count = names.len();
        names.truncate(5);
        Service::ready(AppsSnapshot {
            count,
            sample: names,
        })
    }
}

/// Limite por domínio (Fase 1b/M5). Fase 0 mediu 311,9 ms no domínio sadio
/// mais lento na tty3 contra 25.000 ms de ativação do `org.bluez`; 2 s dá
/// ~6× de margem sem esconder leitura real nem exigir runtime novo.
const DOMAIN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// Corta uma leitura que não responde no prazo. Um único `zbus::block_on`
/// continua dirigindo todos os domínios; o timer é um `oneshot` acordado por
/// uma thread que só dorme (não é runtime nem conexão nova por domínio).
fn bounded_with<T>(
    timeout: std::time::Duration,
    domain: &'static str,
    future: impl std::future::Future<Output = Service<T>>,
) -> impl std::future::Future<Output = Service<T>> {
    let (tx, rx) = futures_channel::oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(timeout);
        let _ = tx.send(());
    });
    async move {
        match futures_util::future::select(Box::pin(future), rx).await {
            futures_util::future::Either::Left((service, _)) => service,
            futures_util::future::Either::Right((_, _)) => {
                Service::unavailable(format!("timeout de {} s em {domain}", timeout.as_secs()))
            }
        }
    }
}

fn bounded<T>(
    domain: &'static str,
    future: impl std::future::Future<Output = Service<T>>,
) -> impl std::future::Future<Output = Service<T>> {
    bounded_with(DOMAIN_TIMEOUT, domain, future)
}

/// Leituras síncronas (`pactl`, `gsettings`, sysfs, XDG) NÃO podem rodar dentro
/// do executor do `zbus::block_on`: um `pactl` travado por 23 s impediu o timer
/// de 2 s e todos os outros domínios viraram `unavailable` (run
/// `tty-20261219-023355.log`). Uma thread comum por leitura — não um runtime
/// novo — mantém o executor livre para os timers e as leituras D-Bus.
fn blocking<T, F>(read: F) -> impl std::future::Future<Output = T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (tx, rx) = futures_channel::oneshot::channel::<T>();
    std::thread::spawn(move || {
        let _ = tx.send(read());
    });
    async move { rx.await.expect("thread de leitura de serviço") }
}

/// Medição da Fase 0/M5: tempo por domínio em `collect()`. Só emite quando
/// `SHELLKIT_SVC_TIMING` está definido; a imprecisão é a de `Instant` (nanos).
struct TimingGuard {
    domain: &'static str,
    started: std::time::Instant,
}

impl Drop for TimingGuard {
    fn drop(&mut self) {
        eprintln!(
            "[m5-svc] dominio={} ms={}",
            self.domain,
            self.started.elapsed().as_secs_f64() * 1000.0
        );
    }
}

/// Lê todos os domínio uma vez e devolve o snapshot chego **e** as leituras
/// individuais para publicação incremental. Um `zbus::block_on` dirige as duas
/// conexões (Context7 `/z-galaxy/zbus`, upgrading-to-6).
fn read_all() -> (Snapshot, Vec<ServiceUpdate>) {
    let timing = std::env::var_os("SHELLKIT_SVC_TIMING").is_some();
    let guard = |domain| {
        timing.then(|| TimingGuard {
            domain,
            started: std::time::Instant::now(),
        })
    };
    zbus::block_on(async {
        let _total = guard("total");
        let system = Connection::system().await;
        let session = Connection::session().await;
        // Fase 1c: leituras independentes em paralelo, dentro do MESMO
        // `zbus::block_on` — nenhum runtime/conexão novo por domínio.
        let (
            network,
            bluetooth,
            power,
            brightness,
            night_light,
            theme,
            session_domain,
            notifications,
            tray,
            audio,
            apps,
        ) = futures_util::join!(
            async {
                let _t = guard("network");
                bounded("network", read_network(&system)).await
            },
            async {
                let _t = guard("bluetooth");
                bounded("bluetooth", read_bluetooth(&system)).await
            },
            async {
                let _t = guard("power");
                bounded("power", read_power(&system)).await
            },
            async {
                let _t = guard("brightness");
                bounded("brightness", blocking(read_brightness)).await
            },
            async {
                let _t = guard("night_light");
                bounded("night_light", read_night_light(&session)).await
            },
            async {
                let _t = guard("theme");
                bounded("theme", blocking(read_theme)).await
            },
            async {
                let _t = guard("session");
                bounded("session", read_session(&system)).await
            },
            async {
                let _t = guard("notifications");
                bounded("notifications", read_notifications(&session)).await
            },
            async {
                let _t = guard("tray");
                bounded("tray", read_tray(&session)).await
            },
            async {
                let _t = guard("audio");
                bounded("audio", blocking(audio::read_audio)).await
            },
            async {
                let _t = guard("apps");
                bounded("apps", blocking(read_apps)).await
            },
        );
        let snapshot = Snapshot {
            network: network.clone(),
            bluetooth: bluetooth.clone(),
            power: power.clone(),
            brightness: brightness.clone(),
            night_light: night_light.clone(),
            theme: theme.clone(),
            session: session_domain.clone(),
            notifications: notifications.clone(),
            tray: tray.clone(),
            audio: audio.clone(),
            apps: apps.clone(),
        };
        let updates = vec![
            ServiceUpdate::Network(network),
            ServiceUpdate::Bluetooth(bluetooth),
            ServiceUpdate::Power(power),
            ServiceUpdate::Brightness(brightness),
            ServiceUpdate::NightLight(night_light),
            ServiceUpdate::Theme(theme),
            ServiceUpdate::Session(session_domain),
            ServiceUpdate::Notifications(notifications),
            ServiceUpdate::Tray(tray),
            ServiceUpdate::Audio(audio),
            ServiceUpdate::Apps(apps),
        ];
        (snapshot, updates)
    })
}

/// API de sempre: snapshot completo (boot, testes, exemplos).
pub fn collect() -> Snapshot {
    read_all().0
}

/// Leituras individuais, na ordem em que ficaram prontas no `join!`.
pub fn collect_updates() -> Vec<ServiceUpdate> {
    read_all().1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connectivity_values_are_mapped_without_inventing_states() {
        assert_eq!(connectivity_label(0), "unknown");
        assert_eq!(connectivity_label(4), "full");
        assert_eq!(connectivity_label(99), "unknown");
    }

    #[test]
    fn backlight_prefers_firmware_then_platform_then_raw() {
        let device = |name: &str, kind: &str| BacklightDevice {
            name: name.to_owned(),
            kind: kind.to_owned(),
            raw: 5,
            max: 10,
        };
        let picked = pick_backlight(vec![
            device("raw0", "raw"),
            device("platform0", "platform"),
            device("firmware0", "firmware"),
        ]);
        assert_eq!(picked.unwrap().name, "firmware0");
        let picked = pick_backlight(vec![device("raw0", "raw"), device("platform0", "platform")]);
        assert_eq!(picked.unwrap().kind, "platform");
        assert!(pick_backlight(Vec::new()).is_none());
    }

    /// APs podem sumir entre AccessPoints e a leitura das propriedades. Um
    /// objeto obsoleto deve ser ignorado, nunca derrubar o domínio Wi-Fi.
    #[test]
    fn wifi_leitura_tolera_pontos_de_acesso_obsoletos() {
        let Some(network) = collect().network.data else {
            eprintln!("SKIP: NetworkManager indisponível");
            return;
        };
        let Some(wifi) = network.wifi else {
            panic!("domínio Wi-Fi caiu por ponto de acesso obsoleto");
        };
        if !wifi.present {
            eprintln!("SKIP: sem dispositivo Wi-Fi nesta máquina");
            return;
        }
        if !network.wireless_enabled || !wifi.enabled {
            eprintln!("SKIP: Wi-Fi desligado; leitura de APs não é pré-condição válida");
            return;
        }
        if wifi.networks.is_empty() {
            eprintln!("SKIP: nenhum AP real visível para exercitar objetos obsoletos");
            return;
        }
        eprintln!("Wi-Fi presente; {} APs legíveis", wifi.networks.len());
    }

    #[test]
    fn absent_service_is_unavailable_not_an_error() {
        let service: Service<()> = Service::unavailable("no device");
        assert!(!service.supported);
        assert_eq!(service.status, ServiceStatus::Unavailable);
        assert!(service.data.is_none());
    }

    #[test]
    fn theme_scheme_nao_inventa_preferencia_desconhecida() {
        let dark = theme_scheme("prefer-dark", Some("blue".into()));
        assert_eq!(dark.scheme, "dark");
        assert!(!dark.follow_system);
        assert_eq!(dark.accent.as_deref(), Some("blue"));

        let light = theme_scheme("prefer-light", None);
        assert_eq!(light.scheme, "light");
        assert!(!light.follow_system);

        let system = theme_scheme("default", None);
        assert_eq!(system.scheme, "auto");
        assert!(system.follow_system);

        let unknown = theme_scheme("valor-novo-do-gnome", None);
        assert_eq!(unknown.scheme, "auto");
        assert!(unknown.follow_system);
        assert!(unknown.accent.is_none());
    }

    /// Cada atualização altera SOMENTE o domínio correspondente no snapshot
    /// autoritativo; `network` publica dois domínios da ponte, `session`/`apps`
    /// nenhum (não são domínios da ponte).
    #[test]
    fn service_update_aplica_apenas_o_proprio_dominio() {
        let mut snapshot = Snapshot::loading();
        let theme = Service {
            status: ServiceStatus::Ready,
            supported: true,
            data: Some(ThemeSnapshot {
                scheme: "dark".into(),
                follow_system: false,
                accent: None,
            }),
            reason: None,
        };
        let update = ServiceUpdate::Theme(theme.clone());
        assert_eq!(update.domains(), &["theme"]);
        update.apply(&mut snapshot);
        assert_eq!(snapshot.theme.data.unwrap().scheme, "dark");
        assert!(snapshot.bluetooth.reason.as_deref() == Some("não carregado"));

        assert_eq!(
            ServiceUpdate::Network(Service::unavailable("x")).domains(),
            &["connectivity", "wifi"]
        );
        assert!(
            ServiceUpdate::Session(Service::unavailable("x"))
                .domains()
                .is_empty()
        );
        assert!(
            ServiceUpdate::Apps(Service::unavailable("x"))
                .domains()
                .is_empty()
        );
    }

    /// Uma leitura bloqueante não pode travar os timers dos outros domínios
    /// (bug da run `tty-20261219-023355.log`: `pactl` por 23 s virou três
    /// domínios `null` apesar do timeout de 2 s).
    #[test]
    fn leitura_bloqueante_nao_trava_os_outros_dominios() {
        let (slow, quick) = zbus::block_on(async {
            let slow = bounded_with::<()>(
                std::time::Duration::from_millis(20),
                "lento",
                blocking(|| {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    Service::unavailable("leitura lenta")
                }),
            );
            let quick = bounded_with::<()>(
                std::time::Duration::from_millis(500),
                "rapido",
                futures_util::future::ready(Service::unavailable("pronto")),
            );
            futures_util::join!(slow, quick)
        });
        assert_eq!(slow.reason.as_deref(), Some("timeout de 0 s em lento"));
        assert_eq!(quick.reason.as_deref(), Some("pronto"));
    }

    /// Estouro vira `unavailable` com razão "timeout", nunca `Err`/throw
    /// (SPEC 7.3). O prazo curto é só do teste; produção usa 2 s.
    #[test]
    fn timeout_por_dominio_devolve_unavailable_com_razao() {
        let service = zbus::block_on(bounded_with::<()>(
            std::time::Duration::from_millis(20),
            "teste",
            futures_util::future::pending(),
        ));
        assert_eq!(service.status, ServiceStatus::Unavailable);
        assert!(!service.supported);
        assert!(service.data.is_none());
        assert_eq!(service.reason.as_deref(), Some("timeout de 0 s em teste"));
    }

    /// `ListNames` não ativa: nome inexistente responde `false` na hora, sem
    /// depender de `service_start_timeout` (Fase 1a/M5).
    #[test]
    fn guarda_de_nome_nao_ativa_servico_ausente() {
        zbus::block_on(async {
            let conn = Connection::session().await.expect("conexão de sessão");
            let inexistente = format!("org.shellkit.test.ausente.p{}", std::process::id());
            assert!(!name_present(&conn, &inexistente).await.expect("ListNames"));
            assert!(
                name_present(&conn, "org.freedesktop.DBus")
                    .await
                    .expect("ListNames")
            );
        });
    }

    /// Posse estrita de nome: livre ⇒ `PrimaryOwner`; com dono alheio ⇒
    /// `Exists` (falso), nunca tomado (padrão do bloco de portais).
    #[test]
    fn posse_estrita_de_nome_nao_disputa() {
        zbus::block_on(async {
            let a = Connection::session().await.expect("conexão a");
            let name = format!("org.shellkit.test.owned.p{}", std::process::id());
            assert!(request_owned_name(&a, &name).await.expect("a possui"));
            let b = Connection::session().await.expect("conexão b");
            assert!(!request_owned_name(&b, &name).await.expect("b não possui"));
        });
    }
}

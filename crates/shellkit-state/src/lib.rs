//! Pure domain model: converts the read-only service snapshot into the
//! contract published by `shellkit-protocol` (M5 plan step 2).
//!
//! No D-Bus, no GPU, no writes, no side effects. A domain whose reading does
//! not contain **every** required field stays `None` in the contract — an
//! empty list or a guessed boolean would be fabricated data, which the project
//! forbids. Richer readings (Wi-Fi networks, audio nodes, battery percentage)
//! arrive in step 4 and replace these conservative conversions.

use std::collections::BTreeMap;

use shellkit_protocol::domain::{
    AppsState, AudioNode, AudioState, AudioStream, BatteryState, BluetoothDevice,
    BluetoothPairingState, BluetoothState, BrightnessState, ConnectivityState, NightLightState,
    Notification, NotificationAction, NotificationsState, PowerState, SessionSnapshot,
    ShellSnapshot, ThemeState, TrayItem as ProtocolTrayItem, TrayMenuEntry, TrayState, WifiNetwork,
    WifiState,
};
use shellkit_services::{
    AudioSnapshot, BrightnessSnapshot, NetworkSnapshot, NightLightSnapshot, NotificationSnapshot,
    PowerSnapshot, Service, ThemeSnapshot, TraySnapshot,
};

/// Brightness: the S5 reading has a level, but no per-output mapping.
/// `outputs` stays empty rather than inventing an output name.
pub fn brightness(service: &Service<BrightnessSnapshot>) -> Option<BrightnessState> {
    service.data.as_ref().map(|data| BrightnessState {
        supported: service.supported,
        value: data.level,
        outputs: BTreeMap::new(),
    })
}

/// Connectivity: `full` and `limited` mean the machine is online; `portal`
/// means a captive portal. The link kind (Wi-Fi vs Ethernet) was not read in
/// S5, so `kind` says so explicitly instead of guessing.
pub fn connectivity(service: &Service<NetworkSnapshot>) -> Option<ConnectivityState> {
    service.data.as_ref().map(|data| ConnectivityState {
        online: matches!(data.connectivity, "full" | "limited"),
        level: data.connectivity.to_owned(),
        kind: "unknown".to_owned(),
    })
}

/// Audio: devices and streams read from the PulseAudio-compatible server.
/// An unknown server remains present only when `pactl` actually reports it.
pub fn audio(service: &Service<AudioSnapshot>) -> Option<AudioState> {
    service.data.as_ref().map(|data| AudioState {
        present: data.server == "pipewire" || data.server == "pulseaudio",
        nodes: data
            .nodes
            .iter()
            .map(|node| AudioNode {
                id: node.id.clone(),
                name: node.name.clone(),
                kind: node.kind.clone(),
                volume: node.volume,
                muted: node.muted,
                default: node.default,
            })
            .collect(),
        streams: data
            .streams
            .iter()
            .map(|stream| AudioStream {
                id: stream.id.clone(),
                app_id: stream.app_id.clone(),
                name: stream.name.clone(),
                volume: stream.volume,
                muted: stream.muted,
                node_id: stream.node_id.clone(),
            })
            .collect(),
    })
}

/// Wi-Fi: access points and saved profile names read from the service layer.
/// `known` comes from the saved profile list, not from guessing.
pub fn wifi(service: &Service<NetworkSnapshot>) -> Option<WifiState> {
    let reading = service.data.as_ref()?.wifi.as_ref()?;
    Some(WifiState {
        present: reading.present,
        enabled: reading.enabled,
        networks: reading
            .networks
            .iter()
            .map(|network| WifiNetwork {
                ssid: network.ssid.clone(),
                signal: network.signal,
                security: if network.secured {
                    "secured".to_owned()
                } else {
                    "open".to_owned()
                },
                known: reading.saved.contains(&network.ssid),
                active: network.active,
            })
            .collect(),
        active: reading.active.clone(),
        saved: reading.saved.clone(),
    })
}

/// Bluetooth: adapter and devices actually reported by BlueZ ObjectManager.
pub fn bluetooth(
    service: &Service<shellkit_services::BluetoothSnapshot>,
) -> Option<BluetoothState> {
    let data = service.data.as_ref()?;
    Some(BluetoothState {
        present: data.present,
        powered: data.powered,
        discovering: data.discovering,
        devices: data
            .devices
            .iter()
            .map(|device| BluetoothDevice {
                id: device.id.clone(),
                name: device.name.clone(),
                kind: device.kind.clone(),
                paired: device.paired,
                connected: device.connected,
                battery: device.battery,
            })
            .collect(),
        pairing: data.pairing.as_ref().map(|request| BluetoothPairingState {
            device: request.device.clone(),
            passkey: request.passkey.clone(),
            response_required: request.response_required,
        }),
    })
}

/// Power: the display device gives battery fields; when it is unknown the
/// battery is marked absent instead of reporting a fabricated 0% charge.
pub fn power(service: &Service<PowerSnapshot>) -> Option<PowerState> {
    let data = service.data.as_ref()?;
    let battery = match data.battery.as_ref() {
        Some(reading) => BatteryState {
            present: reading.present,
            percent: reading.percent,
            state: Some(reading.state.to_owned()),
            time_to_empty_min: reading.time_to_empty_min,
            time_to_full_min: reading.time_to_full_min,
            ac_online: reading.ac_online,
        },
        None => BatteryState {
            present: false,
            percent: None,
            state: None,
            time_to_empty_min: None,
            time_to_full_min: None,
            ac_online: !data.on_battery,
        },
    };
    Some(PowerState {
        battery,
        profile: data
            .active_profile
            .clone()
            .unwrap_or_else(|| "unknown".to_owned()),
        profiles: data.profiles.clone(),
    })
}

/// Notificações: publicadas somente quando o servidor é NOSSO. A lista de
/// outra sessão nunca chega à web; `dnd` é o estado do próprio servidor.
pub fn notifications(service: &Service<NotificationSnapshot>) -> Option<NotificationsState> {
    let data = service.data.as_ref()?;
    if !data.owned_by_shellkit {
        return None;
    }
    Some(NotificationsState {
        list: data
            .list
            .iter()
            .map(|record| Notification {
                id: record.id,
                app_name: record.app_name.clone(),
                title: record.summary.clone(),
                body: record.body.clone(),
                icon: None,
                // `actions` chega como pares [chave, rótulo]; item ímpar é
                // ignorado em vez de virar ação sem rótulo.
                actions: record
                    .actions
                    .chunks(2)
                    .filter_map(|pair| {
                        if pair.len() == 2 {
                            Some(NotificationAction {
                                id: pair[0].clone(),
                                label: pair[1].clone(),
                            })
                        } else {
                            None
                        }
                    })
                    .collect(),
                time: record.time,
            })
            .collect(),
        dnd: data.dnd,
    })
}

/// Tray: publicado somente quando o NOSSO watcher tem o nome da sessão. As
/// entradas de menu (DBusMenu) ainda não são lidas: a lista sai vazia, nunca
/// inventada; o caminho do menu existe em `TrayItemRecord.menu_path`.
pub fn tray(service: &Service<TraySnapshot>) -> Option<TrayState> {
    let data = service.data.as_ref()?;
    if !data.owned_by_shellkit {
        return None;
    }
    Some(TrayState {
        items: data
            .items
            .iter()
            .map(|item| ProtocolTrayItem {
                id: item.id.clone(),
                title: item.title.clone(),
                icon: item.icon.clone(),
                menu: item
                    .menu
                    .iter()
                    .map(|entry| TrayMenuEntry {
                        id: entry.id.clone(),
                        label: entry.label.clone(),
                        enabled: entry.enabled,
                    })
                    .collect(),
            })
            .collect(),
    })
}

/// Night light: `schedule` permanece `None` porque o agendamento ainda não é
/// lido — publicar "meia-noite" por palpite seria inventar estado do sistema.
pub fn night_light(service: &Service<NightLightSnapshot>) -> Option<NightLightState> {
    service.data.as_ref().map(|data| NightLightState {
        supported: service.supported,
        enabled: data.active,
        temperature: data.temperature,
        schedule: None,
    })
}

/// Tema: a leitura do sistema é repassada sem reescrever a preferência.
pub fn theme(service: &Service<ThemeSnapshot>) -> Option<ThemeState> {
    service.data.as_ref().map(|data| ThemeState {
        scheme: data.scheme.clone(),
        follow_system: data.follow_system,
        accent: data.accent.clone(),
    })
}

/// Copy the observed domains into the protocol snapshot. Every bridged field
/// is assigned unconditionally: a domain that became unsupported is cleared,
/// not left stale from an earlier snapshot.
pub fn bridge(services: &shellkit_services::Snapshot, base: &mut ShellSnapshot) {
    base.brightness = brightness(&services.brightness);
    base.night_light = night_light(&services.night_light);
    base.theme = theme(&services.theme);
    base.connectivity = connectivity(&services.network);
    base.wifi = wifi(&services.network);
    base.power = power(&services.power);
    base.audio = audio(&services.audio);
    base.bluetooth = bluetooth(&services.bluetooth);
    base.notifications = notifications(&services.notifications);
    base.tray = tray(&services.tray);
    // Still not bridged: `ethernet` (no devices), `idle`, `clipboard`, `input`,
    // `shortcuts`.
}

/// A minimal, honest empty contract for tests and the initial handshake.
pub fn empty_snapshot() -> ShellSnapshot {
    ShellSnapshot {
        windows: BTreeMap::new(),
        apps: AppsState {
            all: Vec::new(),
            by_category: BTreeMap::new(),
            recent: Vec::new(),
            running: Vec::new(),
            pinned: Vec::new(),
        },
        session: SessionSnapshot {
            state: "active".to_owned(),
            user: None,
        },
        workspaces: None,
        outputs: None,
        brightness: None,
        night_light: None,
        theme: None,
        wallpaper: None,
        connectivity: None,
        wifi: None,
        ethernet: None,
        bluetooth: None,
        audio: None,
        power: None,
        notifications: None,
        tray: None,
        clipboard: None,
        idle: None,
        input: None,
        shortcuts: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shellkit_services::{
        AudioNodeReading, AudioSnapshot as ServiceAudioSnapshot, AudioStreamReading,
        BatteryReading, BluetoothSnapshot, PowerSnapshot, ServiceStatus, WifiNetworkReading,
        WifiReading,
    };

    fn services() -> shellkit_services::Snapshot {
        shellkit_services::Snapshot {
            network: Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: Some(NetworkSnapshot {
                    connectivity: "full",
                    state: 70,
                    networking_enabled: true,
                    wireless_enabled: true,
                    wifi: Some(WifiReading {
                        present: true,
                        enabled: true,
                        networks: vec![WifiNetworkReading {
                            ssid: "shellkit-test".to_owned(),
                            signal: 72,
                            secured: true,
                            active: true,
                        }],
                        active: Some("shellkit-test".to_owned()),
                        saved: vec!["shellkit-test".to_owned()],
                    }),
                }),
                reason: None,
            },
            bluetooth: Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: Some(BluetoothSnapshot {
                    present: true,
                    powered: true,
                    discovering: false,
                    devices: vec![],
                    pairing: None,
                }),
                reason: None,
            },
            power: Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: Some(PowerSnapshot {
                    on_battery: false,
                    lid_is_closed: false,
                    upower_version: "1.90.9".to_owned(),
                    active_profile: Some("performance".to_owned()),
                    battery: Some(BatteryReading {
                        present: true,
                        percent: Some(0.62),
                        state: "discharging",
                        time_to_empty_min: Some(120),
                        time_to_full_min: None,
                        ac_online: false,
                    }),
                    profiles: vec![
                        "power-saver".to_owned(),
                        "balanced".to_owned(),
                        "performance".to_owned(),
                    ],
                }),
                reason: None,
            },
            brightness: Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: Some(BrightnessSnapshot {
                    device: "firmware0".to_owned(),
                    kind: "firmware".to_owned(),
                    level: 0.5,
                }),
                reason: None,
            },
            night_light: Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: Some(NightLightSnapshot {
                    active: false,
                    temperature: 6500,
                }),
                reason: None,
            },
            theme: Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: Some(ThemeSnapshot {
                    scheme: "dark".to_owned(),
                    follow_system: false,
                    accent: Some("blue".to_owned()),
                }),
                reason: None,
            },
            session: shellkit_services::Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: None,
                reason: None,
            },
            notifications: shellkit_services::Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: None,
                reason: None,
            },
            tray: shellkit_services::Service {
                status: ServiceStatus::Unavailable,
                supported: false,
                data: None,
                reason: Some("no watcher".to_owned()),
            },
            audio: Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: Some(ServiceAudioSnapshot {
                    server: "pipewire".to_owned(),
                    version: Some("15.0.0".to_owned()),
                    user_name: Some("daniel".to_owned()),
                    nodes: vec![AudioNodeReading {
                        id: "output:speakers".to_owned(),
                        name: "Speakers".to_owned(),
                        kind: "output".to_owned(),
                        volume: 0.5,
                        muted: false,
                        default: true,
                    }],
                    streams: vec![AudioStreamReading {
                        id: "playback:42".to_owned(),
                        app_id: Some("firefox".to_owned()),
                        name: "Firefox".to_owned(),
                        volume: 0.75,
                        muted: false,
                        node_id: "output:speakers".to_owned(),
                    }],
                }),
                reason: None,
            },
            apps: shellkit_services::Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: None,
                reason: None,
            },
        }
    }

    #[test]
    fn bridges_only_domains_with_complete_readings() {
        let mut snapshot = empty_snapshot();
        bridge(&services(), &mut snapshot);
        let brightness = snapshot.brightness.expect("brightness bridged");
        assert_eq!(brightness.value, 0.5);
        assert!(brightness.outputs.is_empty());
        let connectivity = snapshot.connectivity.expect("connectivity bridged");
        assert!(connectivity.online);
        assert_eq!(connectivity.kind, "unknown");
        let audio = snapshot.audio.expect("audio bridged");
        assert!(audio.present);
        assert_eq!(audio.nodes[0].id, "output:speakers");
        assert_eq!(audio.nodes[0].volume, 0.5);
        assert!(audio.nodes[0].default);
        assert_eq!(audio.streams[0].id, "playback:42");
        assert_eq!(audio.streams[0].app_id.as_deref(), Some("firefox"));
        assert_eq!(audio.streams[0].node_id, "output:speakers");
        let wifi = snapshot.wifi.expect("wi-fi bridged");
        assert!(wifi.present);
        assert_eq!(wifi.networks[0].ssid, "shellkit-test");
        assert_eq!(wifi.networks[0].security, "secured");
        assert!(wifi.networks[0].known);
        assert_eq!(wifi.saved, vec!["shellkit-test".to_owned()]);
        let power = snapshot.power.expect("power bridged");
        assert_eq!(power.profile, "performance");
        assert_eq!(
            power.profiles,
            vec!["power-saver", "balanced", "performance"]
        );
        assert_eq!(power.battery.percent, Some(0.62));
        // Domains whose readings are still incomplete stay absent.
        assert!(snapshot.ethernet.is_none());
        let bluetooth = snapshot.bluetooth.expect("bluetooth bridged");
        assert!(bluetooth.present);
        assert!(bluetooth.powered);
        assert!(!bluetooth.discovering);
        assert!(bluetooth.devices.is_empty());
        assert!(bluetooth.pairing.is_none());
        assert!(snapshot.notifications.is_none());
        assert!(snapshot.tray.is_none());
    }

    #[test]
    fn bluetooth_pairing_bridge_preserva_codigo_e_resposta() {
        let mut services = services();
        services.bluetooth.data.as_mut().expect("bluetooth").pairing =
            Some(shellkit_services::BluetoothPairingRequest {
                device: "/org/bluez/hci0/dev_test".to_owned(),
                passkey: Some("000042".to_owned()),
                response_required: true,
            });
        let bluetooth = bluetooth(&services.bluetooth).expect("bluetooth bridge");
        let pairing = bluetooth.pairing.expect("pergunta de pareamento");
        assert_eq!(pairing.passkey.as_deref(), Some("000042"));
        assert!(pairing.response_required);
    }

    #[test]
    fn unsupported_domain_is_cleared_not_left_stale() {
        let mut snapshot = empty_snapshot();
        snapshot.brightness = Some(BrightnessState {
            supported: true,
            value: 0.9,
            outputs: BTreeMap::new(),
        });
        let mut services = services();
        services.brightness = Service {
            status: ServiceStatus::Unavailable,
            supported: false,
            data: None,
            reason: Some("no backlight".to_owned()),
        };
        bridge(&services, &mut snapshot);
        assert!(snapshot.brightness.is_none());
    }

    #[test]
    fn night_light_e_tema_publicam_leitura_real_e_limpam_quando_ausentes() {
        let mut snapshot = empty_snapshot();
        bridge(&services(), &mut snapshot);
        let night = snapshot.night_light.as_ref().expect("night light lido");
        assert!(night.supported);
        assert!(!night.enabled);
        assert_eq!(night.temperature, 6500);
        assert_eq!(night.schedule, None, "agendamento não lido não é inventado");
        let theme = snapshot.theme.as_ref().expect("tema lido");
        assert_eq!(theme.scheme, "dark");
        assert_eq!(theme.accent.as_deref(), Some("blue"));

        let mut sem = services();
        sem.night_light = Service {
            status: ServiceStatus::Unavailable,
            supported: false,
            data: None,
            reason: Some("gsd-color ausente".to_owned()),
        };
        sem.theme = Service {
            status: ServiceStatus::Unavailable,
            supported: false,
            data: None,
            reason: Some("gsettings ausente".to_owned()),
        };
        bridge(&sem, &mut snapshot);
        assert!(snapshot.night_light.is_none());
        assert!(snapshot.theme.is_none());
    }

    #[test]
    fn unknown_battery_is_not_a_zero_percent_battery() {
        let mut services = services();
        services.power.data.as_mut().unwrap().battery = None;
        let state = power(&services.power).expect("power bridged");
        assert!(!state.battery.present);
        assert_eq!(state.battery.percent, None);
        assert!(state.battery.ac_online); // from OnBattery=false, still known
    }

    #[test]
    fn notificacoes_somente_quando_o_servidor_e_nosso() {
        let record = |actions: Vec<String>| shellkit_services::NotificationRecord {
            id: 7,
            app_name: "app".to_owned(),
            summary: "Título".to_owned(),
            body: "Corpo".to_owned(),
            actions,
            time: 1_700_000_000_000,
        };
        let service = |owned: bool| Service {
            status: shellkit_services::ServiceStatus::Ready,
            supported: true,
            data: Some(NotificationSnapshot {
                owner: ":1.99".to_owned(),
                owned_by_shellkit: owned,
                list: vec![record(vec![
                    "abrir".to_owned(),
                    "Abrir".to_owned(),
                    "sobrando".to_owned(),
                ])],
                dnd: false,
            }),
            reason: None,
        };
        let owned = notifications(&service(true)).expect("dono: publica");
        assert_eq!(owned.list.len(), 1);
        assert_eq!(owned.list[0].title, "Título");
        assert_eq!(owned.list[0].time, 1_700_000_000_000);
        // Par incompleto vira nada, não ação sem rótulo.
        assert_eq!(owned.list[0].actions.len(), 1);
        assert_eq!(owned.list[0].actions[0].id, "abrir");
        // Nome de outra sessão: a web não vê lista alheia.
        assert!(notifications(&service(false)).is_none());
    }

    #[test]
    fn tray_somente_quando_o_watcher_e_nosso() {
        let service = |owned: bool| Service {
            status: shellkit_services::ServiceStatus::Ready,
            supported: true,
            data: Some(TraySnapshot {
                watcher_present: true,
                owned_by_shellkit: owned,
                items: vec![shellkit_services::TrayItemRecord {
                    id: "telegram".to_owned(),
                    title: "Telegram".to_owned(),
                    status: "Active".to_owned(),
                    icon: Some("telegram".to_owned()),
                    menu_path: Some("/MenuBar".to_owned()),
                    item_is_menu: false,
                    menu: vec![shellkit_services::TrayMenuEntryRecord {
                        id: "3".to_owned(),
                        label: "Abrir".to_owned(),
                        enabled: true,
                    }],
                }],
            }),
            reason: None,
        };
        let owned = tray(&service(true)).expect("dono: publica");
        assert_eq!(owned.items.len(), 1);
        assert_eq!(owned.items[0].id, "telegram");
        assert_eq!(owned.items[0].icon.as_deref(), Some("telegram"));
        // Menu lido de verdade chega como entradas do contrato.
        assert_eq!(owned.items[0].menu.len(), 1);
        assert_eq!(owned.items[0].menu[0].id, "3");
        assert_eq!(owned.items[0].menu[0].label, "Abrir");
        assert!(owned.items[0].menu[0].enabled);
        // Watcher de outra sessão: nada publicado.
        assert!(tray(&service(false)).is_none());
    }

    #[test]
    fn connectivity_is_not_online_without_a_connection() {
        let mut services = services();
        services.network.data.as_mut().unwrap().connectivity = "none";
        let state = connectivity(&services.network).expect("reading present");
        assert!(!state.online);
        assert_eq!(state.level, "none");
    }
}

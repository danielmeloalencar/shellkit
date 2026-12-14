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
    AppsState, AudioState, BrightnessState, ConnectivityState, SessionSnapshot, ShellSnapshot,
};
use shellkit_services::{AudioSnapshot, BrightnessSnapshot, NetworkSnapshot, Service};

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

/// Audio: a PipeWire server was detected. Its nodes and streams were not read
/// in S5, so the lists stay empty; `present` reflects the detected server.
pub fn audio(service: &Service<AudioSnapshot>) -> Option<AudioState> {
    service.data.as_ref().map(|data| AudioState {
        present: data.server == "pipewire" || data.server == "pulseaudio",
        nodes: Vec::new(),
        streams: Vec::new(),
    })
}

/// Copy the observed domains into the protocol snapshot. Every bridged field
/// is assigned unconditionally: a domain that became unsupported is cleared,
/// not left stale from an earlier snapshot.
pub fn bridge(services: &shellkit_services::Snapshot, base: &mut ShellSnapshot) {
    base.brightness = brightness(&services.brightness);
    base.connectivity = connectivity(&services.network);
    base.audio = audio(&services.audio);
    // Deliberately not bridged from the coarse S5 reading: `wifi` (no
    // networks), `ethernet` (no devices), `bluetooth` (no `powered`), `power`
    // (no battery percentage/presence), `notifications` (no list or DND),
    // `tray` (unavailable), `theme`, `night_light`, `idle`, `clipboard`,
    // `input`, `shortcuts`. Step 4 adds readings before bridging them.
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
    use shellkit_services::{BluetoothSnapshot, PowerSnapshot, ServiceStatus};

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
                }),
                reason: None,
            },
            bluetooth: Service {
                status: ServiceStatus::Ready,
                supported: true,
                data: Some(BluetoothSnapshot { present: false }),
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
                data: Some(AudioSnapshot {
                    server: "pipewire".to_owned(),
                    version: Some("1.4.2".to_owned()),
                    user_name: Some("daniel".to_owned()),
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
        assert!(audio.nodes.is_empty());
        assert!(audio.streams.is_empty());
        // Coarse readings must not become protocol states with guessed values.
        assert!(snapshot.wifi.is_none());
        assert!(snapshot.ethernet.is_none());
        assert!(snapshot.bluetooth.is_none());
        assert!(snapshot.power.is_none());
        assert!(snapshot.notifications.is_none());
        assert!(snapshot.tray.is_none());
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
    fn connectivity_is_not_online_without_a_connection() {
        let mut services = services();
        services.network.data.as_mut().unwrap().connectivity = "none";
        let state = connectivity(&services.network).expect("reading present");
        assert!(!state.online);
        assert_eq!(state.level, "none");
    }
}

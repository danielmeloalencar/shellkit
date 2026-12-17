//! PulseAudio-compatible audio reads and actions for PipeWire's `pipewire-pulse`.
//!
//! The provider follows Domicile's `platform/system/audio` decisions: `pactl -f
//! json`, IDs with an explicit target, the loudest channel as a fraction of
//! `NORMAL`, and mandatory re-reads after writes. The daemon itself is PipeWire;
//! WirePlumber remains responsible for graph policy.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io::BufRead;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock, mpsc::Sender};
use std::thread;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Service;

/// PulseAudio normal volume used by `pactl` JSON values.
const NORMAL: f64 = 65_536.0;
/// The maximum volume allowed by the catalog, matching pavucontrol.
const MAX_VOLUME: f64 = 1.5;
/// One command at a time keeps concurrent RPCs and the periodic reader from
/// interleaving writes and their mandatory re-reads.
static AUDIO_COMMAND_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

#[derive(Debug, Clone, Serialize)]
pub struct AudioNodeReading {
    pub id: String,
    pub name: String,
    /// `output` or `input`.
    pub kind: String,
    pub volume: f64,
    pub muted: bool,
    pub default: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioStreamReading {
    pub id: String,
    pub app_id: Option<String>,
    pub name: String,
    pub volume: f64,
    pub muted: bool,
    /// Empty when the server does not report a target for this stream.
    pub node_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioSnapshot {
    /// `pipewire` when `pipewire-pulse` serves the protocol; `pulseaudio`
    /// otherwise. Never inferred from the availability of a CLI.
    pub server: String,
    pub version: Option<String>,
    pub user_name: Option<String>,
    pub nodes: Vec<AudioNodeReading>,
    pub streams: Vec<AudioStreamReading>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Output,
    Input,
    Playback,
    Recording,
    /// A card profile, which enables a different output port on the same card.
    CardProfile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioActionError {
    Invalid(String),
    NotFound(String),
    Unavailable(String),
    Refused(String),
}

impl std::fmt::Display for AudioActionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message)
            | Self::NotFound(message)
            | Self::Unavailable(message)
            | Self::Refused(message) => formatter.write_str(message),
        }
    }
}

#[derive(Deserialize)]
struct InfoReading {
    #[serde(default)]
    server_name: Option<String>,
    #[serde(default)]
    server_version: Option<String>,
    #[serde(default)]
    user_name: Option<String>,
    #[serde(default)]
    default_sink_name: Option<String>,
    #[serde(default)]
    default_source_name: Option<String>,
}

#[derive(Deserialize)]
struct DeviceReading {
    index: u32,
    name: String,
    #[serde(default)]
    description: Option<String>,
    mute: bool,
    #[serde(default)]
    volume: HashMap<String, ChannelVolume>,
}

#[derive(Deserialize)]
struct StreamReading {
    index: u32,
    #[serde(default)]
    sink: Option<u32>,
    #[serde(default)]
    source: Option<u32>,
    mute: bool,
    #[serde(default)]
    volume: HashMap<String, ChannelVolume>,
    #[serde(default)]
    properties: HashMap<String, String>,
}

#[derive(Deserialize)]
struct ChannelVolume {
    value: f64,
}

#[derive(Deserialize)]
struct ListReading {
    #[serde(default)]
    cards: Vec<CardReading>,
    #[serde(default)]
    sinks: Vec<DeviceReading>,
    #[serde(default)]
    sources: Vec<DeviceReading>,
    #[serde(default)]
    sink_inputs: Vec<StreamReading>,
    #[serde(default)]
    source_outputs: Vec<StreamReading>,
}

#[derive(Deserialize)]
struct CardReading {
    #[serde(default)]
    index: u32,
    name: String,
    #[serde(default)]
    properties: HashMap<String, String>,
    #[serde(default)]
    profiles: HashMap<String, CardProfileReading>,
    #[serde(default)]
    ports: HashMap<String, CardPortReading>,
    #[serde(default)]
    active_profile: Option<String>,
}

#[derive(Deserialize)]
struct CardProfileReading {
    #[serde(default)]
    priority: i64,
    available: bool,
    #[serde(default)]
    sinks: u32,
}

#[derive(Deserialize)]
struct CardPortReading {
    #[serde(default)]
    description: Option<String>,
    #[serde(rename = "type", default)]
    port_type: Option<String>,
    #[serde(default)]
    availability: Option<String>,
    #[serde(default)]
    profiles: Vec<String>,
    #[serde(default)]
    priority: i64,
}

/// Reads the whole audio state through one `pactl` JSON read pass. A missing
/// server or malformed output is `supported: false`, never an invented device.
pub fn read_audio() -> Service<AudioSnapshot> {
    let info = match run_pactl(&["-f", "json", "info"]) {
        Ok(info) => info,
        Err(error) => return Service::unavailable(error.to_string()),
    };
    let list = match run_pactl(&["-f", "json", "list"]) {
        Ok(list) => list,
        Err(error) => return Service::unavailable(error.to_string()),
    };
    match parse_audio(&info, &list) {
        Ok(snapshot) => Service::ready(snapshot),
        Err(error) => Service::unavailable(format!("pactl JSON inválido: {error}")),
    }
}

/// Pure parser used by reads and recorded fixtures.
pub fn parse_audio(info: &str, list: &str) -> Result<AudioSnapshot, String> {
    let info: InfoReading = serde_json::from_str(info).map_err(|error| error.to_string())?;
    let list: ListReading = serde_json::from_str(list).map_err(|error| error.to_string())?;
    let server = server_label(info.server_name.as_deref());
    let outputs_by_index: HashMap<u32, String> = list
        .sinks
        .iter()
        .map(|sink| (sink.index, target_id(Target::Output, &sink.name)))
        .collect();
    let inputs_by_index: HashMap<u32, String> = list
        .sources
        .iter()
        .map(|source| (source.index, target_id(Target::Input, &source.name)))
        .collect();

    let mut nodes = list
        .sinks
        .iter()
        .map(|sink| node(sink, Target::Output, info.default_sink_name.as_deref()))
        .chain(
            list.sources
                .iter()
                .map(|source| node(source, Target::Input, info.default_source_name.as_deref())),
        )
        .collect::<Vec<_>>();
    nodes.sort_by(|left, right| left.id.cmp(&right.id));
    nodes.extend(profile_nodes(&list.cards));

    let mut streams = list
        .sink_inputs
        .iter()
        .map(|stream| {
            stream_reading(
                stream,
                Target::Playback,
                stream
                    .sink
                    .and_then(|index| outputs_by_index.get(&index))
                    .map(String::as_str),
            )
        })
        .chain(list.source_outputs.iter().map(|stream| {
            stream_reading(
                stream,
                Target::Recording,
                stream
                    .source
                    .and_then(|index| inputs_by_index.get(&index))
                    .map(String::as_str),
            )
        }))
        .collect::<Vec<_>>();
    streams.sort_by(|left, right| left.id.cmp(&right.id));

    Ok(AudioSnapshot {
        server,
        version: info.server_version,
        user_name: info.user_name,
        nodes,
        streams,
    })
}

fn server_label(name: Option<&str>) -> String {
    let name = name.unwrap_or_default().to_lowercase();
    if name.contains("pipewire") {
        "pipewire".to_owned()
    } else if name.contains("pulseaudio") {
        "pulseaudio".to_owned()
    } else {
        "unknown".to_owned()
    }
}

fn node(device: &DeviceReading, target: Target, default_name: Option<&str>) -> AudioNodeReading {
    AudioNodeReading {
        id: target_id(target, &device.name),
        name: display_name(device.description.as_deref(), &device.name).to_owned(),
        kind: if target == Target::Output {
            "output"
        } else {
            "input"
        }
        .to_owned(),
        volume: loudest(&device.volume),
        muted: device.mute,
        default: default_name == Some(device.name.as_str()),
    }
}

/// One human-readable output choice per connected card port. PulseAudio only
/// exposes the sinks enabled by the active profile; GNOME lists the ports a
/// card can switch to, so we read `card.profiles`/`card.ports` and offer the
/// best output profile for each available port (Domicile's card model).
fn profile_nodes(cards: &[CardReading]) -> Vec<AudioNodeReading> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    let mut cards: Vec<&CardReading> = cards.iter().collect();
    cards.sort_by_key(|card| card.index);
    for card in cards {
        let card_name = display_name(
            card.properties.get("device.description").map(String::as_str),
            &card.name,
        );
        let mut ports: Vec<(&String, &CardPortReading)> = card.ports.iter().collect();
        ports.sort_by(|left, right| {
            right.1
                .priority
                .cmp(&left.1.priority)
                .then(left.0.cmp(right.0))
        });
        for (port_name, port) in ports {
            if port.availability.as_deref() == Some("not available") {
                continue;
            }
            let mut candidates: Vec<(&String, &CardProfileReading)> = port
                .profiles
                .iter()
                .filter_map(|name| card.profiles.get_key_value(name))
                .filter(|(name, profile)| {
                    profile.available && profile.sinks > 0 && name.contains("output:")
                })
                .collect();
            candidates.sort_by(|left, right| {
                right.1.priority.cmp(&left.1.priority).then(left.0.cmp(right.0))
            });
            let Some((profile_name, _)) = candidates.first() else {
                continue;
            };
            let id = format!("profile:{}:{}", card.name, profile_name);
            if !seen.insert(id.clone()) {
                continue;
            }
            result.push(AudioNodeReading {
                id,
                name: format!("{} — {}", port_label(port, port_name), card_name),
                kind: "profile".to_owned(),
                // Profiles have no volume of their own; the slider stays bound
                // to the real sink and ignores these fields.
                volume: 0.0,
                muted: false,
                default: card.active_profile.as_deref() == Some(profile_name.as_str()),
            });
        }
    }
    result
}

fn port_label(port: &CardPortReading, name: &str) -> String {
    match display_name(port.description.as_deref(), "") {
        "" => match port.port_type.as_deref() {
            Some("Line") => "Saída de linha".to_owned(),
            Some("SPDIF") => "Saída digital (S/PDIF)".to_owned(),
            Some("HDMI") => "HDMI / DisplayPort".to_owned(),
            Some("Headphones") => "Fones de ouvido".to_owned(),
            Some("Speaker") => "Alto-falantes".to_owned(),
            _ => name.to_owned(),
        },
        description => description.to_owned(),
    }
}

fn stream_reading(
    stream: &StreamReading,
    target: Target,
    node_id: Option<&str>,
) -> AudioStreamReading {
    let application = stream.properties.get("application.name");
    let media = stream.properties.get("media.name");
    let app_id = stream
        .properties
        .get("application.id")
        .filter(|value| !value.is_empty())
        .or_else(|| {
            stream
                .properties
                .get("application.process.binary")
                .filter(|value| !value.is_empty())
        })
        .or_else(|| application.filter(|value| !value.is_empty()))
        .cloned();
    AudioStreamReading {
        id: target_id(target, &stream.index.to_string()),
        app_id,
        name: display_name(
            media.map(String::as_str),
            application.map(String::as_str).unwrap_or("Unknown"),
        )
        .to_owned(),
        volume: loudest(&stream.volume),
        muted: stream.mute,
        node_id: node_id.unwrap_or_default().to_owned(),
    }
}

fn target_id(target: Target, key: &str) -> String {
    let prefix = match target {
        Target::Output => "output",
        Target::Input => "input",
        Target::Playback => "playback",
        Target::Recording => "recording",
        Target::CardProfile => "profile",
    };
    format!("{prefix}:{key}")
}

fn display_name<'a>(description: Option<&'a str>, fallback: &'a str) -> &'a str {
    match description {
        Some(value) if !value.is_empty() && value != "(null)" => value,
        _ => fallback,
    }
}

fn loudest(volume: &HashMap<String, ChannelVolume>) -> f64 {
    volume
        .values()
        .filter(|channel| channel.value.is_finite())
        .map(|channel| channel.value)
        .fold(0.0_f64, f64::max)
        / NORMAL
}

/// Identidade do usuário que invocou a sessão elevada por sudo. Mesma origem e
/// mesma regra do `spawn_app` no shellkitd: `SUDO_UID`/`SUDO_GID` precisam
/// existir juntos, ser numéricos e não-root. `None` ⇒ `pactl` roda direto
/// (nested, ou sessão que já não é root).
fn pactl_identity_from(uid: Option<OsString>, gid: Option<OsString>) -> Option<(u32, u32)> {
    fn id(value: Option<OsString>) -> Option<u32> {
        value
            .and_then(|value| value.into_string().ok())
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|id| *id != 0)
    }
    match (id(uid), id(gid)) {
        (Some(uid), Some(gid)) => Some((uid, gid)),
        _ => None,
    }
}

/// Constrói o comando `pactl`. Com identidade de sudo, envolve com
/// `setpriv --reuid --regid --init-groups` (flags já no ledger) para o cliente
/// PulseAudio falar com o pipewire do usuário: root é recusado quando o
/// `XDG_RUNTIME_DIR` pertence a outro uid. `setpriv` faz `exec`, então o
/// `kill`/`wait` do watcher continua valendo para o `pactl`.
fn pactl_command(identity: Option<(u32, u32)>, args: &[&str]) -> Command {
    let mut command = match identity {
        Some((uid, gid)) => {
            let mut wrapped = Command::new("/usr/bin/setpriv");
            wrapped
                .arg("--reuid")
                .arg(uid.to_string())
                .arg("--regid")
                .arg(gid.to_string())
                .arg("--init-groups")
                .arg("--")
                .arg("pactl");
            wrapped
        }
        None => Command::new("pactl"),
    };
    command.env("LC_ALL", "C").args(args);
    command
}

fn audio_identity() -> Option<(u32, u32)> {
    pactl_identity_from(std::env::var_os("SUDO_UID"), std::env::var_os("SUDO_GID"))
}

fn run_pactl(args: &[&str]) -> Result<String, AudioActionError> {
    let _command_lock = AUDIO_COMMAND_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .expect("fila de comandos pactl");
    let output = pactl_command(audio_identity(), args)
        .output()
        .map_err(|error| AudioActionError::Unavailable(format!("pactl indisponível: {error}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let message = if stderr.is_empty() { stdout } else { stderr };
        return Err(AudioActionError::Refused(if message.is_empty() {
            "pactl falhou sem mensagem".to_owned()
        } else {
            message
        }));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn set_audio_volume(id: &str, volume: f64) -> Result<Service<AudioSnapshot>, AudioActionError> {
    let volume = validate_volume(volume)?;
    let target = parse_target(id)?;
    if target != Target::Output && target != Target::Input {
        return Err(AudioActionError::Invalid(format!(
            "id não é dispositivo: {id}"
        )));
    }
    let current = current_snapshot()?;
    require_node(&current, id)?;
    let raw = raw_volume(volume);
    let command = if target == Target::Output {
        "set-sink-volume"
    } else {
        "set-source-volume"
    };
    run_pactl(&["--", command, device_name(id), &raw.to_string()])?;
    let applied = current_snapshot()?;
    require_volume(&applied, id, volume)?;
    Ok(applied)
}

pub fn set_audio_mute(id: &str, muted: bool) -> Result<Service<AudioSnapshot>, AudioActionError> {
    let target = parse_target(id)?;
    if target != Target::Output && target != Target::Input {
        return Err(AudioActionError::Invalid(format!(
            "id não é dispositivo: {id}"
        )));
    }
    let current = current_snapshot()?;
    require_node(&current, id)?;
    let command = if target == Target::Output {
        "set-sink-mute"
    } else {
        "set-source-mute"
    };
    run_pactl(&["--", command, device_name(id), &bool_flag(muted)])?;
    let applied = current_snapshot()?;
    let node = find_node(&applied, id).ok_or_else(|| not_found(id))?;
    if node.muted != muted {
        return Err(AudioActionError::Refused(format!(
            "releitura retornou muted={} para {id}",
            node.muted
        )));
    }
    Ok(applied)
}

fn set_audio_default(id: &str, kind: Target) -> Result<Service<AudioSnapshot>, AudioActionError> {
    let target = parse_target(id)?;
    if target != kind {
        return Err(AudioActionError::Invalid(format!(
            "id não é {} : {id}",
            if kind == Target::Output {
                "saída"
            } else {
                "entrada"
            }
        )));
    }
    let current = current_snapshot()?;
    require_node(&current, id)?;
    let command = if kind == Target::Output {
        "set-default-sink"
    } else {
        "set-default-source"
    };
    run_pactl(&["--", command, device_name(id)])?;
    let applied = current_snapshot()?;
    let node = find_node(&applied, id).ok_or_else(|| not_found(id))?;
    if !node.default {
        return Err(AudioActionError::Refused(format!(
            "releitura não marcou {id} como padrão"
        )));
    }
    Ok(applied)
}

pub fn set_audio_default_output(id: &str) -> Result<Service<AudioSnapshot>, AudioActionError> {
    match parse_target(id)? {
        Target::Output => set_audio_default(id, Target::Output),
        Target::CardProfile => set_card_profile(id),
        _ => Err(AudioActionError::Invalid(format!(
            "id não é saída nem perfil de placa: {id}"
        ))),
    }
}

/// Switches a sound card to a different output profile. The profile id carries
/// the card and the profile name separated by the first colon after `profile:`.
fn set_card_profile(id: &str) -> Result<Service<AudioSnapshot>, AudioActionError> {
    let (card, profile) = id
        .strip_prefix("profile:")
        .and_then(|rest| rest.split_once(':'))
        .filter(|(card, profile)| !card.is_empty() && !profile.is_empty())
        .ok_or_else(|| AudioActionError::Invalid(format!("perfil de placa inválido: {id}")))?;
    let current = current_snapshot()?;
    require_node(&current, id)?;
    run_pactl(&["--", "set-card-profile", card, profile])?;
    let applied = current_snapshot()?;
    let node = find_node(&applied, id).ok_or_else(|| not_found(id))?;
    if !node.default {
        return Err(AudioActionError::Refused(format!(
            "releitura não marcou o perfil {id} como ativo"
        )));
    }
    Ok(applied)
}

pub fn set_audio_default_input(id: &str) -> Result<Service<AudioSnapshot>, AudioActionError> {
    set_audio_default(id, Target::Input)
}

pub fn move_audio_stream(
    stream: &str,
    node_id: &str,
) -> Result<Service<AudioSnapshot>, AudioActionError> {
    let target = parse_target(stream)?;
    let device = parse_target(node_id)?;
    if (target == Target::Playback && device != Target::Output)
        || (target == Target::Recording && device != Target::Input)
    {
        return Err(AudioActionError::Invalid(format!(
            "movimento incompatível: {stream} → {node_id}"
        )));
    }
    let current = current_snapshot()?;
    require_stream(&current, stream)?;
    require_node(&current, node_id)?;
    let (verb, index) = match target {
        Target::Playback => ("move-sink-input", stream_index(stream)?),
        Target::Recording => ("move-source-output", stream_index(stream)?),
        _ => unreachable!("target validated above"),
    };
    run_pactl(&["--", verb, &index.to_string(), device_name(node_id)])?;
    let applied = current_snapshot()?;
    let reading = find_stream(&applied, stream).ok_or_else(|| not_found(stream))?;
    if reading.node_id != node_id {
        return Err(AudioActionError::Refused(format!(
            "releitura retornou node {} para {stream}",
            reading.node_id
        )));
    }
    Ok(applied)
}

pub fn set_audio_stream_volume(
    stream: &str,
    volume: f64,
) -> Result<Service<AudioSnapshot>, AudioActionError> {
    let volume = validate_volume(volume)?;
    let target = parse_target(stream)?;
    if target != Target::Playback && target != Target::Recording {
        return Err(AudioActionError::Invalid(format!(
            "id não é stream: {stream}"
        )));
    }
    let current = current_snapshot()?;
    require_stream(&current, stream)?;
    let raw = raw_volume(volume);
    let command = if target == Target::Playback {
        "set-sink-input-volume"
    } else {
        "set-source-output-volume"
    };
    run_pactl(&[
        "--",
        command,
        &stream_index(stream)?.to_string(),
        &raw.to_string(),
    ])?;
    let applied = current_snapshot()?;
    require_volume(&applied, stream, volume)?;
    Ok(applied)
}

pub fn set_audio_stream_mute(
    stream: &str,
    muted: bool,
) -> Result<Service<AudioSnapshot>, AudioActionError> {
    let target = parse_target(stream)?;
    if target != Target::Playback && target != Target::Recording {
        return Err(AudioActionError::Invalid(format!(
            "id não é stream: {stream}"
        )));
    }
    let current = current_snapshot()?;
    require_stream(&current, stream)?;
    let command = if target == Target::Playback {
        "set-sink-input-mute"
    } else {
        "set-source-output-mute"
    };
    run_pactl(&[
        "--",
        command,
        &stream_index(stream)?.to_string(),
        &bool_flag(muted),
    ])?;
    let applied = current_snapshot()?;
    let reading = find_stream(&applied, stream).ok_or_else(|| not_found(stream))?;
    if reading.muted != muted {
        return Err(AudioActionError::Refused(format!(
            "releitura retornou muted={} para {stream}",
            reading.muted
        )));
    }
    Ok(applied)
}

/// Starts the single Domicile-style watcher. Client events are ignored because
/// a `pactl` read is itself a client; relevant events wake the service thread.
pub fn start_audio_watcher(tx: Sender<u64>) -> Result<(), AudioActionError> {
    let mut child = pactl_command(audio_identity(), &["--", "-f", "json", "subscribe"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            AudioActionError::Unavailable(format!("pactl subscribe indisponível: {error}"))
        })?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AudioActionError::Unavailable("pactl subscribe sem stdout".to_owned()))?;
    thread::spawn(move || {
        let lines = std::io::BufReader::new(stdout).lines();
        for line in lines {
            let line = match line {
                Ok(line) => line,
                Err(_) => break,
            };
            if !audio_event(&line) {
                continue;
            }
            thread::sleep(std::time::Duration::from_millis(30));
            if tx.send(1).is_err() {
                break;
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    });
    Ok(())
}

fn audio_event(line: &str) -> bool {
    let Ok(event) = serde_json::from_str::<Value>(line) else {
        return false;
    };
    matches!(
        event.get("on").and_then(Value::as_str),
        Some("sink" | "source" | "sink-input" | "source-output" | "card" | "server")
    )
}

fn validate_volume(volume: f64) -> Result<f64, AudioActionError> {
    if !volume.is_finite() || volume < 0.0 || volume > MAX_VOLUME {
        return Err(AudioActionError::Invalid(format!(
            "volume deve ser finito entre 0 e {MAX_VOLUME}: {volume}"
        )));
    }
    Ok(volume)
}

fn raw_volume(volume: f64) -> u32 {
    (volume * NORMAL).round().clamp(0.0, MAX_VOLUME * NORMAL) as u32
}

fn parse_target(id: &str) -> Result<Target, AudioActionError> {
    for (target, prefix) in [
        (Target::Output, "output:"),
        (Target::Input, "input:"),
        (Target::Playback, "playback:"),
        (Target::Recording, "recording:"),
        (Target::CardProfile, "profile:"),
    ] {
        if let Some(key) = id.strip_prefix(prefix) {
            if key.is_empty() {
                break;
            }
            if matches!(target, Target::Playback | Target::Recording)
                && !key.bytes().all(|byte| byte.is_ascii_digit())
            {
                break;
            }
            if target == Target::CardProfile && !key.contains(':') {
                break;
            }
            return Ok(target);
        }
    }
    Err(AudioActionError::Invalid(format!("id desconhecido: {id}")))
}

fn stream_index(id: &str) -> Result<u32, AudioActionError> {
    id.rsplit_once(':')
        .and_then(|(_, key)| key.parse::<u32>().ok())
        .ok_or_else(|| AudioActionError::Invalid(format!("índice de stream inválido: {id}")))
}

fn device_name(id: &str) -> &str {
    id.split_once(':').map(|(_, key)| key).unwrap_or_default()
}

fn current_snapshot() -> Result<Service<AudioSnapshot>, AudioActionError> {
    let service = read_audio();
    let data = service.data.clone().ok_or_else(|| {
        AudioActionError::Unavailable(
            service
                .reason
                .unwrap_or_else(|| "servidor de áudio indisponível".to_owned()),
        )
    })?;
    Ok(Service::ready(data))
}

fn require_node(service: &Service<AudioSnapshot>, id: &str) -> Result<(), AudioActionError> {
    if find_node(service, id).is_some() {
        Ok(())
    } else {
        Err(not_found(id))
    }
}

fn require_stream(service: &Service<AudioSnapshot>, id: &str) -> Result<(), AudioActionError> {
    if find_stream(service, id).is_some() {
        Ok(())
    } else {
        Err(not_found(id))
    }
}

fn require_volume(
    service: &Service<AudioSnapshot>,
    id: &str,
    volume: f64,
) -> Result<(), AudioActionError> {
    if let Some(node) = find_node(service, id) {
        require_close_volume(node.volume, volume, id)
    } else if let Some(stream) = find_stream(service, id) {
        require_close_volume(stream.volume, volume, id)
    } else {
        Err(not_found(id))
    }
}

fn require_close_volume(actual: f64, requested: f64, id: &str) -> Result<(), AudioActionError> {
    if (actual - requested).abs() <= 0.000_1 {
        Ok(())
    } else {
        Err(AudioActionError::Refused(format!(
            "releitura retornou volume {actual} para {id}"
        )))
    }
}

fn find_node<'a>(service: &'a Service<AudioSnapshot>, id: &str) -> Option<&'a AudioNodeReading> {
    service
        .data
        .as_ref()?
        .nodes
        .iter()
        .find(|node| node.id == id)
}

fn find_stream<'a>(
    service: &'a Service<AudioSnapshot>,
    id: &str,
) -> Option<&'a AudioStreamReading> {
    service
        .data
        .as_ref()?
        .streams
        .iter()
        .find(|stream| stream.id == id)
}

fn not_found(id: &str) -> AudioActionError {
    AudioActionError::NotFound(format!("alvo de áudio não encontrado: {id}"))
}

fn bool_flag(value: bool) -> String {
    if value {
        "1".to_owned()
    } else {
        "0".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pactl_roda_direto_sem_identidade_de_sudo() {
        let command = pactl_command(None, &["-f", "json", "info"]);
        assert_eq!(command.get_program(), std::ffi::OsStr::new("pactl"));
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, ["-f", "json", "info"]);
    }

    #[test]
    fn pactl_rebaixa_para_o_usuario_com_setpriv_quando_ha_sudo_uid() {
        let command = pactl_command(
            Some((1000, 1000)),
            &["--", "set-sink-volume", "output:out-a", "65536"],
        );
        assert_eq!(
            command.get_program(),
            std::ffi::OsStr::new("/usr/bin/setpriv")
        );
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "--reuid",
                "1000",
                "--regid",
                "1000",
                "--init-groups",
                "--",
                "pactl",
                "--",
                "set-sink-volume",
                "output:out-a",
                "65536"
            ]
        );
    }

    #[test]
    fn pactl_identity_exige_uid_gid_numericos_e_nao_root() {
        let value = |raw: Option<&str>| raw.map(OsString::from);
        assert!(pactl_identity_from(value(Some("1000")), value(Some("1000"))).is_some());
        assert!(pactl_identity_from(value(Some("0")), value(Some("1000"))).is_none());
        assert!(pactl_identity_from(value(Some("1000")), value(Some("0"))).is_none());
        assert!(pactl_identity_from(value(Some("1000")), None).is_none());
        assert!(pactl_identity_from(value(Some("abc")), value(Some("1000"))).is_none());
    }

    const INFO: &str = r#"{"server_name":"PulseAudio (on PipeWire 1.4.2)","server_version":"15.0.0","user_name":"daniel","default_sink_name":"out-a","default_source_name":"in-a"}"#;
    const LIST: &str = r#"{"sinks":[{"index":1,"name":"out-a","description":"(null)","mute":false,"volume":{"front-left":{"value":32768}}},{"index":2,"name":"out-b","description":"Fones","mute":true,"volume":{"front-left":{"value":65536}}}],"sources":[{"index":3,"name":"in-a","description":"Microfone","mute":false,"volume":{"mono":{"value":65536}}}],"sink_inputs":[{"index":7,"sink":1,"mute":false,"volume":{"mono":{"value":16384}},"properties":{"application.name":"Firefox","application.process.binary":"firefox","media.name":"(null)"}}],"source_outputs":[],"cards":[{"index":48,"name":"card.hdmi","properties":{"device.description":"HDMI Card"},"active_profile":"output:hdmi-stereo","profiles":{"output:hdmi-stereo":{"description":"HDMI stereo","priority":5900,"available":true,"sinks":1},"output:hdmi-stereo-extra1":{"description":"HDMI stereo 2","priority":5700,"available":true,"sinks":1},"off":{"description":"Off","priority":0,"available":true,"sinks":0}},"ports":{"hdmi-output-0":{"name":"hdmi-output-0","description":"HDMI / DisplayPort","type":"HDMI","availability":"available","profiles":["output:hdmi-stereo"],"priority":5900},"hdmi-output-1":{"name":"hdmi-output-1","description":"HDMI / DisplayPort 2","type":"HDMI","availability":"available","profiles":["output:hdmi-stereo-extra1"],"priority":5800}}},{"index":49,"name":"card.analog","properties":{"device.description":"Analog Card"},"active_profile":"output:analog-stereo+input:analog-stereo","profiles":{"output:analog-stereo+input:analog-stereo":{"description":"Analog stereo","priority":6565,"available":true,"sinks":1},"output:iec958-stereo+input:analog-stereo":{"description":"Digital","priority":5565,"available":true,"sinks":1}},"ports":{"analog-output-lineout":{"name":"analog-output-lineout","description":null,"type":"Line","availability":"available","profiles":["output:analog-stereo+input:analog-stereo"],"priority":9000},"iec958-stereo-output":{"name":"iec958-stereo-output","description":null,"type":"SPDIF","availability":"availability unknown","profiles":["output:iec958-stereo+input:analog-stereo"],"priority":0}}}]}"#;

    #[test]
    fn parse_audio_uses_domicile_ids_loudest_channel_and_defaults() {
        let audio = parse_audio(INFO, LIST).expect("pactl JSON lido");
        assert_eq!(audio.server, "pipewire");
        let output_a = audio
            .nodes
            .iter()
            .find(|node| node.id == "output:out-a")
            .expect("saída A");
        assert_eq!(output_a.name, "out-a");
        assert_eq!(output_a.volume, 0.5);
        assert!(output_a.default);
        let output_b = audio
            .nodes
            .iter()
            .find(|node| node.id == "output:out-b")
            .expect("saída B");
        assert_eq!(output_b.name, "Fones");
        assert!(output_b.muted);
        assert!(audio.nodes.iter().any(|node| node.id == "input:in-a"));
        assert_eq!(audio.streams[0].id, "playback:7");
        assert_eq!(audio.streams[0].name, "Firefox");
        assert_eq!(audio.streams[0].app_id.as_deref(), Some("firefox"));
        assert_eq!(audio.streams[0].node_id, "output:out-a");
        assert_eq!(audio.streams[0].volume, 0.25);
        let profiles: Vec<_> = audio
            .nodes
            .iter()
            .filter(|node| node.kind == "profile")
            .collect();
        assert_eq!(profiles.len(), 4);
        assert_eq!(
            profiles[0].name,
            "HDMI / DisplayPort — HDMI Card"
        );
        assert!(profiles[0].default);
        assert_eq!(
            profiles[1].name,
            "HDMI / DisplayPort 2 — HDMI Card"
        );
        assert_eq!(
            profiles[2].name,
            "Saída de linha — Analog Card"
        );
        assert!(profiles[2].default);
        assert_eq!(
            profiles[3].name,
            "Saída digital (S/PDIF) — Analog Card"
        );
    }

    #[test]
    fn invalid_actions_are_refused_before_pactl() {
        assert!(validate_volume(f64::NAN).is_err());
        assert!(validate_volume(-0.1).is_err());
        assert!(validate_volume(1.6).is_err());
        assert!(parse_target("sink:out").is_err());
        assert!(parse_target("playback:not-index").is_err());
        assert!(parse_target("profile:card-without-profile").is_err());
        assert!(parse_target("profile:card:output:stereo").is_ok());
    }

    #[test]
    fn watcher_ignores_client_events_and_wakes_on_mixer_state() {
        assert!(!audio_event(r#"{"on":"client"}"#));
        assert!(audio_event(r#"{"on":"sink"}"#));
        assert!(audio_event(r#"{"on":"source-output"}"#));
    }
}

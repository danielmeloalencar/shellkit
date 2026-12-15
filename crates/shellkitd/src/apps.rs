//! Desktop entries XDG reais do P1 (SPEC 8; fonte 0.8.4 no API-LEDGER).
//!
//! O Rust é dono do snapshot. A web recebe `AppEntry` e envia somente o id;
//! argv nunca é fornecido pela página e nenhum comando passa por shell.
use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[cfg(test)]
use freedesktop_desktop_entry::Iter;
use freedesktop_desktop_entry::{desktop_entries, DesktopEntry};
use shellkit_protocol::domain::{AppEntry, AppsState};
use shellkit_protocol::RpcErr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchSpec {
    pub id: String,
    pub argv: Vec<String>,
    pub cwd: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ClientIdentity {
    uid: u32,
    gid: u32,
}

fn optional_id(key: &str, value: Option<OsString>) -> Result<Option<u32>, RpcErr> {
    value
        .map(|value| {
            value
                .into_string()
                .ok()
                .and_then(|value| value.parse::<u32>().ok())
                .filter(|id| *id != 0)
                .ok_or_else(|| {
                    RpcErr::new(
                        "invalid_launch_environment",
                        format!("{key} deve conter um UID/GID numérico não-root"),
                    )
                })
        })
        .transpose()
}

fn client_identity() -> Result<Option<ClientIdentity>, RpcErr> {
    client_identity_from(env::var_os("SUDO_UID"), env::var_os("SUDO_GID"))
}

fn client_identity_from(
    uid: Option<OsString>,
    gid: Option<OsString>,
) -> Result<Option<ClientIdentity>, RpcErr> {
    match (optional_id("SUDO_UID", uid)?, optional_id("SUDO_GID", gid)?) {
        (Some(uid), Some(gid)) => Ok(Some(ClientIdentity { uid, gid })),
        (None, None) => Ok(None),
        _ => Err(RpcErr::new(
            "invalid_launch_environment",
            "SUDO_UID e SUDO_GID precisam estar definidos juntos",
        )),
    }
}

fn client_path(inherited: Option<OsString>) -> Result<OsString, RpcErr> {
    let inherited = inherited.unwrap_or_default();
    let mut paths: Vec<PathBuf> = env::split_paths(&inherited).collect();
    for directory in ["/usr/local/games", "/usr/games"] {
        if !paths.iter().any(|path| path == Path::new(directory)) {
            paths.push(PathBuf::from(directory));
        }
    }
    env::join_paths(paths).map_err(|err| {
        RpcErr::new(
            "invalid_launch_environment",
            format!("PATH dos clientes inválido: {err}"),
        )
    })
}

fn app_command(
    spec: &LaunchSpec,
    socket_name: &str,
    identity: Option<ClientIdentity>,
    path: OsString,
) -> Result<Command, RpcErr> {
    let program = spec
        .argv
        .first()
        .ok_or_else(|| RpcErr::new("invalid_exec", format!("app {}: executável vazio", spec.id)))?;
    let mut command = if let Some(identity) = identity {
        let mut command = Command::new("/usr/bin/setpriv");
        command
            .arg("--reuid")
            .arg(identity.uid.to_string())
            .arg("--regid")
            .arg(identity.gid.to_string())
            .arg("--init-groups")
            .arg("--")
            .arg(program)
            .args(spec.argv.iter().skip(1));
        command
    } else {
        let mut command = Command::new(program);
        command.args(spec.argv.iter().skip(1));
        command
    };
    command
        .env("WAYLAND_DISPLAY", socket_name)
        .env("XDG_SESSION_TYPE", "wayland")
        // ADR-0024 (OQ-12 aprovado): apps do shellkit reportam o desktop
        // shellkit (modelo domicile). Só afeta os apps lançados aqui — a
        // sessão GNOME do host não muda. O roteamento de portais em dev é
        // por portals.conf (tools/portal-routing.sh), não por este env.
        .env("XDG_CURRENT_DESKTOP", "shellkit")
        .env("PATH", path)
        // Um WAYLAND_SOCKET herdado apontaria para um fd do host, não para o
        // compositor criado aqui. DISPLAY também não pode selecionar o host X11.
        .env_remove("WAYLAND_SOCKET")
        .env_remove("DISPLAY")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        // Herda o destino do log do shellkitd: erros de sandbox, permissão e
        // protocolo não podem mais desaparecer silenciosamente.
        .stderr(Stdio::inherit());
    if let Some(cwd) = &spec.cwd {
        command.current_dir(cwd);
    }
    Ok(command)
}

fn allow_client_socket(socket_name: &str, identity: ClientIdentity) -> Result<(), RpcErr> {
    let runtime_dir = env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| {
        RpcErr::new(
            "invalid_launch_environment",
            "XDG_RUNTIME_DIR ausente ao lançar cliente do usuário",
        )
    })?;
    let socket = PathBuf::from(runtime_dir).join(socket_name);
    std::os::unix::fs::chown(&socket, Some(identity.uid), Some(identity.gid)).map_err(|err| {
        RpcErr::new(
            "launch_failed",
            format!("permissão do socket Wayland {}: {err}", socket.display()),
        )
    })
}

/// Lança o desktop entry sem shell. Em uma sessão elevada por sudo, somente o
/// cliente baixa para o usuário que iniciou a sessão; o compositor permanece
/// privilegiado e nenhum sandbox de terceiros é desativado.
pub fn spawn_app(spec: &LaunchSpec, socket_name: &str) -> Result<Child, RpcErr> {
    let identity = client_identity()?;
    if let Some(identity) = identity {
        allow_client_socket(socket_name, identity)?;
        crate::log!(
            "[p1] apps.launch user id={} uid={} gid={} socket={socket_name}",
            spec.id,
            identity.uid,
            identity.gid
        );
    }
    let path = client_path(env::var_os("PATH"))?;
    app_command(spec, socket_name, identity, path)?
        .spawn()
        .map_err(|err| RpcErr::new("launch_failed", format!("app {}: spawn: {err}", spec.id)))
}

#[derive(Debug)]
pub struct AppCatalog {
    apps: Vec<AppEntry>,
    launches: BTreeMap<String, Result<LaunchSpec, RpcErr>>,
}

impl AppCatalog {
    pub fn discover() -> Self {
        let locales: Vec<String> = Vec::new();
        Self::from_entries(desktop_entries(&locales), &locales)
    }

    /// Entrada controlada dos testes e mesma ordem de precedência do `Iter`
    /// XDG: o primeiro ID encontrado vence; duplicatas posteriores não viram
    /// outro app nem substituem seu comando.
    #[cfg(test)]
    fn from_paths(paths: Vec<PathBuf>) -> Self {
        let locales: Vec<String> = Vec::new();
        let entries = Iter::new(paths.into_iter())
            .filter_map(|path| DesktopEntry::from_path(path, Some(&locales)).ok())
            .collect();
        Self::from_entries(entries, &locales)
    }

    fn from_entries(entries: Vec<DesktopEntry>, locales: &[String]) -> Self {
        let mut apps = Vec::new();
        let mut launches = BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        for entry in entries {
            if entry.hidden() || entry.no_display() || entry.type_() != Some("Application") {
                continue;
            }
            let id = entry.id().to_string();
            let Some(name) = entry.name(locales) else {
                continue;
            };
            let Some(exec) = entry.exec() else {
                continue;
            };
            if !seen.insert(id.clone()) {
                continue;
            }
            let categories: Vec<String> = entry
                .categories()
                .unwrap_or_default()
                .into_iter()
                .filter(|category| !category.is_empty())
                .map(str::to_string)
                .collect();
            let launch = if entry.terminal() {
                Err(RpcErr::new(
                    "unsupported",
                    format!("app {id} exige Terminal=true; suporte chega com política de terminal"),
                ))
            } else {
                entry
                    .parse_exec()
                    .map_err(|err| RpcErr::new("invalid_exec", format!("app {id}: {err}")))
                    .and_then(|argv| {
                        if argv.first().is_some_and(|arg| !arg.is_empty()) {
                            Ok(LaunchSpec {
                                id: id.clone(),
                                argv,
                                cwd: entry.path().map(PathBuf::from),
                            })
                        } else {
                            Err(RpcErr::new(
                                "invalid_exec",
                                format!("app {id}: executável vazio"),
                            ))
                        }
                    })
            };
            launches.insert(id.clone(), launch);
            apps.push(AppEntry {
                id,
                name: name.into_owned(),
                description: entry.comment(locales).map(|value| value.into_owned()),
                icon: entry.icon().map(str::to_string),
                categories,
                exec: exec.to_string(),
            });
        }
        apps.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.id.cmp(&b.id))
        });
        Self { apps, launches }
    }

    pub fn snapshot(&self) -> AppsState {
        let mut by_category: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for app in &self.apps {
            for category in &app.categories {
                by_category
                    .entry(category.clone())
                    .or_default()
                    .push(app.id.clone());
            }
        }
        AppsState {
            all: self.apps.clone(),
            by_category,
            // Histórico e pins persistidos são M5; rodando depende de
            // StartupWMClass/matching confiável, não de heurística de título.
            recent: Vec::new(),
            running: Vec::new(),
            pinned: Vec::new(),
        }
    }

    pub fn launch(&self, id: &str) -> Result<LaunchSpec, RpcErr> {
        self.launches
            .get(id)
            .cloned()
            .unwrap_or_else(|| Err(RpcErr::new("not_found", format!("app desconhecido: {id}"))))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        app_command, client_identity_from, client_path, AppCatalog, ClientIdentity, LaunchSpec,
    };
    use std::ffi::{OsStr, OsString};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("shellkit-apps-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("foot.desktop"),
            "[Desktop Entry]\nType=Application\nName=Foot Terminal\nComment=Wayland terminal\nIcon=foot\nCategories=System;TerminalEmulator;\nExec=foot --title=shellkit-proof\n",
        )
        .unwrap();
        fs::write(
            root.join("hidden.desktop"),
            "[Desktop Entry]\nType=Application\nName=Hidden\nExec=hidden\nHidden=true\n",
        )
        .unwrap();
        fs::write(
            root.join("terminal.desktop"),
            "[Desktop Entry]\nType=Application\nName=Terminal App\nExec=htop\nTerminal=true\n",
        )
        .unwrap();
        root
    }

    #[test]
    fn snapshot_tem_apps_reais_categorias_e_filtra_ocultos() {
        let root = fixture();
        let catalog = AppCatalog::from_paths(vec![root.clone()]);
        let snapshot = catalog.snapshot();
        assert_eq!(snapshot.all.len(), 2);
        assert!(snapshot.all.iter().any(|app| app.id == "foot"));
        assert!(!snapshot.all.iter().any(|app| app.id == "hidden"));
        assert_eq!(snapshot.by_category["System"], ["foot"]);
        assert!(snapshot.recent.is_empty() && snapshot.running.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn launch_parseia_exec_sem_shell_e_erros_sao_tipados() {
        let root = fixture();
        let catalog = AppCatalog::from_paths(vec![root.clone()]);
        let launch = catalog.launch("foot").unwrap();
        assert_eq!(launch.argv, ["foot", "--title=shellkit-proof"]);
        assert_eq!(
            catalog.launch("missing").unwrap_err().error.code,
            "not_found"
        );
        assert_eq!(
            catalog.launch("terminal").unwrap_err().error.code,
            "unsupported"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cliente_sudo_baixa_identidade_sem_desativar_sandbox() {
        let identity = client_identity_from(Some("1000".into()), Some("1000".into()))
            .unwrap()
            .unwrap();
        assert_eq!(
            identity,
            ClientIdentity {
                uid: 1000,
                gid: 1000
            }
        );
        assert!(client_identity_from(Some("1000".into()), None).is_err());
        assert!(client_identity_from(Some("0".into()), Some("0".into())).is_err());

        let spec = LaunchSpec {
            id: "example".into(),
            argv: vec!["example-browser".into(), "--new-window".into()],
            cwd: None,
        };
        let path = client_path(Some(OsString::from("/usr/bin:/bin"))).unwrap();
        let command = app_command(&spec, "shellkit-test", Some(identity), path).unwrap();
        assert_eq!(command.get_program(), OsStr::new("/usr/bin/setpriv"));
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
                "example-browser",
                "--new-window",
            ]
        );
        assert!(!args.iter().any(|arg| arg == "--no-sandbox"));
        let path = command
            .get_envs()
            .find(|(key, _)| *key == OsStr::new("PATH"))
            .and_then(|(_, value)| value)
            .unwrap();
        assert_eq!(
            path,
            OsStr::new("/usr/bin:/bin:/usr/local/games:/usr/games")
        );
        assert!(command
            .get_envs()
            .any(|(key, value)| key == OsStr::new("DISPLAY") && value.is_none()));
        assert!(command
            .get_envs()
            .any(|(key, value)| key == OsStr::new("WAYLAND_DISPLAY")
                && value == Some(OsStr::new("shellkit-test"))));
        // ADR-0024: apps do shellkit reportam o desktop shellkit.
        assert!(command
            .get_envs()
            .any(|(key, value)| key == OsStr::new("XDG_CURRENT_DESKTOP")
                && value == Some(OsStr::new("shellkit"))));
    }

    #[test]
    fn cliente_sem_sudo_conserva_programa_do_desktop_entry() {
        let spec = LaunchSpec {
            id: "example".into(),
            argv: vec!["example".into(), "--flag".into()],
            cwd: None,
        };
        let command = app_command(
            &spec,
            "shellkit-test",
            None,
            OsString::from("/usr/bin:/bin"),
        )
        .unwrap();
        assert_eq!(command.get_program(), OsStr::new("example"));
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, [OsStr::new("--flag")]);
    }
}

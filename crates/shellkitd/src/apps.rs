//! Desktop entries XDG reais do P1 (SPEC 8; fonte 0.8.4 no API-LEDGER).
//!
//! O Rust é dono do snapshot. A web recebe `AppEntry` e envia somente o id;
//! argv nunca é fornecido pela página e nenhum comando passa por shell.
use std::collections::BTreeMap;
use std::path::PathBuf;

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
    use super::AppCatalog;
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
}

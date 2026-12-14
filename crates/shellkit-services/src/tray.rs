//! Host de tray: `org.kde.StatusNotifierWatcher` + leitura dos itens.
//!
//! Mecanismo do domicile (`docs/architecture/SYSTEM-TRAY.md`), sem nada de
//! engine: o compositor hospeda o watcher, lê os itens e a web desenha os
//! ícones/menus. Esta primeira versão usa **varredura por ciclo** (provisão
//! reversível, R6) em vez de `MatchRule`/`NameOwnerChanged`: um item que some
//! é removido na próxima leitura. Menus (`com.canonical.dbusmenu`) ficam para
//! o passo seguinte; `TrayItem.menu` sai vazio enquanto não lidos.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::Type;
use zbus::{interface, Connection, OwnedObjectPath, OwnedVariant, Proxy, Variant};

pub const WATCHER_NAME: &str = "org.kde.StatusNotifierWatcher";
pub const WATCHER_PATH: &str = "/StatusNotifierWatcher";
pub const ITEM_INTERFACE: &str = "org.kde.StatusNotifierItem";
pub const ITEM_PATH: &str = "/StatusNotifierItem";

/// Um item publicável. `menu` são as entradas do DBusMenu (árvore achatada na
/// ordem de leitura); vazio quando o item não tem menu ou ele não foi lido.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrayItemRecord {
    pub id: String,
    pub title: String,
    /// `Active`/`Passive`/`NeedsAttention` do item.
    pub status: String,
    pub icon: Option<String>,
    /// Caminho do DBusMenu no barramento do item, quando existe.
    pub menu_path: Option<String>,
    pub item_is_menu: bool,
    pub menu: Vec<TrayMenuEntryRecord>,
}

/// Uma entrada do menu, na forma do contrato (`TrayMenuEntry`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrayMenuEntryRecord {
    /// O id numérico do dbusmenu, como texto (o clique usa o número).
    pub id: String,
    /// Rótulo com o mnemônico `_` removido (`__` vira `_`).
    pub label: String,
    pub enabled: bool,
}

/// Registro de itens. `Arc` compartilha entre o ObjectServer e o shellkitd.
#[derive(Clone, Debug, Default)]
pub struct TrayWatcher {
    items: Arc<Mutex<HashMap<String, String>>>,
    /// `Id` do item → (barramento, caminho), para o clique.
    ids: Arc<Mutex<HashMap<String, (String, String)>>>,
}

/// Endereço de um item a partir de `RegisterStatusNotifierItem(service)` e do
/// remetente da chamada (domicile `host/src/tray.rs:90`).
fn address(service: &str, sender: &str) -> (String, String) {
    match service.find('/') {
        // Caminho de objeto na conexão do remetente (libappindicator).
        Some(0) => (sender.to_owned(), service.to_owned()),
        // `nome/caminho`.
        Some(at) => (service[..at].to_owned(), service[at..].to_owned()),
        // A spec e o KDE passam só o nome de barramento.
        None => (service.to_owned(), ITEM_PATH.to_owned()),
    }
}

/// O método `org.kde.StatusNotifierItem` de cada clique (domicile
/// `host/src/tray.rs:99-105`). Sem token xdg-activation nesta fase.
fn click_method(action: &str) -> &'static str {
    match action {
        "secondary" => "SecondaryActivate",
        "context" => "ContextMenu",
        _ => "Activate",
    }
}

impl TrayWatcher {
    /// Pares (barramento, caminho) registrados, em ordem estável.
    pub fn registered(&self) -> Vec<(String, String)> {
        let items = self.items.lock().expect("itens do tray").clone();
        let mut list: Vec<(String, String)> = items.into_iter().collect();
        list.sort();
        list
    }

    /// Lê cada item e devolve os publicáveis. Itens `Passive` são ignorados
    /// (decisão domicile) e item ilegível é removido — sumiu ou está morto.
    pub fn read_items(&self, connection: &Connection) -> Vec<TrayItemRecord> {
        let mut records = Vec::new();
        for (bus, path) in self.registered() {
            let properties = match get_all(connection, &bus, &path) {
                Ok(properties) => properties,
                Err(_) => {
                    self.items
                        .lock()
                        .expect("itens do tray")
                        .remove(&bus);
                    continue;
                }
            };
            let status = text(&properties, "Status").unwrap_or_default();
            if status == "Passive" {
                continue;
            }
            let record = TrayItemRecord {
                id: text(&properties, "Id").unwrap_or_else(|| bus.clone()),
                title: text(&properties, "Title").unwrap_or_default(),
                status,
                icon: text(&properties, "IconName").filter(|icon| !icon.is_empty()),
                menu_path: menu_path(&properties),
                item_is_menu: boolean(&properties, "ItemIsMenu"),
                menu: match menu_path(&properties) {
                    Some(path) => read_menu(connection, &bus, &path).unwrap_or_default(),
                    None => Vec::new(),
                },
            };
            self.ids
                .lock()
                .expect("ids do tray")
                .insert(record.id.clone(), (bus, path));
            records.push(record);
        }
        records
    }

    /// Clica no item `id`: `Activate` (padrão), `SecondaryActivate`
    /// (`secondary`) ou `ContextMenu` (`context`), com `call_noreply` — um
    /// clique nunca espera o aplicativo. Origem (0, 0): clientes Wayland não
    /// posicionam janelas (decisão domicile). `Err` = item inexistente ou
    /// falha D-Bus.
    pub fn activate(
        &self,
        connection: &Connection,
        id: &str,
        action: &str,
    ) -> zbus::Result<()> {
        let Some((bus, path)) = self.ids.lock().expect("ids do tray").get(id).cloned() else {
            return Err(zbus::Error::Failure(format!("item {id} inexistente")));
        };
        zbus::block_on(async {
            let proxy = Proxy::new(connection, bus.as_str(), path.as_str(), ITEM_INTERFACE).await?;
            proxy
                .call_noreply(click_method(action), &(0i32, 0i32))
                .await
        })
    }
}

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl TrayWatcher {
    /// Enfileira o registro; a leitura das propriedades acontece no ciclo do
    /// serviço, nunca no executor do barramento.
    fn register_status_notifier_item(&self, service: &str, #[zbus(header)] header: Header<'_>) {
        let Some(sender) = header.sender() else {
            return;
        };
        let (bus, path) = address(service, sender.as_str());
        self.items
            .lock()
            .expect("itens do tray")
            .insert(bus, path);
    }

    /// Ignora outros hosts: este compositor é o único tray da sessão.
    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.registered().into_iter().map(|(bus, _)| bus).collect()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

/// `Properties.GetAll` do item, numa chamada só (domicile `tray.rs:484-490`).
fn get_all(
    connection: &Connection,
    bus: &str,
    path: &str,
) -> zbus::Result<HashMap<String, OwnedVariant>> {
    zbus::block_on(async {
        let proxy = Proxy::new(connection, bus, path, "org.freedesktop.DBus.Properties").await?;
        proxy.call("GetAll", &(ITEM_INTERFACE,)).await
    })
}

fn text(properties: &HashMap<String, OwnedVariant>, key: &str) -> Option<String> {
    properties
        .get(key)
        .and_then(|value| String::try_from(value.clone()).ok())
}

fn boolean(properties: &HashMap<String, OwnedVariant>, key: &str) -> bool {
    properties
        .get(key)
        .and_then(|value| bool::try_from(value.clone()).ok())
        .unwrap_or(false)
}

/// Caminho do menu; `/` e `/NO_DBUSMENU` significam "sem menu" (domicile).
fn menu_path(properties: &HashMap<String, OwnedVariant>) -> Option<String> {
    properties
        .get("Menu")
        .and_then(|value| OwnedObjectPath::try_from(value.clone()).ok())
        .map(|path| path.as_str().to_owned())
        .filter(|path| path != "/" && path != "/NO_DBUSMENU")
}

/// Item do layout do dbusmenu: `(ia{sv}av)` — id, propriedades, filhos.
/// `id`/`properties` existem no fio; a leitura usa os filhos.
#[derive(Debug, Type, Deserialize)]
#[zbus(signature = "(ia{sv}av)")]
struct MenuLayout {
    #[allow(dead_code)]
    id: i32,
    #[allow(dead_code)]
    properties: HashMap<String, OwnedVariant>,
    children: Vec<OwnedVariant>,
}

/// Lê o menu do item: `AboutToShow(0)` e depois `GetLayout(0, -1, [])`,
/// achatando a árvore na ordem de leitura (domicile `dbusmenu.ts:204-240`).
/// Entrada invisível sai; separador não vira entrada clicável. `None` é
/// falha de leitura (item morto ou menu quebrado): o item fica sem menu.
fn read_menu(
    connection: &Connection,
    bus: &str,
    path: &str,
) -> Option<Vec<TrayMenuEntryRecord>> {
    zbus::block_on(async {
        let proxy = Proxy::new(connection, bus, path, DBUSMENU_INTERFACE).await?;
        let changed: bool = proxy.call("AboutToShow", &(0i32,)).await?;
        let (_revision, root): (u32, MenuLayout) = proxy
            .call("GetLayout", &(0i32, -1i32, Vec::<String>::new()))
            .await?;
        let root = if changed {
            // O aplicativo disse que mudou: releia (uma vez por ciclo).
            proxy
                .call::<_, _, (u32, MenuLayout)>(
                    "GetLayout",
                    &(0i32, -1i32, Vec::<String>::new()),
                )
                .await?
                .1
        } else {
            root
        };
        let mut entries = Vec::new();
        collect_entries(&root.children, &mut entries, 0);
        Ok::<_, zbus::Error>(entries)
    })
    .ok()
}

const DBUSMENU_INTERFACE: &str = "com.canonical.dbusmenu";

/// Teto de profundidade: menus reais não passam disso; um ciclo no item não
/// pode travar o ciclo de serviços.
const MENU_MAX_DEPTH: usize = 8;

fn collect_entries(
    children: &[OwnedVariant],
    out: &mut Vec<TrayMenuEntryRecord>,
    depth: usize,
) {
    if depth > MENU_MAX_DEPTH {
        return;
    }
    for child in children {
        if let Ok(value) = Variant::try_from(child) {
            collect_entry(&value, out, depth);
        }
    }
}

fn collect_entry(value: &Variant<'_>, out: &mut Vec<TrayMenuEntryRecord>, depth: usize) {
    let Variant::Structure(fields) = value else {
        return;
    };
    let fields = fields.fields();
    if fields.len() != 3 {
        return;
    }
    let Variant::I32(id) = &fields[0] else {
        return;
    };
    let Variant::Dict(properties) = &fields[1] else {
        return;
    };
    let mut label = None;
    let mut enabled = true;
    let mut visible = true;
    let mut separator = false;
    let mut submenu = false;
    for (key, value) in properties.iter() {
        let Variant::Str(key) = key else {
            continue;
        };
        match key.as_str() {
            "label" => {
                if let Variant::Str(text) = value {
                    label = Some(text.as_str().to_owned());
                }
            }
            "enabled" => {
                if let Variant::Bool(flag) = value {
                    enabled = *flag;
                }
            }
            "visible" => {
                if let Variant::Bool(flag) = value {
                    visible = *flag;
                }
            }
            "type" => {
                if let Variant::Str(text) = value {
                    separator = text.as_str() == "separator";
                }
            }
            "children-display" => {
                if let Variant::Str(text) = value {
                    submenu = text.as_str() == "submenu";
                }
            }
            _ => {}
        }
    }
    if !visible {
        return;
    }
    if !separator
        && let Some(label) = label
    {
        out.push(TrayMenuEntryRecord {
            id: id.to_string(),
            label: unescape_label(&label),
            enabled,
        });
    }
    if submenu
        && let Variant::Array(children) = &fields[2]
    {
        let owned: Vec<OwnedVariant> = children
            .iter()
            .filter_map(|child| child.try_to_owned().ok())
            .collect();
        collect_entries(&owned, out, depth + 1);
    }
}

/// Inverso do `dbusmenuLabel` do domicile: `&&`/`__` escapam; `&` vira `_` e
/// `_` de mnemônico sai do rótulo.
fn unescape_label(label: &str) -> String {
    let mut out = String::new();
    let mut chars = label.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '&' => match chars.peek() {
                Some('&') => {
                    chars.next();
                    out.push('&');
                }
                _ => out.push('_'),
            },
            '_' => {
                if chars.peek() == Some(&'_') {
                    chars.next();
                    out.push('_');
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// Conexão viva do watcher + handle dos itens + se o nome é nosso.
pub struct TrayService {
    _connection: Connection,
    pub watcher: TrayWatcher,
    pub owned: bool,
}

impl TrayService {
    /// Lê os itens registrados no NOSSO watcher; ilegíveis são removidos.
    pub fn read_items(&self) -> Vec<TrayItemRecord> {
        self.watcher.read_items(&self._connection)
    }

    /// Clica no item `id` (método conforme `action`); `Err` = inexistente.
    pub fn activate(&self, id: &str, action: &str) -> zbus::Result<()> {
        self.watcher.activate(&self._connection, id, action)
    }
}

/// Bloqueia a thread chamadora: conecta na sessão, serve o watcher e toma os
/// nomes (watcher + host; itens checam o host antes de registrar). Se o nome
/// do watcher já tem dono (a sessão aninhada de outro desktop), devolve
/// `owned: false` e o domínio fica indisponível — recomendação domicile.
pub fn start_tray_service() -> zbus::Result<TrayService> {
    zbus::block_on(async {
        let connection = Connection::session().await?;
        let watcher = TrayWatcher::default();
        connection
            .object_server()
            .at(WATCHER_PATH, watcher.clone())
            .await?;
        let owned = match connection.request_name(WATCHER_NAME).await {
            Ok(()) => true,
            Err(zbus::Error::NameTaken) => false,
            Err(error) => return Err(error),
        };
        // O nome de host é best-effort: sem ele alguns itens não registram.
        let _ = connection
            .request_name(format!("org.kde.StatusNotifierHost-{}", std::process::id()))
            .await;
        Ok(TrayService {
            _connection: connection,
            watcher,
            owned,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nomes próprios de teste por processo (elementos nunca começam com dígito).
    fn test_name(kind: &str) -> String {
        format!("org.shellkit.test.tray.{kind}p{}", std::process::id())
    }

    /// Item mínimo de teste: só as propriedades que o host lê + `Activate`.
    struct TestItem {
        activated: std::sync::Arc<std::sync::atomic::AtomicU32>,
    }

    #[interface(name = "org.kde.StatusNotifierItem")]
    impl TestItem {
        #[zbus(property)]
        fn id(&self) -> String {
            "teste".to_owned()
        }

        #[zbus(property)]
        fn title(&self) -> String {
            "Item de teste".to_owned()
        }

        #[zbus(property)]
        fn status(&self) -> String {
            "Active".to_owned()
        }

        #[zbus(property)]
        fn icon_name(&self) -> String {
            String::new()
        }

        #[zbus(property)]
        fn menu(&self) -> OwnedObjectPath {
            "/NO_DBUSMENU".try_into().expect("caminho válido")
        }

        #[zbus(property)]
        fn item_is_menu(&self) -> bool {
            false
        }

        fn activate(&self, _x: i32, _y: i32) {
            use std::sync::atomic::Ordering;
            self.activated.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn watcher_registra_e_le_itens_na_sessao_real() {
        // `read_items` é síncrono (block_on próprio): o teste fica em fases
        // FORA do runtime para nunca aninhar `block_on`.
        let watcher = TrayWatcher::default();
        let item_name = test_name("item.");
        let bogus = test_name("bogus.");
        let counter = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let (watcher_connection, client, destination, item_connection) = zbus::block_on(async {
            let watcher_connection = zbus::connection::Builder::session()
                .serve_at(WATCHER_PATH, watcher.clone())
                .name(test_name("watcher."))
                .build()
                .await
                .expect("conexão do watcher");
            let client = Connection::session().await.expect("conexão do cliente");
            let destination = watcher_connection
                .unique_name()
                .expect("nome único")
                .as_str()
                .to_owned();
            let item_connection = zbus::connection::Builder::session()
                .serve_at(ITEM_PATH, TestItem {
                    activated: counter.clone(),
                })
                .name(test_name("item."))
                .build()
                .await
                .expect("conexão do item");
            Ok::<_, zbus::Error>((watcher_connection, client, destination, item_connection))
        })
        .expect("conexões da sessão");

        zbus::block_on(async {
            let proxy = Proxy::new(&client, destination.as_str(), WATCHER_PATH, WATCHER_NAME)
                .await
                .expect("proxy do watcher");
            let registered: zbus::Result<()> = proxy
                .call("RegisterStatusNotifierItem", &(item_name.as_str(),))
                .await;
            assert!(registered.is_ok(), "registro do item");
        });

        assert!(watcher
            .registered()
            .iter()
            .any(|(bus, path)| bus == &item_name && path == ITEM_PATH));
        let items = watcher.read_items(&client);
        assert_eq!(items.len(), 1, "um item legível");
        assert_eq!(items[0].id, "teste");
        assert_eq!(items[0].title, "Item de teste");
        assert_eq!(items[0].status, "Active");
        assert_eq!(items[0].menu_path, None, "/NO_DBUSMENU não é menu");

        // Clique: Activate chega ao item com `call_noreply` e não espera —
        // a entrega é assíncrona, então o teste aguarda com teto de tempo.
        watcher
            .activate(&client, "teste", "primary")
            .expect("Activate no item de teste");
        let mut seen = 0u32;
        for _ in 0..200 {
            seen = counter.load(std::sync::atomic::Ordering::Relaxed);
            if seen >= 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(seen, 1, "Activate contado pelo item");
        assert!(
            watcher.activate(&client, "inexistente", "primary").is_err(),
            "item inexistente não clica"
        );

        // Item registrado mas ilegível (barramento inexistente) é removido
        // na próxima leitura, sem panic.
        zbus::block_on(async {
            let proxy = Proxy::new(&client, destination.as_str(), WATCHER_PATH, WATCHER_NAME)
                .await
                .expect("proxy do watcher");
            let bogus_registered: zbus::Result<()> = proxy
                .call("RegisterStatusNotifierItem", &(bogus.as_str(),))
                .await;
            assert!(bogus_registered.is_ok());
        });
        assert!(watcher.registered().iter().any(|(bus, _)| bus == &bogus));
        watcher.read_items(&client);
        assert!(
            !watcher.registered().iter().any(|(bus, _)| bus == &bogus),
            "item ilegível sai do registro"
        );
        drop(watcher_connection);
        drop(item_connection);
    }
}

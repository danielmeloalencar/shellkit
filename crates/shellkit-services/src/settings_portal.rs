//! `org.freedesktop.impl.portal.Settings` (bloco portais 2, ADR-0023/0024):
//! apps leem o tema do desktop pelo portal. Modelo do domicile
//! (`platform/portals/settings/src/lib.rs`, consultado antes — R9):
//! `Read`/`ReadOne` (v2) + `ReadAll` com prefixo de namespace + sinal
//! `SettingChanged`; chave que este desktop não serve devolve erro para o
//! frontend tentar o próximo backend (nada inventado).
//!
//! Fonte dos valores: a MESMA leitura real de tema do snapshot
//! (`ThemeSnapshot.scheme`: `dark`/`light`/`auto`, vinda do gsettings).
//! `color-scheme` do portal: 0 = sem preferência, 1 = dark, 2 = light
//! (spec; domicile `color_scheme()` — não é cast da ordem do enum).
//!
//! Honesto: `accent-color` NÃO é servido — a leitura do gsettings é um
//! nome (`blue`…), e o portal espera `(ddd)` RGB; o mapeamento nome→RGB
//! do GNOME não foi verificado em fonte, então a chave fica para o
//! próximo backend. Demais chaves (contrast, reduced-motion, ícones,
//! cursor, fontes) também não são lidas ⇒ erro/next backend.

use std::collections::HashMap;
use std::sync::Mutex;

use zbus::object_server::SignalEmitter;
use zbus::{interface, OwnedVariant, Variant};

/// Namespace padrão que os toolkits leem para o esquema de cores.
const APPEARANCE: &str = "org.freedesktop.appearance";
/// Interface do GNOME que o GTK 3 lê (esquema de cores como string).
const INTERFACE: &str = "org.gnome.desktop.interface";
const COLOR_SCHEME: &str = "color-scheme";

/// Uma configuração servida: namespace, chave e valor.
type Setting = (&'static str, &'static str, OwnedVariant);

/// O backend Settings. `scheme` é o valor lido do sistema
/// (`dark`/`light`/`auto`); `None` = tema ainda não lido/indisponível
/// (nenhuma chave servida — o frontend tenta o próximo backend).
#[derive(Default)]
pub struct SettingsPortal {
    scheme: Mutex<Option<String>>,
}

/// `ReadAll` com prefixo: casa componentes pontilhados inteiros
/// (`org.freedesktop` casa `org.freedesktop.appearance`;
/// `org.freedesktop.appear` não). Lista vazia casa tudo (domicile
/// `wants()`).
fn wants(namespace: &str, requested: &[String]) -> bool {
    requested.is_empty()
        || requested.iter().any(|prefix| {
            namespace == prefix
                || namespace
                    .strip_prefix(prefix.as_str())
                    .is_some_and(|rest| rest.starts_with('.'))
        })
}

/// Todas as chaves servidas para o esquema lido. `auto` ⇒ 0 (sem
/// preferência) no portal e `default` no GTK — nunca palpite.
fn values(scheme: Option<&str>) -> Vec<Setting> {
    let Some(scheme) = scheme else {
        return Vec::new();
    };
    let (portal_value, gtk_value) = match scheme {
        "dark" => (1u32, "prefer-dark"),
        "light" => (2u32, "prefer-light"),
        _ => (0u32, "default"),
    };
    vec![
        (
            APPEARANCE,
            COLOR_SCHEME,
            OwnedVariant::from(portal_value),
        ),
        (
            INTERFACE,
            COLOR_SCHEME,
            OwnedVariant::try_from(Variant::from(gtk_value))
                .expect("string não carrega fds"),
        ),
    ]
}

#[interface(name = "org.freedesktop.impl.portal.Settings")]
impl SettingsPortal {
    /// Nome da v1, ainda chamado por frontends antigos (domicile).
    fn read(&self, namespace: &str, key: &str) -> zbus::fdo::Result<OwnedVariant> {
        self.read_one(namespace, key)
    }

    /// Uma configuração (v2). Chave não servida ⇒ erro: o frontend passa
    /// ao próximo backend (domicile `read_one`; o spec nomeia
    /// `org.freedesktop.portal.Error.NotFound`, mas o frontend não
    /// distingue o nome do erro e o `fdo::Error` não o tem).
    fn read_one(&self, namespace: &str, key: &str) -> zbus::fdo::Result<OwnedVariant> {
        let scheme = self.scheme.lock().expect("settings portal").clone();
        values(scheme.as_deref())
            .into_iter()
            .find(|(ns, k, _)| *ns == namespace && *k == key)
            .map(|(_, _, value)| value)
            .ok_or_else(|| {
                zbus::fdo::Error::UnknownProperty(format!(
                    "{namespace} {key} não é servido por este desktop"
                ))
            })
    }

    /// Todas as configurações dos namespaces pedidos (prefixo pontilhado).
    fn read_all(
        &self,
        namespaces: Vec<String>,
    ) -> HashMap<String, HashMap<String, OwnedVariant>> {
        let scheme = self.scheme.lock().expect("settings portal").clone();
        let mut read: HashMap<String, HashMap<String, OwnedVariant>> = HashMap::new();
        for (namespace, key, value) in values(scheme.as_deref()) {
            if wants(namespace, &namespaces) {
                read.entry(namespace.to_string())
                    .or_default()
                    .insert(key.to_string(), value);
            }
        }
        read
    }

    #[zbus(signal)]
    async fn setting_changed(
        emitter: &SignalEmitter<'_>,
        namespace: &str,
        key: &str,
        value: Variant<'_>,
    ) -> zbus::Result<()>;

    // `name` explícito (atributo de método, fora de `property(...)`): o
    // default do zbus é PascalCase ("Version"; zbus_macros/src/iface.rs:262)
    // e o spec do portal é "version".
    #[zbus(property(emits_changed_signal = "const"), name = "version")]
    fn version(&self) -> u32 {
        2
    }
}

impl SettingsPortal {
    /// Guarda o novo esquema e devolve SOMENTE as chaves que mudaram
    /// (domicile `changed()`/`moved()`): quem escuta `SettingChanged`
    /// recebe apenas o que se moveu.
    pub fn apply(&self, scheme: Option<String>) -> Vec<Setting> {
        let mut slot = self.scheme.lock().expect("settings portal");
        let moved = moved(slot.as_deref(), scheme.as_deref());
        *slot = scheme;
        moved
    }
}

/// Chaves cujos valores diferem entre dois esquemas.
fn moved(was: Option<&str>, now: Option<&str>) -> Vec<Setting> {
    let before = values(was);
    let after = values(now);
    after
        .into_iter()
        .filter(|(ns, key, value)| {
            !before
                .iter()
                .any(|(bns, bkey, bvalue)| bns == ns && bkey == key && bvalue == value)
        })
        .collect()
}

/// Núcleo async de [`update_settings`]: aplica o esquema e emite
/// `SettingChanged` para cada chave movida. Usável dentro de um runtime
/// existente (testes); a versão bloqueante é para a thread de serviços.
pub async fn update_settings_async(
    settings: &zbus::object_server::InterfaceRef<SettingsPortal>,
    scheme: Option<String>,
) -> zbus::Result<()> {
    let moved = settings.get_mut().await.apply(scheme);
    for (namespace, key, value) in moved {
        SettingsPortal::setting_changed(
            settings.signal_emitter(),
            namespace,
            key,
            Variant::from(value),
        )
        .await?;
    }
    Ok(())
}

/// Aplica o esquema lido e emite `SettingChanged` para cada chave movida.
/// Bloqueia a thread chamadora (a thread de serviços do shellkitd — nunca
/// o loop principal). `None` limpa (tema indisponível ⇒ sem chaves).
pub fn update_settings(
    settings: &zbus::object_server::InterfaceRef<SettingsPortal>,
    scheme: Option<String>,
) -> zbus::Result<()> {
    zbus::block_on(update_settings_async(settings, scheme))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn portal(scheme: Option<&str>) -> SettingsPortal {
        let portal = SettingsPortal::default();
        portal.apply(scheme.map(String::from));
        portal
    }

    #[test]
    fn dark_e_um_light_e_dois_auto_e_zero() {
        // Os números do portal diferem da ordem do enum (0 = sem
        // preferência; domicile `color_scheme`).
        let dark = portal(Some("dark"));
        assert_eq!(
            u32::try_from(dark.read_one(APPEARANCE, COLOR_SCHEME).expect("chave")),
            Ok(1)
        );
        let light = portal(Some("light"));
        assert_eq!(
            u32::try_from(light.read_one(APPEARANCE, COLOR_SCHEME).expect("chave")),
            Ok(2)
        );
        let auto = portal(Some("auto"));
        assert_eq!(
            u32::try_from(auto.read_one(APPEARANCE, COLOR_SCHEME).expect("chave")),
            Ok(0)
        );
        assert_eq!(
            String::try_from(auto.read_one(INTERFACE, COLOR_SCHEME).expect("chave")),
            Ok("default".to_owned())
        );
    }

    #[test]
    fn chave_nao_servida_devolve_erro_para_o_proximo_backend() {
        let settings = portal(Some("dark"));
        // accent-color não é servido (leitura é nome, não RGB — honesto).
        assert!(settings.read_one(APPEARANCE, "accent-color").is_err());
        assert!(settings.read_one(INTERFACE, "icon-theme").is_err());
        assert!(settings.read_one("org.inexistente", "x").is_err());
        // Tema não lido: nenhuma chave.
        let vazio = portal(None);
        assert!(vazio.read_one(APPEARANCE, COLOR_SCHEME).is_err());
        assert!(vazio.read_all(Vec::new()).is_empty());
    }

    #[test]
    fn read_all_casa_prefixo_pontilhado_inteiro() {
        let settings = portal(Some("dark"));
        let tudo = settings.read_all(Vec::new());
        assert_eq!(tudo.len(), 2);
        let so_appearance = settings.read_all(vec!["org.freedesktop".to_owned()]);
        assert_eq!(so_appearance.len(), 1);
        assert!(so_appearance.contains_key(APPEARANCE));
        // Prefixo parcial NÃO casa (domicile `wants`).
        let parcial = settings.read_all(vec!["org.freedesktop.appear".to_owned()]);
        assert!(parcial.is_empty());
        let interface = settings.read_all(vec![INTERFACE.to_owned()]);
        assert_eq!(interface.len(), 1);
        assert_eq!(
            String::try_from(interface[INTERFACE][COLOR_SCHEME].try_clone().expect("clone")),
            Ok("prefer-dark".to_owned())
        );
    }

    #[test]
    fn apply_devolve_so_o_que_mudou() {
        let settings = portal(Some("dark"));
        // Mesmo esquema: nada se move.
        assert!(settings.apply(Some("dark".to_owned())).is_empty());
        // dark → light: as duas chaves de esquema mudam.
        let moved = settings.apply(Some("light".to_owned()));
        assert_eq!(moved.len(), 2);
        // light → None (tema ficou indisponível): as chaves somem — o
        // sinal não carrega "chave removida"; o próximo Read erra (honesto).
        let removidas = settings.apply(None);
        assert!(removidas.is_empty());
        assert!(settings.read_one(APPEARANCE, COLOR_SCHEME).is_err());
    }

    /// Roundtrip no bus real com nome único: Read/ReadAll/version e o sinal
    /// `SettingChanged` chegam a um listener de verdade.
    #[test]
    fn settings_no_bus_real_com_sinal_para_listener() {
        use futures_util::StreamExt;
        zbus::block_on(async {
            let connection = zbus::connection::Builder::session()
                .serve_at(
                    crate::portals::OBJECT_PATH,
                    SettingsPortal::default(),
                )
                .build()
                .await
                .expect("conexão do backend");
            let server = connection.object_server();
            let settings = server
                .interface::<_, SettingsPortal>(crate::portals::OBJECT_PATH)
                .await
                .expect("interface servida");
            let name = connection.unique_name().expect("nome único").to_string();

            let client = zbus::Connection::session().await.expect("cliente");
            let proxy = zbus::Proxy::new(
                &client,
                name.clone(),
                crate::portals::OBJECT_PATH,
                "org.freedesktop.impl.portal.Settings",
            )
            .await
            .expect("proxy");
            assert_eq!(proxy.get_property::<u32>("version").await.expect("version"), 2);

            let mut signals = proxy
                .receive_signal("SettingChanged")
                .await
                .expect("assinatura do sinal");

            // Primeira aplicação: dark.
            crate::settings_portal::update_settings_async(&settings, Some("dark".to_owned()))
                .await
                .expect("aplicar dark");
            let signal = signals.next().await.expect("sinal");
            let (ns, key, value) = signal
                .body()
                .deserialize::<(String, String, OwnedVariant)>()
                .expect("corpo do sinal");
            assert_eq!((ns.as_str(), key.as_str()), (APPEARANCE, COLOR_SCHEME));
            assert_eq!(u32::try_from(value).expect("u32"), 1);
            let signal = signals.next().await.expect("sinal gtk");
            let (_, _, gtk) = signal
                .body()
                .deserialize::<(String, String, OwnedVariant)>()
                .expect("corpo");
            assert_eq!(String::try_from(gtk).expect("string"), "prefer-dark");

            // ReadOne via bus com o valor aplicado.
            let value: OwnedVariant = proxy
                .call("ReadOne", &(APPEARANCE, COLOR_SCHEME))
                .await
                .expect("ReadOne");
            assert_eq!(u32::try_from(value).expect("u32"), 1);

            // dark → light: dois sinais, valores novos.
            crate::settings_portal::update_settings_async(&settings, Some("light".to_owned()))
                .await
                .expect("aplicar light");
            let signal = signals.next().await.expect("sinal");
            let (_, _, value) = signal
                .body()
                .deserialize::<(String, String, OwnedVariant)>()
                .expect("corpo");
            assert_eq!(u32::try_from(value).expect("u32"), 2);
            let _ = signals.next().await.expect("sinal gtk");
        });
    }
}
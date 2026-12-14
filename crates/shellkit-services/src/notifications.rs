//! Servidor de notificações: dono de `org.freedesktop.Notifications`.
//!
//! Mecanismo D-Bus real (M5 passo 6), com as decisões do domicile
//! (`referecias/domicile/docs/architecture/NOTIFICATIONS.md`): o compositor é
//! o servidor e o shell desenha os toasts/drawer. O nome só é pedido na
//! sessão do shellkit — em desenvolvimento o GNOME já o possui (S5). As
//! assinaturas usadas estão no `docs/API-LEDGER.md`, seção passo 6.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use zbus::object_server::SignalEmitter;
use zbus::{interface, Connection, OwnedVariant};

pub const NOTIFICATIONS_NAME: &str = "org.freedesktop.Notifications";
pub const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";

/// Capacidades honestas do servidor hoje: o shell desenha o corpo. Ações e
/// ícones entram quando o drawer do shell as consumir (passo 7+).
const CAPABILITIES: [&str; 1] = ["body"];

/// Uma notificação ativa, na forma que o snapshot publica para a web.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NotificationRecord {
    pub id: u32,
    pub app_name: String,
    pub summary: String,
    pub body: String,
    /// Pares `[chave, rótulo]` recebidos de `Notify`.
    pub actions: Vec<String>,
    /// Criação em ms desde a época (Unix), medido de verdade no `Notify`.
    pub time: u64,
}

#[derive(Debug, Default)]
struct NotificationsState {
    next_id: AtomicU32,
    active: Mutex<Vec<NotificationRecord>>,
    /// Estado do próprio servidor (não há método D-Bus para "não perturbe");
    /// o shell muda via RPC quando esse passo existir.
    dnd: AtomicBool,
}

/// Handle compartilhável: o ObjectServer serve um clone e o `shellkitd` lê o
/// MESMO estado por `Arc` (o clone compartilha, não duplica).
#[derive(Clone, Debug, Default)]
pub struct NotificationsServer {
    state: Arc<NotificationsState>,
}

impl NotificationsServer {
    /// Notificações ativas agora (para publicar no snapshot da web).
    pub fn active(&self) -> Vec<NotificationRecord> {
        self.state.active.lock().expect("lista de notificações").clone()
    }

    pub fn dnd(&self) -> bool {
        self.state.dnd.load(Ordering::Relaxed)
    }

    pub fn set_dnd(&self, value: bool) {
        self.state.dnd.store(value, Ordering::Relaxed);
    }
}

#[interface(name = "org.freedesktop.Notifications")]
impl NotificationsServer {
    /// `Notify` do contrato: cria (ou substitui) e devolve o id.
    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &mut self,
        app_name: &str,
        replaces_id: u32,
        _app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<String>,
        _hints: HashMap<String, OwnedVariant>,
        _expire_timeout: i32,
    ) -> zbus::fdo::Result<u32> {
        let mut active = self.state.active.lock().expect("lista de notificações");
        if replaces_id != 0
            && let Some(record) = active.iter_mut().find(|record| record.id == replaces_id)
        {
            record.app_name = app_name.to_owned();
            record.summary = summary.to_owned();
            record.body = body.to_owned();
            record.actions = actions;
            return Ok(replaces_id);
        }
        let id = self.state.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_millis() as u64)
            .unwrap_or(0);
        active.push(NotificationRecord {
            id,
            app_name: app_name.to_owned(),
            summary: summary.to_owned(),
            body: body.to_owned(),
            actions,
            time,
        });
        Ok(id)
    }

    /// `CloseNotification`: remove e emite `NotificationClosed`. Id
    /// inexistente responde `InvalidArgs` (sem variante `InvalidId` no zbus).
    async fn close_notification(
        &mut self,
        id: u32,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        {
            let mut active = self.state.active.lock().expect("lista de notificações");
            let Some(index) = active.iter().position(|record| record.id == id) else {
                return Err(zbus::fdo::Error::InvalidArgs(format!(
                    "id {id} inexistente"
                )));
            };
            active.remove(index);
        }
        Self::notification_closed(&emitter, id).await?;
        Ok(())
    }

    fn get_capabilities(&self) -> zbus::fdo::Result<Vec<String>> {
        Ok(CAPABILITIES.iter().map(|cap| cap.to_string()).collect())
    }

    fn get_server_information(&self) -> zbus::fdo::Result<(String, String, String, String)> {
        Ok((
            "shellkit".to_owned(),
            "shellkit project".to_owned(),
            env!("CARGO_PKG_VERSION").to_owned(),
            "1.2".to_owned(),
        ))
    }

    #[zbus(signal)]
    async fn notification_closed(
        signal_emitter: &SignalEmitter<'_>,
        id: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(
        signal_emitter: &SignalEmitter<'_>,
        id: u32,
        action_key: String,
    ) -> zbus::Result<()>;
}

/// Serve a interface e pede o nome na sessão dada. Chamar somente na sessão
/// do shellkit: em outra sessão o dono atual permanece o que já existir.
/// Devolve se o nome foi obtido (`false` = já tinha dono, por exemplo o GNOME
/// em uma sessão de desenvolvimento).
pub async fn serve(session: &Connection, server: NotificationsServer) -> zbus::Result<bool> {
    session
        .object_server()
        .at(NOTIFICATIONS_PATH, server)
        .await?;
    match session.request_name(NOTIFICATIONS_NAME).await {
        Ok(()) => Ok(true),
        Err(zbus::Error::NameTaken) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Conexão viva do servidor + handle do estado + se o nome é nosso.
pub struct NotificationsService {
    _connection: Connection,
    pub server: NotificationsServer,
    pub owned: bool,
}

/// Bloqueia a thread chamadora: conecta na sessão, serve a interface e tenta
/// o nome. Manter o `NotificationsService` vivo enquanto a sessão existir.
pub fn start_notifications_service() -> zbus::Result<NotificationsService> {
    zbus::block_on(async {
        let connection = Connection::session().await?;
        let server = NotificationsServer::default();
        let owned = serve(&connection, server.clone()).await?;
        Ok(NotificationsService {
            _connection: connection,
            server,
            owned,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::Proxy;

    /// Nome próprio por processo: nunca disputa o nome real com o GNOME.
    fn test_name() -> String {
        // Elementos de nome well-known não podem começar com dígito.
        format!("org.shellkit.test.notifications.p{}", std::process::id())
    }

    #[test]
    fn servidor_atende_contrato_na_sessao_real() {
        zbus::block_on(async {
            let connection = zbus::connection::Builder::session()
                .serve_at(NOTIFICATIONS_PATH, NotificationsServer::default())
                .name(test_name())
                .build()
                .await
                .expect("conexão do servidor");
            let client = Connection::session().await.expect("conexão do cliente");
            let destination = connection.unique_name().expect("nome único").clone();
            let proxy = Proxy::new(&client, destination, NOTIFICATIONS_PATH, NOTIFICATIONS_NAME)
                .await
                .expect("proxy do cliente");

            let id: u32 = proxy
                .call(
                    "Notify",
                    &(
                        "app",
                        0u32,
                        "",
                        "Título",
                        "Corpo",
                        Vec::<String>::new(),
                        HashMap::<String, OwnedVariant>::new(),
                        -1i32,
                    ),
                )
                .await
                .expect("notify");
            assert_eq!(id, 1);

            let capabilities: Vec<String> = proxy
                .call("GetCapabilities", &())
                .await
                .expect("get capabilities");
            assert_eq!(capabilities, vec!["body"]);

            let info: (String, String, String, String) = proxy
                .call("GetServerInformation", &())
                .await
                .expect("get server information");
            assert_eq!(info.0, "shellkit");
            assert_eq!(info.3, "1.2");

            // `replaces_id` substitui sem criar novo id.
            let replaced: u32 = proxy
                .call(
                    "Notify",
                    &(
                        "app",
                        1u32,
                        "",
                        "Título novo",
                        "Corpo novo",
                        Vec::<String>::new(),
                        HashMap::<String, OwnedVariant>::new(),
                        -1i32,
                    ),
                )
                .await
                .expect("notify replace");
            assert_eq!(replaced, 1);

            let closed: zbus::Result<()> = proxy
                .call("CloseNotification", &(1u32,))
                .await;
            assert!(closed.is_ok(), "close real deve ter sucesso");

            let missing: zbus::Result<()> = proxy.call("CloseNotification", &(1u32,)).await;
            assert!(missing.is_err(), "fechar id inexistente deve falhar");
        });
    }
}

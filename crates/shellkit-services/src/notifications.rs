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
use zbus::{Connection, OwnedVariant, interface};

pub const NOTIFICATIONS_NAME: &str = "org.freedesktop.Notifications";
pub const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";

/// Capacidades honestas: a central do shell desenha corpo e botões de ação.
const CAPABILITIES: [&str; 2] = ["body", "actions"];

/// Razões do sinal `NotificationClosed` (assinatura viva `uu`): dispensa ou
/// limpeza pelo usuário = 2; `CloseNotification` pelo aplicativo = 3.
const CLOSED_BY_USER: u32 = 2;
const CLOSED_BY_APPLICATION: u32 = 3;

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

/// Aviso de mudança para o loop de serviços (Fase 1e/M5): chamado no ato de
/// `Notify`/`Close`/`clear`/DND, sem esperar o ciclo de `collect()`.
pub type NotificationChangeListener = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct NotificationsState {
    next_id: AtomicU32,
    active: Mutex<Vec<NotificationRecord>>,
    /// Estado do próprio servidor (não há método D-Bus para "não perturbe");
    /// o shell muda via RPC `notifications.setDnd`.
    dnd: AtomicBool,
    /// Conexão viva da sessão para emitir `NotificationClosed`/
    /// `ActionInvoked` fora de chamadas D-Bus (preenchida por `serve`).
    /// Ausente em testes só-de-estado: a emissão vira no-op.
    connection: Mutex<Option<Connection>>,
    change: Mutex<Option<NotificationChangeListener>>,
}

impl std::fmt::Debug for NotificationsState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotificationsState")
            .field("active", &self.active)
            .field("dnd", &self.dnd)
            .finish_non_exhaustive()
    }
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
        self.state
            .active
            .lock()
            .expect("lista de notificações")
            .clone()
    }

    pub fn dnd(&self) -> bool {
        self.state.dnd.load(Ordering::Relaxed)
    }

    pub fn set_dnd(&self, value: bool) {
        self.state.dnd.store(value, Ordering::Relaxed);
        self.emit_changed();
    }

    /// Registra (ou remove) o aviso de mudança usado pelo `shellkitd` para
    /// publicar o domínio `notifications` em tempo real.
    pub fn set_change_listener(&self, listener: Option<NotificationChangeListener>) {
        *self.state.change.lock().expect("listener de notificações") = listener;
    }

    /// Avisa sem segurar a lista: o listener relê `active()`/`dnd()` por Arc.
    fn emit_changed(&self) {
        let listener = self
            .state
            .change
            .lock()
            .expect("listener de notificações")
            .clone();
        if let Some(listener) = listener {
            listener();
        }
    }

    /// Se `id` está ativo (para erro tipado honesto antes de emitir).
    pub fn has(&self, id: u32) -> bool {
        self.state
            .active
            .lock()
            .expect("lista de notificações")
            .iter()
            .any(|record| record.id == id)
    }

    /// Cria notificação vinda do shell (RPC `notifications.notify`): mesmo
    /// mecanismo do `Notify`, com `replaces_id=0` (nunca substitui).
    pub fn push(&self, app_name: &str, summary: &str, body: &str, actions: Vec<String>) -> u32 {
        self.insert_record(app_name, 0, summary, body, actions)
    }

    /// Remove `id` do estado; id inexistente é `InvalidArgs` (mesma regra do
    /// `CloseNotification`).
    pub fn remove(&self, id: u32) -> zbus::fdo::Result<()> {
        self.remove_record(id)
    }

    /// Remove todas as ativas, devolvendo os ids em ordem de chegada (RPC
    /// `notifications.clear`).
    pub fn remove_all(&self) -> Vec<u32> {
        let ids = {
            let mut active = self.state.active.lock().expect("lista de notificações");
            let ids = active.iter().map(|record| record.id).collect();
            active.clear();
            ids
        };
        self.emit_changed();
        ids
    }

    /// Emite `NotificationClosed(id, reason=2)` no bus da sessão para uma
    /// dispensa/limpeza pelo usuário. Sem conexão é no-op com sucesso.
    pub async fn emit_closed(&self, id: u32) -> zbus::Result<()> {
        let Some(connection) = self
            .state
            .connection
            .lock()
            .expect("slot de conexão")
            .clone()
        else {
            return Ok(());
        };
        connection
            .emit_signal(
                None::<&str>,
                NOTIFICATIONS_PATH,
                "org.freedesktop.Notifications",
                "NotificationClosed",
                &(id, CLOSED_BY_USER),
            )
            .await
    }

    /// Emite `ActionInvoked(id, chave)` — estratégia do domicile: o shell
    /// aperta o botão e o servidor avisa o app; a notificação NÃO é
    /// removida (o spec do freedesktop mantém a viva até `Close`).
    pub async fn emit_action(&self, id: u32, action: &str) -> zbus::Result<()> {
        let Some(connection) = self
            .state
            .connection
            .lock()
            .expect("slot de conexão")
            .clone()
        else {
            return Ok(());
        };
        connection
            .emit_signal(
                None::<&str>,
                NOTIFICATIONS_PATH,
                "org.freedesktop.Notifications",
                "ActionInvoked",
                &(id, action.to_owned()),
            )
            .await
    }

    fn insert_record(
        &self,
        app_name: &str,
        replaces_id: u32,
        summary: &str,
        body: &str,
        actions: Vec<String>,
    ) -> u32 {
        let id = {
            let mut active = self.state.active.lock().expect("lista de notificações");
            if replaces_id != 0
                && let Some(record) = active.iter_mut().find(|record| record.id == replaces_id)
            {
                record.app_name = app_name.to_owned();
                record.summary = summary.to_owned();
                record.body = body.to_owned();
                record.actions = actions;
                replaces_id
            } else {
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
                id
            }
        };
        self.emit_changed();
        id
    }

    fn remove_record(&self, id: u32) -> zbus::fdo::Result<()> {
        {
            let mut active = self.state.active.lock().expect("lista de notificações");
            let Some(index) = active.iter().position(|record| record.id == id) else {
                return Err(zbus::fdo::Error::InvalidArgs(format!(
                    "id {id} inexistente"
                )));
            };
            active.remove(index);
        }
        self.emit_changed();
        Ok(())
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
        Ok(self.insert_record(app_name, replaces_id, summary, body, actions))
    }

    /// `CloseNotification`: remove e emite `NotificationClosed(id, reason=3)`.
    /// Id inexistente responde `InvalidArgs` (sem `InvalidId` no zbus).
    async fn close_notification(
        &mut self,
        id: u32,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        self.remove_record(id)?;
        Self::notification_closed(&emitter, id, CLOSED_BY_APPLICATION).await?;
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
        reason: u32,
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
    // Conexão viva para as emissões fora de chamadas D-Bus (ações do shell).
    *server.state.connection.lock().expect("slot de conexão") = Some(session.clone());
    session
        .object_server()
        .at(NOTIFICATIONS_PATH, server)
        .await?;
    // Posse estrita compartilhada (helper do crate): `DO_NOT_QUEUE` e só
    // `PrimaryOwner` é dono — nunca toma o nome do GNOME (o default do zbus
    // seria permissivo, vendor fdo/dbus.rs:91-94).
    crate::request_owned_name(session, NOTIFICATIONS_NAME).await
}

/// Conexão viva do servidor + handle do estado + se o nome é nosso.
pub struct NotificationsService {
    _connection: Connection,
    pub server: NotificationsServer,
    pub owned: bool,
    /// Nome único do nosso dono no bus (`GetNameOwner` do contrato).
    pub owner: String,
}

/// Bloqueia a thread chamadora: conecta na sessão, serve a interface e tenta
/// o nome. Manter o `NotificationsService` vivo enquanto a sessão existir.
pub fn start_notifications_service() -> zbus::Result<NotificationsService> {
    zbus::block_on(async {
        let connection = Connection::session().await?;
        let server = NotificationsServer::default();
        let owned = serve(&connection, server.clone()).await?;
        let owner = connection
            .unique_name()
            .map(ToString::to_string)
            .unwrap_or_else(|| NOTIFICATIONS_NAME.to_string());
        Ok(NotificationsService {
            _connection: connection,
            server,
            owned,
            owner,
        })
    })
}

/// Emite `NotificationClosed` em thread nova: o chamador (loop principal)
/// nunca bloqueia; a remoção do estado já ocorreu antes. Sem conexão, no-op.
pub fn spawn_emit_closed(server: NotificationsServer, id: u32) {
    std::thread::spawn(move || {
        if let Err(error) = zbus::block_on(server.emit_closed(id)) {
            eprintln!("[shellkit-services] NotificationClosed id={id} não emitido: {error}");
        }
    });
}

/// Emite `ActionInvoked` em thread nova (mesma regra de `spawn_emit_closed`).
pub fn spawn_emit_action(server: NotificationsServer, id: u32, action: String) {
    std::thread::spawn(move || {
        if let Err(error) = zbus::block_on(server.emit_action(id, &action)) {
            eprintln!("[shellkit-services] ActionInvoked id={id} não emitido: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use zbus::Proxy;

    /// O listener dispara no ato de `Notify`/`Close`/`clear`/DND — sem ciclo
    /// de `collect()` — e nunca segura o cadeado da lista ao ser chamado.
    #[test]
    fn listener_de_mudanca_dispara_em_cada_acao() {
        let server = NotificationsServer::default();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        server.set_change_listener(Some(Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        })));
        let id = server.push("app", "oi", "corpo", vec![]);
        assert_eq!(server.active().len(), 1);
        server.remove(id).expect("remover");
        let id = server.push("app", "segundo", "", vec![]);
        server.remove_all();
        assert!(id > 0);
        server.set_dnd(true);
        assert_eq!(calls.load(Ordering::Relaxed), 5);
    }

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
            assert_eq!(capabilities, vec!["body", "actions"]);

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

            let closed: zbus::Result<()> = proxy.call("CloseNotification", &(1u32,)).await;
            assert!(closed.is_ok(), "close real deve ter sucesso");

            let missing: zbus::Result<()> = proxy.call("CloseNotification", &(1u32,)).await;
            assert!(missing.is_err(), "fechar id inexistente deve falhar");
        });
    }

    /// Ações do shell (RPCs) operam o MESMO estado que o `Notify`/
    /// `CloseNotification` do bus: push/remove/clear/dnd, com erro honesto
    /// para id inexistente. Sem conexão (default), as emissões são no-op.
    #[test]
    fn acoes_do_shell_operam_o_mesmo_estado() {
        let server = NotificationsServer::default();
        let first = server.push(
            "app",
            "Título",
            "Corpo",
            vec!["ok".to_owned(), "OK".to_owned()],
        );
        assert_eq!(first, 1);
        assert!(server.has(first));
        assert_eq!(
            server.active()[0].actions,
            vec!["ok".to_owned(), "OK".to_owned()]
        );
        server.remove(first).expect("remove real");
        assert!(!server.has(first));
        assert!(
            server.remove(first).is_err(),
            "remove de id inexistente deve falhar"
        );
        let second = server.push("app", "A", "B", Vec::new());
        let third = server.push("app", "C", "D", Vec::new());
        assert_eq!(server.remove_all(), vec![second, third]);
        assert!(server.active().is_empty());
        server.set_dnd(true);
        assert!(server.dnd());
    }

    /// As emissões `NotificationClosed`/`ActionInvoked` saem de verdade no
    /// bus da sessão e um listener as recebe com o corpo certo (estratégia
    /// do domicile: o shell aperta, o servidor avisa o app).
    #[test]
    fn emissoes_chegam_a_um_listener_na_sessao_real() {
        zbus::block_on(async {
            use futures_util::StreamExt;
            let server = NotificationsServer::default();
            let connection = zbus::connection::Builder::session()
                .serve_at(NOTIFICATIONS_PATH, server.clone())
                .name(test_name())
                .build()
                .await
                .expect("conexão do servidor");
            // `serve_at` registra o objeto; a conexão viva é ligada depois
            // (mesmo estado compartilhado por Arc).
            *server.state.connection.lock().expect("slot de conexão") = Some(connection.clone());
            let listener = Connection::session().await.expect("conexão do listener");
            let destination = connection.unique_name().expect("nome único").clone();
            let proxy = Proxy::new(
                &listener,
                destination,
                NOTIFICATIONS_PATH,
                NOTIFICATIONS_NAME,
            )
            .await
            .expect("proxy do listener");
            let mut closed = proxy
                .receive_signal("NotificationClosed")
                .await
                .expect("inscrever closed");
            let mut invoked = proxy
                .receive_signal("ActionInvoked")
                .await
                .expect("inscrever action");
            let id = server.push("app", "T", "B", Vec::new());
            server.remove(id).expect("remove");
            server.emit_closed(id).await.expect("emit closed");
            server
                .emit_action(id, "default")
                .await
                .expect("emit action");
            let signal = closed.next().await.expect("sinal NotificationClosed");
            let (closed_id, reason): (u32, u32) = signal.body().deserialize().expect("body closed");
            assert_eq!((closed_id, reason), (id, 2));
            let signal = invoked.next().await.expect("sinal ActionInvoked");
            let (invoked_id, key): (u32, String) =
                signal.body().deserialize().expect("body action");
            assert_eq!((invoked_id, key.as_str()), (id, "default"));

            // O fechamento pedido pelo aplicativo usa reason=3, não a razão
            // de dispensa pelo usuário emitida pelas ações do shell.
            let from_app = server.push("app", "Fecha pelo app", "B", Vec::new());
            let result: zbus::Result<()> = proxy.call("CloseNotification", &(from_app,)).await;
            result.expect("CloseNotification");
            let signal = closed.next().await.expect("closed pelo aplicativo");
            let (closed_id, reason): (u32, u32) =
                signal.body().deserialize().expect("body closed pelo app");
            assert_eq!((closed_id, reason), (from_app, 3));
        });
    }
}

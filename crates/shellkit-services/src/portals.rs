//! Backend de portais (ADR-0023): o shellkit é o backend do
//! xdg-desktop-portal real e possui `org.freedesktop.impl.portal.desktop.shellkit`
//! — o nome do backend, NUNCA o do frontend
//! `org.freedesktop.portal.Desktop` (modelo validado pelo domicile:
//! `platform/core/compositor/src/portals/mod.rs:78-82` — "so other portal
//! interfaces still reach their own backends").
//!
//! Interfaces em `/org/freedesktop/portal/desktop` (domicile
//! `platform/portals/core/src/lib.rs:18`); respostas `0` sucesso, `1`
//! cancelado pelo usuário, `2` qualquer outro fim (domicile
//! `platform/core/protocol/src/lib.rs:2593-2621`); `Request.Close` cancela a
//! requisição com resposta `2` (domicile `platform/portals/core/src/request.rs`);
//! sem ninguém escutando, recusa na hora (domicile `queue.rs:257-260`).
//!
//! Escopo: FileChooser (`OpenFile`/`SaveFile`/`SaveFiles`) com os filtros do
//! spec (`filters`/`current_filter`) e withdraw publicado à web. As
//! assinaturas dos filtros são as que o frontend 1.20.3 valida
//! (`file-chooser.c:328-365`; evidência
//! `docs/evidence/M5/portal-routing-sources-20261215.md`); os results
//! repassam `current_filter` ao app (`file-chooser.c:100-107`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use futures_channel::oneshot::{Receiver, channel};
use zbus::object_server::ObjectServer;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant};

pub const BACKEND_NAME: &str = "org.freedesktop.impl.portal.desktop.shellkit";
pub const OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";

/// Modo de escolha de arquivos (`FileChooserMode` do spec do portal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileChooserMode {
    Open,
    Save,
    SaveFiles,
}

/// Filtro do FileChooser: `(sa(us))` no protocolo — nome + lista de padrões
/// `(kind, pattern)`; kind `0` = glob, `1` = MIME type (spec do portal;
/// o frontend valida o tipo antes de chamar o backend).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileFilter {
    pub name: String,
    pub patterns: Vec<(u32, String)>,
}

/// T4: pedido de captura de tela — o backend Screenshot envia ao loop
/// principal do shellkitd (canal próprio), que spawna a thread de captura
/// (`shellkitd::capture`); a resposta é o caminho do PNG ou um erro.
pub struct CaptureRequest {
    pub reply: futures_channel::oneshot::Sender<Result<std::path::PathBuf, String>>,
}

/// Requisição de FileChooser publicada para o shell (diálogo web, ADR-0023).
#[derive(Debug, Clone, serde::Serialize)]
pub struct FileChooserRequest {
    pub id: u32,
    pub app_id: String,
    pub mode: FileChooserMode,
    pub title: String,
    /// Filtros pedidos pelo app (`filters`); vazio = sem restrição.
    pub filters: Vec<FileFilter>,
    /// Filtro inicialmente selecionado (`current_filter`), se o app pediu.
    pub current_filter: Option<FileFilter>,
}

/// Resposta do shell a uma requisição de FileChooser.
#[derive(Debug, Clone)]
pub enum FileAnswer {
    /// Caminhos ABSOLUTOS (arquivos, ou a pasta no caso de `SaveFiles`);
    /// codificados como `uris` `file://` e resposta `0`. O filtro escolhido
    /// no diálogo (se houver) volta nos results como `current_filter`.
    Chosen(Vec<String>, Option<FileFilter>),
    /// Cancelado pelo usuário: resposta `1`.
    Canceled,
    /// `Request.Close` ou perda do respondente: resposta `2`.
    Withdrawn,
}

/// Lê `filters` `a(sa(us))` e `current_filter` `(sa(us))` das options.
/// Entrada malformada vira lista vazia/`None` (o frontend já valida antes
/// de chamar; aqui a leitura é tolerante, nunca inventa filtro).
fn parse_filters(options: &HashMap<String, OwnedVariant>) -> (Vec<FileFilter>, Option<FileFilter>) {
    let filters = options
        .get("filters")
        .and_then(|value| value.try_clone().ok())
        .and_then(|value| Vec::<(String, Vec<(u32, String)>)>::try_from(value).ok())
        .map(|entries| {
            entries
                .into_iter()
                .map(|(name, patterns)| FileFilter { name, patterns })
                .collect()
        })
        .unwrap_or_default();
    let current_filter = options
        .get("current_filter")
        .and_then(|value| value.try_clone().ok())
        .and_then(|value| <(String, Vec<(u32, String)>)>::try_from(value).ok())
        .map(|(name, patterns)| FileFilter { name, patterns });
    (filters, current_filter)
}

/// Fila de requisições de portal (a `Queue` do domicile reduzida a
/// FileChooser). A escuta é ligada pelo `shellkitd` quando há shell web
/// conectado (`set_listening`); sem escuta, `submit` devolve `None` e a
/// chamada recusa na hora (honesto, resposta `2`).
#[derive(Default)]
pub struct PortalQueue {
    next_id: AtomicU32,
    pending: Mutex<HashMap<u32, futures_channel::oneshot::Sender<FileAnswer>>>,
    listening: Mutex<bool>,
    /// Listener único (padrão `Queue::listen` do domicile): recebe cada
    /// requisição publicada para a web desenhar o diálogo.
    listener: Mutex<Option<RequestListener>>,
    /// Listener de withdraw: a aplicação fechou o `Request` e a web deve
    /// fechar o diálogo correspondente (evento `portal.withdraw {id}`).
    withdraw_listener: Mutex<Option<WithdrawListener>>,
}

/// Listener de publicação de requisições (um único; ver `set_listener`).
pub type RequestListener = Box<dyn Fn(FileChooserRequest) + Send + Sync>;
/// Listener de withdraw (um único; ver `set_withdraw_listener`).
pub type WithdrawListener = Box<dyn Fn(u32) + Send + Sync>;

impl PortalQueue {
    /// Se há shell escutando diálogos (o `shellkitd` marca).
    pub fn set_listening(&self, value: bool) {
        *self.listening.lock().expect("fila de portais") = value;
    }

    /// Liga o listener de publicação (um único; o segundo substitui).
    pub fn set_listener(&self, listener: Option<RequestListener>) {
        *self.listener.lock().expect("fila de portais") = listener;
    }

    /// Liga o listener de withdraw (um único; o segundo substitui).
    pub fn set_withdraw_listener(&self, listener: Option<WithdrawListener>) {
        *self.withdraw_listener.lock().expect("fila de portais") = listener;
    }

    /// Entra na fila; `None` = ninguém escutando (recusa honesta).
    pub fn submit(
        &self,
        app_id: &str,
        mode: FileChooserMode,
        title: &str,
        filters: Vec<FileFilter>,
        current_filter: Option<FileFilter>,
    ) -> Option<(u32, Receiver<FileAnswer>)> {
        if !*self.listening.lock().expect("fila de portais") {
            return None;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let (sender, receiver) = channel();
        self.pending
            .lock()
            .expect("fila de portais")
            .insert(id, sender);
        eprintln!(
            "[shellkit-services] portal: file-chooser pedido id={id} app={app_id} modo={mode:?} título={title:?} filtros={}",
            filters.len()
        );
        if let Some(listener) = self.listener.lock().expect("fila de portais").as_ref() {
            listener(FileChooserRequest {
                id,
                app_id: app_id.to_owned(),
                mode,
                title: title.to_owned(),
                filters,
                current_filter,
            });
        }
        Some((id, receiver))
    }

    /// Resposta do shell ao `id`; falsa se já respondida/fechada (domicile
    /// `queue.rs:70-95`: resposta que não encaixa é descartada).
    pub fn answer(&self, id: u32, answer: FileAnswer) -> bool {
        let sender = self.pending.lock().expect("fila de portais").remove(&id);
        match sender {
            Some(sender) => sender.send(answer).is_ok(),
            None => false,
        }
    }

    /// A aplicação fechou o `Request`: cancela (resposta `2`) e avisa a web
    /// para fechar o diálogo — só se a requisição ainda estava pendente
    /// (um segundo `Close` não publica evento duplicado).
    pub fn withdraw(&self, id: u32) {
        if !self.answer(id, FileAnswer::Withdrawn) {
            return;
        }
        if let Some(listener) = self
            .withdraw_listener
            .lock()
            .expect("fila de portais")
            .as_ref()
        {
            listener(id);
        }
    }

    /// Ids aguardando resposta (gate e depuração).
    pub fn pending_ids(&self) -> Vec<u32> {
        self.pending
            .lock()
            .expect("fila de portais")
            .keys()
            .copied()
            .collect()
    }
}

/// `org.freedesktop.impl.portal.Request`: o handle que o frontend exporta
/// enquanto o diálogo espera, para a aplicação poder fechar (domicile
/// `platform/portals/core/src/request.rs:14-20`).
pub struct PortalRequest {
    id: u32,
    queue: Arc<PortalQueue>,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl PortalRequest {
    /// A aplicação desistiu: a chamada que o abriu termina com resposta `2`.
    fn close(&self) {
        self.queue.withdraw(self.id);
    }
}

/// O backend FileChooser: cada chamada entra na fila, exporta o `Request` no
/// handle recebido e espera a resposta do shell (domicile
/// `platform/portals/file-chooser/src/lib.rs:39-129`).
pub struct FileChooser {
    pub queue: Arc<PortalQueue>,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl FileChooser {
    #[allow(clippy::too_many_arguments)] // A assinatura é do próprio spec.
    async fn open_file(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedVariant>,
    ) -> (u32, HashMap<String, OwnedVariant>) {
        self.choose(
            server,
            handle,
            app_id,
            FileChooserMode::Open,
            &title,
            &options,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn save_file(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedVariant>,
    ) -> (u32, HashMap<String, OwnedVariant>) {
        self.choose(
            server,
            handle,
            app_id,
            FileChooserMode::Save,
            &title,
            &options,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn save_files(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        handle: OwnedObjectPath,
        app_id: String,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedVariant>,
    ) -> (u32, HashMap<String, OwnedVariant>) {
        self.choose(
            server,
            handle,
            app_id,
            FileChooserMode::SaveFiles,
            &title,
            &options,
        )
        .await
    }
}

impl FileChooser {
    async fn choose(
        &self,
        server: &ObjectServer,
        handle: OwnedObjectPath,
        app_id: String,
        mode: FileChooserMode,
        title: &str,
        options: &HashMap<String, OwnedVariant>,
    ) -> (u32, HashMap<String, OwnedVariant>) {
        let (filters, current_filter) = parse_filters(options);
        let Some((id, answered)) = self
            .queue
            .submit(&app_id, mode, title, filters, current_filter)
        else {
            // Ninguém escutando: recusa na hora (domicile queue.rs:257-260).
            return (2, HashMap::new());
        };
        let request = PortalRequest {
            id,
            queue: self.queue.clone(),
        };
        if let Err(why) = server.at(&handle, request).await {
            eprintln!("[shellkit-services] portal: Request não exportado no handle: {why}");
        }
        // O await NÃO bloqueia o runtime: o `Close` da aplicação é
        // processado enquanto a espera corre (padrão do domicile).
        let answer = answered.await.unwrap_or(FileAnswer::Withdrawn);
        let _ = server.remove::<PortalRequest, _>(&handle).await;
        match answer {
            FileAnswer::Chosen(paths, filter) => {
                // Só caminhos absolutos viram `uris` (domicile recusa
                // relativos: resposta `2`).
                let uris: Vec<String> = paths
                    .iter()
                    .filter_map(|path| url::Url::from_file_path(path).ok())
                    .map(|uri| uri.to_string())
                    .collect();
                if uris.is_empty() {
                    return (2, HashMap::new());
                }
                let Ok(variant) = OwnedVariant::try_from(Variant::from(uris)) else {
                    return (2, HashMap::new());
                };
                let mut results = HashMap::new();
                results.insert("uris".to_string(), variant);
                // O frontend repassa `current_filter` ao app
                // (file-chooser.c:104-107 da versão 1.20.3).
                if let Some(filter) = filter {
                    let value = Variant::from((filter.name, filter.patterns));
                    if let Ok(variant) = OwnedVariant::try_from(value) {
                        results.insert("current_filter".to_string(), variant);
                    }
                }
                (0, results)
            }
            FileAnswer::Canceled => (1, HashMap::new()),
            FileAnswer::Withdrawn => (2, HashMap::new()),
        }
    }
}

/// Conexão viva + fila + se o nome do backend é nosso. Manter vivo enquanto
/// a sessão existir (mesmo padrão do `NotificationsService`). O Settings
/// (T2) é servido na MESMA conexão/nome — um backend, várias interfaces.
pub struct PortalService {
    _connection: Connection,
    pub queue: Arc<PortalQueue>,
    pub owned: bool,
    /// Handle do Settings para aplicar o tema lido e emitir
    /// `SettingChanged` (a thread de serviços do shellkitd alimenta).
    pub settings: zbus::object_server::InterfaceRef<crate::SettingsPortal>,
    /// T4: canal de captura para o loop principal do shellkitd; `None` =
    /// sem seam (Screenshot responde 2 — honesto).
    pub capture: Option<std::sync::mpsc::Sender<CaptureRequest>>,
}

/// Versão sem seam de captura (testes e usos que não precisam de Screenshot).
pub fn start_portal_service() -> zbus::Result<PortalService> {
    start_portal_service_with_capture(None)
}

/// Bloqueia a thread chamadora: conecta na sessão, registra o FileChooser e
/// o Settings em `OBJECT_PATH` e pede o nome do backend. `owned=false` =
/// nome já tem dono (outro backend de portal): no-op honesto, nunca disputa.
/// `capture` liga o backend Screenshot (T4) ao loop principal do shellkitd.
pub fn start_portal_service_with_capture(
    capture: Option<std::sync::mpsc::Sender<CaptureRequest>>,
) -> zbus::Result<PortalService> {
    zbus::block_on(async {
        let connection = Connection::session().await?;
        let queue = Arc::new(PortalQueue::default());
        let server = connection.object_server();
        server
            .at(
                OBJECT_PATH,
                FileChooser {
                    queue: queue.clone(),
                },
            )
            .await?;
        server
            .at(OBJECT_PATH, crate::SettingsPortal::default())
            .await?;
        server
            .at(OBJECT_PATH, crate::Screenshot::new(capture.clone()))
            .await?;
        let settings = server
            .interface::<_, crate::SettingsPortal>(OBJECT_PATH)
            .await?;
        // Posse estrita compartilhada (helper do crate): `DO_NOT_QUEUE`,
        // só `PrimaryOwner` é dono — nunca disputa nome.
        let owned = crate::request_owned_name(&connection, BACKEND_NAME).await?;
        eprintln!("[shellkit-services] portal backend: owned={owned}");
        Ok(PortalService {
            _connection: connection,
            queue,
            owned,
            settings,
            capture,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::Proxy;

    /// Backend servido numa conexão própria (nome único automático — nunca
    /// disputa nomes well-known com nada).
    fn served(listening: bool) -> (Connection, Arc<PortalQueue>) {
        zbus::block_on(async {
            let queue = Arc::new(PortalQueue::default());
            queue.set_listening(listening);
            let connection = zbus::connection::Builder::session()
                .serve_at(
                    OBJECT_PATH,
                    FileChooser {
                        queue: queue.clone(),
                    },
                )
                .build()
                .await
                .expect("conexão do backend");
            (connection, queue)
        })
    }

    /// Chamada `OpenFile` em thread própria (bloqueia até a resposta), como
    /// o app faria via o frontend do portal.
    fn calling(
        destination: String,
        handle: String,
        options: HashMap<String, OwnedVariant>,
    ) -> std::thread::JoinHandle<(u32, HashMap<String, OwnedVariant>)> {
        std::thread::spawn(move || {
            zbus::block_on(async {
                let client = Connection::session().await.expect("conexão do cliente");
                let proxy = Proxy::new(
                    &client,
                    destination,
                    OBJECT_PATH,
                    "org.freedesktop.impl.portal.FileChooser",
                )
                .await
                .expect("proxy do FileChooser");
                let handle = OwnedObjectPath::try_from(handle.as_str()).expect("caminho do handle");
                proxy
                    .call(
                        "OpenFile",
                        &(
                            handle,
                            "org.example.App".to_string(),
                            String::new(),
                            "Abrir arquivo".to_string(),
                            options,
                        ),
                    )
                    .await
                    .expect("open_file respondido")
            })
        })
    }

    /// Options com `filters` `a(sa(us))` e `current_filter` `(sa(us))` —
    /// as assinaturas que o frontend 1.20.3 valida (file-chooser.c:328-365).
    fn options_com_filtros() -> HashMap<String, OwnedVariant> {
        let filters: Vec<(String, Vec<(u32, String)>)> = vec![
            (
                "Textos".to_owned(),
                vec![(0, "*.txt".to_owned()), (1, "text/plain".to_owned())],
            ),
            ("Imagens".to_owned(), vec![(0, "*.png".to_owned())]),
        ];
        // u32 explícito: o spec é `(us)`; literais sem anotação infeririam
        // i32 e o zbus (estrito) serializaria `(is)` — tipo errado.
        let current: (String, Vec<(u32, String)>) = (
            "Textos".to_owned(),
            vec![(0, "*.txt".to_owned()), (1, "text/plain".to_owned())],
        );
        let mut options = HashMap::new();
        options.insert(
            "filters".to_owned(),
            OwnedVariant::try_from(Variant::from(filters)).expect("filters"),
        );
        options.insert(
            "current_filter".to_owned(),
            OwnedVariant::try_from(Variant::from(current)).expect("current_filter"),
        );
        options
    }

    /// Espera a requisição aparecer na fila (a chamada viaja em outra thread).
    fn wait_pending(queue: &PortalQueue) -> u32 {
        for _ in 0..200 {
            if let Some(id) = queue.pending_ids().first().copied() {
                return id;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("a requisição não chegou na fila em 5 s");
    }

    #[test]
    fn escolha_do_shell_responde_com_uris_file() {
        let (connection, queue) = served(true);
        let call = calling(
            connection
                .unique_name()
                .expect("nome único")
                .as_str()
                .to_owned(),
            "/org/freedesktop/portal/desktop/request/test/1".to_owned(),
            HashMap::new(),
        );
        let id = wait_pending(&queue);
        assert!(queue.answer(id, FileAnswer::Chosen(vec!["/tmp/a.txt".to_owned()], None)));
        let (response, results) = call.join().expect("chamada");
        assert_eq!(response, 0);
        let uris = Vec::<String>::try_from(results["uris"].try_clone().expect("cloned"))
            .expect("uris como Vec<String>");
        assert_eq!(uris, vec!["file:///tmp/a.txt"]);
        assert!(queue.pending_ids().is_empty());
    }

    #[test]
    fn close_da_aplicacao_cancela_com_resposta_2() {
        let (connection, queue) = served(true);
        let handle = "/org/freedesktop/portal/desktop/request/test/2";
        let call = calling(
            connection
                .unique_name()
                .expect("nome único")
                .as_str()
                .to_owned(),
            handle.to_owned(),
            HashMap::new(),
        );
        wait_pending(&queue);
        zbus::block_on(async {
            let client = Connection::session().await.expect("conexão do cliente");
            let proxy = Proxy::new(
                &client,
                connection.unique_name().expect("nome único").clone(),
                OwnedObjectPath::try_from(handle).expect("caminho"),
                "org.freedesktop.impl.portal.Request",
            )
            .await
            .expect("proxy do Request");
            proxy.call_method("Close", &()).await.expect("close");
        });
        let (response, results) = call.join().expect("chamada");
        assert_eq!(response, 2);
        assert!(results.is_empty());
        assert!(queue.pending_ids().is_empty());
    }

    #[test]
    fn sem_escuta_recusa_na_hora_com_resposta_2() {
        let (connection, _queue) = served(false);
        let (response, results) = calling(
            connection
                .unique_name()
                .expect("nome único")
                .as_str()
                .to_owned(),
            "/org/freedesktop/portal/desktop/request/test/3".to_owned(),
            HashMap::new(),
        )
        .join()
        .expect("chamada");
        assert_eq!(response, 2);
        assert!(results.is_empty());
    }

    #[test]
    fn caminhos_relativos_sao_recusados() {
        let (connection, queue) = served(true);
        let call = calling(
            connection
                .unique_name()
                .expect("nome único")
                .as_str()
                .to_owned(),
            "/org/freedesktop/portal/desktop/request/test/4".to_owned(),
            HashMap::new(),
        );
        let id = wait_pending(&queue);
        assert!(queue.answer(
            id,
            FileAnswer::Chosen(vec!["relativo.txt".to_owned()], None)
        ));
        let (response, _) = call.join().expect("chamada");
        assert_eq!(response, 2);
    }

    #[test]
    fn listener_recebe_a_requisicao_publicada() {
        let queue = PortalQueue::default();
        queue.set_listening(true);
        let (tx, rx) = std::sync::mpsc::channel();
        queue.set_listener(Some(Box::new(move |request| {
            tx.send(request).expect("publicado");
        })));
        let (id, _answer) = queue
            .submit(
                "org.example.App",
                FileChooserMode::Save,
                "Salvar",
                Vec::new(),
                None,
            )
            .expect("escuta ativa");
        let published = rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("evento");
        assert_eq!(published.id, id);
        assert_eq!(published.app_id, "org.example.App");
        assert_eq!(published.mode, FileChooserMode::Save);
        assert_eq!(published.title, "Salvar");
        assert!(published.filters.is_empty());
        assert!(published.current_filter.is_none());
    }

    /// Roundtrip no bus real: os filtros do app chegam ao diálogo e o filtro
    /// escolhido volta nos results como `current_filter` (o frontend repassa
    /// ao app — file-chooser.c:104-107 da versão 1.20.3).
    #[test]
    fn filtros_do_app_chegam_ao_dialogo_e_current_filter_volta_ao_app() {
        let (connection, queue) = served(true);
        let (tx, rx) = std::sync::mpsc::channel();
        queue.set_listener(Some(Box::new(move |request| {
            tx.send(request).expect("publicado");
        })));
        let call = calling(
            connection
                .unique_name()
                .expect("nome único")
                .as_str()
                .to_owned(),
            "/org/freedesktop/portal/desktop/request/test/5".to_owned(),
            options_com_filtros(),
        );
        let published = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("evento");
        assert_eq!(published.filters.len(), 2);
        assert_eq!(published.filters[0].name, "Textos");
        assert_eq!(
            published.filters[0].patterns,
            vec![(0, "*.txt".to_owned()), (1, "text/plain".to_owned())]
        );
        assert_eq!(published.current_filter, Some(published.filters[0].clone()));
        let escolhido = published.filters[1].clone();
        assert!(queue.answer(
            published.id,
            FileAnswer::Chosen(vec!["/tmp/a.png".to_owned()], Some(escolhido.clone()))
        ));
        let (response, results) = call.join().expect("chamada");
        assert_eq!(response, 0);
        let current = <(String, Vec<(u32, String)>)>::try_from(
            results["current_filter"].try_clone().expect("cloned"),
        )
        .expect("current_filter nos results");
        assert_eq!(current, (escolhido.name, escolhido.patterns));
    }

    /// `Request.Close` publica withdraw para a web fechar o diálogo — uma
    /// única vez por requisição pendente; a chamada termina com resposta 2.
    #[test]
    fn withdraw_notifica_a_web_uma_unica_vez() {
        let queue = PortalQueue::default();
        queue.set_listening(true);
        let (tx, rx) = std::sync::mpsc::channel();
        queue.set_withdraw_listener(Some(Box::new(move |id| {
            tx.send(id).expect("withdraw publicado");
        })));
        let (id, mut answered) = queue
            .submit("app", FileChooserMode::Open, "Abrir", Vec::new(), None)
            .expect("escuta ativa");
        queue.withdraw(id);
        assert_eq!(
            rx.recv_timeout(std::time::Duration::from_secs(2))
                .expect("evento"),
            id
        );
        assert!(matches!(
            answered
                .try_recv()
                .expect("sem cancelamento")
                .expect("resposta"),
            FileAnswer::Withdrawn
        ));
        // Segundo Close: nada pendente ⇒ sem evento duplicado.
        queue.withdraw(id);
        assert!(
            rx.recv_timeout(std::time::Duration::from_millis(100))
                .is_err()
        );
    }

    /// Parse direto das options construídas (sem bus): isola construção
    /// vs roundtrip D-Bus quando o teste de integração falha.
    #[test]
    fn parse_direto_das_options_com_filtros() {
        let (filters, current) = parse_filters(&options_com_filtros());
        assert_eq!(filters.len(), 2);
        assert_eq!(current, Some(filters[0].clone()));
    }

    /// Options malformadas não inventam filtro (o frontend já valida; a
    /// leitura do backend é tolerante).
    #[test]
    fn filtros_malformados_viram_lista_vazia() {
        let mut options = HashMap::new();
        options.insert(
            "filters".to_owned(),
            OwnedVariant::try_from(Variant::from("não é a(sa(us))")).expect("variante"),
        );
        options.insert(
            "current_filter".to_owned(),
            OwnedVariant::try_from(Variant::from(42u32)).expect("variante"),
        );
        let (filters, current) = parse_filters(&options);
        assert!(filters.is_empty());
        assert!(current.is_none());
    }

    #[test]
    fn nome_do_backend_com_dono_alheio_nao_e_disputado() {
        // Outro processo segura o nome do backend (estrito: `DO_NOT_QUEUE`,
        // sem os flags permissivos do default do zbus); o serviço nosso deve
        // nascer com `owned=false` (no-op honesto).
        let holder = zbus::block_on(async {
            let connection = Connection::session().await.expect("conexão do dono");
            connection
                .request_name_with_flags(BACKEND_NAME, zbus::fdo::RequestNameFlags::DO_NOT_QUEUE)
                .await
                .expect("dono do nome");
            connection
        });
        let service = start_portal_service().expect("serviço de portal");
        assert!(!service.owned, "nome com dono alheio ⇒ owned=false");
        drop(holder);
    }
}

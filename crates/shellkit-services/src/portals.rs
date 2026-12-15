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
//! Escopo deste bloco: FileChooser (`OpenFile`/`SaveFile`/`SaveFiles`).
//! Filtros/choices do spec e o diálogo web vêm no bloco seguinte.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use futures_channel::oneshot::{channel, Receiver};
use zbus::object_server::ObjectServer;
use zbus::{interface, Connection, OwnedObjectPath, OwnedVariant, Variant};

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

/// Requisição de FileChooser publicada para o shell (diálogo web, ADR-0023).
#[derive(Debug, Clone, serde::Serialize)]
pub struct FileChooserRequest {
    pub id: u32,
    pub app_id: String,
    pub mode: FileChooserMode,
    pub title: String,
}

/// Resposta do shell a uma requisição de FileChooser.
#[derive(Debug, Clone)]
pub enum FileAnswer {
    /// Caminhos ABSOLUTOS (arquivos, ou a pasta no caso de `SaveFiles`);
    /// codificados como `uris` `file://` e resposta `0`.
    Chosen(Vec<String>),
    /// Cancelado pelo usuário: resposta `1`.
    Canceled,
    /// `Request.Close` ou perda do respondente: resposta `2`.
    Withdrawn,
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
    listener: Mutex<Option<Box<dyn Fn(FileChooserRequest) + Send + Sync>>>,
}

impl PortalQueue {
    /// Se há shell escutando diálogos (o `shellkitd` marca).
    pub fn set_listening(&self, value: bool) {
        *self.listening.lock().expect("fila de portais") = value;
    }

    /// Liga o listener de publicação (um único; o segundo substitui).
    pub fn set_listener(&self, listener: Option<Box<dyn Fn(FileChooserRequest) + Send + Sync>>) {
        *self.listener.lock().expect("fila de portais") = listener;
    }

    /// Entra na fila; `None` = ninguém escutando (recusa honesta).
    pub fn submit(
        &self,
        app_id: &str,
        mode: FileChooserMode,
        title: &str,
    ) -> Option<(u32, Receiver<FileAnswer>)> {
        if !*self.listening.lock().expect("fila de portais") {
            return None;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let (sender, receiver) = channel();
        self.pending.lock().expect("fila de portais").insert(id, sender);
        eprintln!(
            "[shellkit-services] portal: file-chooser pedido id={id} app={app_id} modo={mode:?} título={title:?}"
        );
        if let Some(listener) = self.listener.lock().expect("fila de portais").as_ref() {
            listener(FileChooserRequest {
                id,
                app_id: app_id.to_owned(),
                mode,
                title: title.to_owned(),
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

    /// A aplicação fechou o `Request`: cancela (resposta `2`).
    pub fn withdraw(&self, id: u32) {
        let _ = self.answer(id, FileAnswer::Withdrawn);
    }

    /// Ids aguardando resposta (gate e depuração).
    pub fn pending_ids(&self) -> Vec<u32> {
        self.pending.lock().expect("fila de portais").keys().copied().collect()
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
        _options: HashMap<String, OwnedVariant>,
    ) -> (u32, HashMap<String, OwnedVariant>) {
        self.choose(server, handle, app_id, FileChooserMode::Open, &title)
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
        _options: HashMap<String, OwnedVariant>,
    ) -> (u32, HashMap<String, OwnedVariant>) {
        self.choose(server, handle, app_id, FileChooserMode::Save, &title)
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
        _options: HashMap<String, OwnedVariant>,
    ) -> (u32, HashMap<String, OwnedVariant>) {
        self.choose(server, handle, app_id, FileChooserMode::SaveFiles, &title)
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
    ) -> (u32, HashMap<String, OwnedVariant>) {
        let Some((id, answered)) = self.queue.submit(&app_id, mode, title) else {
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
            FileAnswer::Chosen(paths) => {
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
                (0, results)
            }
            FileAnswer::Canceled => (1, HashMap::new()),
            FileAnswer::Withdrawn => (2, HashMap::new()),
        }
    }
}

/// Conexão viva + fila + se o nome do backend é nosso. Manter vivo enquanto
/// a sessão existir (mesmo padrão do `NotificationsService`).
pub struct PortalService {
    _connection: Connection,
    pub queue: Arc<PortalQueue>,
    pub owned: bool,
}

/// Bloqueia a thread chamadora: conecta na sessão, registra o FileChooser em
/// `OBJECT_PATH` e pede o nome do backend. `owned=false` = nome já tem dono
/// (outro backend de portal): no-op honesto, nunca disputa.
pub fn start_portal_service() -> zbus::Result<PortalService> {
    zbus::block_on(async {
        let connection = Connection::session().await?;
        let queue = Arc::new(PortalQueue::default());
        connection
            .object_server()
            .at(OBJECT_PATH, FileChooser {
                queue: queue.clone(),
            })
            .await?;
        // Posse estrita compartilhada (helper do crate): `DO_NOT_QUEUE`,
        // só `PrimaryOwner` é dono — nunca disputa nome.
        let owned = crate::request_owned_name(&connection, BACKEND_NAME).await?;
        eprintln!("[shellkit-services] portal backend: owned={owned}");
        Ok(PortalService {
            _connection: connection,
            queue,
            owned,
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
                .serve_at(OBJECT_PATH, FileChooser {
                    queue: queue.clone(),
                })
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
                            HashMap::<String, OwnedVariant>::new(),
                        ),
                    )
                    .await
                    .expect("open_file respondido")
            })
        })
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
        let call = calling(connection.unique_name().expect("nome único").as_str().to_owned(), "/org/freedesktop/portal/desktop/request/test/1".to_owned());
        let id = wait_pending(&queue);
        assert!(queue.answer(id, FileAnswer::Chosen(vec!["/tmp/a.txt".to_owned()])));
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
        let call = calling(connection.unique_name().expect("nome único").as_str().to_owned(), handle.to_owned());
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
            connection.unique_name().expect("nome único").as_str().to_owned(),
            "/org/freedesktop/portal/desktop/request/test/3".to_owned(),
        )
        .join()
        .expect("chamada");
        assert_eq!(response, 2);
        assert!(results.is_empty());
    }

    #[test]
    fn caminhos_relativos_sao_recusados() {
        let (connection, queue) = served(true);
        let call = calling(connection.unique_name().expect("nome único").as_str().to_owned(), "/org/freedesktop/portal/desktop/request/test/4".to_owned());
        let id = wait_pending(&queue);
        assert!(queue.answer(id, FileAnswer::Chosen(vec!["relativo.txt".to_owned()])));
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
            .submit("org.example.App", FileChooserMode::Save, "Salvar")
            .expect("escuta ativa");
        let published = rx.recv_timeout(std::time::Duration::from_secs(2)).expect("evento");
        assert_eq!(published.id, id);
        assert_eq!(published.app_id, "org.example.App");
        assert_eq!(published.mode, FileChooserMode::Save);
        assert_eq!(published.title, "Salvar");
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
//! `org.freedesktop.impl.portal.Screenshot` (T4, ADR-0023/0024): captura
//! não-interativa da mesa. O backend NÃO desenha diálogo nem captura
//! pixels: envia um `CaptureRequest` ao loop principal do shellkitd, que
//! spawna o cliente Wayland de captura (`shellkitd::capture`) e preenche o
//! frame com a cena sob `dev-screenshot` (restrição 3). A resposta é a
//! `uri` do PNG gravado.
//!
//! Modelo do domicile (`platform/portals/screenshot/src/lib.rs`, consultado
//! antes — R9): respostas 0/1/2, `Request` exportado no handle com `Close`.
//! Escopo deste bloco: NÃO-interativo. Interativo/PickColor/Screencast e
//! PermissionStore ficam para blocos futuros (recusa honesta, nada fingido).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use futures_channel::oneshot::{Sender, channel};
use zbus::object_server::ObjectServer;
use zbus::{OwnedObjectPath, OwnedVariant, Variant, interface};

use crate::portals::CaptureRequest;

/// Cancelamento via `Request.Close` (resolve o método na hora).
type CancelReply = Sender<()>;

/// Backend Screenshot. `capture=None` ⇒ sem seam ⇒ resposta 2 (honesto).
#[derive(Clone)]
pub struct Screenshot {
    capture: Option<std::sync::mpsc::Sender<CaptureRequest>>,
    pending: Arc<Mutex<HashMap<u32, CancelReply>>>,
    next_id: Arc<AtomicU32>,
}

impl Screenshot {
    pub fn new(capture: Option<std::sync::mpsc::Sender<CaptureRequest>>) -> Self {
        Self {
            capture,
            pending: Arc::new(Mutex::new(HashMap::new())),
            next_id: Arc::new(AtomicU32::new(0)),
        }
    }
}

#[interface(name = "org.freedesktop.impl.portal.Screenshot")]
impl Screenshot {
    #[allow(clippy::too_many_arguments)] // A assinatura é do próprio spec.
    async fn screenshot(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        handle: OwnedObjectPath,
        _app_id: String,
        _parent_window: String,
        options: HashMap<String, OwnedVariant>,
    ) -> (u32, HashMap<String, OwnedVariant>) {
        // Interativo (diálogo de área) não implementado: recusa honesta.
        let interactive = options
            .get("interactive")
            .and_then(|value| value.try_clone().ok())
            .and_then(|value| bool::try_from(value).ok())
            .unwrap_or(false);
        if interactive {
            return (2, HashMap::new());
        }
        let Some(capture) = &self.capture else {
            return (2, HashMap::new());
        };
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let (reply_tx, reply_rx) = channel::<Result<PathBuf, String>>();
        let (cancel_tx, cancel_rx) = channel::<()>();
        self.pending
            .lock()
            .expect("screenshot")
            .insert(id, cancel_tx);
        let _ = server
            .at(
                handle.clone(),
                ScreenshotRequest {
                    id,
                    pending: self.pending.clone(),
                },
            )
            .await;
        if capture.send(CaptureRequest { reply: reply_tx }).is_err() {
            self.pending.lock().expect("screenshot").remove(&id);
            let _ = server.remove::<ScreenshotRequest, _>(handle.clone()).await;
            return (2, HashMap::new());
        }
        // O que chegar primeiro: o PNG da thread de captura ou o Close.
        let result = match futures_util::future::select(reply_rx, cancel_rx).await {
            futures_util::future::Either::Left((reply, _)) => {
                reply.unwrap_or_else(|_| Err("captura desistiu".into()))
            }
            futures_util::future::Either::Right(_) => Err("Request.Close".into()),
        };
        self.pending.lock().expect("screenshot").remove(&id);
        let _ = server.remove::<ScreenshotRequest, _>(handle.clone()).await;
        match result {
            Ok(path) => {
                let Some(uri) = url::Url::from_file_path(&path).ok() else {
                    return (2, HashMap::new());
                };
                let Ok(variant) = OwnedVariant::try_from(Variant::from(uri.to_string())) else {
                    return (2, HashMap::new());
                };
                let mut results = HashMap::new();
                results.insert("uri".to_string(), variant);
                (0, results)
            }
            Err(_) => (2, HashMap::new()),
        }
    }
}

/// `Request` do handle: `Close` cancela a espera (resposta 2). A thread de
/// captura pode terminar depois e gravar o PNG mesmo assim — o resultado é
/// descartado (registrado; o protocolo não exige matar a captura).
#[derive(Clone)]
struct ScreenshotRequest {
    id: u32,
    pending: Arc<Mutex<HashMap<u32, CancelReply>>>,
}

#[interface(name = "org.freedesktop.impl.portal.Request")]
impl ScreenshotRequest {
    async fn close(&self) {
        if let Some(cancel) = self.pending.lock().expect("screenshot").remove(&self.id) {
            let _ = cancel.send(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::{Connection, Proxy};

    const SCREENSHOT_IFACE: &str = "org.freedesktop.impl.portal.Screenshot";
    const PATH: &str = crate::portals::OBJECT_PATH;

    /// Backend servido em conexão própria (nome único — nunca disputa).
    fn served(
        capture: Option<std::sync::mpsc::Sender<CaptureRequest>>,
    ) -> (Connection, Screenshot) {
        zbus::block_on(async {
            let screenshot = Screenshot::new(capture);
            let connection = zbus::connection::Builder::session()
                .serve_at(PATH, screenshot.clone())
                .build()
                .await
                .expect("conexão do backend");
            (connection, screenshot)
        })
    }

    fn calling(
        destination: String,
        handle: String,
        options: HashMap<String, OwnedVariant>,
    ) -> std::thread::JoinHandle<(u32, HashMap<String, OwnedVariant>)> {
        std::thread::spawn(move || {
            zbus::block_on(async {
                let client = Connection::session().await.expect("cliente");
                let proxy = Proxy::new(&client, destination, PATH, SCREENSHOT_IFACE)
                    .await
                    .expect("proxy");
                let handle = OwnedObjectPath::try_from(handle.as_str()).expect("handle");
                proxy
                    .call(
                        "Screenshot",
                        &(
                            handle,
                            "org.example.App".to_string(),
                            String::new(),
                            options,
                        ),
                    )
                    .await
                    .expect("screenshot respondido")
            })
        })
    }

    /// Seam completo: o pedido chega ao canal, a "captura" responde um PNG
    /// e o app recebe `uri` file:// (resposta 0).
    #[test]
    fn screenshot_com_seam_responde_uri() {
        let (tx, rx) = std::sync::mpsc::channel::<CaptureRequest>();
        let png =
            std::env::temp_dir().join(format!("shellkit-shot-test-{}.png", std::process::id()));
        std::fs::write(&png, b"png-fake-do-teste").expect("arquivo de teste");
        let png_thread = png.clone();
        let capture = std::thread::spawn(move || {
            let request = rx.recv().expect("pedido de captura");
            let _ = request.reply.send(Ok(png_thread));
        });
        let (connection, _screenshot) = served(Some(tx));
        let call = calling(
            connection.unique_name().expect("nome").as_str().to_owned(),
            "/org/freedesktop/portal/desktop/request/shot/1".to_owned(),
            HashMap::new(),
        );
        let (response, results) = call.join().expect("chamada");
        capture.join().expect("thread de captura");
        assert_eq!(response, 0);
        let uri = String::try_from(results["uri"].try_clone().expect("clone")).expect("uri");
        assert_eq!(
            uri,
            url::Url::from_file_path(&png).expect("url").to_string()
        );
        let _ = std::fs::remove_file(&png);
    }

    /// `Request.Close` durante a captura resolve a chamada na hora com 2.
    #[test]
    fn close_durante_a_captura_responde_2() {
        let (tx, rx) = std::sync::mpsc::channel::<CaptureRequest>();
        let capture = std::thread::spawn(move || {
            let request = rx.recv().expect("pedido");
            // Segura a resposta: o Close deve vencer a corrida.
            std::thread::sleep(std::time::Duration::from_secs(2));
            let _ = request.reply.send(Err("tarde demais".into()));
        });
        let (connection, screenshot) = served(Some(tx));
        let handle = "/org/freedesktop/portal/desktop/request/shot/2";
        let call = calling(
            connection.unique_name().expect("nome").as_str().to_owned(),
            handle.to_owned(),
            HashMap::new(),
        );
        // Espera o pedido aparecer no pending e fecha o Request.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            if !screenshot.pending.lock().expect("pending").is_empty() {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "pedido não chegou");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        zbus::block_on(async {
            let client = Connection::session().await.expect("cliente");
            let proxy = Proxy::new(
                &client,
                connection.unique_name().expect("nome").clone(),
                handle,
                "org.freedesktop.impl.portal.Request",
            )
            .await
            .expect("proxy do Request");
            proxy.call_method("Close", &()).await.expect("close");
        });
        let (response, results) = call.join().expect("chamada");
        assert_eq!(response, 2);
        assert!(results.is_empty());
        let _ = capture.join();
    }

    /// Sem seam ⇒ 2; interativo ⇒ 2 sem nem enviar pedido (honesto).
    #[test]
    fn sem_seam_ou_interativo_recusa() {
        let (connection, _screenshot) = served(None);
        let (response, _) = calling(
            connection.unique_name().expect("nome").as_str().to_owned(),
            "/org/freedesktop/portal/desktop/request/shot/3".to_owned(),
            HashMap::new(),
        )
        .join()
        .expect("chamada");
        assert_eq!(response, 2);

        let (tx, rx) = std::sync::mpsc::channel::<CaptureRequest>();
        let (connection2, _screenshot2) = served(Some(tx));
        let mut options = HashMap::new();
        options.insert(
            "interactive".to_owned(),
            OwnedVariant::try_from(Variant::from(true)).expect("bool"),
        );
        let (response, _) = calling(
            connection2.unique_name().expect("nome").as_str().to_owned(),
            "/org/freedesktop/portal/desktop/request/shot/4".to_owned(),
            options,
        )
        .join()
        .expect("chamada");
        assert_eq!(response, 2);
        assert!(rx.try_recv().is_err(), "interativo não pode enviar pedido");
    }
}

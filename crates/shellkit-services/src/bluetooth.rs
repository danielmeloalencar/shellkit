//! Agente BlueZ para pareamento com confirmação explícita na UI do shell.
//!
//! A capacidade `DisplayYesNo` cobre comparação numérica e autorização sem
//! fingir suporte a entrada de PIN. O agente é da aplicação, não o default do
//! sistema: não disputa o agente do GNOME nem aceita uma solicitação sozinho.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use futures_channel::oneshot;
use serde::Serialize;
use zbus::{OwnedObjectPath, interface};

pub const AGENT_PATH: &str = "/org/shellkit/BluetoothAgent";
pub const AGENT_CAPABILITY: &str = "DisplayYesNo";

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct BluetoothPairingRequest {
    pub device: String,
    /// String preserva zeros à esquerda e também serve para DisplayPinCode.
    pub passkey: Option<String>,
    pub response_required: bool,
}

#[derive(Debug)]
struct PendingPairing {
    request: BluetoothPairingRequest,
    response: Option<oneshot::Sender<bool>>,
}

#[derive(Clone, Debug, Default)]
pub struct BluetoothPairingAgent {
    pending: Arc<Mutex<BTreeMap<String, PendingPairing>>>,
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.bluez.Error", impl_display = true)]
enum AgentError {
    Rejected(String),
    Canceled(String),
}

impl BluetoothPairingAgent {
    pub fn pending(&self) -> Option<BluetoothPairingRequest> {
        self.pending
            .lock()
            .expect("solicitações de pareamento")
            .values()
            .next()
            .map(|pending| pending.request.clone())
    }

    /// Responde a solicitação exata. Um código apenas exibido não tem botão de
    /// resposta; retorna false para o RPC informar `not_found` em vez de fingir.
    pub fn respond(&self, device: &str, accepted: bool) -> bool {
        let response = self
            .pending
            .lock()
            .expect("solicitações de pareamento")
            .remove(device)
            .and_then(|pending| pending.response);
        response
            .map(|response| response.send(accepted).is_ok())
            .unwrap_or(false)
    }

    /// Limpa feedback ao terminar Pair; remover o remetente também cancela um
    /// await ainda pendente, sem deixar uma solicitação zumbi na tela.
    pub fn clear(&self, device: &str) {
        self.pending
            .lock()
            .expect("solicitações de pareamento")
            .remove(device);
    }

    fn insert(
        &self,
        device: &OwnedObjectPath,
        passkey: Option<String>,
        respond: bool,
    ) -> Option<oneshot::Receiver<bool>> {
        let (sender, receiver) = respond.then(oneshot::channel).unzip();
        self.pending
            .lock()
            .expect("solicitações de pareamento")
            .insert(
                device.as_str().to_owned(),
                PendingPairing {
                    request: BluetoothPairingRequest {
                        device: device.as_str().to_owned(),
                        passkey,
                        response_required: respond,
                    },
                    response: sender,
                },
            );
        receiver
    }

    async fn wait(
        &self,
        device: &OwnedObjectPath,
        passkey: Option<String>,
    ) -> Result<(), AgentError> {
        let receiver = self
            .insert(device, passkey, true)
            .expect("solicitação com resposta");
        match receiver.await {
            Ok(true) => Ok(()),
            Ok(false) => Err(AgentError::Rejected(
                "pareamento rejeitado pelo usuário".to_owned(),
            )),
            Err(_) => Err(AgentError::Canceled(
                "solicitação de pareamento cancelada".to_owned(),
            )),
        }
    }
}

#[interface(name = "org.bluez.Agent1")]
impl BluetoothPairingAgent {
    fn release(&self) {
        self.pending
            .lock()
            .expect("solicitações de pareamento")
            .clear();
    }

    async fn request_confirmation(
        &self,
        device: OwnedObjectPath,
        passkey: u32,
    ) -> Result<(), AgentError> {
        self.wait(&device, Some(format!("{passkey:06}"))).await
    }

    fn display_pin_code(&self, device: OwnedObjectPath, pincode: String) {
        self.insert(&device, Some(pincode), false);
    }

    fn display_passkey(&self, device: OwnedObjectPath, passkey: u32, _entered: u16) {
        self.insert(&device, Some(format!("{passkey:06}")), false);
    }

    async fn request_authorization(&self, device: OwnedObjectPath) -> Result<(), AgentError> {
        self.wait(&device, None).await
    }

    fn cancel(&self) {
        self.pending
            .lock()
            .expect("solicitações de pareamento")
            .clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device() -> OwnedObjectPath {
        OwnedObjectPath::try_from("/org/bluez/hci0/dev_98_B7_1E_58_81_08").expect("path de teste")
    }

    #[test]
    fn confirmacao_espera_resposta_explicita_e_preserva_zeros() {
        let agent = BluetoothPairingAgent::default();
        let other = agent.clone();
        let device = device();
        let responder = std::thread::spawn(move || {
            for _ in 0..100 {
                if other.pending().is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let pending = other.pending().expect("pergunta publicada");
            assert_eq!(pending.passkey.as_deref(), Some("000042"));
            assert!(pending.response_required);
            assert!(other.respond(pending.device.as_str(), true));
        });
        let result = zbus::block_on(agent.request_confirmation(device, 42));
        responder.join().expect("thread de resposta");
        assert!(result.is_ok());
        assert!(agent.pending().is_none());
    }

    #[test]
    fn rejeicao_nao_confirma_e_cancel_remove_pergunta() {
        let agent = BluetoothPairingAgent::default();
        let other = agent.clone();
        let responder = std::thread::spawn(move || {
            for _ in 0..100 {
                if let Some(pending) = other.pending() {
                    assert!(other.respond(pending.device.as_str(), false));
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("pergunta não publicada");
        });
        let result = zbus::block_on(agent.request_authorization(device()));
        responder.join().expect("thread de resposta");
        assert!(matches!(result, Err(AgentError::Rejected(_))));

        agent.display_passkey(device(), 7, 0);
        assert_eq!(
            agent.pending().and_then(|pending| pending.passkey),
            Some("000007".to_owned())
        );
        assert!(!agent.respond(device().as_str(), true));
        agent.cancel();
        assert!(agent.pending().is_none());
    }
}

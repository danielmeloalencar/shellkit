//! Cliente D-Bus real para a prova integrada de notificações do M5.
//!
//! Uso:
//!   notification_frontend_proof info
//!   notification_frontend_proof notify [resumo [corpo]]
//!   notification_frontend_proof listen closed|action
//!
//! Execute no MESMO barramento isolado do `shellkitd` (`dbus-run-session`).
//! `notify` chama `org.freedesktop.Notifications.Notify`; `listen` imprime os
//! sinais recebidos e faz flush para que o harness possa sincronizar por log.

use std::collections::HashMap;
use std::io::Write;

use futures_util::StreamExt;
use zbus::{Connection, OwnedVariant, Proxy};

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

fn flush_stdout() {
    std::io::stdout().flush().expect("flush da prova");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("help");
    zbus::block_on(async {
        let connection = Connection::session().await.expect("barramento da sessão");
        let proxy = Proxy::new(&connection, NAME, PATH, NAME)
            .await
            .expect("proxy de notificações");
        match command {
            "info" => {
                let info: (String, String, String, String) = proxy
                    .call("GetServerInformation", &())
                    .await
                    .expect("GetServerInformation");
                let capabilities: Vec<String> = proxy
                    .call("GetCapabilities", &())
                    .await
                    .expect("GetCapabilities");
                println!(
                    "server={} vendor={} version={} spec={} capabilities={capabilities:?}",
                    info.0, info.1, info.2, info.3
                );
            }
            "notify" => {
                let summary = args.get(2).map(String::as_str).unwrap_or("Prova Shellkit");
                let body = args
                    .get(3)
                    .map(String::as_str)
                    .unwrap_or("Notificação real");
                let id: u32 = proxy
                    .call(
                        "Notify",
                        &(
                            "org.shellkit.NotificationProof",
                            0u32,
                            "",
                            summary,
                            body,
                            vec![
                                "default".to_string(),
                                "Abrir".to_string(),
                                "ok".to_string(),
                                "Confirmar".to_string(),
                            ],
                            HashMap::<String, OwnedVariant>::new(),
                            0i32,
                        ),
                    )
                    .await
                    .expect("Notify");
                println!("id={id}");
            }
            "listen" => {
                let kind = args.get(2).map(String::as_str).unwrap_or("help");
                let signal_name = match kind {
                    "closed" => "NotificationClosed",
                    "action" => "ActionInvoked",
                    _ => {
                        eprintln!("uso: notification_frontend_proof listen closed|action");
                        std::process::exit(2);
                    }
                };
                let mut signals = proxy
                    .receive_signal(signal_name)
                    .await
                    .expect("assinatura de sinal");
                println!("READY signal={signal_name}");
                flush_stdout();
                while let Some(signal) = signals.next().await {
                    match kind {
                        "closed" => {
                            let (id, reason): (u32, u32) = signal
                                .body()
                                .deserialize()
                                .expect("NotificationClosed(id, reason)");
                            println!("NotificationClosed id={id} reason={reason}");
                        }
                        "action" => {
                            let (id, action): (u32, String) = signal
                                .body()
                                .deserialize()
                                .expect("ActionInvoked(id, action)");
                            println!("ActionInvoked id={id} action={action}");
                        }
                        _ => unreachable!(),
                    }
                    flush_stdout();
                }
            }
            _ => {
                eprintln!(
                    "uso: notification_frontend_proof info | notify [resumo [corpo]] | listen closed|action"
                );
                std::process::exit(2);
            }
        }
    });
}

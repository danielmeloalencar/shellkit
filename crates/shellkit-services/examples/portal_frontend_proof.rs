//! Prova física do T5 (bloco portais 2): chama o FRONTEND real
//! `org.freedesktop.portal.Desktop` da sessão (não o backend direto) e
//! imprime a resposta. Com o roteamento ligado (`tools/portal-routing.sh
//! enable`, ADR-0024) e o shellkitd no ar, as chamadas caem no nosso
//! backend.
//!
//! Assinaturas confirmadas por introspecção do frontend instalado
//! (1.20.3): `OpenFile ssa{sv} → o`, `Screenshot sa{sv} → o` (o path do
//! Request volta no retorno; a resposta chega pelo sinal `Response`
//! `u a{sv}` no Request — `xdp-request.c:198-227`), `ReadOne ss → v`.
//!
//! Uso:
//!   cargo run -p shellkit-services --example portal_frontend_proof -- open [--filters] [--self-close]
//!   cargo run -p shellkit-services --example portal_frontend_proof -- screenshot
//!   cargo run -p shellkit-services --example portal_frontend_proof -- settings
//!   cargo run -p shellkit-services --example portal_frontend_proof -- close <request-path>
//!
//! `open`/`screenshot` esperam o operador responder o diálogo (sem prazo:
//! Ctrl+C para desistir). `open --self-close` prova o withdraw: o próprio
//! chamador fecha o Request após 1,5 s e o diálogo web deve fechar sozinho.
//! O frontend só aceita `Close` desse mesmo chamador; `close` em outro
//! processo serve para verificar a recusa `AccessDenied: Unmatched caller`.

use std::collections::HashMap;

use futures_util::StreamExt;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Proxy, Variant};

const DESKTOP: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

fn variant_of<T: Into<Variant<'static>>>(value: T) -> OwnedVariant {
    OwnedVariant::try_from(value.into()).expect("variante sem fds")
}

/// Path do Request que o frontend vai exportar: sender sem ':', pontos
/// viram '_', + handle_token (xdp-request.c:214-227).
fn request_path(conn: &Connection, token: &str) -> String {
    let sender = conn.unique_name().expect("nome único").as_str();
    let sender = sender.trim_start_matches(':').replace('.', "_");
    format!("/org/freedesktop/portal/desktop/request/{sender}/{token}")
}

fn print_results(response: u32, results: &HashMap<String, OwnedVariant>) {
    println!("response={response}");
    for (key, value) in results {
        println!("  {key} = {value:?}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("help");
    zbus::block_on(async {
        let conn = Connection::session().await.expect("bus da sessão");
        match cmd {
            "open" => {
                let token = format!("shellkit_proof_{}", std::process::id());
                let expected = request_path(&conn, &token);
                let mut options: HashMap<String, OwnedVariant> = HashMap::new();
                options.insert("handle_token".to_owned(), variant_of(token));
                if args.iter().any(|a| a == "--filters") {
                    let filters: Vec<(String, Vec<(u32, String)>)> = vec![
                        (
                            "Textos".to_owned(),
                            vec![(0, "*.txt".to_owned()), (1, "text/plain".to_owned())],
                        ),
                        ("Imagens".to_owned(), vec![(0, "*.png".to_owned())]),
                    ];
                    options.insert("filters".to_owned(), variant_of(filters));
                    let current: (String, Vec<(u32, String)>) = (
                        "Textos".to_owned(),
                        vec![(0, "*.txt".to_owned()), (1, "text/plain".to_owned())],
                    );
                    options.insert("current_filter".to_owned(), variant_of(current));
                }
                // Assina ANTES de chamar: nenhum Response pode escapar.
                let request = Proxy::new(
                    &conn,
                    DESKTOP,
                    expected.as_str(),
                    "org.freedesktop.portal.Request",
                )
                .await
                .expect("proxy do Request");
                let mut stream = request
                    .receive_signal("Response")
                    .await
                    .expect("assinatura do Response");
                let portal = Proxy::new(
                    &conn,
                    DESKTOP,
                    PORTAL_PATH,
                    "org.freedesktop.portal.FileChooser",
                )
                .await
                .expect("proxy do FileChooser");
                let path: OwnedObjectPath = portal
                    .call(
                        "OpenFile",
                        &(
                            String::new(),
                            "Prova T5 — escolha um arquivo".to_string(),
                            options,
                        ),
                    )
                    .await
                    .expect("OpenFile via frontend");
                println!("request: {path}");
                assert_eq!(path.as_str(), expected, "path do Request inesperado");
                if args.iter().any(|a| a == "--self-close") {
                    // Withdraw: o PRÓPRIO chamador fecha o Request (o frontend
                    // exige "matched caller" — AccessDenied para terceiros).
                    // O diálogo web deve fechar sozinho via portal.withdraw.
                    println!("self-close em 1.5 s (diálogo deve fechar sozinho)");
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    let request = Proxy::new(
                        &conn,
                        DESKTOP,
                        path.as_str(),
                        "org.freedesktop.portal.Request",
                    )
                    .await
                    .expect("proxy do Request");
                    request
                        .call_method("Close", &())
                        .await
                        .expect("Close do próprio chamador");
                    println!("Close enviado pelo próprio chamador");
                    // Quem fecha o próprio Request NÃO espera Response (o
                    // frontend não emite para o fechador; o diálogo web deve
                    // fechar sozinho via portal.withdraw — prova visual).
                    println!("withdraw enviado; o diálogo deve fechar sozinho (sem Response)");
                    return;
                }
                println!("opere o diálogo no shellkit (ou Ctrl+C)");
                let signal = stream.next().await.expect("sinal Response");
                let (response, results) = signal
                    .body()
                    .deserialize::<(u32, HashMap<String, OwnedVariant>)>()
                    .expect("corpo do Response");
                print_results(response, &results);
            }
            "screenshot" => {
                let token = format!("shellkit_shot_{}", std::process::id());
                let expected = request_path(&conn, &token);
                let mut options: HashMap<String, OwnedVariant> = HashMap::new();
                options.insert("handle_token".to_owned(), variant_of(token));
                let request = Proxy::new(
                    &conn,
                    DESKTOP,
                    expected.as_str(),
                    "org.freedesktop.portal.Request",
                )
                .await
                .expect("proxy do Request");
                let mut stream = request
                    .receive_signal("Response")
                    .await
                    .expect("assinatura do Response");
                let portal = Proxy::new(
                    &conn,
                    DESKTOP,
                    PORTAL_PATH,
                    "org.freedesktop.portal.Screenshot",
                )
                .await
                .expect("proxy do Screenshot");
                let path: OwnedObjectPath = portal
                    .call("Screenshot", &(String::new(), options))
                    .await
                    .expect("Screenshot via frontend");
                println!("request: {path}");
                let signal = stream.next().await.expect("sinal Response");
                let (response, results) = signal
                    .body()
                    .deserialize::<(u32, HashMap<String, OwnedVariant>)>()
                    .expect("corpo do Response");
                print_results(response, &results);
            }
            "settings" => {
                let portal = Proxy::new(
                    &conn,
                    DESKTOP,
                    PORTAL_PATH,
                    "org.freedesktop.portal.Settings",
                )
                .await
                .expect("proxy do Settings");
                let value: OwnedVariant = portal
                    .call("ReadOne", &("org.freedesktop.appearance", "color-scheme"))
                    .await
                    .expect("ReadOne appearance");
                println!("appearance.color-scheme = {value:?}");
                let value: OwnedVariant = portal
                    .call("ReadOne", &("org.gnome.desktop.interface", "color-scheme"))
                    .await
                    .expect("ReadOne interface");
                println!("interface.color-scheme = {value:?}");
                let all: HashMap<String, HashMap<String, OwnedVariant>> = portal
                    .call(
                        "ReadAll",
                        &(vec!["org.freedesktop.appearance".to_string()],),
                    )
                    .await
                    .expect("ReadAll");
                println!("ReadAll(appearance) = {all:?}");
            }
            "close" => {
                let path = args.get(2).expect("uso: close <request-path>");
                let request = Proxy::new(
                    &conn,
                    DESKTOP,
                    path.as_str(),
                    "org.freedesktop.portal.Request",
                )
                .await
                .expect("proxy do Request");
                request.call_method("Close", &()).await.expect("Close");
                println!("Close enviado a {path}");
            }
            _ => {
                eprintln!(
                    "uso: portal_frontend_proof open [--filters] [--self-close] | screenshot | settings | close <request-path>"
                );
                std::process::exit(2);
            }
        }
    });
}

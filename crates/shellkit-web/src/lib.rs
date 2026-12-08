//! `shellkit-web` — embedding do Servo no shellkit.
//!
//! Nasce no spike **S1** (M1): harness mínimo que renderiza um bundle
//! único de React num `WebView` com `SoftwareRenderingContext`. No **S3**
//! (M2) ganha `RenderingContext` sobre contexto EGL compartilhado e o
//! `RefreshDriver` ligado ao frame clock da saída.
//!
//! Regras que valem aqui (SPEC/AGENTS):
//! - tipos do Servo usam `Rc`: tudo do embedding vive na thread principal;
//! - `take_screenshot` só existe sob verificação de desenvolvimento
//!   (restrição 3 — nunca no caminho de apresentação);
//! - nenhuma API fora do ledger (`docs/API-LEDGER.md`).

pub mod external_images;
pub mod input_router;
pub mod render;
pub mod shell_protocol;

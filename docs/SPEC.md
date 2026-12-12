# Spec Mestre: compositor Wayland web-native (Servo + Smithay + React)

Versão 0.4 · 2026-12-05 · nome de trabalho: `shellkit` (renomear é trivial, não bloqueia nada) · prosa em pt-BR, identificadores em inglês.

Este documento é escrito para um agente LLM executar sem supervisão constante e para ser retomado em uma conversa nova. Tudo marcado **VERIFICADO** foi lido no código-fonte de referência (`referecias/servo` e `referecias/smithay`) em 2026-12-04, com `arquivo:linha`. Tudo marcado **NÃO VERIFICADO** é hipótese e só pode virar código depois de passar pela regra R1. O roadmap vivo (marcos, decisões pendentes, riscos) está em `docs/ROADMAP.md`; a tarefa corrente está em `docs/STATE.md`.

## 0. Como o agente deve usar este documento

Você não tem memória entre conversas. O repositório tem. Ao iniciar qualquer sessão, leia nesta ordem: (1) `docs/STATE.md` (onde paramos e qual é a próxima tarefa), (2) `AGENTS.md`, (3) as seções deste spec que o STATE citar, (4) `docs/API-LEDGER.md` antes de escrever qualquer chamada de API.

### Regras de operação (inegociáveis)

- **R1. Nunca chutar API.** Nome, assinatura, campo ou feature flag só entra no código se estiver no `docs/API-LEDGER.md` com `arquivo:linha` na fonte pinada. Se não estiver, consulte a fonte (regra R9), registre no ledger e só então use. Se não achar, escreva `NÃO ENCONTRADO` e pare o raciocínio que depende disso. A mesma regra vale para ferramentas: não invente comandos nem flags; descubra, valide e registre em `docs/TOOLS.md`.
- **R2. Todo spike termina em GO, NO-GO ou PARCIAL** com evidência bruta (comandos e saídas coladas, hashes, SHAs). Narrativa sem saída bruta não conta.
- **R3. Proibido demo falso.** Screenshot de mock, frame pré-gravado, texto do tipo "funcionaria assim", janela desenhada à mão fingindo ser cliente. Se não rodou, o status é `NÃO EXECUTADO`.
- **R4. Uma tarefa por vez.** Ao terminar: atualizar `docs/STATE.md`, commitar pequeno, parar ou seguir para a próxima do STATE.
- **R5. Discordou do spec? Escreva um ADR** em `docs/adr/NNNN-titulo.md` (contexto, decisão, alternativas, consequências) antes de agir. Não altere o spec silenciosamente.
- **R6. Dúvida de produto** vai para `docs/OPEN-QUESTIONS.md`; siga com a opção reversível mais barata.
- **R7. Sem teste ou sem comando de verificação documentado, não está feito.**
- **R8. Nada existe fora do repositório.** Se algo só existe na sua cabeça, escreva em arquivo antes de encerrar a sessão.
- **R9. Consultar sempre as referências.** Antes de decidir qualquer detalhe de API, comportamento ou arquitetura que dependa do Servo ou do Smithay, consulte o código em `referecias/servo` e `referecias/smithay` usando o **codegraph**. Se o codegraph não bastar (busca textual, arquivos de configuração, histórico git, macros, features), use outra ferramenta: `rg`/`grep`, `git log` e `git blame`, `rust-analyzer`, `cargo doc`, `cargo metadata`, leitura direta do arquivo. Registre a fonte consultada (ferramenta, consulta e arquivo:linha) em cada entrada do ledger e em cada relatório de spike. Detalhes na seção 3.2.
- **R10. Orçamento por spike.** Cada spike tem orçamento padrão de 150 chamadas de ferramenta ou 4 horas de relógio, o que vier primeiro. Estourou? Pare e entregue o relatório com veredito PARCIAL (o que foi provado, o que não foi, próximo passo sugerido). Só o humano amplia o orçamento, registrando em `docs/OPEN-QUESTIONS.md`. Isso evita tentativas sem fim.

### Checklist de início e fim de sessão

Início: ler STATE, rodar `tools/doctor.sh` (versões de rustc, cargo, python, pacotes apt, SHAs pinados; criado no S0), confirmar que a árvore está limpa. Fim: atualizar STATE com formato fixo (tarefa, status, evidência, próxima ação exata, riscos novos), commitar.

## 1. Objetivo e critério de sucesso

Um framework para criar desktops Linux completos (nível GNOME/XFCE) escrevendo apenas UI/UX em componentes web. O dev nunca toca em Wayland, DBus, DRM, buffers ou áudio. O framework entrega estado e ações por hooks e funções.

- **Rust (mecanismo):** compositor Wayland (Smithay), motor web (Servo), serviços de sistema, aplicação de layout de monitores, entrada, bloqueio de sessão.
- **Web (política):** aparência, posicionamento e animação de janelas, workspaces, atalhos, quais painéis existem, regras de foco, tema, o que mostrar no tray.
- **Núcleo JS agnóstico:** `@shellkit/core` é uma store externa (subscribe e getSnapshot) mais cliente de RPC. `@shellkit/react` é um adaptador fino com Context API e `useSyncExternalStore`. Vue e Svelte (sem prioridade) serão adaptadores igualmente finos sobre o mesmo core.

**Critério de sucesso final, mensurável:** O `examples/gnome-like`, em sessão real (DRM/libseat) e em modo aninhado (winit), entrega TODAS as funcionalidades abaixo usando apenas `@shellkit/react`:

- painel, dock, launcher com busca (incluindo entrada de texto via IME), central de notificações e tray;
- quick settings: Wi-Fi, Bluetooth, áudio, brilho, night light e tema claro/escuro;
- gerenciamento de janelas: mover, redimensionar, maximizar, minimizar, tela cheia, workspaces e alternância entre janelas;
- multi-monitor: um monitor, estendido e espelhado;
- copiar e colar e arrastar e soltar entre apps;
- login (greeter), lock e idle;
- recuperação de falha: se o shell web cair, ele reinicia sem perder as janelas dos clientes.

A quantidade de linhas do `gnome-like` é uma **métrica reportada** a cada marco, não um gate: contar linhas premiaria esconder complexidade. O que define o sucesso é a lista acima funcionando. A referência de legibilidade é a seção 7.1: um desktop deve se ler como composição de componentes.

### 1.1 Fora de escopo (non-goals)

Até decisão em contrário via ADR: apps X11 (XWayland só na P7); HDR e gerenciamento de cor; VR; múltiplas sessões simultâneas; extensões Wayland além das listadas neste spec; conteúdo web de terceiros dentro do shell; outros motores web; GPUs sem EGL/GLES; compatibilidade com extensões do GNOME ou KDE; empacotamento para distros além do Debian 13 (trixie).

## 2. Restrições inegociáveis e os gates que as verificam

| # | Restrição | Gate (como provar) |
|---|---|---|
| 1 | Sem hole-punch | Clientes Wayland são texturas dentro do display list do WebRender (ver seção 5). Teste S4: border-radius, opacity, transform e z-index misturando elemento web e janela cliente renderizam corretos. Revisão: proibido o Rust compor clientes fora da cena web. |
| 2 | Sem fork profundo de motor como plano A | Preferir mudanças somente em `components/servo`, `components/paint` e `components/shared/*` (API de embedding). Mudança em `components/script`, `style` ou `layout` exige ADR e é limitada a um elemento ou atributo mínimo. Todo patch deve ser upstreamável **em forma** (pequeno, sem hacks locais), **sem submissão**: patch local, sem issues/PRs upstream (ADR-0010). Orçamento orientativo: até 600 linhas de Rust no patch set, por projeto de referência (ADR-0012); o fluxo de estouro está em 2.2. |
| 3 | Sem readback no caminho de apresentação | `tools/evidence/no-readback.sh`: (a) grep proibindo `read_to_image`, `read_framebuffer_to_image`, `glReadPixels`, `ExportMem`, `take_screenshot` fora de `#[cfg(feature = "dev-screenshot")]` e de testes; (b) trace em runtime de 10 s mostrando zero chamadas de leitura de pixels. |
| 4 | Evidência antes de compromisso | Template de relatório de spike (seção 14). Spike sem relatório não existe. |
| 5 | Confirmar nomes de API na fonte pinada | `docs/API-LEDGER.md` + `tools/api-check.sh --verify-ledger` rodando em CI e checando que cada símbolo ainda existe no arquivo com a assinatura normalizada registrada (a linha é informativa). |
| 6 | Mecanismo no Rust, política na web | Revisão: o Rust não decide onde uma janela fica, nem quem recebe foco por política, nem atalhos. O JS não toca fds, buffers, nem protocolo Wayland. Não é compositor em JavaScript. |

### 2.1 Como a restrição 1 deve ser lida (decisão do humano, ADR-0001)

A restrição, nas palavras do humano: sem hole-punch, nada de moldura em Rust com buraco para o conteúdo. Este spec a lê de forma **conservadora**: compor janelas de clientes por baixo ou por cima de uma página com regiões transparentes também é hole-punch, só que invertido. Por isso a seção 5 exige que o cliente apareça dentro da cena do WebRender.

Existe uma alternativa séria que o agente NÃO pode adotar sozinho: o Rust compõe as texturas dos clientes no mesmo passe de scanout, entre camadas do shell (inferior, clientes, superior), e a web envia por janela um descritor declarativo de efeitos (`cornerRadius`, `shadow`, `opacity`, `transform`, `elevation`) que o Rust interpola com o frame clock. Ela dá cantos, sombra, opacidade e escala durante animação, e não dá CSS arbitrário sobre o conteúdo do cliente nem z-index intercalado. Uma estimativa externa de 200 a 400 linhas é NÃO VERIFICADA. Conforme a leitura, a camada superior precisaria de regiões transparentes, ou seja, pode violar a restrição 1.

**Regra:** só o humano decide entre as duas leituras, por ADR-0001, antes do S4b. O S4a (seção 11) roda no marco M0 justamente para informar essa decisão com evidência. Enquanto não houver ADR-0001 aprovado, vale a leitura conservadora.

### 2.2 Orçamento de patch como portão de decisão

O orçamento de 600 linhas (ADR-0012) é um portão de decisão, não um limite para burlar. Ele é medido por projeto (Servo e Smithay) com `git diff --shortstat <pin> HEAD -- '*.rs'` em `third_party/<projeto>`; as áreas permitidas e a exceção mínima de `script`/`layout` do ADR-0001 permanecem. Estourou? Pare, registre o diff medido e entregue PARCIAL com opções: (a) humano amplia o orçamento por ADR; (b) dividir em série upstream menor; (c) reavaliar a rota no ADR-0001. É proibido contornar o orçamento rebaixando para hole-punch ou para a leitura conservadora sem ADR do humano.

## 3. Fontes de referência e fatos VERIFICADOS

### 3.1 Fontes pinadas

| Projeto | Caminho | Branch |
|---|---|---|
| servo/servo | `referecias/servo` | main |
| smithay/smithay | `referecias/smithay` | master |

`docs/PINS.md` é a autoridade sobre os SHAs (confira com `git -C referecias/servo rev-parse HEAD` e `git -C referecias/smithay rev-parse HEAD`). Valores observados em 2026-12-04: Servo `b58f3fe6cd17713d80fa1d04bc96c9d4e8072039`, Smithay `57e69728632a5bff49a1f278d5fc1559e847e57e`. As árvores `referecias/` são somente leitura: nunca edite arquivos ali. Mudanças em Servo ou Smithay seguem a restrição 2 e vivem **fora** de `referecias/`. Padrão proposto (confirmar em ADR-0004): `third_party/servo` e `third_party/smithay` são clones locais (`git clone referecias/servo third_party/servo`, no SHA pinado) com a branch `shellkit/patches`; o workspace aponta para eles por dependência de caminho ou `[patch]`; cada patch é exportado com `git format-patch` para `patches/<projeto>/NNNN-titulo.patch` (série pequena e upstreamável). `referecias/` continua como base limpa, e `git diff` entre as duas árvores mostra exatamente o que mudamos (o gate do orçamento da restrição 2 (600 linhas, ADR-0012), fluxo em 2.2).

**Licenças (VERIFICADO):** Servo `license = "MPL-2.0"` (`Cargo.toml:21`); Smithay `license = "MIT"` (`Cargo.toml:5`). A licença do próprio shellkit é decisão do humano (ADR-0002), tomada antes do primeiro código do `shellkitd`; patches em arquivos do Servo ficam sob a licença desses arquivos. Isto não é aconselhamento jurídico.

Crates externos que o projeto usa mas que não estão em `referecias/` (surfman, gleam, glow, calloop, zbus, pipewire etc.) só deixam de ser NÃO VERIFICADO depois que a fonte na versão do `Cargo.lock` for obtida (`cargo vendor` ou registry local do cargo) e consultada pela regra R9. Isso vale, em especial, para o surfman 0.14.0 declarado no workspace do Servo.

### 3.2 Consulta obrigatória às referências (regra R9)

1. **Ferramenta primária: codegraph.** Use-o para localizar definições, assinaturas, chamadores, implementadores de traits e dependências entre módulos em `referecias/servo` e `referecias/smithay`. Antes do primeiro uso, descubra como a ferramenta é exposta no seu ambiente (CLI ou ferramenta de agente), rode a ajuda dela e registre em `docs/TOOLS.md` apenas os comandos que você de fato executou e funcionaram. Não invente flags.
2. **Ferramentas de apoio** quando o codegraph não bastar: `rg` ou `grep` para busca textual e macros; `git log`/`git blame` para histórico e intenção; `cargo metadata`, `Cargo.toml` e `Cargo.lock` para features, versões e dependências; `rust-analyzer` e `cargo doc` para tipos resolvidos; leitura direta do arquivo para confirmar o texto exato da assinatura.
3. **Toda entrada do ledger e todo relatório de spike registra:** a ferramenta usada, a consulta, o `arquivo:linha` e a assinatura copiada literalmente do arquivo.
4. **Antes de usar qualquer símbolo do Servo ou do Smithay**, confirme que ele existe no SHA pinado. Divergência entre este spec e o checkout é resolvida em favor do checkout, e o spec é corrigido por ADR.
5. **Chave do ledger:** arquivo + símbolo + assinatura normalizada (sem espaços redundantes nem comentários). O número de linha é só informativo: `tools/api-check.sh --verify-ledger` localiza o símbolo no arquivo, compara a assinatura normalizada e atualiza a linha; falha apenas se o símbolo sumir ou a assinatura mudar. Assim, atualizar o SHA não gera falsos erros.

### 3.3 Toolchain

- Servo: `rust-toolchain.toml` fixa `channel = "1.99.1"` com componentes clippy, llvm-tools, rustc-dev, rustfmt, rust-src.
- Smithay: `version = "0.7.0"`, `edition = "2024"`, `rust-version = "1.88"`.
- Ambiente informado pelo humano: Debian 13 (trixie), rustc 1.100.1, Python 3.13.5. O workspace do `shellkit` depende dos dois, então deve compilar com o toolchain exigido pelo Servo (1.99.1) ou superior compatível. O S0 decide se o `rust-toolchain.toml` do shellkit fixa 1.99.1 ou aceita o 1.100.1 instalado, com evidência de build.

### 3.4 API-LEDGER inicial: Servo

As linhas foram lidas em 2026-12-04 e podem variar entre commits: a R1 exige reconferir no checkout antes de usar.

| Símbolo | Local | Notas |
|---|---|---|
| `trait RenderingContext` | `components/shared/paint/rendering_context.rs:34` | Sem corpo padrão (obrigatórios): `read_to_image(&self, DeviceIntRect) -> Option<RgbaImage>` `:45`, `size` `:47`, `resize(&self, PhysicalSize<u32>)` `:54`, `present` `:57`, `make_current(&self) -> Result<(), Error>` `:61`, `gleam_gl_api() -> Rc<dyn gleam::gl::Gl>` `:63`, `glow_gl_api() -> Arc<glow::Context>` `:65`. Com padrão: `prepare_for_rendering`, `size2d`, `create_texture`/`destroy_texture` (padrão `None`), `connection`, `refresh_driver`, `adapter`. Importável como `paint_api::rendering_context::RenderingContext` e reexportado por `servo`. |
| `SoftwareRenderingContext` / `WindowRenderingContext` / `OffscreenRenderingContext` | mesmo arquivo `:296` / `:437` / `:764` | Implementações prontas; usam surfman. |
| `ServoBuilder` | `components/servo/servo.rs:1557` | `.opts` `:1580`, `.preferences` `:1585`, `.event_loop_waker(Box<dyn EventLoopWaker>)` `:1590`, `.protocol_registry(ProtocolRegistry)` `:1595`, `.build() -> Servo` `:1576`. |
| `Servo::spin_event_loop(&self)` | `servo.rs:1176` | **Não bloqueia (VERIFICADO).** A doc pública (`:1171-1175`) diz que atualiza o `Paint`, roda os delegates e não troca buffers; a implementação interna (`servo.rs:330`) drena as filas com `try_recv` e retorna. Padrão do servoshell: o `EventLoopWaker` (`ports/servoshell/desktop/event_loop.rs:106`) envia um evento ao loop do SO e o handler chama `spin_event_loop` (`ports/servoshell/desktop/app.rs:174-185`). Logo, o loop hospedeiro (no shellkit, o calloop) é o mestre. |
| `trait EventLoopWaker: 'static + Send + Sync` | `components/shared/embedder/lib.rs:241` | `fn clone_box(&self) -> Box<dyn EventLoopWaker>` e `fn wake(&self)`; `wake` pode ser chamado de outra thread. |
| `WebViewBuilder` | `components/servo/webview.rs:1132` | `new(&Servo, Rc<dyn RenderingContext>)` `:1151`, `.delegate(Rc<dyn WebViewDelegate>)` `:1179`, `.url(Url)` `:1185`, `.hidpi_scale_factor` `:1191`, `.user_content_manager(Rc<UserContentManager>)` `:1202`, `.build()` `:1233`. |
| `WebView` | `webview.rs:87` | `paint` `:739`, `resize(PhysicalSize<u32>)` `:473`, `load(Url)` `:537`, `notify_input_event(InputEvent) -> InputEventId` `:634`, `notify_scroll_event` `:622`, `notify_theme_change(Theme)` `:524`, `set_focused` `:437`, `show`/`hide` `:508`/`:516`, `evaluate_javascript<T: ToString>(&self, script: T, callback: impl FnOnce(Result<JSValue, JavaScriptEvaluationError>) + 'static)` `:750`, `take_screenshot` `:779`. |
| `UserContentManager` | `components/servo/user_content_manager.rs:17` | `new(&Servo)` `:23`, `add_script(Rc<UserScript>)` `:34`, `add_stylesheet` `:52`. `UserScript::new(String, Option<PathBuf>)` em `components/shared/embedder/user_contents.rs:103`. |
| `trait WebViewDelegate` (callbacks) | `components/servo/webview_delegate.rs` | `notify_new_frame_ready` `:962`, `notify_cursor_changed` `:957`, `request_navigation` `:998`, `load_web_resource` `:1080`, `show_notification` `:1083`, `show_console_message(WebView, ConsoleLogLevel, String)` `:1087`, `notify_crashed` `:985`. |
| `trait ProtocolHandler: Send + Sync` | `components/net/protocols/mod.rs:38` | `privileged_paths`, `load(&'a self, &'a mut Request, &mut DoneChannel, &FetchContext) -> FutureResponse<'a>`, `is_fetchable` (padrão false), `is_secure` (padrão false). |
| `ProtocolRegistry::register` | `components/net/protocols/mod.rs:104` | `register(&mut self, scheme: &str, handler: impl ProtocolHandler + 'static) -> Result<(), ProtocolRegisterError>`; esquemas proibidos: `http`, `https`, `chrome`, `about` (`:36`). Reexportado como `servo::protocol_handler::{ProtocolHandler, ProtocolRegistry}` (`servo/lib.rs:145`). Exemplo real: `ports/servoshell/desktop/protocols/resource.rs`. |
| `navigator.servo` (`ServoInternals`) | `components/script_bindings/webidls/ServoInternals.webidl` | Somente memória e preferências, exposto por `ServoInternals::is_servo_internal`. NÃO é um canal genérico JS para Rust. |
| `trait WebRenderExternalImageApi` | `components/shared/paint/lib.rs:553` | `lock(&mut self, id: u64) -> (ExternalImageSource<'_>, UntypedSize2D<i32>)` e `unlock(&mut self, id: u64)`. |
| `enum WebRenderImageHandlerType` | `components/shared/paint/lib.rs:560` | Conjunto fechado: `WebGl` `:561`, `Media` `:562`, `WebGpu` `:563`. Não há handler de embedder genérico. `ExternalImageSource::NativeTexture(u32)` é usado em `:658`. |
| `trait RefreshDriver` | `components/shared/embedder/lib.rs:289` | `fn observe_next_frame(&self, start_frame_callback: Box<dyn Fn() + Send + 'static>)`. O embedder implementa para ditar quando o Servo começa a preparar o próximo frame (a doc cita vsync). Chega ao Servo por `RenderingContext::refresh_driver(&self) -> Option<Rc<dyn RefreshDriver>>` (`rendering_context.rs:84`); `SoftwareRenderingContext::new_with_refresh_driver` em `:307`. É o gancho do frame clock (seção 4.6). |
| IME | `components/shared/embedder/input_events.rs:57` | `InputEvent::Ime(ImeEvent)`; `enum ImeEvent` em `:431` (variantes `Update` e `Commit` vistas; copiar a definição completa antes de usar). |
| Acessibilidade | `components/servo/servo.rs:1226` | `Servo::forward_accessibility_action(&self, ActionRequest)`; a doc de `webview.rs:110-112` cita `WebView::set_accessibility_active` (copiar a assinatura antes de usar); dependência `accesskit 0.25` (`Cargo.toml:33`). A maturidade do suporte é NÃO VERIFICADA; a ponte para AT-SPI não existe no shellkit (spike S8). |
| Registro de imagens (caminho do S4a) | `components/shared/paint/lib.rs:372`, `:392`, `:581`, `:761`; `components/paint/painter.rs:1165` | `generate_image_key_blocking(&self, WebViewId) -> Option<ImageKey>` `:372`; `add_image(...)` `:392` (tipo dono a confirmar); `WebRenderExternalImageIdManager::next_id(&mut self, WebRenderImageHandlerType) -> ExternalImageId` `:581`; `SerializableImageData::External(ExternalImageData)` `:761`; `ImageUpdate::AddImage(key, description, data, is_animated_image)` em `painter.rs:1165`. O crate `servo` não expõe nada disso ao embedder (nenhum método do ledger). |
| Features padrão do crate `servo` | `components/servo/Cargo.toml:21` | `aws-lc-rs`, `bundled`, `clipboard`, `default_tooling`, `js_jit`, `multiprocess`, `harfrust`. |
| `surfman = "0.14.0"` | `Cargo.toml:253` (workspace do Servo) | A fonte do surfman NÃO está em `referecias/`. Tudo sobre surfman é NÃO VERIFICADO até obtê-la via cargo. |

### 3.5 API-LEDGER inicial: Smithay

| Símbolo | Local | Notas |
|---|---|---|
| `EGLContext::new_shared(&EGLDisplay, &EGLContext) -> Result<EGLContext, Error>` | `src/backend/egl/context.rs:168` | Variantes: `new_shared_with_priority` `:176`, `new_shared_with_config` `:185`, `new_shared_with_config_and_priority` `:198` (copiar a assinatura completa antes de usar). Também: `unsafe from_raw` `:107`; `get_context_handle` `:494`; `unsafe make_current` `:373`; `dmabuf_render_formats` `:474`; `dmabuf_texture_formats` `:479`. |
| `unsafe GlesRenderer::new(EGLContext)` | `src/backend/renderer/gles/mod.rs:575` | `with_capabilities` `:598`; `egl_context()` `:1967`. |
| `ImportDma` | `src/backend/renderer/mod.rs:643` | `import_dmabuf(&mut self, &Dmabuf, Option<&[Rectangle<i32, BufferCoord>]>) -> Result<Self::TextureId, Self::Error>` `:665`. `impl ImportDma for GlesRenderer` em `gles/mod.rs:1277`. |
| `Bind<Target>` | `renderer/mod.rs:216` | `bind(&mut self, &'a mut Target) -> Result<Self::Framebuffer<'a>, Self::Error>` `:224`. Para `GlesRenderer`: `Bind<EGLSurface>` `gles/mod.rs:1556`, `Bind<Dmabuf>` `:1562`, `Bind<GlesTexture>` `:1657`, `Bind<GlesRenderbuffer>` `:1663`; `Offscreen<GlesTexture>` `:1705`. |
| `unsafe GlesTexture::from_raw(&GlesRenderer, Option<GLenum>, bool opaque, GLuint, Size<i32, BufferCoord>)` | `renderer/gles/texture.rs:23` | A textura deve ser não externa e não y-invertida; o renderer assume a posse. `tex_id()` `:46`. |
| `ExportMem for GlesRenderer` | `gles/mod.rs:1387` | É readback. Proibido no caminho de apresentação (restrição 3). |
| `Dmabuf`, `DmabufBuilder` | `src/backend/allocator/dmabuf.rs:82`, `:134` | `add_plane` `:143`, `build` `:169`. |
| `ForeignToplevelListState` | `src/wayland/foreign_toplevel_list/mod.rs:283` | `new(&DisplayHandle)` `:292`, `new_toplevel` `:331`. |
| `IdleNotifierState<D>` | `src/wayland/idle_notify/mod.rs` | `new(display: &DisplayHandle, loop_handle: LoopHandle<'static, D>) -> Self` (`:122` no checkout, `:117` na primeira leitura; where: `D: GlobalDispatch<ExtIdleNotifierV1, GlobalData>`, `D: IdleNotifierHandler`, `D: 'static`); `notify_activity(&mut self, seat: &Seat<D>)` (`:238` no checkout, `:233` na primeira leitura). |
| `SessionLockManagerState` | `src/wayland/session_lock/mod.rs:81` | `new<D, F>(&DisplayHandle, filter)` `:87`. |
| `IdleInhibitManagerState` / `WlrLayerShellState` / `XdgActivationState` | `idle_inhibit/mod.rs:40` / `shell/wlr_layer/mod.rs:190` / `xdg_activation/mod.rs:162` | Todos com `new<D>(&DisplayHandle)`. |
| Dependências | `Cargo.toml` | `calloop 0.14.5`, `wayland-server 0.31.13`, `winit =0.31.0-beta.4`, `drm 0.14.0`, `gbm 0.18.0`, `libseat 0.2.3`. Features padrão incluem `backend_drm`, `backend_gbm`, `backend_libinput`, `backend_udev`, `backend_session_libseat`, `backend_winit`, `renderer_gl`, `xwayland`, `wayland_frontend`, `backend_vulkan`, `backend_libei`. |

Também presentes em `src/wayland/` (nomes de módulo, sem assinatura registrada ainda): `shell/xdg` (inclui `decoration`), `shell/kde`, `fractional_scale`, `viewporter`, `cursor_shape`, `presentation`, `text_input`, `input_method`, `virtual_keyboard`, `pointer_constraints`, `relative_pointer`, `security_context`, `drm_syncobj`, `selection` (`data_device`, `primary_selection`, `wlr_data_control`, `ext_data_control`), `image_copy_capture`, `tablet_manager`, `xwayland_shell`, `xdg_foreign`, `dmabuf`, `output`. Antes de usar qualquer um, registre assinatura no ledger (R1).

Não encontrados (por nome de módulo): ext-workspace, wlr-output-management, gamma-control, wlr-foreign-toplevel-management, wlr-screencopy. Confirme com o codegraph e com `grep` no checkout antes de tratar como definitivo. Consequência de projeto: workspaces e lista de janelas são estado do próprio shellkit, porque o compositor é dono das janelas. Esses protocolos só importariam para interoperar com barras de terceiros, o que fica fora do escopo inicial.

## 4. Arquitetura

### 4.1 Processo e threads

Um binário `shellkitd`. A thread principal roda o loop calloop do Smithay e o Servo (os tipos do Servo usam `Rc`, então não são `Send`: tudo do embedding vive na thread principal). `Servo::spin_event_loop` não bloqueia (ver ledger), então o loop mestre é o calloop: `EventLoopWaker::wake` (chamado de outra thread) deve acordar o calloop, e o handler chama `spin_event_loop`, como o servoshell faz com o winit. O mecanismo para acordar o calloop (provável canal ping) é NÃO VERIFICADO; confirmar na fonte do calloop 0.14.5 no S1. Serviços de sistema (DBus etc.) rodam em threads ou tarefas próprias e conversam com a principal por canais; nunca bloqueiam o loop.

### 4.2 Workspace Cargo e pacotes JS

| Caminho | Papel |
|---|---|
| `crates/shellkit-protocol` | Tipos do protocolo de ponte e schema; gera os tipos TypeScript. Fonte única de verdade. |
| `crates/shellkit-state` | Modelo de domínio puro (apps, janelas, workspaces, saídas, rede, áudio, notificações, tray, sessão). Sem GPU, 100% testável. |
| `crates/shellkit-services` | Adaptadores de sistema (DBus, backlight, áudio, PAM). Alimentam o state. |
| `crates/shellkit-compositor` | Smithay: estado Wayland, handlers, saídas, entrada, superfícies, exportação de texturas. |
| `crates/shellkit-web` | Embedding do Servo: `RenderingContext` customizado, protocol handler, ponte, user scripts. |
| `crates/shellkitd` | Binário que une tudo, modos `session`, `nested` (winit) e `greeter`. |
| `packages/core` | `@shellkit/core`: store, cliente RPC, tipos gerados. Sem dependência de framework. |
| `packages/react` | `@shellkit/react`: Provider, hooks, componentes (`WindowSurface` etc.). |
| `packages/vue`, `packages/svelte` | Adiados, sem prioridade. Só entram depois da API do core estabilizar. |
| `examples/` | `minimal`, `gnome-like`, `xfce-like`. |
| `tools/` | `doctor.sh`, `api-check.sh`, `evidence/*`. |

### 4.3 Fluxo de dados

O Rust é dono do estado (single source of truth). A web recebe um snapshot ao conectar e depois patches. Ações da web viram comandos tipados (RPC). A web nunca mantém uma cópia autoritativa de nada que o sistema possui (volume, rede, janelas).

### 4.4 Caminho de renderização alvo (hipótese a validar em S3 e S4)

1. Smithay cria o `EGLDisplay` e o contexto principal do `GlesRenderer`.
2. Um segundo contexto é criado com `EGLContext::new_shared` (compartilha texturas com o principal) e serve ao WebRender do Servo por meio de um `RenderingContext` customizado do shellkit cujo `gleam_gl_api` e `glow_gl_api` são construídos a partir das funções GL desse contexto. Como construir esses objetos a partir do EGL é NÃO VERIFICADO (depende de `gleam` e `glow`, fora de `referecias/`).
3. O WebRender desenha a página inteira em um framebuffer cujo anexo de cor é uma textura GL.
4. Cada janela cliente Wayland chega como `wl_buffer` dmabuf, entra por `ImportDma::import_dmabuf` e vira `GlesTexture`. Essa textura é entregue ao WebRender como imagem externa dentro da cena (seção 5).
5. A textura final da página é desenhada pelo Smithay como um único quad cobrindo a saída e levada ao scanout. Isso não é hole-punch: o quad é a cena inteira, não uma moldura com buraco.
6. Em nenhum ponto há leitura de pixels para a CPU.

**Decisão pendente (ADR-0003, após S3):** um `WebView` por saída versus um único `WebView` cobrindo o espaço virtual das saídas. Trade-offs: com um por saída, o custo de render do shell se multiplica pelo número de saídas e painéis ou janelas que atravessam duas saídas exigem árvores coerentes sincronizadas por `seq`; com um único, é preciso recortar uma cena grande por saída, mas some a sincronização. Não há padrão provisório: o S3 mede frame time e jitter nas duas opções com 2 saídas de resoluções diferentes, e o primeiro protótipo usa uma saída.

### 4.5 Segurança básica da ponte

A web do shell é privilegiada. O registro de protocolos é entregue uma vez ao `ServoBuilder::protocol_registry` e vale para todos os `WebView` da mesma instância do Servo, então **o referrer não é autenticação**. Desenho: `shell.hello` emite um token de capacidade por `WebView`; o protocol handler exige o token em cada requisição e responde 403 sem ele; tokens nunca vão para logs. O `WebView` do shell só carrega `shell://`, e `request_navigation` nega qualquer outro destino. Conteúdo de terceiros, se um dia existir, roda em `WebView` separado e nunca recebe token.

### 4.6 Dono do frame clock (hipótese a validar em S3)

O dono é o Smithay, pelo frame clock de cada saída (vblank ou page flip). O Servo oferece o gancho certo: `RefreshDriver::observe_next_frame` (VERIFICADO, ver ledger), com callback `Send`. O shellkit implementa `RefreshDriver` guardando os callbacks registrados e chamando todos quando o frame da saída começa. Sequência por frame: callbacks, `spin_event_loop`, `WebView::paint`, `present` na textura compartilhada, composição pelo Smithay, agendamento do próximo flip. Se o shell atrasar, o compositor reutiliza a última textura e nunca bloqueia clientes nem o cursor. O S3 mede o jitter do início do frame contra o vblank (p50, p95, p99) e os frames perdidos em 60 s, com e sem carga de clientes.

## 5. O problema central: janelas de clientes dentro da cena web, sem hole-punch

**Fato VERIFICADO:** o conjunto de handlers de imagem externa do WebRender no Servo é fechado (`WebGl`, `Media`, `WebGpu`, em `components/shared/paint/lib.rs:560`) e nenhum método do ledger da seção 3.4 permite ao embedder registrar texturas próprias na cena. `navigator.servo` também não ajuda. Ou seja: na fonte lida não existe caminho pronto para uma textura do compositor aparecer dentro do documento web. Este é o maior risco técnico do projeto e é tratado como spike S4, com critério de parada explícito.

**Contrato desejado na web:** `<WindowSurface id={w.id} />` participa do layout CSS normal, do stacking context e aceita `border-radius`, `opacity`, `transform` e filtros, mostrando o conteúdo do cliente Wayland.

**Evidência preliminar (leitura em 2026-12-05; NÃO é o veredito do S4a):** os únicos produtores de imagens externas hoje são `webgl`, `webgpu` e `media` (arquivos que referenciam `ExternalImageId`). O ID nasce em `WebRenderExternalImageIdManager::next_id(handler_type)` (`shared/paint/lib.rs:581`) com o tipo fechado. O registro passa por `add_image(...)` (`:392`) e `ImageUpdate::AddImage` (`paint/painter.rs:1165`), que o crate `servo` não expõe ao embedder. Falta localizar como layout e script transformam um `ImageKey` em item de display list (a busca por `image_key` nos diretórios `layout` e `shared/layout` não retornou nada; o consumo está em outro lugar, a descobrir no S4a). Se a rota A for viável, ela exige no mínimo (1) um tipo de handler do embedder, (2) uma API de embedding para registrar a imagem e (3) um elemento ou atributo que exiba um `ImageKey`, o que provavelmente toca `script` ou `layout`.

**Sobre animação:** na rota A o WebRender aplica o `transform` do React à textura do cliente dentro da própria cena, então escalar ou mover durante a animação não congela o conteúdo. O que continua valendo é a geometria lógica (tamanho enviado ao cliente), tratada em 5.2.

### 5.1 Rotas candidatas (ordem de preferência)

| Rota | Ideia | O que provar | Risco |
|---|---|---|---|
| A. Extensão pequena e upstreamável do embedding | Novo tipo `Embedder` no conjunto de handlers e uma API em `ServoBuilder` ou `WebView` para o embedder fornecer um `WebRenderExternalImageApi`; um elemento ou atributo mínimo referencia o id da imagem externa. | (1) como o display list de um canvas chega a um `ExternalImageId`; (2) a menor mudança em script/layout que gera o mesmo item; (3) patch local, sem submissão (ADR-0010): a mudança vive em `third_party/servo` + série em `patches/servo/`, upstreamável em forma, **sem** issue/PR upstream. | Médio-alto. Toca `script`, exige ADR. |
| B. Reuso do caminho WebGL | `<canvas>` WebGL cujo swap chain recebe a textura do cliente. | Se é possível sem tocar `script`. Depende de internals do surfman (NÃO VERIFICADO até obter a fonte). | Alto. Provável NO-GO, mas barato de verificar. |
| C. Reuso do caminho Media | Vídeo acelerado por GL (`Servo::initialize_gl_accelerated_media`, `servo.rs:1167`). | Semântica de vídeo, pacing de frames, latência de entrada. | Alto. |
| PROIBIDA | O Rust compõe clientes por baixo ou por cima de uma página com regiões transparentes. | Nada. | Viola a restrição 1 na leitura conservadora (seção 2.1; só o humano muda isso, por ADR-0001). Não é aceita nem como atalho temporário rotulado como demo. |

**Divisão do S4:** o trabalho se divide em duas etapas.

- **S4a (viabilidade por leitura de fonte, sem compilar, no marco M0):** responder com ledger e `arquivo:linha`: (1) quem pode registrar uma imagem externa hoje e o que o embedder precisaria ver exposto; (2) como um `ImageKey` vira item de display list (script e layout) e qual é a menor mudança que exibiria uma imagem externa; (3) se as rotas B e C dispensam tocar `script`. Veredito GO, NO-GO ou PARCIAL por rota.
- **S4b (implementação):** só começa com o veredito do S4a e o ADR-0001 aprovado.

**Critério de parada:** se A, B e C terminarem em NO-GO com evidência, o agente PARA, escreve ADR com as opções restantes (inclusive contribuição maior ao Servo e a alternativa da seção 2.1) e pede decisão humana. É proibido rebaixar para hole-punch para fazer algo funcionar.

### 5.2 Geometria, foco e entrada

**A geometria lógica é do Rust e é autoritativa.** `windows.setGeometry(id, rect)` define posição e tamanho que o cliente recebe e contra os quais o Rust faz hit-test, sem atraso de frame. O React renderiza a partir dessa geometria. Transforms puramente visuais (escala ou rotação durante uma animação) não afetam o hit-test; quando o dev quer que afetem, informa pelo canal opcional `surface_placements`, carimbado com o id do frame e com a flag `visualOnly: false`. A política de foco continua na web (`windows.focus(id)`); o mecanismo no Rust entrega teclado ao cliente focado e eventos de ponteiro ao `WebView` ou ao cliente conforme o hit-test. Transforms 3D ou rotações fortes são aproximados pelo quad envolvente (limitação documentada). A latência do canal opcional é medida em S6.

### 5.3 Invariantes de mecanismo (gates do S4b e S6; a validar, não VERIFICADO)

Estas invariantes são contrato de comportamento do caminho cliente→cena. Cada uma tem teste e entra como critério de saída do S4b (e do S6 para input). Nenhuma é presumida pronta.

- **Input sob transformação CSS.** O mapeamento do ponto do cliente usa o ponto local inverso-projetado pela transformação (layout), não o retângulo de tela. Critério: clique/movimento chega ao cliente com erro ≤ 1 px nos cantos e no centro, sob `rotate`/`scale` e `object-fit`.
- **Ciclo de vida do buffer.** `wl_buffer.release` só é emitido após o último uso da textura pelo motor (unlock), nunca no commit. Critério: 1.000 commits com 2–3 buffers reciclados sem travar o cliente, sem corrupção e com contagem de fds estável.
- **Ordem de época.** Nenhum frame apresenta conteúdo do cliente mais novo que a geometria/DOM que o posiciona. Invariante `image_epoch <= display_list_epoch` registrada por frame em log; um update atrasado nunca aparece sob display list antiga. Promete ordem, não atomicidade de mutação DOM arbitrária.
- **Pacing de frame callbacks.** Os `frame_callbacks` do cliente são disparados após `paint` + `present`, nunca no commit. Critério: cliente não entra em busy-loop; taxa de callbacks acompanha a taxa de paint; sem crescimento ilimitado de callbacks pendentes.

## 6. Ponte JS e Rust

**Fatos VERIFICADOS:** Rust para JS existe: `WebView::evaluate_javascript` (`webview.rs:750`). JS para Rust não tem API pronta; a rota candidata é um protocolo customizado via `ProtocolHandler`, com `is_fetchable() -> true` para permitir `fetch()` sem no-cors (padrão é false). Esquemas `http`, `https`, `chrome` e `about` não podem ser registrados.

### 6.1 Desenho (NÃO VERIFICADO até o spike S2)

- **Registro:** `ProtocolRegistry::register("shell", ShellProtocolHandler)` entregue ao `ServoBuilder::protocol_registry`.
- **Assets e CLI do `shellkitd`:** `shellkitd [nested|session] --desktop <dist>` serve somente o diretório de build informado, que precisa conter `index.html`; o parser e essa validação são comuns aos dois modos (o backend `session` chega no M4 e, até lá, é recusado sem disfarçar `nested` como sessão real). `trace` usa o mesmo seletor para os gates. Sem `--desktop`, o daemon serve **apenas** a página de boas-vindas HTML/CSS embutida no binário: ela é auto-contida/offline, não executa RPC nem possui token, explica que nenhum desktop foi carregado e mostra `shellkitd --desktop ./dist` e o caminho `examples/minimal/dist`. Não existe fallback para `test-page`, `SHELLKIT_ASSETS` ou outro asset de desenvolvimento. Em ambos os modos de assets, `shell://app/...` rejeita path traversal e asset ausente; o desktop usa bundle clássico **IIFE**, sem módulos ES, e o `WebView` nega qualquer navegação cujo esquema não seja `shell`.
- **RPC:** `POST shell://rpc/<namespace>.<método>` com corpo JSON. Resposta `{ ok: true, result }` ou `{ ok: false, error: { code, message } }`.
- **Eventos Rust para JS:** há dois mecanismos candidatos e **nenhum é padrão até o S2 medir**: (i) push por `evaluate_javascript` chamando `window.__shellkit.push(<json>)` coalescido por frame (cuidado com U+2028 e U+2029 ao embutir JSON; custa um `eval` por frame); (ii) streaming ou long-poll `GET shell://events?since=<seq>` com resposta em streaming (depende de o `ProtocolHandler` conseguir entregar o corpo em partes, a confirmar).
- **Handshake:** `shell.hello` retorna `{ protocolVersion, seq, snapshot, token }`. O `token` de capacidade (seção 4.5) acompanha toda requisição seguinte. Patches carregam `seq`; lacuna de `seq` força novo snapshot.
- **Versionamento:** `protocolVersion` semântico; o core JS recusa major diferente.
- **Tipos:** definidos uma vez em `shellkit-protocol` (Rust), com schema e tipos TypeScript gerados. Ferramenta de geração NÃO VERIFICADA (candidatas: ts-rs, specta, schemars com json-schema-to-typescript); escolher em S2 por evidência (determinismo, build offline).
- **Segredos:** a senha de login ou de desbloqueio é a única entrada sensível. `session.authenticate` recebe, usa e zera; o corpo dessa rota nunca é logado.

### 6.2 Critérios do spike S2

Medir os dois mecanismos de eventos (i) e (ii) e registrar a escolha em ADR-0006 com os números. O p99 é medido **do lado do JS**, da chamada `fetch` até a promise resolvida, portanto inclui o custo da pilha de rede do Servo (cache, parsing, roteamento), não só a lógica Rust. Critérios: RPC com p99 abaixo de 5 ms em 1000 chamadas; 60 eventos por segundo durante 30 s sem perda e sem crescimento de memória; erro de tipo na chamada TS detectado em compilação; requisição sem token recebe 403.

### 6.3 Gate de produto: latência (de ponta a ponta; alvos são decisão do humano, não fatos medidos)

Gate de produto, não da ponte isoladamente: a ponte é um dos contribuintes do caminho input→pixel. Mantido nesta seção por estabilidade das referências cruzadas com o ROADMAP. Medir em build release com cliente instrumentado (timestamps em eventos e commits):

- p95 de input → pixel apresentado ≤ 50 ms (3 frames a 60 Hz);
- p95 de commit do cliente → present ≤ 2 intervalos de frame (33,4 ms a 60 Hz) — emenda de 2026-12-11, **ADR-0017** (decisão humana; o valor de 1 intervalo permanece como referência de excelência, não como gate);
- registrar p50/p95/p99, taxa de eventos, coalescidos e perdidos, em `docs/evidence/`.

Não atingir = GO técnico com NO-GO de produto: parar, reportar os números, humano decide. Proibido maquiar: readback, `glFinish` escondido, reduzir resolução ou carga sem declarar no relatório.

### 6.4 Gate de produto: memória e fds

Regra vigente (emenda de 2026-12-05, **ADR-0011**, decisão humana; registro no §15 v0.5):

- RSS de `shellkitd` + processos do Servo medido em **RELEASE**, em ocioso (60 s) e sob carga (60 s), com **push primário (ADR-0006)** e **carga realista**, quando existir `shellkitd`;
- soak de 60 min do **harness de referência**: a janela de warm-up de ~30 min **pode subir**; após ela, RSS e contagem de fds devem ficar planos dentro da tolerância — **inclinação ≤ ~3 MB/h** e **sem subida sustentada além do platô + margem**;
- teto absoluto de RSS só existe depois de ADR com a primeira **medição real de produto**; até lá, o teto prático do harness de referência é o **platô medido + margem (~500 MB)**;
- **não exigir estabilidade literal desde t=0**. É proibido maquiar a medição (reduzir carga/resolução, readback ou `glFinish` escondido).

A redação anterior ("RSS e contagem de fds estáveis, sem tendência monotônica
de crescimento" desde t=0) foi substituída pelo ADR-0011; o gate de produto
continua em aberto até existir `shellkitd`.

## 7. API do framework (React)

**Princípio:** o dev só importa `@shellkit/react`. Um Provider global (Context API), hooks por domínio, componentes de superfície. Nenhum conhecimento de DBus, Wayland ou DRM.

### 7.1 Meta de legibilidade: um desktop completo, limpo

```tsx
import { Desktop, Output, Layer, WindowSurface, useWindows, useWorkspaces,
         useNetwork, useAudio, usePower, useSession } from '@shellkit/react';

export default function App() {
  return (
    <Desktop>
      <Output>
        <Wallpaper />
        <Workspace />
        <Layer z={10}><Panel /><Dock /></Layer>
        <Layer z={20}><NotificationCenter /></Layer>
        <SessionOverlay />
      </Output>
    </Desktop>
  );
}

function Workspace() {
  const { windows } = useWindows({ workspace: 'current' });
  return windows.map(w => (
    <WindowFrame key={w.id} window={w}>
      <WindowSurface id={w.id} />
    </WindowFrame>
  ));
}

function SessionOverlay() {
  const { state, unlock } = useSession();   // 'greeter' | 'active' | 'locked'
  if (state === 'locked') return <LockScreen onSubmit={unlock} />;
  return null;
}
```

O dev escreve `Panel`, `Dock`, `WindowFrame`, `LockScreen` etc. com HTML, CSS e estes hooks. O arrastar de janelas é política: pointer events no `WindowFrame` chamam `windows.setGeometry(id, rect)`.

### 7.2 Catálogo de hooks

Fonte única do catálogo público. A coluna "Fonte no Rust" indica o mecanismo; o gate de cobertura está em 7.4.

| Hook | Estado exposto | Ações | Fonte no Rust |
|---|---|---|---|
| `useApps()` | `all`, `byCategory`, `recent`, `search(q)`; cada app com nome, ícone, categorias, exec | `launch(app)`, `launchWith(app, files)` | Desktop entries XDG |
| `useWindows(filtro?)` | Lista com id, título, appId, workspace, saída, estado (min, max, fullscreen), urgência, pid, ícone | `focus`, `close`, `minimize`, `maximize`, `fullscreen`, `moveToWorkspace`, `moveToOutput`, `setGeometry`, `raise` | Compositor (Smithay) |
| `useWorkspaces()` | `list`, `active` | `create`, `remove`, `activate`, `rename` | Estado shellkit (workspace é conceito próprio) |
| `useOutputs()` | Monitores com modos, escala, posição, ativo | `setLayout('single', 'extend', 'mirror' ou custom)`, `setMode`, `setScale`, `setPosition`, `enable` | DRM via Smithay |
| `useBrightness()` | Valor 0 a 1 por saída ou backlight, `supported` | `set(value)` | sysfs backlight ou logind |
| `useNightLight()` | `enabled`, `temperature`, `schedule` | `set(...)` | Transformação de cor por saída (NÃO VERIFICADO, spike S5) |
| `useTheme()` | `scheme` (light ou dark), `followSystem` | `setScheme` | Estado shellkit; chama `WebView::notify_theme_change(Theme)` (verificado, `webview.rs:524`) e publica no portal de aparência (NÃO VERIFICADO) |
| `useNetwork()` | Wi-Fi (ligado, redes, ativa), Ethernet, VPN, conexões | `connect`, `disconnect`, `setWifiEnabled`, `scan` | NetworkManager |
| `useBluetooth()` | `powered`, `discovering`, dispositivos (tipo, pareado, conectado, bateria) | `power`, `scan`, `pair`, `connect`, `disconnect`, `forget` | BlueZ |
| `useAudio()` | Saídas, entradas, padrão, volume, mudo, streams | `setVolume`, `mute`, `setDefault` | PipeWire (NÃO VERIFICADO) |
| `usePower()` | Bateria (percentual, estado, tempo), AC, perfil | `setProfile` | UPower e power-profiles-daemon |
| `useNotifications()` | Lista, não perturbe | `dismiss`, `invoke(id, ação)`, `clear`, `setDnd` | Servidor `org.freedesktop.Notifications` próprio |
| `useTray()` | Itens do tray | ver seção 9 | StatusNotifierItem |
| `useSession()` | `state` (greeter, active, locked, idle), usuário, capacidades | `lock`, `unlock(senha)`, `logout`, `suspend`, `reboot`, `poweroff` | logind, PAM, compositor |
| `useIdle({ after, onIdle })` | `idle`, `inhibited` | `inhibit()` | `IdleNotifierState` e `IdleInhibitManagerState` (verificados) |
| `useInput()` | Layouts de teclado, repetição, velocidade do ponteiro, rolagem natural | `setLayout`, `setRepeat`, ... | Seat do Smithay (xkb) |
| `useShortcut(acorde, fn)` | nada | registra o acorde | O Rust mantém uma tabela acorde para `actionId` compilada no handler de teclado. Acorde desconhecido passa direto ao cliente. Ao disparar, o Rust só emite `shortcut.fired` de forma assíncrona e nunca espera o JS, então um shell travado não trava o compositor. Atalhos de emergência (trocar de VT, encerrar a sessão, reiniciar o shell) ficam fixos no Rust. A política (qual acorde faz o quê) fica na web. |
| `useClipboard()` | Conteúdo atual e tipos MIME | `copy`, `paste`, `clear` | Módulos `selection` do Smithay (NÃO VERIFICADO; arrastar e soltar entra na P3 com gate próprio) |

### 7.3 Convenções de API

- Todo hook retorna objeto estável e imutável com `status: 'loading' | 'ready' | 'unavailable'`. Hardware ausente (sem Bluetooth) devolve `supported: false`, nunca lança.
- Ações retornam Promise e rejeitam com erro tipado (`code`, `message`).
- Hooks com filtro (`useWindows({ workspace })`) só re-renderizam quando o recorte muda (seletor sobre a store externa).
- Funções fora de React existem para tudo (`shell.windows.close(id)`) para o dev poder chamar de qualquer lugar.
- `@shellkit/react/testing` expõe `<MockDesktop state={...}>`: permite desenvolver e testar a UI em um navegador comum, sem compositor. Isso é essencial para um dev júnior e para CI.
- A cobertura do catálogo é gate: toda funcionalidade da seção 1 é alcançável pelo catálogo da seção 7.2, conforme os critérios de 7.4.

### 7.4 O catálogo público de hooks é gate

O catálogo da seção 7.2 é a superfície pública contractada (fonte única; não existe segunda lista). Este gate exige:

- Toda funcionalidade da seção 1 é alcançável por API pública tipada de `@shellkit/react`, sem Rust no exemplo e sem imports internos. Exceções documentadas: arrastar e soltar tem gate próprio na P3; IME é entrada (S1); recuperação de falha do shell é comportamento do compositor, não hook.
- O `gnome-like` importa apenas `@shellkit/react` (verificado por lint de imports em CI).
- Todo hook do catálogo tem implementação em `MockDesktop` com teste; nenhum hook entra sem exemplo documentado.
- Ações de escrita (`connect`, `pair`, `set`, `launch`) exigem teste real em hardware/VM, não só mock.
- Divergência entre a 7.2 e qualquer outra lista é resolvida em favor da 7.2; corrigir por ADR.

## 8. Serviços de sistema no Rust (tudo NÃO VERIFICADO aqui; validar em S5)

| Domínio | Fonte | Crate candidato | Observações |
|---|---|---|---|
| Apps | Desktop entries e ícones XDG | `freedesktop-desktop-entry`, `freedesktop-icons` | Ícones servidos por `shell://icon/<nome>?size=` |
| Rede | NetworkManager (DBus) | `zbus` | Agente de segredos para senha de Wi-Fi |
| Bluetooth | BlueZ (DBus) | `zbus` | Agente de pareamento |
| Energia | UPower, power-profiles-daemon, logind | `zbus` | |
| Sessão | systemd-logind (Lock, Unlock, Suspend, Inhibit) | `zbus` | |
| Áudio | PipeWire ou WirePlumber | crate `pipewire` ou protocolo pulse | Escolher em S5 |
| Brilho | `/sys/class/backlight` e logind | | Permissões via logind |
| Notificações | Interface `org.freedesktop.Notifications` | `zbus` | O shellkit é dono do nome no barramento |
| Tray | StatusNotifierWatcher e DBusMenu | `zbus` | Seção 9 |
| Tema | Portal `org.freedesktop.appearance` | `zbus` | Backend próprio |
| Login | greetd (IPC) e PAM | `greetd_ipc`, `pam` | Seção 13 |
| Portais | xdg-desktop-portal (backend próprio: FileChooser, Settings, captura de tela) | `zbus` | Sem backend próprio, apps Flatpak não abrem diálogo de arquivo; captura usa `image_copy_capture` (NÃO VERIFICADO); entra na P3 |
| Monitores | DRM | `smithay-drm-extras` (existe em `referecias/smithay` com `drm_scanner` e `display_info`) | Verificado que o crate existe; API a registrar |

Pacotes apt candidatos no Debian 13 (NÃO VERIFICADO; `tools/doctor.sh` confirma com `apt-cache policy`): `libwayland-dev`, `libseat-dev`, `libinput-dev`, `libudev-dev`, `libgbm-dev`, `libdrm-dev`, `libegl-dev`, `libgles-dev`, `libxkbcommon-dev`, `libdbus-1-dev`, `libpam0g-dev`, `libpipewire-0.3-dev`, `pkg-config`, `clang`, `cmake`, mais as dependências de build do Servo (o S0 deve extraí-las da documentação e dos scripts de bootstrap em `referecias/servo`).

## 9. Tray: desenho recomendado

Recomendação: o shellkit implementa StatusNotifierWatcher e Host (SNI) com DBusMenu. É o padrão usado por Qt, GTK (via appindicator) e Electron, e não depende de X11. Apps que só têm XEmbed não aparecem; documentar como limitação (XWayland fica para uma fase posterior).

```ts
type TrayItem = {
  id: string; title: string;
  status: 'passive' | 'active' | 'attention';
  category: string;
  icon: string;            // URL shell://icon/...
  attentionIcon?: string;
  tooltip?: { title: string; body: string };
  hasMenu: boolean;
};

const { items, activate, secondaryActivate, scroll, menu } = useTray();
const tree = await menu.get(item.id);        // { id, label, enabled, checked, icon, children }[]
await menu.trigger(item.id, entryId);
```

Política na web: onde mostrar, overflow, agrupar, esconder itens passivos, e desenhar o menu em React (consistência visual; nunca popup nativo). Mecanismo no Rust: registrar o watcher, converter pixmaps de ícone em PNG servidos por `shell://icon`, traduzir DBusMenu para a árvore acima. `activate(item, x, y)` recebe coordenadas globais fornecidas pela web.

## 10. Ordem de execução

A ordem completa, os marcos, as decisões pendentes e os riscos estão em `docs/ROADMAP.md`. Resumo: `M0` (`S0` em paralelo com `S4a`, mais ADR-0001, 0002, 0004 e 0005) → `M1` (`S1`, `S2`) → `M2` (`S3`) → `M3` (`S4b` ou a alternativa decidida no ADR-0001, `S6`) → `M4` a `M8`. Nenhuma fase `P*` começa antes de `S3` e `S4a` terem veredito. Uma sessão do agente cobre no máximo um spike, dentro do orçamento da R10.

## 11. Spikes (cada um com relatório e veredito)

| Spike | Pergunta | Método | GO se | Se NO-GO |
|---|---|---|---|---|
| S0 | Ambiente reproduzível? | Registrar os SHAs de `referecias/servo` e `referecias/smithay` em `docs/PINS.md`; configurar o codegraph e registrar em `docs/TOOLS.md` os comandos que funcionam; `rustup` com o toolchain do Servo; compilar o Servo, `smallvil` e `anvil`; extrair as dependências de apt do bootstrap do Servo; criar `tools/doctor.sh`, `tools/api-check.sh` (chave por símbolo, seção 3.2) e `tools/evidence/no-readback.sh`; **propor a estratégia de CI do compositor** (candidatas, todas NÃO VERIFICADAS: winit aninhado dentro de um compositor Wayland headless com GL por software; VM com GPU virtual) e registrar em ADR-0005. | Ambos compilam; `smallvil` abre em modo aninhado; `tools/doctor.sh` verde; codegraph responde nas duas árvores; ADR-0005 proposto. | Registrar o bloqueio exato; sem S0 nada avança. |
| S4a | A rota A da seção 5 é viável sem fork profundo? | Leitura de fonte (R9), sem compilar, conforme a seção 5.1. Roda em paralelo com o S0. | Veredito por rota com `arquivo:linha`, tamanho estimado do patch e plano de patch local (ADR-0010: sem submissão upstream). | Informa o ADR-0001; não bloqueia o S0. |
| S1 | React roda no Servo e o que falta? | Bundle único (Vite) num `WebView` com `SoftwareRenderingContext`; `take_screenshot` só como verificação de desenvolvimento. Matriz de suporte para grid, flex, custom properties, transform, opacity, border-radius, backdrop-filter, animações, fontes, `ResizeObserver`. **Também:** (a) integração do loop com o calloop (acordar via `wake`, chamar `spin_event_loop`); (b) entrada de texto com IME (`InputEvent::Ime`) num campo de busca; (c) reinício do `WebView` após `notify_crashed` com o estado reidratado pelo handshake. | Renderiza; `notify_input_event` e IME funcionam; o loop integra; o reinício recupera a UI; matriz publicada (OK, PARCIAL, FALHA) com medições. | Lacunas viram restrições de design; só bloqueia se o layout básico ou o loop falharem. |
| S2 | A ponte aguenta? | Seção 6, medindo os dois mecanismos de eventos. | Critérios da seção 6.2. | Se nenhum passar, propor contribuição mínima ao Servo (ADR). |
| S3 | Zero-copy possível, e qual topologia de `WebView`? | `RenderingContext` customizado sobre `EGLContext::new_shared`; WebRender desenha em textura; Smithay a desenha em modo aninhado (winit). `RefreshDriver` ligado ao frame clock da saída (seção 4.6). Responder com leitura de fonte: como obter `gleam::gl::Gl` e `glow::Context` do EGL; versão mínima de GL ou GLES exigida pelo WebRender; sincronização entre contextos (há `egl/fence.rs` e `renderer/sync` no Smithay, a registrar). Medir um `WebView` por saída contra um único `WebView`, com 2 saídas de resoluções diferentes. | Página React visível via textura compartilhada; `no-readback.sh` passa; jitter contra vblank e frames perdidos medidos; ADR-0003 proposto com dados. | Avaliar exportação dmabuf a partir de surfman (obter e ler a fonte do surfman 0.14.0). Se nenhuma rota for zero-copy: PARAR e pedir decisão humana. |
| S4b | Janela cliente dentro da cena sem hole-punch? | Seção 5, só após S4a e ADR-0001. Cliente real (por exemplo `weston-terminal` ou `foot`, a confirmar disponibilidade), nunca simulado. | Janela cliente aparece na cena com `border-radius`, `opacity`, `transform` e `z-index` corretos, a 60 fps no hardware de teste; e as invariantes de 5.3 medidas (input ≤ 1 px sob transform, release após último uso, ordem de época, callbacks após present). | Critério de parada da seção 5.1. |
| S5 | Serviços de sistema legíveis? | Seção 8, somente leitura: snapshot JSON de cada serviço na máquina real; ausência tratada. | JSON válido com dados reais por serviço. | Serviço ausente vira `supported: false`; só bloqueia se zbus não funcionar. |
| S6 | Entrada e foco corretos? | Rotear teclado e mouse entre o `WebView` e um cliente; hit-test pela geometria lógica; cursor via `notify_cursor_changed`; atalhos globais por tabela. | Digitar e clicar no cliente e na UI funciona; latência medida; mapeamento de input sob `rotate`/`scale` com erro ≤ 1 px nos cantos e centro (5.3). | Ajustar o protocolo; ADR. |
| S7 | Lock e idle seguros? | `IdleNotifierState` mais tela de lock em web; com a sessão travada nenhum evento chega a clientes e nenhum buffer de cliente é composto nem capturável (`image_copy_capture` deve ser negado). | Testes automatizados de isolamento passam. | Bloqueia lançamento (segurança). |
| S8 | Acessibilidade é viável? | Ligar o `AccessKit` do Servo (`set_accessibility_active`, `forward_accessibility_action`) a uma ponte AT-SPI e testar se um leitor de tela enxerga um painel simples. NÃO VERIFICADO que exista caminho pronto. | Leitor de tela lê o painel, ou o escopo fica decidido em ADR-0007. | Registrar a limitação no spec e em `docs/OPEN-QUESTIONS.md`. |

## 12. Fases após os spikes

Detalhe, critérios de saída e dependências em `docs/ROADMAP.md`.

- **P1 Esqueleto andante:** uma saída aninhada, um `WebView`, um cliente xdg em `WindowSurface`, hooks `useWindows` e `useApps`, UI de emergência embutida e reinício do shell.
- **P2 Sessão real:** DRM, udev, libinput e libseat; multi-saída; `useOutputs` (single, extend, mirror).
- **P3 Serviços e integração:** rede, Bluetooth, áudio, energia, brilho, notificações, tray, tema, night light, clipboard, arrastar e soltar, portais.
- **P4 API estável:** congelar `shellkit-protocol` v1, `@shellkit/core` e `@shellkit/react`, `MockDesktop`, documentação para devs.
- **P5 Login, lock e idle:** modo `greeter` sob greetd (recomendação preliminar, ADR-0008 após S5 e S7), autenticação via PAM, lock dentro da sessão.
- **P6 Exemplos:** `minimal`, `gnome-like`, `xfce-like` cumprindo a lista da seção 1.
- **P7 Adaptadores Vue e Svelte** (sem prioridade) e XWayland.

## 13. Login, lock e idle: decisões preliminares

O modo `greeter` roda o próprio compositor sob greetd (IPC via `greetd_ipc`, NÃO VERIFICADO) e autentica via PAM. O lock acontece dentro da sessão: a tela de lock é UI web e o Rust garante o isolamento (sem eventos para clientes, sem composição ou captura de buffers de clientes). Idle usa `IdleNotifierState` e respeita inibidores (`IdleInhibitManagerState`). Toda decisão final vira ADR depois dos spikes S5 e S7.

## 14. Documentação do repositório (o que o agente cria no S0 e mantém)

Arquivos obrigatórios: `AGENTS.md` (as regras R1 a R10 e a ordem de leitura), `docs/SPEC.md` (este documento), `docs/ROADMAP.md`, `docs/STATE.md`, `docs/API-LEDGER.md`, `docs/PINS.md`, `docs/TOOLS.md` (comandos validados do codegraph e das ferramentas de apoio), `docs/OPEN-QUESTIONS.md`, `docs/adr/`, `docs/spikes/Sn/REPORT.md`, `docs/evidence/` (logs brutos), `tools/`, `third_party/` e `patches/` (só quando houver patch, ver seção 3.1).

Commits: `tipo(escopo): resumo`, um assunto por commit, sempre citando o spike ou tarefa (`spike(S2): ...`). CI mínimo: `cargo fmt --check`, `cargo clippy`, `cargo test`, `tools/api-check.sh --verify-ledger`, `tools/evidence/no-readback.sh`, e testes JS do core.

### Template de `docs/STATE.md`

```md
# STATE
Atualizado: <data UTC> · Sessão: <n> · Modelo: <nome e versão>
## Tarefa atual
<id e título> · Status: NÃO INICIADA / EM ANDAMENTO / BLOQUEADA / CONCLUÍDA
## Feito (com evidência)
- <item> · commit <sha> · evidência: <caminho em docs/evidence/>
## Falhando ou pendente
- <item> · comando para reproduzir: <comando>
## Próxima ação exata
<um comando ou edição concreta que a próxima sessão executa primeiro>
## Decisões tomadas
- <ADR NNNN ou nenhuma>
## Riscos novos
- <item ou nenhum>
```

### Template de relatório de spike

```md
# Spike Sn: <título>
Veredito: GO / NO-GO / PARCIAL / NÃO EXECUTADO
Pergunta · Fontes consultadas (ferramenta, consulta, arquivo:linha) · Método · Comandos executados · Saída bruta · Medições · O que mudaria o veredito · Impacto no spec
```

### Template de entrada do `docs/API-LEDGER.md`

`| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha (informativa) | consulta (ferramenta e comando) | verificado em (data) |`

### Template de `docs/TOOLS.md`

```md
# TOOLS
## codegraph
Como é exposto neste ambiente: <CLI ou ferramenta de agente>
Comandos validados (cada um executado de verdade, com exemplo de saída):
- <comando> · para que serve · exemplo de uso em referecias/<projeto>
Limitações observadas: <o que o codegraph não responde bem e qual ferramenta de apoio usar>
## Ferramentas de apoio
- <rg, git, cargo metadata, rust-analyzer, cargo doc...> · comandos validados
```

## 15. Registro de revisões

**v0.5 (2026-12-05), emenda da 6.4 por decisão humana (ADR-0011).**

- **6.4 reescrita:** não exigir estabilidade literal desde t=0. Warm-up de ~30 min pode subir; pós-warm-up, inclinação ≤ ~3 MB/h e sem subida sustentada além do platô + margem; teto prático do harness de referência = platô medido + margem (~500 MB); gate de produto re-medido em RELEASE, com push primário (ADR-0006) e carga realista, quando existir `shellkitd`.
- **Decisões correlatas:** ADR-0003 ACEITO (T2, único `WebView`; limitação do proxy e revalidação no M4 com DRM multi-saída real) e ADR-0011 ACEITO; OQ-6 RESOLVIDA; gate G2 fechado no ROADMAP.
- **Nada VERIFICADO alterado:** medições do S3, ledgers e fatos das seções 3–5 permanecem como na v0.4.

**v0.4 (2026-12-05), correção editorial e de gates (sem alterar fatos VERIFICADOS).**

- **Restrição 2:** o texto do portão de decisão saiu da célula da tabela (que estava quebrada) e virou a subseção 2.2; a célula volta a ser uma linha válida e remete a 2.2.
- **Hierarquia:** 6.3, 6.4 e 7.4 corrigidos de `##` para `###` (subseções). Escopo de 6.3/6.4 clarificado como gates de produto de ponta a ponta (a ponte é um contribuinte), mantidos na seção 6 por estabilidade das referências cruzadas com o ROADMAP.
- **7.4 de-duplicada:** deixa de repetir um catálogo mínimo (que criava tabela malformada e contradições de fonte com a 7.2, ex.: workspaces/clipboard/night light) e passa a ser um gate sobre a 7.2, com fonte única do catálogo. 7.3 ganha bullet de cross-link para 7.4.
- **Nova 5.3 (invariantes de mecanismo):** input sob transform (≤ 1 px), ciclo de release de buffer, ordem de época e pacing de frame callbacks; ligada como critério de saída do S4b e do S6.
- **Nada VERIFICADO alterado:** ledgers 3.4/3.5, fatos da seção 5 e licenças permanecem como na v0.3.

**v0.3 (2026-12-05), revisão externa verificada contra o código-fonte.**

- **Aceito:** S4a separado e antecipado; geometria lógica autoritativa no Rust (5.2); frame clock explícito (4.6); topologia de `WebView` sem padrão provisório (4.4); token de capacidade (4.5); atalhos por tabela (7.2); orçamento por spike (R10); chave do ledger por símbolo (3.2); local dos patches (3.1); non-goals (1.1); lista de funcionalidades como gate e linhas como métrica (1); estratégia de CI (S0); IME, recuperação de falha, portais, clipboard e acessibilidade (S1, S8, P3); licença (3.1).
- **Corrigido por evidência:** a revisão presumia que `Servo::spin_event_loop` poderia bloquear; a fonte mostra que não (`servo.rs:330`, drenagem com `try_recv`), e o padrão do servoshell é loop hospedeiro como mestre. A revisão afirmava a falta de dono do frame clock; a lacuna era real no spec, e a fonte já oferece o gancho (`RefreshDriver`). A revisão chamava a acessibilidade do Servo de imatura sem prova; a fonte mostra integração com AccessKit, e a maturidade segue NÃO VERIFICADA (S8).
- **Ajustado:** o argumento de que o transform do React congela o cliente vale para a alternativa da seção 2.1, não para a rota A (5, nota sobre animação). A alternativa de camadas é uma decisão do humano (ADR-0001), não do agente. A inversão do padrão da ponte (streaming primeiro) virou medição obrigatória no S2 antes de escolher (6.1 e 6.2).
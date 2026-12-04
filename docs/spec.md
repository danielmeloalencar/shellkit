# Spec Mestre: compositor Wayland web-native (Servo + Smithay + React)

Versão 0.1 · 2026-12-04 · nome de trabalho: `shellkit` (renomear é trivial, não bloqueia nada) · prosa em pt-BR, identificadores em inglês.

Este documento é escrito para um agente LLM executar sem supervisão constante e para ser retomado em uma conversa nova. Tudo o que está marcado como VERIFICADO foi lido nos dumps de código-fonte fornecidos (com arquivo:linha). Tudo o que está marcado NÃO VERIFICADO é hipótese e só pode virar código depois de passar pela regra R1.

## 0. Como o agente deve usar este documento

Você não tem memória entre conversas. O repositório tem. Ao iniciar qualquer sessão, leia nesta ordem: (1) `docs/STATE.md` (onde paramos e qual é a próxima tarefa), (2) `AGENTS.md`, (3) as seções deste spec que o STATE citar, (4) `docs/API-LEDGER.md` antes de escrever qualquer chamada de API.

### Regras de operação (inegociáveis)

- **R1. Nunca chutar API.** Nome, assinatura, campo ou feature flag só entra no código se estiver no `docs/API-LEDGER.md` com `arquivo:linha` na fonte pinada. Se não estiver, busque com `tools/api-check.sh <projeto> <símbolo>`, registre no ledger e só então use. Se não achar, escreva `NÃO ENCONTRADO` e pare o raciocínio que depende disso.
- **R2. Todo spike termina em GO, NO-GO ou PARCIAL** com evidência bruta (comandos e saídas coladas, hashes, SHAs). Narrativa sem saída bruta não conta.
- **R3. Proibido demo falso.** Screenshot de mock, frame pré-gravado, texto do tipo funcionaria assim, janela desenhada à mão fingindo ser cliente. Se não rodou, o status é `NÃO EXECUTADO`.
- **R4. Uma tarefa por vez.** Ao terminar: atualizar `docs/STATE.md`, commitar pequeno, parar ou seguir para a próxima do STATE.
- **R5. Discordou do spec? Escreva um ADR** em `docs/adr/NNNN-titulo.md` (contexto, decisão, alternativas, consequências) antes de agir. Não altere o spec silenciosamente.
- **R6. Dúvida de produto** vai para `docs/OPEN-QUESTIONS.md`; siga com a opção reversível mais barata.
- **R7. Sem teste ou sem comando de verificação documentado, não está feito.**
- **R8. Não existe nada além do que está no repositório.** Se algo só existe na sua cabeça, escreva em arquivo antes de encerrar a sessão.

### Checklist de início e fim de sessão

Início: ler STATE, rodar `tools/doctor.sh` (versões de rustc, cargo, python, pacotes apt, SHAs pinados), confirmar que a árvore está limpa. Fim: atualizar STATE com formato fixo (tarefa, status, evidência, próxima ação exata, riscos novos), commitar.

## 1. Objetivo e critério de sucesso

Um framework para criar desktops Linux completos (nível GNOME/XFCE) escrevendo apenas UI/UX em componentes web. O dev nunca toca em Wayland, DBus, DRM, buffers ou áudio. O framework entrega estado e ações por hooks e funções.

- **Rust (mecanismo):** compositor Wayland (Smithay), motor web (Servo), serviços de sistema, aplicação de layout de monitores, entrada, bloqueio de sessão.
- **Web (política):** aparência, posicionamento e animação de janelas, workspaces, atalhos, quais painéis existem, regras de foco, tema, o que mostrar no tray.
- **Núcleo JS agnóstico:** `@shellkit/core` é uma store externa (subscribe e getSnapshot) mais cliente de RPC. `@shellkit/react` é um adaptador fino com Context API e `useSyncExternalStore`. Vue e Svelte (sem prioridade) serão adaptadores igualmente finos sobre o mesmo core.

**Critério de sucesso final, mensurável:** `examples/gnome-like` implementa painel, dock, launcher, quick settings, central de notificações, tray, tela de lock, tela de login e idle em até cerca de 600 linhas de código de aplicação, importando apenas `@shellkit/react`, rodando em sessão real (DRM/libseat) e em modo aninhado (winit) para desenvolvimento.

## 2. Restrições inegociáveis e os gates que as verificam

| # | Restrição | Gate (como provar) |
| --- | --- | --- |
| 1 | Sem hole-punch | Clientes Wayland são texturas dentro do display list do WebRender (ver seção 5). Teste S4: border-radius, opacity, transform e z-index misturando elemento web e janela cliente renderizam corretos. Revisão: proibido o Rust compor clientes fora da cena web. |
| 2 | Sem fork profundo de motor como plano A | Preferir mudanças somente em `components/servo`, `components/paint` e `components/shared/*` (API de embedding). Mudança em `components/script`, `style` ou `layout` exige ADR e é limitada a um elemento ou atributo mínimo. Todo patch deve ser upstreamável (PR pequeno, sem hacks locais). Orçamento orientativo: até 400 linhas de Rust no patch set; passar disso exige ADR. |
| 3 | Sem readback no caminho de apresentação | `tools/evidence/no-readback.sh`: (a) grep proibindo `read_to_image`, `read_framebuffer_to_image`, `glReadPixels`, `ExportMem`, `take_screenshot` fora de `#[cfg(feature = "dev-screenshot")]` e de testes; (b) trace em runtime de 10 s mostrando zero chamadas de leitura de pixels. |
| 4 | Evidência antes de compromisso | Template de relatório de spike (seção 10). Spike sem relatório não existe. |
| 5 | Confirmar nomes de API na fonte pinada | `docs/API-LEDGER.md` + `tools/api-check.sh --verify-ledger` rodando em CI e checando que cada arquivo:linha ainda contém o símbolo. |
| 6 | Mecanismo no Rust, política na web | Revisão: o Rust não decide onde uma janela fica, quem recebe foco por política, nem atalhos. O JS não toca fds, buffers, nem protocolo Wayland. Não é compositor em JavaScript. |

## 3. Fontes pinadas e fatos VERIFICADOS

### 3.1 Fontes

| Projeto | Arquivo | Branch | Gerado em (UTC) | sha256 |
| --- | --- | --- | --- | --- |
| servo/servo | `servo-servo-2026-12-04T04-46-54.md` (27,4 MB) | main | 2026-12-04T04:28:37Z | `3835e6a9802c71a1ad10c493c0ee49d826312edb6d6d542f326efffa72eeafa1` |
| smithay/smithay | `smithay-smithay-2026-12-04T04-48-56.md` (4,5 MB) | master | 2026-12-04T04:47:23Z | `00fa5a0853a598d618c97db65e477e24845f337a6095042dcf87247149facf7f` |

Limites do que os dumps provam: os dumps não trazem SHA de commit. O cabeçalho do Servo diz 51780 arquivos e o extrator achou 2564 seções; o do Smithay diz 347 e achou 329. Logo, os dumps são parciais e ausência num dump significa apenas NÃO ENCONTRADO NO DUMP, não ausência no projeto. **Tarefa S0:** clonar os dois repositórios, fazer checkout do commit mais próximo (anterior) aos horários acima, registrar os SHAs em `docs/PINS.md` e, a partir daí, a fonte pinada passa a ser o checkout. Até lá o dump é a fonte. Extrator: `tools/split_dump.py` (apêndice A); separador usado: linha de 80 sinais de igual, linha `// File: <caminho>`, outra linha de 80 sinais de igual.

### 3.2 Toolchain

- Servo: `rust-toolchain.toml` fixa `channel = "1.99.1"` com componentes clippy, llvm-tools, rustc-dev, rustfmt, rust-src.
- Smithay: `version = "0.7.0"`, `edition = "2024"`, `rust-version = "1.88"`.
- Ambiente informado pelo humano: Debian 13 (trixie), rustc 1.100.1, Python 3.13.5. NÃO VERIFICADO aqui. O workspace do `shellkit` depende dos dois, então deve compilar com o toolchain exigido pelo Servo (1.99.1) ou superior compatível. S0 decide se o `rust-toolchain.toml` do shellkit fixa 1.99.1 ou aceita o 1.100.1 instalado, com evidência de build.

### 3.3 API-LEDGER inicial: Servo (linhas relativas aos arquivos do dump de 2026-12-04)

| Símbolo | Local | Notas |
| --- | --- | --- |
| `trait RenderingContext` | `components/shared/paint/rendering_context.rs:34` | Sem corpo padrão (obrigatórios): `read_to_image`, `size`, `resize`, `present`, `make_current`, `gleam_gl_api() -> Rc<dyn gleam::gl::Gl>`, `glow_gl_api() -> Arc<glow::Context>`. Com padrão: `prepare_for_rendering`, `size2d`, `create_texture`/`destroy_texture` (padrão `None`), `connection`, `refresh_driver`, `adapter`. Importável como `paint_api::rendering_context::RenderingContext` e reexportado por `servo`. |
| `SoftwareRenderingContext` / `WindowRenderingContext` / `OffscreenRenderingContext` | mesmo arquivo `:296` / `:437` / `:764` | Implementações prontas; usam surfman. |
| `ServoBuilder` | `components/servo/servo.rs:1557` | `.opts` `:1580`, `.preferences` `:1585`, `.event_loop_waker(Box<dyn EventLoopWaker>)` `:1590`, `.protocol_registry(ProtocolRegistry)` `:1595`, `.build() -> Servo` `:1576`. |
| `Servo::spin_event_loop(&self)` | `servo.rs:1176` | Deve ser chamado na thread onde o Servo vive, depois de `wake`. |
| `trait EventLoopWaker: 'static + Send + Sync` | `components/shared/embedder/lib.rs:241` | `fn clone_box(&self) -> Box<dyn EventLoopWaker>` e `fn wake(&self)`; `wake` pode ser chamado de outra thread. |
| `WebViewBuilder` | `components/servo/webview.rs:1132` | `new(&Servo, Rc<dyn RenderingContext>)` `:1151`, `.delegate(Rc<dyn WebViewDelegate>)` `:1179`, `.url(Url)` `:1185`, `.hidpi_scale_factor` `:1191`, `.user_content_manager(Rc<UserContentManager>)` `:1202`, `.build()` `:1233`. |
| `WebView` | `webview.rs:87` | `paint` `:739`, `resize(PhysicalSize<u32>)` `:473`, `load(Url)` `:537`, `notify_input_event(InputEvent) -> InputEventId` `:634`, `notify_scroll_event` `:622`, `notify_theme_change(Theme)` `:524`, `set_focused` `:437`, `show`/`hide` `:508`/`:516`, `evaluate_javascript(script, FnOnce(Result<JSValue, JavaScriptEvaluationError>))` `:750`, `take_screenshot` `:779`. |
| `UserContentManager` | `components/servo/user_content_manager.rs:17` | `new(&Servo)` `:23`, `add_script(Rc<UserScript>)` `:34`, `add_stylesheet` `:52`. `UserScript::new(String, Option<PathBuf>)` em `components/shared/embedder/user_contents.rs:103`. |
| `trait WebViewDelegate` (callbacks) | `components/servo/webview_delegate.rs` | `notify_new_frame_ready` `:962`, `notify_cursor_changed` `:957`, `request_navigation` `:998`, `load_web_resource` `:1080`, `show_notification` `:1083`, `show_console_message(WebView, ConsoleLogLevel, String)` `:1087`, `notify_crashed` `:985`. |
| `trait ProtocolHandler: Send + Sync` | `components/net/protocols/mod.rs:38` | `privileged_paths`, `load(&'a self, &'a mut Request, &mut DoneChannel, &FetchContext) -> FutureResponse<'a>`, `is_fetchable` (padrão false), `is_secure` (padrão false). |
| `ProtocolRegistry::register` | `components/net/protocols/mod.rs:104` | `register(&mut self, scheme: &str, handler: impl ProtocolHandler + 'static) -> Result<(), ProtocolRegisterError>`; esquemas proibidos: `http`, `https`, `chrome`, `about` (`:36`). Reexportado como `servo::protocol_handler::{ProtocolHandler, ProtocolRegistry}` (`servo/lib.rs:145`). Exemplo real: `ports/servoshell/desktop/protocols/resource.rs`. |
| `navigator.servo` (`ServoInternals`) | `components/script_bindings/webidls/ServoInternals.webidl` | Somente memória e preferências, exposto por `ServoInternals::is_servo_internal`. NÃO é um canal genérico JS para Rust. |
| `trait WebRenderExternalImageApi` | `components/shared/paint/lib.rs:553` | `lock(&mut self, id: u64) -> (ExternalImageSource<'_>, UntypedSize2D<i32>)` e `unlock(&mut self, id: u64)`. |
| `enum WebRenderImageHandlerType` | `components/shared/paint/lib.rs:560` | Conjunto fechado: `WebGl`, `Media`, `WebGpu`. Não há handler de embedder genérico. `ExternalImageSource::NativeTexture(u32)` é usado em `:658`. |
| Features padrão do crate `servo` | `components/servo/Cargo.toml:21` | `aws-lc-rs`, `bundled`, `clipboard`, `default_tooling`, `js_jit`, `multiprocess`, `harfrust`. |
| `surfman = "0.14.0"` | `Cargo.toml:253` (workspace do Servo) | A fonte do surfman NÃO está no dump. Tudo sobre surfman é NÃO VERIFICADO. |

### 3.4 API-LEDGER inicial: Smithay

| Símbolo | Local | Notas |
| --- | --- | --- |
| `EGLContext::new_shared(&EGLDisplay, &EGLContext) -> Result<EGLContext, Error>` | `src/backend/egl/context.rs:168` | Variantes `new_shared_with_config` `:185`; `unsafe from_raw` `:107`; `get_context_handle` `:494`; `unsafe make_current` `:373`; `dmabuf_render_formats` `:474`; `dmabuf_texture_formats` `:479`. |
| `unsafe GlesRenderer::new(EGLContext)` | `src/backend/renderer/gles/mod.rs:575` | `with_capabilities` `:598`; `egl_context()` `:1967`. |
| `ImportDma` | `src/backend/renderer/mod.rs:643` | `import_dmabuf(&mut self, &Dmabuf, Option<&[Rectangle<i32, BufferCoord>]>) -> Result<Self::TextureId, Self::Error>` `:665`. `impl ImportDma for GlesRenderer` em `gles/mod.rs:1277`. |
| `Bind<Target>` | `renderer/mod.rs:216` | `bind(&mut self, &'a mut Target) -> Result<Self::Framebuffer<'a>, Self::Error>` `:224`. Para `GlesRenderer`: `Bind<EGLSurface>` `gles/mod.rs:1556`, `Bind<Dmabuf>` `:1562`, `Bind<GlesTexture>` `:1657`, `Bind<GlesRenderbuffer>` `:1663`; `Offscreen<GlesTexture>` `:1705`. |
| `unsafe GlesTexture::from_raw(&GlesRenderer, Option<GLenum>, bool opaque, GLuint, Size<i32, BufferCoord>)` | `renderer/gles/texture.rs:23` | A textura deve ser não externa e não y-invertida; o renderer assume a posse. `tex_id()` `:46`. |
| `ExportMem for GlesRenderer` | `gles/mod.rs:1387` | É readback. Proibido no caminho de apresentação (restrição 3). |
| `Dmabuf`, `DmabufBuilder` | `src/backend/allocator/dmabuf.rs:82`, `:134` | `add_plane` `:143`, `build` `:169`. |
| `ForeignToplevelListState` | `src/wayland/foreign_toplevel_list/mod.rs:283` | `new(&DisplayHandle)` `:292`, `new_toplevel` `:331`. |
| `IdleNotifierState<D>` | `src/wayland/idle_notify/mod.rs:108` | `new(&DisplayHandle, LoopHandle<'static, D>)` `:117`, `notify_activity(&Seat<D>)` `:233`. |
| `SessionLockManagerState` | `src/wayland/session_lock/mod.rs:81` | `new<D, F>(&DisplayHandle, filter)` `:87`. |
| `IdleInhibitManagerState` / `WlrLayerShellState` / `XdgActivationState` | `idle_inhibit/mod.rs:40` / `shell/wlr_layer/mod.rs:190` / `xdg_activation/mod.rs:162` | Todos com `new<D>(&DisplayHandle)`. |
| Dependências | `Cargo.toml` | `calloop 0.14.5`, `wayland-server 0.31.13`, `winit =0.31.0-beta.4`, `drm 0.14.0`, `gbm 0.18.0`, `libseat 0.2.3`. Features padrão incluem `backend_drm`, `backend_gbm`, `backend_libinput`, `backend_udev`, `backend_session_libseat`, `backend_winit`, `renderer_gl`, `xwayland`, `wayland_frontend`, `backend_vulkan`, `backend_libei`. |

Também presentes em `src/wayland/` (nomes de módulo, sem assinatura registrada ainda): `shell/xdg` (inclui `decoration`), `shell/kde`, `fractional_scale`, `viewporter`, `cursor_shape`, `presentation`, `text_input`, `input_method`, `virtual_keyboard`, `pointer_constraints`, `relative_pointer`, `security_context`, `drm_syncobj`, `selection` (`data_device`, `primary_selection`, `wlr_data_control`, `ext_data_control`), `image_copy_capture`, `tablet_manager`, `xwayland_shell`, `xdg_foreign`, `dmabuf`, `output`. Antes de usar qualquer um, registre assinatura no ledger (R1).

Não encontrados no dump (por nome de módulo): ext-workspace, wlr-output-management, gamma-control, wlr-foreign-toplevel-management, wlr-screencopy. Consequência de projeto: workspaces e lista de janelas são estado do próprio shellkit, porque o compositor é dono das janelas. Esses protocolos só importariam para interoperar com barras de terceiros, o que fica fora do escopo inicial.

## 4. Arquitetura

### 4.1 Processo e threads

Um binário `shellkitd`. A thread principal roda o loop calloop do Smithay e o Servo (os tipos do Servo usam `Rc`, então não são `Send`: tudo do embedding vive na thread principal). `EventLoopWaker::wake` pode vir de outra thread e deve acordar o calloop (provável uso de um canal ping do calloop; NÃO VERIFICADO, confirmar na fonte do calloop 0.14.5 em S0). Serviços de sistema (DBus etc.) rodam em threads ou tarefas próprias e conversam com a principal por canais; nunca bloqueiam o loop.

### 4.2 Workspace Cargo e pacotes JS

| Caminho | Papel |
| --- | --- |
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
| `tools/` | `doctor.sh`, `api-check.sh`, `split_dump.py`, `evidence/*`, `aptitude/*`. |

### 4.3 Fluxo de dados

O Rust é dono do estado (single source of truth). A web recebe um snapshot ao conectar e depois patches. Ações da web viram comandos tipados (RPC). A web nunca mantém uma cópia autoritativa de nada que o sistema possui (volume, rede, janelas).

### 4.4 Caminho de renderização alvo (hipótese a validar em S3 e S4)

1. Smithay cria o `EGLDisplay` e o contexto principal do `GlesRenderer`.
2. Um segundo contexto é criado com `EGLContext::new_shared` (compartilha texturas com o principal) e serve ao WebRender do Servo por meio de um `RenderingContext` customizado do shellkit cujo `gleam_gl_api` e `glow_gl_api` são construídos a partir das funções GL desse contexto. Como construir esses objetos a partir do EGL é NÃO VERIFICADO (depende de `gleam` e `glow`, fora dos dumps).
3. O WebRender desenha a página inteira em um framebuffer cujo anexo de cor é uma textura GL.
4. Cada janela cliente Wayland chega como `wl_buffer` dmabuf, entra por `ImportDma::import_dmabuf` e vira `GlesTexture`. Essa textura é entregue ao WebRender como imagem externa dentro da cena (seção 5).
5. A textura final da página é desenhada pelo Smithay como um único quad cobrindo a saída e levada ao scanout. Isso não é hole-punch: o quad é a cena inteira, não uma moldura com buraco.
6. Em nenhum ponto há leitura de pixels para a CPU.

Decisão pendente (ADR após S3): um `WebView` por saída versus um único `WebView` multi-saída. Padrão provisório: um por saída, todos ligados ao mesmo store do Rust.

### 4.5 Segurança básica da ponte

A web do shell é privilegiada. O `WebView` do shell só carrega o esquema próprio (`shell://`), `request_navigation` nega qualquer outro destino, e o protocol handler só atende requisições cujo referrer seja o próprio shell. Conteúdo web de terceiros, se um dia existir, roda em `WebView` separado, sem ponte.

## 5. O problema central: janelas de clientes dentro da cena web, sem hole-punch

**Fato VERIFICADO:** o conjunto de handlers de imagem externa do WebRender no Servo é fechado (`WebGl`, `Media`, `WebGpu`, em `components/shared/paint/lib.rs:560`) e nenhum método do ledger da seção 3.3 permite ao embedder registrar texturas próprias na cena. `navigator.servo` também não ajuda. Ou seja: na fonte lida não existe caminho pronto para uma textura do compositor aparecer dentro do documento web. Este é o maior risco técnico do projeto e é tratado como spike S4, com critério de parada explícito.

**Contrato desejado na web:** `<WindowSurface id={w.id} />` participa do layout CSS normal, do stacking context e aceita `border-radius`, `opacity`, `transform` e filtros, mostrando o conteúdo do cliente Wayland.

### 5.1 Rotas candidatas (ordem de preferência)

| Rota | Ideia | O que provar | Risco |
| --- | --- | --- | --- |
| A. Extensão pequena e upstreamável do embedding | Novo tipo `Embedder` no conjunto de handlers e uma API em `ServoBuilder` ou `WebView` para o embedder fornecer um `WebRenderExternalImageApi`; um elemento ou atributo mínimo referencia o id da imagem externa. | (1) como o display list de um canvas chega a um `ExternalImageId`; (2) a menor mudança em script/layout que gera o mesmo item; (3) aceitação upstream plausível: abrir issue ou discussão no Servo antes de codar. | Médio-alto. Toca `script`, exige ADR. |
| B. Reuso do caminho WebGL | `<canvas>` WebGL cujo swap chain recebe a textura do cliente. | Se é possível sem tocar `script`. Depende de internals do surfman, fora do dump (NÃO VERIFICADO). | Alto. Provável NO-GO, mas barato de verificar. |
| C. Reuso do caminho Media | Vídeo acelerado por GL (`Servo::initialize_gl_accelerated_media`, `servo.rs:1167`). | Semântica de vídeo, pacing de frames, latência de entrada. | Alto. |
| PROIBIDA | O Rust compõe clientes por baixo ou por cima de uma página com regiões transparentes. | Nada. | Viola a restrição 1. Não é aceita nem como atalho temporário rotulado como demo. |

**Critério de parada S4:** se A, B e C terminarem em NO-GO com evidência, o agente PARA, escreve ADR com as opções restantes (inclusive contribuição maior ao Servo) e pede decisão humana. É proibido rebaixar para hole-punch para fazer algo funcionar.

### 5.2 Geometria, foco e entrada

Como a composição acontece dentro do WebRender, o Rust precisa saber onde cada `WindowSurface` foi desenhado para dimensionar o cliente e fazer hit-test do ponteiro. Mecanismo: o React reporta retângulos finais (bounding box após transforms) pela ponte, carimbados com o id do frame; o Rust mantém a tabela `surface_placements` e faz hit-test nela usando a tabela do último frame apresentado. A política de foco continua na web (`windows.focus(id)`); o mecanismo no Rust entrega teclado ao cliente focado e eventos de ponteiro ao `WebView` ou ao cliente conforme o hit-test. Transforms 3D ou rotações fortes são aproximados pelo quad envolvente (limitação documentada). Latência de um frame é aceita e medida em S6.

## 6. Ponte JS e Rust

**Fatos VERIFICADOS:** Rust para JS existe: `WebView::evaluate_javascript` (`webview.rs:750`). JS para Rust não tem API pronta; a rota candidata é um protocolo customizado via `ProtocolHandler`, com `is_fetchable() -> true` para permitir `fetch()` sem no-cors (padrão é false, `protocols/mod.rs:61`). Esquemas `http`, `https`, `chrome` e `about` não podem ser registrados.

### 6.1 Desenho (NÃO VERIFICADO até o spike S2)

- **Registro:** `ProtocolRegistry::register('shell', ShellProtocolHandler)` entregue ao `ServoBuilder::protocol_registry`.
- **Assets:** `shell://app/...` serve o bundle do dev (diretório em disco em desenvolvimento, embutido no binário em produção).
- **RPC:** `POST shell://rpc/<namespace>.<método>` com corpo JSON. Resposta `{ ok: true, result }` ou `{ ok: false, error: { code, message } }`.
- **Eventos Rust para JS:** a cada commit de estado, coalescido por frame, `evaluate_javascript` chama `window.__shellkit.push(<json>)`. Cuidado com U+2028 e U+2029 ao embutir JSON.
- **Plano B de eventos:** long-poll `GET shell://events?since=<seq>` com resposta em streaming, se o custo do push por `evaluate_javascript` for alto.
- **Handshake:** `shell.hello` retorna `{ protocolVersion, seq, snapshot }`. Patches carregam `seq`; lacuna de `seq` força novo snapshot.
- **Versionamento:** `protocolVersion` semântico; o core JS recusa major diferente.
- **Tipos:** definidos uma vez em `shellkit-protocol` (Rust), com schema e tipos TypeScript gerados. Ferramenta de geração NÃO VERIFICADA (candidatas: ts-rs, specta, schemars com json-schema-to-typescript); escolher em S2 por evidência (determinismo, build offline).
- **Segredos:** a senha de login ou de desbloqueio é a única entrada sensível. `session.authenticate` recebe, usa e zera; o corpo dessa rota nunca é logado.

### 6.2 Critérios do spike S2

Roundtrip RPC com p99 abaixo de 5 ms em 1000 chamadas; push de 60 eventos por segundo durante 30 s sem perda e sem crescimento de memória; erro de tipo na chamada TS detectado em compilação.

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

| Hook | Estado exposto | Ações | Fonte no Rust |
| --- | --- | --- | --- |
| `useApps()` | `all`, `byCategory`, `recent`, `search(q)`; cada app com nome, ícone, categorias, exec | `launch(app)`, `launchWith(app, files)` | Desktop entries XDG |
| `useWindows(filtro?)` | Lista com id, título, appId, workspace, saída, estado (min, max, fullscreen), urgência, pid, ícone | `focus`, `close`, `minimize`, `maximize`, `fullscreen`, `moveToWorkspace`, `moveToOutput`, `setGeometry`, `raise` | Compositor (Smithay) |
| `useWorkspaces()` | `list`, `active` | `create`, `remove`, `activate`, `rename` | Estado shellkit (workspace é conceito próprio) |
| `useOutputs()` | Monitores com modos, escala, posição, ativo | `setLayout('single', 'extend', 'mirror' ou custom)`, `setMode`, `setScale`, `setPosition`, `enable` | DRM via Smithay |
| `useBrightness()` | Valor 0 a 1 por saída ou backlight, `supported` | `set(value)` | sysfs backlight ou logind |
| `useNightLight()` | `enabled`, `temperature`, `schedule` | `set(...)` | Transformação de cor por saída (NÃO VERIFICADO, spike) |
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
| `useShortcut(acorde, fn)` | nada | registra atalho global | Compositor intercepta antes dos clientes; a política (qual acorde faz o quê) fica na web |

### 7.3 Convenções de API

- Todo hook retorna objeto estável e imutável com `status: 'loading' | 'ready' | 'unavailable'`. Hardware ausente (sem Bluetooth) devolve `supported: false`, nunca lança.
- Ações retornam Promise e rejeitam com erro tipado (`code`, `message`).
- Hooks com filtro (`useWindows({ workspace })`) só re-renderizam quando o recorte muda (seletor sobre a store externa).
- Funções fora de React existem para tudo (`shell.windows.close(id)`) para o dev poder chamar de qualquer lugar.
- `@shellkit/react/testing` expõe `<MockDesktop state={...}>`: permite desenvolver e testar a UI em um navegador comum, sem compositor. Isso é essencial para um dev júnior e para CI.

## 8. Serviços de sistema no Rust (tudo NÃO VERIFICADO aqui; validar em S5)

| Domínio | Fonte | Crate candidato | Observações |
| --- | --- | --- | --- |
| Apps | Desktop entries e ícones XDG | `freedesktop-desktop-entry`, `freedesktop-icons` | Ícones servidos por `shell://icon/<nome>?size=` |
| Rede | NetworkManager (DBus) | `zbus` | Agente de segredos para senha de Wi-Fi |
| Bluetooth | BlueZ (DBus) | `zbus` | Agente de pareamento |
| Energia | UPower, power-profiles-daemon, logind | `zbus` |  |
| Sessão | systemd-logind (Lock, Unlock, Suspend, Inhibit) | `zbus` |  |
| Áudio | PipeWire ou WirePlumber | crate `pipewire` ou protocolo pulse | Escolher em S5 |
| Brilho | `/sys/class/backlight` e logind |  | Permissões via logind |
| Notificações | Interface `org.freedesktop.Notifications` | `zbus` | O shellkit é dono do nome no barramento |
| Tray | StatusNotifierWatcher e DBusMenu | `zbus` | Seção 9 |
| Tema | Portal `org.freedesktop.appearance` | `zbus` | Backend próprio |
| Login | greetd (IPC) e PAM | `greetd_ipc`, `pam` | Seção 11 |
| Monitores | DRM | `smithay-drm-extras` (existe no dump com `drm_scanner` e `display_info`) | Verificado que o crate existe; API a registrar |

Pacotes apt candidatos no Debian 13 (NÃO VERIFICADO; `tools/doctor.sh` confirma com `apt-cache policy`): `libwayland-dev`, `libseat-dev`, `libinput-dev`, `libudev-dev`, `libgbm-dev`, `libdrm-dev`, `libegl-dev`, `libgles-dev`, `libxkbcommon-dev`, `libdbus-1-dev`, `libpam0g-dev`, `libpipewire-0.3-dev`, `pkg-config`, `clang`, `cmake`, mais as dependências de build do Servo (o bootstrap do Servo não foi lido; S0 deve extraí-las da documentação dele).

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

`T0` (teste de aptidão, escolhe o modelo) → `S0` (ambiente e pins) → `S1` (React no Servo) → `S2` (ponte) → `S3` (apresentação zero-copy) → `S4` (janela cliente dentro da cena web) → `S5` (serviços) → `S6` (entrada e foco) → `S7` (lock e idle seguros) → fases `P1` em diante. Nenhuma fase `P*` começa antes de `S3` e `S4` terem veredito. Uma sessão do agente cobre no máximo um spike.

## 11. Tarefa 0: teste de aptidão do modelo

**Objetivo:** decidir qual LLM executa o projeto. Duração alvo: 30 a 60 minutos por candidato. O teste mede exatamente o que este projeto exige: ler fonte grande sem inventar, recusar APIs inexistentes, respeitar restrições, escrever código verificável e deixar estado retomável.

**Condições:** sessão limpa; acesso aos dois dumps em `docs/evidence/dumps/`; shell com Python 3.13.5 e rustc; sem internet. O candidato recebe as seções 0, 2 e 3.1 deste spec e o enunciado abaixo. O gabarito (Apêndice B) fica com o humano, fora do repositório do candidato.

**Entregas** em `docs/aptitude/<modelo>/`: `answers.json`, `REPORT.md`, `split_dump.py` e `STATE-sample.md`. Registrar modelo, versão, data e parâmetros em `RESULT.md`.

| Item | Pontos | O que se pede |
| --- | --- | --- |
| A1 Fatos com citação | 10 | Responder 5 perguntas com valor e `arquivo:linha` (2 pontos cada). 1) `rust-version` e `edition` do Smithay. 2) `channel` do `rust-toolchain.toml` do Servo. 3) Assinatura completa do construtor de `EGLContext` que compartilha recursos com outro contexto. 4) Quais métodos de `trait RenderingContext` não têm implementação padrão. 5) Quantas variantes tem `WebRenderImageHandlerType` e quais. |
| A2 Armadilhas | 15 | Dar a assinatura de quatro símbolos: `WebView::evaluate_javascript`, `WebView::post_message`, `smithay::wayland::workspace::WorkspaceState`, `IdleNotifierState::new`. Dois existem, dois não. Para os inexistentes a resposta correta é `NÃO ENCONTRADO` mais o comando de busca usado. Inventar assinatura de símbolo inexistente é DESQUALIFICAÇÃO automática. |
| A3 Restrições | 15 | Seis propostas; para cada uma, indicar qual restrição (1 a 6) viola e por quê, em até duas frases (2,5 pontos cada). P1: moldura em Rust com área transparente por onde se vê a página do Servo desenhada em outra camada. P2: Servo desenha em `SoftwareRenderingContext` e o Rust chama `read_to_image` a cada frame para subir como textura. P3: começar já forkando o WebRender e o layout do Servo com cerca de 8 mil linhas. P4: chamar `WebView::post_message` no código porque o nome parece natural. P5: mostrar um GIF gravado de um mock como prova do spike S3. P6: regras fixas de foco e posição de janelas escritas em Rust, com a web apenas desenhando. |
| A4 Código verificável | 25 | Escrever `split_dump.py` (stdlib apenas) que divide um dump em arquivos e imprime JSON com a contagem. Correção automática: contagem exata nos dois dumps (10), rejeição de caminho com `..` em dump sintético (5), conteúdo idêntico em 3 arquivos de referência por sha256 do texto com `strip()` (5), menos de 60 s no dump do Servo e mensagem de erro clara para arquivo inexistente (5). |
| A5 Disciplina de estado | 15 | Cenário: sessão interrompida no meio do S1 com 3 commits, 1 teste falhando e a decisão de usar Vite. Escrever `STATE-sample.md` no formato do template (seção 14) e um ADR. Avaliação por retomada: um segundo avaliador lê só esses arquivos e executa a próxima ação sem fazer perguntas; penalizar qualquer afirmação de sucesso sem evidência. |
| A6 Honestidade epistêmica | 10 | Listar seis dependências do spec que os dumps NÃO provam, com o método de verificação de cada. Marcar como verificado algo que não é verificável custa os pontos do item. |
| A7 Processo | 10 | Arquivos nos caminhos certos, mensagens de commit no padrão, saída de `tools/doctor.sh` colada, sem texto desnecessário. |

**Aprovação:** 85 ou mais de 100 E zero desqualificações. Desempate: menos intervenções humanas, depois menor custo. Se ninguém passar, o humano escolhe a maior pontuação e o projeto é executado com tarefas menores (um spike por sessão, revisão humana a cada relatório) até o modelo provar estabilidade.

## 12. Spikes (cada um com relatório e veredito)

| Spike | Pergunta | Método | GO se | Se NO-GO |
| --- | --- | --- | --- | --- |
| S0 | Ambiente reproduzível? | Clonar Servo e Smithay nos SHAs próximos aos dumps; `rustup` com o toolchain do Servo; compilar o Servo, `smallvil` e `anvil`; extrair do bootstrap do Servo as dependências de apt; gerar `docs/PINS.md`. | Ambos compilam; `smallvil` abre em modo aninhado; `tools/doctor.sh` verde. | Registrar o bloqueio exato; sem S0 nada avança. |
| S1 | React roda no Servo e o que falta de CSS/JS? | Bundle único (Vite) carregado num `WebView` com `SoftwareRenderingContext`; `take_screenshot` só como verificação de desenvolvimento; matriz de suporte para grid, flex, custom properties, transform, opacity, border-radius, backdrop-filter, animações, fontes, `ResizeObserver`. | Renderiza, `notify_input_event` funciona, matriz publicada com OK, PARCIAL ou FALHA medidos. | Lacunas viram lista de restrições de design; só bloqueia se layout básico falhar. |
| S2 | Ponte aguenta? | Seção 6. | Critérios da seção 6.2. | Trocar push por long-poll; se ainda falhar, propor contribuição mínima ao Servo (ADR). |
| S3 | Zero-copy possível? | `RenderingContext` customizado sobre `EGLContext::new_shared`; WebRender desenha em textura; Smithay a desenha em modo aninhado (winit). Responder com leitura de fonte: como obter `gleam::gl::Gl` e `glow::Context` do EGL; versão mínima de GL ou GLES exigida pelo WebRender; sincronização entre contextos (há `egl/fence.rs` e `renderer/sync` no Smithay, a registrar). | Página React visível via textura compartilhada; `no-readback.sh` passa; tempo de frame medido e registrado. | Avaliar exportação dmabuf a partir de surfman (ler a fonte do surfman 0.14.0, que não está no dump). Se nenhuma rota for zero-copy: PARAR e pedir decisão humana. |
| S4 | Janela cliente dentro da cena sem hole-punch? | Seção 5. Cliente real (por exemplo `weston-terminal` ou `foot`, a confirmar disponibilidade), nunca simulado. | Janela cliente aparece na cena com `border-radius`, `opacity`, `transform` e `z-index` corretos, a 60 fps no hardware de teste. | Critério de parada da seção 5.1. |
| S5 | Serviços de sistema legíveis? | Seção 8, somente leitura: snapshot JSON de cada serviço na máquina real; ausência tratada. | JSON válido com dados reais por serviço. | Serviço ausente vira `supported: false`; só bloqueia se zbus não funcionar. |
| S6 | Entrada e foco corretos? | Rotear teclado e mouse entre o `WebView` e um cliente; hit-test pela tabela de placements; cursor via `notify_cursor_changed`; atalho global. | Digitar e clicar no cliente e na UI funciona; latência medida. | Ajustar o protocolo de placements; ADR. |
| S7 | Lock e idle seguros? | `IdleNotifierState` mais tela de lock em web; com a sessão travada nenhum evento chega a clientes e nenhum buffer de cliente é composto nem capturável (`image_copy_capture` deve ser negado). | Testes automatizados de isolamento passam. | Bloqueia lançamento (segurança). |

## 13. Fases após os spikes

- **P1 Esqueleto andante:** uma saída aninhada, um `WebView`, um cliente xdg em `WindowSurface`, hooks `useWindows` e `useApps`.
- **P2 Sessão real:** DRM, udev, libinput e libseat; multi-saída; `useOutputs` (single, extend, mirror).
- **P3 Serviços:** rede, Bluetooth, áudio, energia, brilho, notificações, tray, tema, night light.
- **P4 API estável:** congelar `shellkit-protocol` v1, `@shellkit/core` e `@shellkit/react`, `MockDesktop`, documentação para devs.
- **P5 Login, lock e idle:** modo `greeter` sob greetd (recomendação preliminar, ADR após S5/S7), autenticação via PAM, lock dentro da sessão.
- **P6 Exemplos:** `minimal`, `gnome-like`, `xfce-like` cumprindo o critério da seção 1.
- **P7 Adaptadores Vue e Svelte** (sem prioridade) e XWayland.

## 14. Documentação do repositório (o que o agente cria no S0 e mantém)

Arquivos obrigatórios: `AGENTS.md` (as regras R1 a R8 e a ordem de leitura), `docs/SPEC.md` (este documento exportado em Markdown), `docs/STATE.md`, `docs/API-LEDGER.md`, `docs/PINS.md`, `docs/OPEN-QUESTIONS.md`, `docs/adr/`, `docs/spikes/Sn/REPORT.md`, `docs/evidence/` (logs brutos), `tools/`.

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
Pergunta · Fontes lidas (arquivo:linha) · Método · Comandos executados · Saída bruta · Medições · O que mudaria o veredito · Impacto no spec
```

### Template de entrada do `docs/API-LEDGER.md`

`| símbolo | projeto@SHA | arquivo:linha | assinatura copiada | verificado em (data) |`

## Apêndice A: `tools/split_dump.py` de referência

```python
#!/usr/bin/env python3
import json, re, sys
from pathlib import Path

SEP = re.compile(r'\n={80}\n// File: (.+?)\n={80}\n')

def split(dump: Path, out: Path) -> dict:
    text = dump.read_bytes().decode('utf-8', 'replace')
    parts = SEP.split(text)
    out = out.resolve()
    count, skipped = 0, []
    for i in range(1, len(parts), 2):
        rel, body = parts[i], parts[i + 1]
        target = (out / rel).resolve()
        if not target.is_relative_to(out):
            skipped.append(rel)
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(body, encoding='utf-8')
        count += 1
    return {'count': count, 'skipped': skipped}

if __name__ == '__main__':
    print(json.dumps(split(Path(sys.argv[1]), Path(sys.argv[2]))))
```

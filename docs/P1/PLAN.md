# P1 — Esqueleto andante (ROADMAP M3; SPEC 4.2/5.2/6.1/7)

Data: 2026-12-08 · Status: EM ANDAMENTO · Restrição vigente: **ADR-0013** (sem
novos patches no Servo; somente APIs já registradas; lacuna de API ⇒ PARAR +
OPEN-QUESTIONS + decisão humana).

## Critérios de saída (ROADMAP M3, linha P1)

1. Um cliente xdg **real** (foot) renderizado dentro de `<WindowSurface>` de
   `@shellkit/react`, numa saída aninhada com um único `WebView` (T2, ADR-0003).
2. Hooks `useWindows` e `useApps` funcionais contra o Rust (snapshot + patches,
   ADR-0006), com testes em navegador comum via `MockDesktop` (SPEC 7.3).
3. UI de emergência **embutida** no shell e **reinício real do shell**
   (recriar `WebView` + reidratar pelo handshake, padrão S1) sem matar clientes.
4. Gates: fmt/clippy/test Rust, testes JS (core + react), typecheck,
   `api-check --verify-ledger` 0 falhas, `no-readback` estático + runtime no
   binário `shellkitd` com controle negativo.
5. Evidência bruta em `docs/evidence/P1/`, relatório em `docs/P1/REPORT.md`,
   capturas reais (`dev-screenshot`), aceite visual do usuário antes de fechar.

## Decisões de escopo (humano, 2026-12-08)

- **Binário:** nasce `crates/shellkitd` em modo `nested`, extraindo o mecanismo
  do `s6-harness` para módulos de biblioteca. Os harnesses de spike
  (`g3-harness.rs`, `s6-harness.rs`) **não são tocados** (artefatos de evidência
  congelados; o ledger consulta as fontes pinadas, não os harnesses).
- **useApps:** crate `freedesktop-desktop-entry` (candidato do SPEC 8). Antes de
  usar: obter a fonte na versão do `Cargo.lock` (R9.5), consultar e registrar no
  ledger (R1). Varredura real dos diretórios XDG; `launch` real via spawn com
  `WAYLAND_DISPLAY` do socket do shellkitd.
- **useWindows:** subconjunto funcional — `focus`, `close`, `setGeometry`,
  `raise`, `minimize`, `maximize`. As demais ações do catálogo (`fullscreen`,
  `moveToWorkspace`, `moveToOutput`) existem tipadas mas rejeitam com erro
  `unsupported` documentado até M4/M7. Estado: id, título, appId, geometria
  autoritativa, foco, minimizada/maximizada.
- `launchWith` e `recent` do `useApps`: fora do P1 (erro tipado `unsupported` /
  lista vazia documentada); portais e histórico ficam no M5.
- `crates/shellkit-state` e `crates/shellkit-services` **não** nascem no P1: o
  modelo de domínio (janelas/apps) vive no `shellkitd` enquanto for pequeno;
  extração para `shellkit-state` no M5 (opção reversível, R6).

## Arquitetura do P1

```
crates/shellkit-compositor/   Smithay: XdgShell/Shm/Dmabuf/seat/output,
                              import de buffers → GlesTexture, ciclo de vida
                              de superfícies; sem dependência do Servo.
                              Expõe eventos de superfície (criada/commit/
                              destruída) por canal/callback para o shellkitd.
crates/shellkit-web/          + render.rs (EglRenderingContext, WinitFrameClock)
                              + external_images.rs (provider Embedder:
                              publish/was_unlocked/reset — padrão G3/S6)
                              input_router.rs e shell_protocol.rs reusados.
crates/shellkitd/             binário nested: loop fundido winit+calloop+Servo
                              (espera do unlock antes do present, lição S6),
                              modelo de janelas autoritativo, apps XDG, RPC
                              windows.*/apps.*/shell.restart, snapshot+patches,
                              emergência fixa (Ctrl+Shift+E/U), restart real.
packages/react/               @shellkit/react: ShellProvider, useWindows,
                              useApps, WindowSurface, MockDesktop (testing).
crates/shellkitd/shell-ui/    shell embutido (React + @shellkit/react), bundle
                              iife (lição S1: sem módulos ES), servido por
                              shell://app/. Semente do examples/minimal (M8).
```

Fluxo de estado (SPEC 4.3): Rust é dono. `shell.hello` devolve snapshot
`{ windows, apps, session }`; mudanças viram `state.set`/`state.remove`
(formato do `store.ts`: `{op, path, value}`) por push coalescido (ADR-0006);
long-poll `shell://events?since=` é re-sincronização após gap. Ações da web são
RPC tipados; o Rust nunca espera o JS para entregar teclado (S6).

Hit-test: reuso integral do `input_router` do S6 — geometria lógica
autoritativa, `surface_placements` único opt-in carimbado por frame, grab
implícito, click-to-focus, repetição de tecla (correções run13/run14).

Emergência (decisão humana 2026-12-08, registrada no STATE):
- **Ctrl+Shift+E** (`RestartShell`): recria o `WebView` e reidrata pelo
  handshake; clientes Wayland e texturas sobrevivem (re-register de canvases
  provado no S4b). Efeito real no binário, não só log.
- **Ctrl+Shift+U** (`ShowEmergencyUi`): evento para o shell mostrar o overlay
  embutido (com ação de reiniciar via RPC `shell.restart`). Se o JS estiver
  travado, Ctrl+Shift+E continua funcionando (mecanismo no Rust).
- Proibido Ctrl+Alt+F* (conflito de VT GNOME/logind).

## Passos (commits pequenos, R4)

1. [x] Plano + STATE (este arquivo).
2. [x] `shellkit-web`: extrair `render.rs` + `external_images.rs` do s6-harness
       (limpos, sem métricas de spike); testes unitários do que não precisa de GPU.
       Evidência: `docs/evidence/P1/step2-*` (9 testes, clippy EXIT=0, estático VERDE).
3. [x] `crates/shellkit-compositor`: estado Smithay + handlers + import de
       buffers + eventos de superfície; compila e passa nos gates.
       Evidência: `docs/evidence/P1/step3-*` (2 testes, clippy 0, api-check
       229 ok/0 falhas, fmt-gate VERDE). APIs novas no ledger (seção P1):
       title/app_id via `XdgToplevelSurfaceData` (não `ToplevelState`);
       xdg não tem estado "minimized" → `Suspended` + esconder na cena;
       `allocator::Format` é reexport de `drm_fourcc::DrmFormat`.
4. [x] `crates/shellkitd` (nested): loop + modelo de janelas + RPC
       `windows.*` + snapshot/patches; prova scriptada com foot (página de
       teste mínima antes do React). Evidência: `docs/evidence/P1/step4-*`
       (prova EXIT=0: focus/setGeometry/maximize/minimize/raise/close,
       fullscreen com erro `unsupported`, teclado no foot commits 2→6,
       restart real com cliente vivo commits 10→2 + capturas reais;
       22 testes Rust, clippy 0 warnings no shellkitd, fmt/api-check VERDE).
       Lições: canvas precisa de `getContext('2d')` para o gancho registrar;
       feature `dev-screenshot` do shellkitd propaga para o shellkit-web;
       re-registro com mesmo id (resize) mantém frames em voo (invariante 5.3).
5. [x] `packages/react`: Provider/hooks/WindowSurface/MockDesktop + testes
       `node --test` (renderToString) + typecheck (gate negativo incluso).
       Concluído pela trilha SDK-DX v2 com escopo ampliado pelo ADR-0014: 117
       capacidades imperativas, 23 hooks, ações isoladas por provider, 10
       presets opcionais, 9 testes React e CI verde (run 48145279492).
       Evidência: `docs/evidence/JS/c6-*`.
6. [x] `shell-ui` React + bundle iife + integração no shellkitd. O bundle
   clássico precisou de `define.process.env.NODE_ENV` (library mode do Vite
   não substitui `process.env.*`); gate anti-vazamento no `sdk-bundle-gate`.
7. [x] Apps: dependência `freedesktop-desktop-entry` verificada (R9.5) +
       ledger + RPC `apps.*` + `useApps` real + launch.
8. [x] Emergência embutida + restart real (recriar WebView, clientes sobrevivem);
        prova tipada com `JSValue` (o callback do Servo devolve `Boolean(true)`,
        não o texto `true`) e capturas do FBO composto.
9. [x] Evidência completa + gates (no-readback runtime no shellkitd) + REPORT
        em `docs/P1/REPORT.md`; ledger 0 falhas.
10. [x] Aceite visual do usuário (sessão aninhada aberta, ponto a ponto) →
        correções → STATE/ROADMAP (P1 concluído) → push → resumo leigo.

## Riscos e limites

- Extração do mecanismo é o maior custo; divergência do harness congelado é
  esperada (o harness tem métricas/fases que o produto não precisa).
- `freedesktop-desktop-entry` é crate externo NÃO VERIFICADO até obter a fonte
  na versão do lock (R9.5); se a API não cobrir o necessário, registrar
  `NÃO ENCONTRADO` e parar o raciocínio que depende dela (R1).
- Restart com clientes vivos: o provider mantém texturas por label; a nova
  página re-registra os canvases (S4b provou re-register). Se o re-register
  falhar com cliente vivo, PARAR e reportar (sem patch novo, ADR-0013).
- Orçamento: P1 não é spike, mas se estourar o orçamento padrão da R10
  (150 chamadas/4 h por etapa grande), entregar PARCIAL do que está provado.
- Gate de memória SPEC 6.4 (produto, RELEASE, push primário, carga realista)
  passa a ser medível com o shellkitd; medição completa fica como tarefa
  própria após o P1 (ADR-0011), não bloqueia o esqueleto.
# Spike S1: React roda no Servo e o que falta?

Veredito: **GO** (critérios da SPEC, linha S1; 2026-12-05)
Orçamento R10: dentro de 150 chamadas / 4 h (sessão 2).

## Critérios e veredito por critério

| Critério (SPEC S1) | Veredito | Evidência |
|---|---|---|
| Renderiza (bundle único React num `WebView` com `SoftwareRenderingContext`) | **GO** | `docs/evidence/S1/s1-harness-render.png` (1024×768, render visual: h1 azul por custom property, grid 3+1, flex A B, opacity, border-radius) + `s1-harness-run-12.log` |
| `notify_input_event` e IME funcionam | **GO** | `s1-harness-run-12.log`: preedit (`Update("ca")`, `Update("caf")`) + `Commit("café IME")` ⇒ `value="café IME"`; screenshot `s1-ime.png` mostra o texto no campo focado |
| O loop integra (calloop) | **GO** | calloop é o loop mestre (`EventLoopWaker` = `LoopSignal`): ping em processo retorna dispatch em **0 ms** (timeout 200 ms); wake cross-thread de outra thread (`LoopSignal::wakeup` aos ~300 ms) retorna dispatch em **4 ms** (timeout 400 ms); `ping recebido t=2127ms` no handler da fonte |
| O reinício recupera a UI | **PARCIAL** | caminho recriar-`WebView` + reidratar demonstrado (WebView2 load Complete; `value="café IME"` recuperado). O gatilho real de `notify_crashed` é `ConstellationToEmbedderMsg::Panic` (servo.rs:939-945) e **não há rota pública limpa em processo único** — conforme risco conhecido do plano, o critério sai PARCIAL com essa justificativa; o hook `notify_crashed` no delegate está implementado e loga |
| Matriz publicada (OK/PARCIAL/FALHA) com medições | **GO** | tabela abaixo + `docs/evidence/S1/s1-matrix.json` + screenshots |

"Nenhum critério bloqueia": layout básico OK (grid/flex medidos), loop OK.

## Matriz de suporte (run-12, medições em `s1-matrix.json`)

| Feature | Status | Medição |
|---|---|---|
| grid | OK | `display=grid`, 3 filhos na mesma linha, 4º em linha seguinte |
| flex | OK | `display=flex`, filhos em linha, `gap=12px` via `getBoundingClientRect` |
| custom properties | OK | `color=rgb(53, 132, 228)` a partir de `var(--s1-accent)` |
| transform | OK | `transform=matrix(1, 0, 0, 1, 10, 0)` para `translateX(10px)` |
| opacity | OK | `opacity=0.5` computado e visível no screenshot |
| border-radius | OK | `border-radius=12px` computado e visível no screenshot |
| backdrop-filter | PARCIAL | propriedade **ausente** do computed style (parser não a expõe); não renderiza |
| fontes | PARCIAL | texto renderiza com sans-serif do sistema (311×40); `document.fonts` (FontFaceSet) **ausente** |
| ResizeObserver | OK | callback dispara com `contentRect.width=100` |
| animations | FALHA | `transform` avança um passo (0.456 px) e congela; `getAnimations` ausente. Sem frame clock no spin headless a animação CSS não tiqueta |

Notas de medição: `offsetRight` retornou `NaN` no probe de flex (o probe
final usa `getBoundingClientRect`, que funciona); `document.fonts.check`
não existe (probe inicial crashed e cortou a matriz em 9/10 — corrigido com
guard).

## Lacunas encontradas → restrições de design

1. **Módulos ES em `file://` falham** (`Module fetching failed`,
   `components/script/scripting/module_loading.rs:505`), com ou sem
   `crossorigin`; script clássico em `file://` funciona. O bundle do shell
   deve ser **script clássico (iife) ou servido pelo protocolo `shell://`**
   (S2). Detalhe: Vite emite `type="module"` no HTML e injeta o script no
   `<head>`; sem `type="module"` o script clássico executa **antes** do DOM
   (`createRoot(null)` ⇒ "Script error.") — o build pós-processa para
   `<script defer src=...>` (ver `spikes/s1-web/package.json`).
2. **Animações CSS exigem frame clock**: sem `RefreshDriver` ligado à
   saída (S3/M2), animações congelam após um passo. Restrição: o shell não
   pode depender de timing de animação CSS para estado; transições de
   interface precisam do frame clock do S3 ou de driver próprio na web.
3. **`backdrop-filter` ausente**: design do shell não deve usá-la (ou deve
   degradar graciosamente).
4. **FontFaceSet (`document.fonts`) ausente**: carregamento de fontes via
   API web não existe; tipografia do shell = fontes do sistema
   (fontconfig). `@font-face` dinâmico fica fora de escopo.
5. **Web Animations (`getAnimations`) ausente**: idem 2 para JS.
6. **`notify_crashed` sem gatilho público limpo em processo único**: a
   recuperação de falha do shell não pode esperar crash espontâneo; o
   caminho é o handshake de reidratação (S2) + recriação de `WebView`, como
   demonstrado. Avaliar multiprocess só com ADR (muda o modelo `Rc` da
   SPEC 3.x).
7. **Provedor de criptografia antes de `Servo::build`**: `prewarm_tls`
   acessa o conector, que panifica sem provider default
   (`components/net/connector.rs:400-411`); `shellkitd` deve instalar
   `rustls::crypto::aws_lc_rs::default_provider()` no init (padrão
   `ports/servoshell/lib.rs:44-48`).
8. **Semântica de `calloop::EventLoop::run`**: o timeout é POR dispatch
   ("waiting at most timeout every time", loop_logic.rs:648-650) e o laço
   `while !stop` não retorna com eventos frequentes — primeira versão do
   harness travou aqui (evidência: runs 11 e stacks `/proc` com main em
   `do_epoll_wait` com utime crescendo). O loop mestre do shellkit deve
   usar `dispatch` em ciclo com deadline próprio (implementado no harness;
   registrado no ledger).
9. **Flake de teardown**: nas runs com caminho de falha (runs 2–9) o
   processo saía com SIGSEGV (exit 139, `MutexImpl::~MutexImpl` /
   `pthread_mutex_destroy`); nas runs de sucesso (10, 12) a saída é limpa.
   Não reproduzido no caminho bom; monitorar no S3 (contexto GL real).

## Comandos de reprodução

```sh
# bundle
cd spikes/s1-web && npm install && npm run build
# harness (build usa CARGO_TARGET_DIR externo — docs/PINS.md)
cd /home/daniel/shellkit
CARGO_TARGET_DIR=/home/daniel/.cache/shellkit/shellkit-target \
  LIBCLANG_PATH=/home/daniel/.cache/shellkit/lib \
  PATH=/usr/lib/llvm-19/bin:$PATH \
  cargo build -p shellkit-web --example s1-harness
timeout 180 ~/.cache/shellkit/shellkit-target/debug/examples/s1-harness \
  file:///home/daniel/shellkit/spikes/s1-web/dist/index.html \
  docs/evidence/S1/s1-harness-render.png
tools/api-check.sh --verify-ledger   # 78 ok, 0 falhas
```

Saída final (run-12): `[s1] SUCESSO`, exit 0.

## Índice de evidência bruta (`docs/evidence/S1/`)

- `s1-harness-build.log` — build do harness (exit 0, 6m09s na limpeza;
  reconstruções incrementais depois).
- `s1-harness-run-12.log` — run final com todos os passos (calloop, IME,
  reinício, matriz, screenshots).
- `s1-matrix.json` — matriz de suporte serializada via `evaluate_javascript`.
- `s1-harness-render.png`, `s1-ime.png` — screenshots de desenvolvimento
  (restrição 3: fora do caminho de apresentação).
- `s1-web-npm-install.log`, `s1-web-vite-build-2.log` — ambiente JS e build
  do bundle.
- `s1-harness-run-6.log` — diagnóstico `Module fetching failed` (módulo ES
  em file://); `s1-harness-run-8.log` — diagnóstico "Script error."
  (script clássico síncrono no head); `s1-harness-run-11.log` — run travada
  no `EventLoop::run` (lição 8).

## Próximo passo (STATE)

S2 (a ponte aguenta?): seção 6 da SPEC; os dois mecanismos de eventos. O
protocolo `shell://` (restrição 1 acima) nasce aqui.
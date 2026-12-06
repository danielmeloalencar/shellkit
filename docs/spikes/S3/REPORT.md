# S3 — relatório (zero-copy + frame clock + topologia)

Status: **GO parcial** (2026-12-05) — rota A zero-copy comprovada ponta a
ponta (WebRender→textura→Smithay sem readback), frame clock destrava animação
CSS, jitter medido (p99 ≤ 10.1 ms em 60 s, release), topologia T1/T2 medida em
proxy (ADR-0003 PROPOSTO). Soak M2 de 60 min refeito em condições limpas e **fechado com veredito
PARCIAL (com ressalva)**: fds e eventos perfeitos, RSS estabiliza em ~435 MB
após ~30 min, mas a curva é monotônica (zero quedas) e não satisfaz
literalmente a SPEC 6.4. Gate de produto permanece em aberto até `shellkitd`.

Veredito por critério de saída (SPEC, linha S3):

| critério | status |
|---|---|
| Página visível via textura compartilhada (zero-copy) | **GO** (smoke + harness; sem readback) |
| `RenderingContext` sobre `EGLContext::new_shared` | **GO** |
| `RefreshDriver` ligado ao frame clock; animação CSS anda | **GO** (S1 fechado) |
| Jitter vs vblank + frames perdidos em 60 s (com/sem carga) | **GO** (pacing 60 Hz artificial; ver limitações) |
| `no-readback.sh` | **GO estático**; runtime pendente até `shellkitd` (M2+) |
| Topologia T1 vs T2 com dados → ADR-0003 | **PARCIAL** (proxy 1 janela; winit não suporta 2 event loops/thread — medida, não suposta) |
| Soak M2 60 min release RSS+fds | **PARCIAL (com ressalva)** — run limpo exit 0, fds Δ0, 0 gaps, RSS estabiliza ~435 MB após 30 min; curva monotônica (0 quedas) impede PASS literal (SPEC 6.4) |

## 1. O que foi provado (evidência bruta)

### 1.1 Fontes externas consultadas (R9.5)

- `cargo vendor --locked vendor` na raiz do workspace
  (`docs/evidence/S3/cargo-vendor.log`); fontes de `gleam 0.15.1`,
  `glow 0.17.0`, `surfman 0.14.0` em `vendor/` (gerado, ignorado no git).
  `winit 0.31.0-beta.4` consultado no registry do cargo
  (`~/.cargo/registry/src/.../winit-0.31.0-beta.4/`).
- Ledger: seção "S3" em `docs/API-LEDGER.md` — `EGLContext::new_shared`
  (SAFE, configless), `make_current` (unsafe), `GlesTexture::from_raw`
  (posse via destruction callback), `GlesRenderer::egl_context`,
  `WinitEventLoop::dispatch_new_events` → `PumpStatus`,
  `gleam::GlesFns::load_with`, `glow::Context::from_loader_function`,
  `RefreshDriver`/`RenderingContext` (Servo), `WinitGraphicsBackend::bind/
  submit/window_size`. Duas assinaturas escritas de memória foram corrigidas
  após leitura da fonte (R1): `new_shared` é safe/configless (não o genérico
  com attributes que eu registra primeiro); `from_raw` toma `&GlesRenderer`
  (não `&mut`).

### 1.2 Smoke do pipeline GL (debug) — `docs/evidence/S3/smoke-run-1.log`, exit 0

- `shared EGL context OK; gleam tex=1; glow_version=OpenGL ES 3.2 NVIDIA 620.70.10`
- 120 frames: textura GL criada num contexto EGL compartilhado, importada no
  `GlesRenderer` via `GlesTexture::from_raw`, desenhada como quad com
  `render_texture_from_to` + `submit`. Sem erro GL.
- Provado: compartilhamento EGL Smithay↔Servo funciona; gleam/glow carregam
  via `egl::get_proc_address`; a textura é visível ao renderer Smithay
  (zero-copy — nenhum byte de pixel copiado).

### 1.3 Harness completo (dev) — `docs/evidence/S3/full-run-dev-1.log`, exit 0

- `EglRenderingContext` (implementa `servo::RenderingContext`) sobre contexto
  EGL compartilhado: Servo/WebRender pinta num FBO+textura; Smithay exibe como
  quad na janela winit 1280x800.
- **Frame clock OK (S1 fechado)**: animação CSS `@keyframes spin` avançou —
  `t0='matrix(0.996836, 0.0794828, ...)'` → `t1='matrix(0.989814, 0.142367, ...)'`.
- Bugs desta run (corrigidos depois; números ficam só como histórico):
  fase estática saiu com 2 submits (detecção de fechamento usava o callback de
  qualquer evento em vez de `PumpStatus::Exit`); wrapper `GlesTexture`
  droppado entre fases (o Smithay deleta a textura ao droppar o wrapper —
  posse). Correções: `matches!(..., PumpStatus::Exit(_))`; wrapper vive o run
  todo.

### 1.4 Harness completo (release — OFICIAL) — `docs/evidence/S3/release-run-1.log`, exit 0

```
[s3] janela 1280x800
[s3] contexto EGL compartilhado OK; textura=1; gleam+glow carregados
[s3] load Complete
[s3] animação CSS: t0='matrix(0.999929, 0.0119052, ...)' t1='matrix(0.0836102, -0.996499, ...)' => ANIMANDO (frame clock OK)
[s3] medição sem carga (estático): submits=3526 (esperado ~3599) jitter p50=0.01ms p95=0.73ms p99=10.12ms tardios(>25ms)=40
[s3] medição com carga (animação CSS): submits=3583 (esperado ~3599) jitter p50=0.01ms p95=0.62ms p99=2.07ms tardios(>25ms)=10
[s3] RESUMO: animando=true frames_delegate=3876 ticks_clock=7407
```

- 3876 frames pintados pelo delegate em ~120 s de medição; 7407 ticks do
  frame clock (callbacks do `RefreshDriver` disparados a cada submit).
- Nenhum crash/SIGSEGV no caminho de sucesso (flake de teardown do S1/S2 não
  reapareceu).

### 1.5 Gate no-readback — `docs/evidence/S3/no-readback.txt`, exit 0

- Estático: **VERDE**. Exceção estreita adicionada no S3: stub
  `fn read_to_image` com corpo `None` (o trait `RenderingContext` do Servo
  EXIGE o método; o stub não faz readback — é conformidade com a restrição 3,
  não violação). Qualquer outro uso continua [FAIL]. Mudança documentada no
  cabeçalho do próprio gate.
- Runtime: pendente até existir `shellkitd` (M2+). O código do S3 não contém
  nenhum símbolo proibido fora do stub (verificável por inspeção + gate).

## 2. Medições

### 2.1 Jitter vs 60 Hz (release, 60 s por fase; pacing artificial de 60 Hz)

| fase | submits/60s | p50 | p95 | p99 | tardios >25ms |
|---|---|---|---|---|---|
| sem carga (estático) | 3526 | 0.014 ms | 0.734 ms | 10.118 ms | 40 |
| com carga (animação CSS) | 3583 | 0.013 ms | 0.620 ms | 2.065 ms | 10 |

Frames perdidos: 3526/3599 (98.0%) e 3583/3599 (99.6%) — a diferença é o
pacing por sleep + dispatch, não atraso de pipeline.

### 2.2 Topologia T1 vs T2 (proxy; 30 s por modo) — `topology-t1.log` / `topology-t2.log`

| métrica | T1: 2 WebViews | T2: 1 WebView |
|---|---|---|
| submits | 1777 | 1773 |
| jitter p50/p95/p99 (ms) | 0.03/0.12/1.69 | 0.01/0.25/1.89 |
| tardios >25ms | 4 | 12 |
| RSS baseline | 263 876 kB | 193 900 kB |
| Δ RSS (30 s) | +20 176 kB | +12 496 kB |

Leitura: jitter equivalente; o 2º WebView custa ~70 MB de baseline. Dados no
**ADR-0003 (PROPOSTO**: T2, único WebView cobrindo o espaço virtual`).

Limitação honesta: winit 0.31.0-beta.4 não permite 2 event loops/thread
(fonte citada no ADR) — não há 2 saídas físicas no proxy. O que o proxy mede
(Servo/WebRender por WebView, texturas, quads, recorte por sub-retângulo) é o
custo que o ADR-0003 pondera; o que não cobre é vblank físico de 2 saídas.

### 2.3 Soak M2 (60 min, release, RSS+fds) — `soak-60min-clean.log`

**Histórico honesto dos runs (R2/R3):**

| run | arquivo | condição | uso |
|---|---|---|---|
| 1 | `soak-run1-sobreposto.log` | 18:59–19:52 (local), ~53 min; sobreposto ao run 2 de 19:27 a 19:52 | **DESCARTADO** como evidência de gate |
| 2 | `soak-60min-release.log` | 19:27–20:27 (local), 60 min completos; primeiros ~25 min sobrepostos ao run 1 | **DESCARTADO** como gate limpo; janela isolada 2400–3600 s plana (422 832→424 328 kB, fds 43) serve só de dado de apoio |
| 3 | `soak-60min-clean.log` | iniciado `2026-12-05T23:34:02Z`, `S3_SOAK_SECONDS=3600 timeout 3660`, processo único (binário PID 1154590, `pgrep` antes/depois), binário recompilado (`clean-build.log`), `exit=0` | **OFICIAL** — fonte do veredito |

**Números do run 3** (`soak_summary`, `soak_stats`, `clean-analysis.txt`):

| métrica | valor |
|---|---|
| duração | 3600,0 s, `exit=0` |
| eventos | 224 430 recebidos, **0 gaps** |
| RSS inicial → final | 200 328 → 445 636 kB (+245 308 kB) |
| RSS médio 1800–3600 s | 434 715 kB (~424,7 MiB) |
| inclinação 1800–3600 s | 2,618 MB/h (~1,3 MB em 30 min) |
| quedas em 719 amostras | **0** (curva estritamente monotônica) |
| fds | 43 → 43 (Δ0) |

Leitura: a memória **não é ilimitada** — estabiliza em ~435 MB a partir de
~30 min e cresce só ~1,3 MB na última meia hora; fds não vazam e nenhum evento
se perde. Por outro lado, a curva é estritamente monotônica (zero quedas) e o
RSS sobe 245 MB no total, então **não satisfaz literalmente** "RSS e contagem
de fds estáveis, sem tendência monotônica de crescimento" (SPEC 6.4, linha 268).
O padrão é compatível com warm-up/alcance de heap do Servo sob long-poll
contínuo a 60 ev/s — cenário de **pior caso**, já que o ADR-0006 tornou o push
primário e o long-poll apenas re-sincronização.

**Veredito: PARCIAL (com ressalva).** Não declaro PASS limpo no gate literal;
também não há evidência de leak ilimitado. O gate de produto da SPEC 6.4 (RSS
de `shellkitd` + processos do Servo em ocioso/carga e soak sem crescimento)
continua **em aberto** até existir `shellkitd`. Recomendação ao humano (OQ-6):
aceitar ~435 MB como teto empírico do harness, manter o ADR-0006 (push
primário) e registrar o teto por ADR quando houver medição real de produto; se
a estabilidade literal desde t=0 for exigida, aplicar patch local (ADR-0010)
ou eliminar o long-poll de carga contínua.

## 3. Decisões e consequências

- **Rota A** (contexto EGL compartilhado + textura importada) escolhida e
  provada; plano B (dmabuf via surfman) NÃO acionado.
- **Armadilha registrada:** `GlesTexture::from_raw` toma posse — ao droppar o
  wrapper, o Smithay DELETA a textura GL. O wrapper precisa viver tanto quanto
  a textura (padrão no harness: criado na 1ª bind, droppado só no fim).
- **Gate no-readback:** exceção documentada para stub de trait (seção 1.5).
- **RefreshDriver sem patch:** callbacks de `observe_next_frame` guardados e
  disparados a cada submit (`tick`); nenhum patch em Servo/Smithay (ADR-0010
  não acionado).
- **`PumpStatus::Exit`** é a deteção correta de janela fechada (o callback de
  `dispatch_new_events` dispara em qualquer evento).

## 4. Riscos/limitações registrados

- Pacing medido com sleep artificial de 60 Hz; vsync real da saída
  (EGL EXT_swap_control / page flip) não habilitado no harness aninhado — o
  jitter medido é do loop+pipeline. No compositor real (M3+), o frame clock
  vem do vblank da saída e a medição deve ser repetida.
- Sincronização entre contextos: o harness conta com a semântica de objetos
  compartilhados do EGL + `finish()`/ordering do loop single-thread. Smithay
  tem `egl/fence.rs` e `renderer/sync` (SPEC 4.4 manda registrar) — não foram
  necessários em modo aninhado single-thread; viram pré-requisito de M3
  (scanout com fence entre textura do Servo e composição do Smithay).
- Proxy de topologia (seção 2.2) — condição de reversão no ADR-0003.
- Teardown limpo no caminho de sucesso; monitorar em runs de falha.

## 5. Próximo passo

- Soak limpo fechado: veredito PARCIAL em 2.3; decidir OQ-6 (aceitar teto
  empírico ~435 MB) e medir o gate de produto da SPEC 6.4 quando `shellkitd`
  existir.
- Atualizar STATE/ROADMAP (M2: S3 GO parcial; ADR-0003 PROPOSTO aguardando
  humano).
- S4b (trilha JS/store) só depois da aprovação do ADR-0003 pelo humano.

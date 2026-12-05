# ADR-0005: Estratégia de CI do compositor

Status: **ACEITO** (decisão do humano, 2026-12-05; agente propõe, informado
pelo S0)
Decisão registrada: CI com winit aninhado em compositor headless (GL por
software); VM com GPU virtual como fallback.

## Contexto

O compositor precisa de CI que exercite: build, testes do domínio
(`shellkit-state` sem GPU), testes JS do core, gate de ledger
(`api-check`), gate de readback (`no-readback`) e — a partir do M2/M3 —
subida real do compositor com GL. Candidatas da SPEC (ambas NÃO VERIFICADAS
antes do S0):

- (a) winit aninhado dentro de um compositor Wayland headless com GL por
  software;
- (b) VM com GPU virtual.

## Evidência do S0 (2026-12-05)

- Esta máquina tem sessão Wayland ativa (`WAYLAND_DISPLAY=wayland-0`) e
  Mesa; `smallvil` **abriu aninhado** via winit (evidência:
  `docs/evidence/S0/smallvil-nested-run.txt`) — ou seja, o padrão "winit
  aninhado" funciona **nesta** classe de máquina, com GL de hardware.
- GL por software (llvmpipe/swiftshader) **não foi testado** — continua
  NÃO VERIFICADO.
- Builds completos: Servo 9m37s (sem media), Smithay ~30-45s por binário —
  CI com cache de `CARGO_TARGET_DIR` é viável.

## Decisão proposta

Dois níveis, do mais barato ao mais fiel:

1. **CI por PR (rápido, sem GPU):** build + `cargo test` +
   `api-check --verify-ledger` + `no-readback.sh` + testes JS. Roda em
   runner comum; não abre janela nenhuma.
2. **CI de compositor (nightly/on-demand):** `shellkitd` em modo `nested`
   sobre winit com GL por software (`LIBGL_ALWAYS_SOFTWARE=1` ou
   swiftshader) dentro da própria sessão CI, com smoke test (janela criada,
   frame composto, screenshot só sob `dev-screenshot`). Se GL por software
   falhar no teste inicial, o fallback é runner com GPU (VM com GPU
   virtual — candidata (b)), mantida como plano B documentado.

Nada disso bloqueia o M0: o gate do S0 é ambiente reproduzível, já
atendido (PARCIAL por pacotes apt — OQ-3).

## Alternativas

- **Só VM com GPU virtual desde o início:** mais fiel, mas caro/frágil de
  manter e não exercita o caminho de software que usuários sem GPU usam.
- **Só winit aninhado em hardware:** não roda em runner comum de CI.
- **Esperar M2 para decidir:** arrisca descobrir bloqueio de GL por
  software tarde demais (S3 é o maior risco de GL do projeto).

## Consequências

- O primeiro teste do nível 2 (GL por software) é tarefa do S3/M2; se
  falhar, este ADR é revisitado com o fallback (b) — decisão volta ao
  humano.
- `docs/TOOLS.md`/`docs/PINS.md` guardam os comandos exatos validados; CI
  só replica o que está registrado lá (R1).
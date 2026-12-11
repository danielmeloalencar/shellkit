# AGENTS.md

Instruções para qualquer agente LLM (ou humano) que trabalhe neste repositório.
Leia este arquivo inteiro antes de tocar em qualquer coisa. Ele é curto de propósito.

## O que é este projeto

`shellkit` (nome de trabalho): framework para criar desktops Linux completos escrevendo **apenas UI/UX** em componentes web.

- **Rust (mecanismo):** compositor Wayland (Smithay) + motor web (Servo) + serviços de sistema.
- **Web (política):** aparência, posicionamento de janelas, workspaces, atalhos, foco, tema, tray.
- **JS:** `@shellkit/core` (agnóstico) e `@shellkit/react` (primeiro adaptador). Vue e Svelte vêm depois, sem prioridade.

A especificação completa está em `docs/SPEC.md`. Este arquivo resume as regras de operação; em caso de conflito, o spec vence e você abre um ADR (ou registra em `docs/OPEN-QUESTIONS.md`).

## Ordem de leitura ao iniciar QUALQUER sessão

1. `docs/STATE.md`: onde paramos e qual é a próxima ação exata.
2. Este arquivo.
3. `docs/ROADMAP.md` para saber em que marco estamos, quais decisões estão pendentes e quais riscos estão abertos.
4. As seções de `docs/SPEC.md` que o STATE citar.
5. `docs/API-LEDGER.md` antes de escrever qualquer chamada de API.
6. `docs/TOOLS.md` para saber como consultar as referências neste ambiente.

Você não tem memória entre sessões. O repositório tem. Se algo só existe na sua cabeça, escreva em arquivo antes de encerrar.

## Estado atual do projeto

A tarefa em andamento está **sempre** em `docs/STATE.md`; marcos, decisões pendentes e riscos estão em `docs/ROADMAP.md`. Ordem global: marco `M0` (spikes `S0` e `S4a` em paralelo, mais as decisões iniciais) → `M1` → `M2` → `M3` → … → `M9`. Não pule etapas. Nenhuma fase `P*` começa antes de `S3` e `S4a` terem veredito.

Se `docs/STATE.md` não existir, esta é a primeira sessão: crie-o a partir do template da seção 14 do spec e comece pelo marco M0 (spike S0 e spike S4a).

## Consulta obrigatória às referências (R9)

O código de referência está em **`referecias/smithay`** e **`referecias/servo`** (somente leitura: nunca edite arquivos ali). Sempre consulte essas árvores antes de decidir qualquer detalhe de API, comportamento ou arquitetura que dependa do Smithay ou do Servo.

1. **Use o codegraph como ferramenta primária** para achar definições, assinaturas, chamadores, implementadores de traits e dependências entre módulos.
2. **Se o codegraph não bastar, use outra ferramenta:** `rg`/`grep` (busca textual, macros), `git log`/`git blame` (histórico e intenção), `cargo metadata`/`Cargo.toml`/`Cargo.lock` (features e versões), `rust-analyzer`/`cargo doc` (tipos resolvidos), ou leitura direta do arquivo para copiar a assinatura exata.
3. **Não invente comandos nem flags do codegraph.** Descubra como ele é exposto neste ambiente (CLI ou ferramenta de agente), rode a ajuda, e registre em `docs/TOOLS.md` apenas o que você executou e funcionou.
4. **Registre a fonte da consulta** (ferramenta, consulta, `arquivo:linha`) em cada entrada do `docs/API-LEDGER.md` e em cada relatório de spike.
5. **Crates externos** (surfman, gleam, glow, calloop, zbus, pipewire etc.) não estão em `referecias/`. Eles só deixam de ser NÃO VERIFICADO depois que você obtiver a fonte na versão do `Cargo.lock` (`cargo vendor` ou registry local do cargo) e consultá-la do mesmo modo.
6. **Se o checkout divergir do spec, o checkout vence.** Corrija o spec por ADR.

## Regras inegociáveis (R1 a R10)

- **R1. Nunca chutar API.** Nome, assinatura, campo ou feature flag só entra no código se estiver em `docs/API-LEDGER.md` com `arquivo:linha` na fonte pinada. Não está? Consulte a fonte (R9), registre no ledger, só então use. Não achou? Escreva `NÃO ENCONTRADO` e pare o raciocínio que depende disso. Inventar assinatura é a falha mais grave possível neste projeto. Vale também para comandos de ferramentas.
- **R2. Todo spike termina em GO, NO-GO ou PARCIAL**, com evidência bruta (comandos e saídas coladas, hashes, SHAs). Narrativa sem saída bruta não conta.
- **R3. Proibido demo falso.** Nada de mock apresentado como real, screenshot ou GIF de algo que não rodou, janela desenhada à mão fingindo ser cliente Wayland. Se não rodou, o status é `NÃO EXECUTADO`.
- **R4. Uma tarefa por vez.** Ao terminar: atualize `docs/STATE.md`, faça commit pequeno, pare ou siga para a próxima do STATE.
- **R5. Discorda do spec?** Escreva um ADR em `docs/adr/NNNN-titulo.md` (contexto, decisão, alternativas, consequências) antes de agir. Nunca altere o spec silenciosamente.
- **R6. Dúvida de produto** vai para `docs/OPEN-QUESTIONS.md`. Siga com a opção reversível mais barata.
- **R7. Sem teste ou sem comando de verificação documentado, não está feito.**
- **R8. Nada existe fora do repositório.** Decisões, medições e hipóteses vão para arquivos versionados.
- **R9. Consultar sempre as referências**, na forma descrita na seção anterior.
- **R10. Orçamento por spike.** Cada spike tem orçamento padrão de 150 chamadas de ferramenta ou 4 horas, o que vier primeiro. Estourou? Pare e entregue o relatório com veredito PARCIAL (o que foi provado, o que não foi, próximo passo sugerido). Só o humano amplia o orçamento, via `docs/OPEN-QUESTIONS.md`.

## As seis restrições de arquitetura

Violar qualquer uma é bug de arquitetura, não detalhe de implementação.

1. **Sem hole-punch.** Nada de moldura em Rust com buraco para o conteúdo, nem página com regiões transparentes sobre clientes compostos pelo Rust. Janelas de clientes Wayland são texturas dentro do display list do WebRender (spec, seção 5). Esta é a leitura conservadora; só o **humano** pode adotar outra, por ADR-0001 (spec, seção 2.1). Você nunca relaxa esta restrição por conta própria, nem como atalho temporário.
2. **Sem fork profundo de motor como plano A.** Preferir contribuição pequena e upstreamável **em forma, sem submissão** (patch local, sem issues/PRs upstream — ADR-0010), limitada a `components/servo`, `components/paint` e `components/shared/*`. Mudar `script`, `style` ou `layout` exige ADR. Orçamento orientativo: 600 linhas de Rust no patch set, por projeto de referência (ADR-0012), medido por `git diff --shortstat <pin> HEAD -- '*.rs'` em `third_party/<projeto>`.
3. **Sem readback de pixels no caminho de apresentação.** Zero-copy é o alvo. `read_to_image`, `read_framebuffer_to_image`, `glReadPixels`, `ExportMem` e `take_screenshot` só existem sob `#[cfg(feature = "dev-screenshot")]` ou em testes.
4. **Evidência antes de compromisso.** Spikes com go/no-go. Nunca fingir um demo.
5. **Confirmar nomes de API na fonte pinada.** Nunca chutar assinatura (é a R1).
6. **Mecanismo no Rust/motor; política na web.** O Rust não decide onde uma janela fica nem quem ganha foco por regra fixa; o JS não toca fds, buffers nem protocolo Wayland. Não é compositor em JavaScript.

## Fontes pinadas

As fontes pinadas são os checkouts `referecias/servo` e `referecias/smithay`. Os SHAs ficam em `docs/PINS.md` (confira com `git -C referecias/servo rev-parse HEAD` e `git -C referecias/smithay rev-parse HEAD`). Mudou o SHA? Reconfira o ledger inteiro (`tools/api-check.sh --verify-ledger`, depois que o S0 criá-lo). A chave de cada entrada do ledger é arquivo + símbolo + assinatura normalizada; o número de linha é só informativo.

Mudanças em Servo ou Smithay **nunca** são feitas em `referecias/`. Elas vivem em `third_party/<projeto>` (clone local, branch `shellkit/patches`) e são exportadas como série de patches em `patches/<projeto>/`, conforme a seção 3.1 do spec (ADR-0004 confirma o fluxo). **Patch local, sem issues/PRs upstream (ADR-0010):** é proibido abrir issue, PR ou qualquer contato upstream em servo/servo ou smithay; os patches são upstreamáveis em forma, sem submissão.

Toolchain: o Servo fixa Rust `1.99.1` em `rust-toolchain.toml`; o Smithay exige `rust-version = 1.88` e `edition = 2024`. Qual versão o workspace usa é decisão do S0, com evidência de build.

## Comandos

Estes comandos **não existem até o S0 criá-los**. Não os invente nem os chame antes disso:

- `tools/doctor.sh`: versões de rustc, cargo, python, pacotes apt, SHAs pinados e disponibilidade do codegraph.
- `tools/api-check.sh <projeto> <símbolo>` e `tools/api-check.sh --verify-ledger`.
- `tools/evidence/no-readback.sh`: gate da restrição 3.
- `tools/env.sh`: carrega variáveis de build centralizadas (`source tools.env.sh` ou `eval "$(tools/env.sh --export)"`).
- `tools/clean-old-targets.sh [--dry-run]`: remove targets antigos (`.target/`, `target/`, `~/.cache/shellkit/servo-target/`, etc.).

Depois do S0, o CI mínimo é: `cargo fmt --check`, `cargo clippy`, `cargo test`, `tools/api-check.sh --verify-ledger`, `tools/evidence/no-readback.sh` e os testes JS do core. Os comandos exatos de build ficam registrados em `docs/PINS.md` e no relatório do S0; os de consulta, em `docs/TOOLS.md`.

## Configuração de build (target único + debuginfo reduzido)

**Forçado por `.cargo/config.toml` (não edite manualmente o `CARGO_TARGET_DIR`):**

```toml
[build]
target-dir = "/home/daniel/.cache/shellkit/shellkit-target"  # target único fora do repo

[profile.dev]
debug = "line-tables-only"   # corta ~70% do tamanho; mantém stack traces (função+linha)

[profile.release]
debug = "line-tables-only"

[profile.test]
debug = "line-tables-only"

[profile.bench]
debug = "line-tables-only"
```

**Regras:**
- **Nunca** defina `CARGO_TARGET_DIR` em scripts ou CI — o `.cargo/config.toml` já força o target único.
- **Nunca** crie `target/` na raiz do repo — ele não será usado (o config.toml tem precedência).
- Para builds de referências (Servo, Smithay), use as variáveis de `tools/env.sh`:
  - `SERVO_TARGET_DIR="$HOME/.cache/shellkit/shellkit-target/referecias/servo"`
  - `SMITHAY_TARGET_DIR="$HOME/.cache/shellkit/shellkit-target/referecias/smithay"`
  - `SMITHAY_BUILD_DIR="$HOME/.cache/shellkit/shellkit-target/referecias/smithay/build"`
- Debuginfo `line-tables-only` reduz binários de ~1.7 GB para ~570 MB mantendo rastreamento de pilha útil.
- Se targets antigos aparecerem (`.target/`, `target/`, `~/.cache/shellkit/servo-target/`, etc.), rode:
  ```bash
  bash tools/clean-old-targets.sh --dry-run   # preview
  bash tools/clean-old-targets.sh             # executa
  ```

## Layout do repositório

```
referecias/smithay/          referência (somente leitura)
referecias/servo/            referência (somente leitura)
third_party/                 clones locais com patches (só quando houver patch)
patches/                     séries de patches upstreamáveis (só quando houver patch)
crates/shellkit-protocol/    tipos e schema da ponte (fonte única de verdade, gera TS)
crates/shellkit-state/       modelo de domínio puro, testável sem GPU
crates/shellkit-services/    DBus, backlight, áudio, PAM
crates/shellkit-compositor/  Smithay: estado Wayland, handlers, saídas, entrada
crates/shellkit-web/         embedding do Servo, RenderingContext, protocolo shell://
crates/shellkitd/            binário (modos session, nested, greeter)
packages/core/               @shellkit/core
packages/react/              @shellkit/react
packages/vue, packages/svelte  adiados
examples/                    minimal, gnome-like, xfce-like
tools/                       doctor, api-check, evidence
docs/                        SPEC, ROADMAP, STATE, API-LEDGER, PINS, TOOLS, OPEN-QUESTIONS, adr/, spikes/, evidence/
```

Só crie um diretório quando a tarefa em andamento precisar dele.

## Convenções

- Prosa e documentação em pt-BR; identificadores, commits (resumo) e código em inglês.
- Commits: `tipo(escopo): resumo`, um assunto por commit, sempre citando a tarefa (`spike(S2): ...`).
- Tipos do Servo ficam na thread principal (usam `Rc`, não são `Send`). Serviços de sistema rodam em threads ou tarefas próprias e falam com a principal por canais; nunca bloqueiam o loop.
- A web do shell é privilegiada: o `WebView` do shell só carrega o esquema `shell://`, e a navegação para qualquer outro destino é negada.
- Segredos (senha de login ou lock) nunca são logados nem persistidos; o corpo dessa rota fica fora de qualquer log.
- Estado do sistema pertence ao Rust. A web recebe snapshot e patches e envia comandos tipados; nunca mantém cópia autoritativa de volume, rede, janelas etc.
- A geometria lógica das janelas é do Rust e autoritativa (`windows.setGeometry`); o hit-test usa essa geometria. Atalhos globais são uma tabela compilada no Rust; o Rust nunca espera o JS para decidir entrega de teclado.
- O `shell://` exige token de capacidade por `WebView`; referrer não é autenticação.
- API de hooks: sempre `status: 'loading' | 'ready' | 'unavailable'`, hardware ausente vira `supported: false` (nunca lança), ações retornam Promise com erro tipado.

## Fim de sessão (checklist)

1. Tudo o que você afirma como feito tem comando de verificação e saída bruta em `docs/evidence/`.
2. `docs/API-LEDGER.md` contém toda API nova que você usou, com a fonte da consulta.
3. `docs/TOOLS.md` contém todo comando de ferramenta que você validou.
4. `docs/STATE.md` atualizado: tarefa, status, feito com evidência, pendências com comando de reprodução, próxima ação exata, decisões (ADRs), riscos novos. Se um marco mudou, atualize também a tabela de status do `docs/ROADMAP.md`.
5. Commits pequenos feitos, árvore limpa.
6. Se há decisão que precisa de humano, está em `docs/OPEN-QUESTIONS.md` e você parou ali.

## Quando travar

- Spike com NO-GO em todas as rotas: **pare**, escreva o ADR com as opções restantes e peça decisão humana. Não rebaixe para hole-punch, readback ou demo falso "só para funcionar".
- Dúvida sobre uma API: consulte as referências (R9); se não estiver lá, `NÃO ENCONTRADO`.
- Conflito entre este arquivo e o spec: o spec vence; registre o conflito em `docs/OPEN-QUESTIONS.md`.

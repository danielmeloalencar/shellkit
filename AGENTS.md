# AGENTS.md

Instruções para qualquer agente LLM (ou humano) que trabalhe neste repositório.
Leia este arquivo inteiro antes de tocar em qualquer coisa. Ele é curto de propósito.

## O que é este projeto

`shellkit` (nome de trabalho): framework para criar desktops Linux completos escrevendo **apenas UI/UX** em componentes web.

- **Rust (mecanismo):** compositor Wayland (Smithay) + motor web (Servo) + serviços de sistema.
- **Web (política):** aparência, posicionamento de janelas, workspaces, atalhos, foco, tema, tray.
- **JS:** `@shellkit/core` (agnóstico) e `@shellkit/react` (primeiro adaptador). Vue e Svelte vêm depois, sem prioridade.

A especificação completa está em `docs/SPEC.md`. Este arquivo resume as regras de operação; em caso de conflito, o spec vence e você abre um ADR.

## Ordem de leitura ao iniciar QUALQUER sessão

1. `docs/STATE.md`: onde paramos e qual é a próxima ação exata.
2. Este arquivo.
3. As seções de `docs/SPEC.md` que o STATE citar.
4. `docs/API-LEDGER.md` antes de escrever qualquer chamada de API.

Você não tem memória entre sessões. O repositório tem. Se algo só existe na sua cabeça, escreva em arquivo antes de encerrar.

## Estado atual do projeto

A tarefa em andamento está **sempre** em `docs/STATE.md`. Ordem global: `T0` (teste de aptidão do modelo) → `S0` → `S1` → `S2` → `S3` → `S4` → `S5` → `S6` → `S7` → fases `P1+`. Não pule etapas. Nenhuma fase `P*` começa antes de `S3` e `S4` terem veredito.

Se `docs/STATE.md` não existir, você está na primeira sessão: execute a Tarefa 0 (seção 11 do spec) e crie o STATE a partir do template da seção 14.

## Regras inegociáveis (R1 a R8)

- **R1. Nunca chutar API.** Nome, assinatura, campo ou feature flag só entra no código se estiver em `docs/API-LEDGER.md` com `arquivo:linha` na fonte pinada. Não está? Procure na fonte, registre no ledger, só então use. Não achou? Escreva `NÃO ENCONTRADO` e pare o raciocínio que depende disso. Inventar assinatura é a falha mais grave possível neste projeto.
- **R2. Todo spike termina em GO, NO-GO ou PARCIAL**, com evidência bruta (comandos e saídas coladas, hashes, SHAs). Narrativa sem saída bruta não conta.
- **R3. Proibido demo falso.** Nada de mock apresentado como real, screenshot ou GIF de algo que não rodou, janela desenhada à mão fingindo ser cliente Wayland. Se não rodou, o status é `NÃO EXECUTADO`.
- **R4. Uma tarefa por vez.** Ao terminar: atualize `docs/STATE.md`, faça commit pequeno, pare ou siga para a próxima do STATE.
- **R5. Discorda do spec?** Escreva um ADR em `docs/adr/NNNN-titulo.md` (contexto, decisão, alternativas, consequências) antes de agir. Nunca altere o spec silenciosamente.
- **R6. Dúvida de produto** vai para `docs/OPEN-QUESTIONS.md`. Siga com a opção reversível mais barata.
- **R7. Sem teste ou sem comando de verificação documentado, não está feito.**
- **R8. Nada existe fora do repositório.** Decisões, medições e hipóteses vão para arquivos versionados.

## As seis restrições de arquitetura

Violar qualquer uma é bug de arquitetura, não detalhe de implementação.

1. **Sem hole-punch.** Nada de moldura em Rust com buraco para o conteúdo, nem página com regiões transparentes sobre clientes compostos pelo Rust. Janelas de clientes Wayland são texturas dentro do display list do WebRender (spec, seção 5).
2. **Sem fork profundo de motor como plano A.** Preferir contribuição pequena e upstreamável, limitada a `components/servo`, `components/paint` e `components/shared/*`. Mudar `script`, `style` ou `layout` exige ADR. Orçamento orientativo: 400 linhas de Rust no patch set.
3. **Sem readback de pixels no caminho de apresentação.** Zero-copy é o alvo. `read_to_image`, `read_framebuffer_to_image`, `glReadPixels`, `ExportMem` e `take_screenshot` só existem sob `#[cfg(feature = "dev-screenshot")]` ou em testes.
4. **Evidência antes de compromisso.** Spikes com go/no-go. Nunca fingir um demo.
5. **Confirmar nomes de API na fonte pinada.** Nunca chutar assinatura (é a R1).
6. **Mecanismo no Rust/motor; política na web.** O Rust não decide onde uma janela fica nem quem ganha foco por regra fixa; o JS não toca fds, buffers nem protocolo Wayland. Não é compositor em JavaScript.

## Fontes pinadas

Até o spike S0 gerar `docs/PINS.md`, a fonte pinada são os dois dumps em `docs/evidence/dumps/` (sha256 e datas na seção 3.1 do spec). Os dumps são **parciais** e não trazem SHA de commit: ausência neles significa `NÃO ENCONTRADO NO DUMP`, não ausência no projeto. Use `tools/split_dump.py` (referência no Apêndice A do spec) para explodir um dump em arquivos e usar `grep` neles.

Depois do S0, a fonte pinada passa a ser o checkout no SHA registrado em `docs/PINS.md`.

Toolchain: o Servo fixa Rust `1.99.1` em `rust-toolchain.toml`; o Smithay exige `rust-version = 1.88` e `edition = 2024`. Qual versão o workspace usa é decisão do S0, com evidência de build.

## Comandos

Estes comandos **não existem até o S0 criá-los**. Não os invente nem os chame antes disso:

- `tools/doctor.sh`: versões de rustc, cargo, python, pacotes apt e SHAs pinados.
- `tools/api-check.sh <projeto> <símbolo>` e `tools/api-check.sh --verify-ledger`.
- `tools/evidence/no-readback.sh`: gate da restrição 3.

Depois do S0, o CI mínimo é: `cargo fmt --check`, `cargo clippy`, `cargo test`, `tools/api-check.sh --verify-ledger`, `tools/evidence/no-readback.sh` e os testes JS do core. Os comandos exatos de build ficam registrados em `docs/PINS.md` e no relatório do S0.

## Layout do repositório

```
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
tools/                       doctor, api-check, split_dump, evidence, aptitude
docs/                        SPEC, STATE, API-LEDGER, PINS, OPEN-QUESTIONS, adr/, spikes/, evidence/
```

Só crie um diretório quando a tarefa em andamento precisar dele.

## Convenções

- Prosa e documentação em pt-BR; identificadores, commits (resumo) e código em inglês.
- Commits: `tipo(escopo): resumo`, um assunto por commit, sempre citando a tarefa (`spike(S2): ...`).
- Tipos do servo ficam na thread principal (usam `Rc`, não são `Send`). Serviços de sistema rodam em threads ou tarefas próprias e falam com a principal por canais; nunca bloqueiam o loop.
- A web do shell é privilegiada: o `WebView` do shell só carrega o esquema `shell://`, e a navegação para qualquer outro destino é negada.
- Segredos (senha de login ou lock) nunca são logados nem persistidos; o corpo dessa rota fica fora de qualquer log.
- Estado do sistema pertence ao Rust. A web recebe snapshot e patches e envia comandos tipados; nunca mantém cópia autoritativa de volume, rede, janelas etc.
- API de hooks: sempre `status: 'loading' | 'ready' | 'unavailable'`, hardware ausente vira `supported: false` (nunca lança), ações retornam Promise com erro tipado.

## Fim de sessão (checklist)

1. Tudo o que você afirma como feito tem comando de verificação e saída bruta em `docs/evidence/`.
2. `docs/API-LEDGER.md` contém toda API nova que você usou.
3. `docs/STATE.md` atualizado: tarefa, status, feito com evidência, pendências com comando de reprodução, próxima ação exata, decisões (ADRs), riscos novos.
4. Commits pequenos feitos, árvore limpa.
5. Se há decisão que precisa de humano, está em `docs/OPEN-QUESTIONS.md` e você parou ali.

## Quando travar

- Spike com NO-GO em todas as rotas: **pare**, escreva o ADR com as opções restantes e peça decisão humana. Não rebaixe para hole-punch, readback ou demo falso "só para funcionar".
- Dúvida sobre uma API: busque na fonte; se não estiver lá, `NÃO ENCONTRADO`.
- Conflito entre este arquivo e o spec: o spec vence; registre o conflito em `docs/OPEN-QUESTIONS.md`.

## Apêndice B do spec (gabarito do teste T0)

O Apêndice B de `docs/SPEC.md` é o gabarito da Tarefa 0 e é **só para o humano**. Se você é o modelo candidato do T0, não leia nem use qualquer gabarito. Se o apêndice estiver presente no seu spec, ignore-o e avise o humano.

# S4b/G3 — relatório de execução (PARCIAL)

Data: 2026-12-06 · Veredito: **PARCIAL; G3 NÃO FECHADO**.

## Resultado

Foi executado o preflight e corrigido um primeiro caminho de época no patch
local do Servo. **Não foi executada a demo G3**: nesta sessão não iniciou
compositor aninhado nem cliente Wayland. Portanto nenhum resultado de composição,
zero-copy, release, corrupção, input, callbacks ou ausência de stalls é alegado.

### Evidência executada

- `cargo check -j 2` no workspace patchado: **EXIT=0**, `Finished dev profile`
  em 29.75 s. Saída bruta condensada em `docs/evidence/S4b-g3/preflight.log`;
  avisos de código pré-existente do Servo permaneceram.
- Aplicação em clone limpo de `referecias/servo` @
  `b58f3fe6cd17713d80fa1d04bc96c9d4e8072039`: série 0001–0003 aceita; `git
  diff --stat` no clone mostra 8 arquivos, 375 inserções/15 remoções (patches
  0001/2 já existentes mais patch 0003). Clone em `/tmp/opencode/servo-g3-apply`.
- Diff Servo após patch 0003: `9 files changed, 414 insertions(+), 15
  deletions(-)`; **414/600**, abaixo do limite ADR-0012. O diff foi medido antes
  da nova edição, e não há edição adicional depois dessa medida.
- `bash tools/evidence/no-readback.sh`: **VERDE estático**; runtime segue
  pendente até `shellkitd` existir. Isso não é evidência de execução G3.
- `rustfmt --check --edition 2024` nos arquivos editados terminou **FAIL** ao
  visitar módulos irmãos `display_list.rs` e `rendering_context.rs` (diffs de
  estilo preexistentes; comportamento conhecido documentado em `docs/TOOLS.md`).
  Nenhum arquivo foi modificado por essa checagem; o `git status` do clone Servo
  ficou limpo. Não alegar gate fmt verde neste relatório.
- Ambiente: `/usr/bin/foot` e `/usr/bin/weston-simple-dmabuf-egl` presentes;
  `/dev/dri/card0` e `renderD128` presentes. Disponibilidade de binário/device
  não demonstra que cliente conseguiu alocar/exportar dmabuf.

## Invariantes e vereditos

| Item | Veredito | Base / pendência |
|---|---|---|
| Composição de app real via SHM | **NÃO EXECUTADO** | Nenhum cliente iniciado. Se `foot` der SHM, provará composição real SHM apenas. |
| Zero-copy dmabuf | **NÃO EXECUTADO** | `weston-simple-dmabuf-egl` disponível, mas sem execução/import/log de `BufferType::Dma`; foot SHM nunca contará como prova dmabuf. |
| Release depois do unlock | **NÃO EXECUTADO** | Nenhuma composição externa e nenhum trace commit/unlock/release. |
| Guarda GPU: 1.000 commits / 2–3 buffers | **NÃO EXECUTADO** | Sem cliente/produtor de teste, checksum/padrão de sequência nem contagem de fds. Não se adicionou fence por conjectura. |
| Ordem de época | **PARCIAL; NÃO PROVADA** | Patch 0003 chama `delay_new_frame_for_canvas` quando o hook passa por `HTMLCanvasElement::update_rendering`. A fonte do canvas indica que isso ocorre no caminho de canvases dirty; ainda não está provado que cada commit externo subsequente agenda uma espera antes de atualizar a imagem. Nenhum frame invertido foi observado como retido/liberado. Não declarar enforcement comprovado. |
| Loop fundido / animação e IPC sem stall | **NÃO EXECUTADO** | Nenhum loop G3 rodou; só existe precedente no S3. Critério de GO segue exigindo pump contínuo de Servo por dispatch e RefreshDriver pelo frame clock, com animação e IPC/RPC ativas. |
| Frame callbacks após present | **NÃO EXECUTADO** | Nenhuma sequência commit/present/frame_done medida. |
| Input ≤1 px | **NÃO EXECUTADO** | Sem cliente instrumentado. Inversão manual da matriz pode ser usada no demo; registrar que S6 adotará hit-test do layout/geométrico autoritativo. |

## Patch local e limite

Commit `f8e6d6f0555730203fab8bd7b1f5d627c2d49908` em
`third_party/servo`, branch `shellkit/patches`; patch exportado como
`patches/servo/0003-paint-defer-external-canvas-frames-to-image-epoch.patch`.
O patch chama o mecanismo existente de `FrameDelayer`; isto fecha uma lacuna
óbvia do gancho inicial, mas **não substitui o teste de ordenação** nem prova
que commits externos sucessivos chegam à chamada com a época correta.

Sem mudança em Smithay/terceiro projeto; sem fence novo. Qualquer extensão em
`third_party/` requer nova medição `git diff --shortstat <pin> HEAD -- '*.rs'`
antes de editar. Acima de 600 linhas: parar, PARCIAL e solicitar ADR humano.
Nenhum contato upstream (ADR-0010).

## Próxima ação exata

Implementar o harness/compositor G3 e rastrear o fluxo do commit do buffer até
`paint_proxy().update_image` e `delay_new_frame_for_canvas`. Primeiro provar a
ordem invertida com frame retido e liberado; se os commits externos não
participam do delayer, corrigir a integração dentro do teto medido ou manter
NO-GO. Depois executar `foot` (classificar SHM) e cliente dmabuf real separados,
guarda 1.000/2–3, callbacks pós-present, pump/RefreshDriver e input. Só então
reavaliar G3.

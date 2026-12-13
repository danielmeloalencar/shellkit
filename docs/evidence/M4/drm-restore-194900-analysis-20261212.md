# Run `194900` — request corrigido no hardware, `EINVAL` restante é do driver; teardown visual limpo

Data: 2026-12-12 · Run única às 19:49 · Commit shellkit `29f6ae7` · Smithay `1271a700`.

## Veredito

**PARCIAL: a predição offline bateu (320 propriedades, zero imutáveis, zero
`DPMS`), mas o atomic restore ainda retorna `EINVAL` — e agora é provado que a
rejeição NÃO está nos handlers do núcleo UAPI v6.12; está na validação/commit do
driver NVIDIA. O `DROP_MASTER EINVAL` e o exit 8 persistem. Pela primeira vez o
encerramento VISUAL passou: o dono relatou console restaurado normal e GNOME
responsivo, sem colunas duplicadas. M4 segue NÃO GO.**

## Run física

Binário conferido no cabeçalho do log:

```text
048683f883379ddca07c85a7ea7b1824b5541d91893be232bb7a146ba83123cb
RUST_LOG=smithay::backend::drm=trace
SHELLKIT_TRACE_IOCTL=1
```

5,0076 s, 296 frames submetidos por saída (295/296 presents), contrato mantido:
`frames_lost: null`, `drm_sequence_valid: false`,
`jitter_source: "vblank_timestamps"`. Run curta de diagnóstico — não é gate de
latência nem substitui medição de 60 s.

Aceite visual relatado pelo dono nesta run (registrado em 2026-12-12):
**"Console restaurado normal"** e **"Sim, responsivo"** para o GNOME. Colunas
duplicadas: **não presentes**. Este é o primeiro aceite visual de teardown; as
runs anteriores não tinham relato do estado do console.

SHA-256 dos artefatos brutos:

```text
4db463fd924c5b66c38f1ffcf88e0206913d564464ed0d8734f23cdc8b186f8f  tty-20261212-194900.log
7eda18f957225890d82174500cc25653fe002c95fa3ff2f832772198276cee5d  tty-20261212-194900.ioctl.strace
dd14d1957dc2858cf86325c58d3346b9b730f3329111a5ce8d363e0d74b7240f  tty-20261212-194900.metrics.json
0c841a0ab65616995b0d6233ac803cd44d8be9745fc94fac0404b5ffe2bf5cd2  drm-restore-320-decoding-20261212.txt
```

## Request físico decodificado

A decodificação cruza o `Previous state: AtomicModeReq` do log com o metadado
`DRM_IOCTL_MODE_GETPROPERTY` do strace:

```text
objects=20 properties=320 sum_counts=320
immutable_occurrences=0
dpms_occurrences=0
unknown_property_ids=0
non_atomic_bit_occurrences=172
atomic_bit_occurrences=148
```

O request no hardware é exatamente o predito pela transformação offline de
`175249`. Os 20 objetos são 12 planes, 4 CRTCs e 4 conectores.

## O núcleo v6.12 aceita todos os 320 pares

Análise par a par contra `drm_atomic_uapi.c` (recortes verbatim em
`linux-v6.12-drm-restore-handlers-20261212.txt`):

| Par do request | Handler do núcleo v6.12 | Resultado |
|---|---|---|
| `FB_ID=160` (planes 61 e 80, framebuffer criado no arquivo DRM do GNOME) | `drm_framebuffer_lookup` por `drm_file`; não encontrado → `drm_atomic_set_fb_for_plane(NULL)` **sem erro** | plane fica sem FB; **sem EINVAL** |
| `IN_FENCE_FD=-1` | `U642I64(val) == -1 → return 0` | aceito |
| `OUT_FENCE_PTR=0` | `if (!fence_ptr) return 0` | aceito |
| `MODE_ID=164/165` (blobs criados pelo GNOME) | `drm_property_lookup_blob` é **global** ao device | resolvido |
| `CRTC_ID=72/91` | CRTCs são objetos globais | resolvido |
| Imutáveis / `DPMS` | já filtrados pelos patches `0001`/`0002` | zero ocorrências |

**Observação:** escrita de `FB_ID` de outro arquivo não retorna `EINVAL` no
v6.12 — desanexa silenciosamente. O estado resultante é CRTC ativo (`ACTIVE=1`,
`MODE_ID` do GNOME, conector anexado) com plane primário **sem framebuffer**.

## Onde está o `EINVAL` restante

1. O ioctl `DRM_IOCTL_MODE_ATOMIC` exige `DRM_MASTER` (`drm_ioctl.c:642`); não
   master retorna **EACCES** (`drm_ioctl_permit`, `drm_ioctl.c:543-563`).
2. A run recebeu **EINVAL**, não EACCES ⇒ o fd 9 ainda era master no restore
   (08.317599).
3. Todos os handlers do núcleo aceitam os pares (seção anterior) ⇒ a rejeição
   está na **validação/commit do driver NVIDIA** — candidatas: check de CRTC
   ativo sem FB, ou escrita atomic de propriedades NVIDIA sem o bit `ATOMIC`
   (172 ocorrências, ex. `NV_INPUT_COLORSPACE`, `NV_PLANE_*`). Nada disso é
   verificável em fonte pública pinada (driver proprietário) — hipóteses, não
   fatos.

## `DROP_MASTER EINVAL`: separação agora com fato novo

Sequência no strace (nenhum outro ioctl no `card0` entre elas):

```text
08.317599 DRM_IOCTL_MODE_ATOMIC (flags=0x400, 20 objetos) = -1 EINVAL
08.350332 DRM_IOCTL_DROP_MASTER                          = -1 EINVAL
```

- `drm_master_check_perm` não explica para root (`CAP_SYS_ADMIN` passa,
  `drm_auth.c:234-243`).
- O `EINVAL` do `DROP_MASTER` (`drm_auth.c:297-329`) significa file não-master,
  device sem master ou lessee.
- Logo, o master saiu do arquivo entre 08.317 e 08.350 **sem ioctl visível no
  `card0`** — o strace cobre só a thread principal; logind/GNOME e outras
  threads são invisíveis. Mecanismo **NÃO PROVADO**. Não há base para mudar
  lifecycle; investigação segue separada.

## Exit 8

`shellkitd/openvt finalizado com código 8` persiste (591 ocorrências de `seq=0`
preservam a indisponibilidade de perdas; nada novo sobre o gatilho do openvt).

## Próximo passo: restauração em degraus (diagnóstico)

Como o núcleo aceita o request inteiro, o próximo commit Smithay (`0003`)
transforma o `Drop` em tentativa em degraus, cada resultado logado:

1. **Completo** (320 pares — comportamento atual);
2. **Somente núcleo**: remove as 172 ocorrências sem o bit
   `DRM_MODE_PROP_ATOMIC` (148 restantes) — isola rejeição de propriedade NVIDIA;
3. **Somente desligamento**: além do passo 2, remove `FB_ID`/`CRTC_ID`/`ACTIVE`/
   `MODE_ID` com valor ≠ 0 — estado puramente de desligamento (os commits de
   disable `0x400` já passam neste driver).

Cada degrau é logado com o erro original; nada é suprimido. O primeiro que
passar é usado como restauração; os três resultados ficam no log físico. Se até
o passo 3 falhar, resta apenas hipótese de driver e o relatório deve parar.

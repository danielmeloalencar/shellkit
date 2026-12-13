# Revisão externa do handoff M4 — 2026-12-13

## Origem

Revisão recebida de Claude sobre o pacote `claude/`, acompanhada de
`/home/daniel/Downloads/restore-probe.diff`. Não é decisão humana nem aceite de
GO. O diff externo tem SHA-256
`40dd4d6e5f004f01551354918513e179eca84215aa43452a94d50f68d8a69b87`, 166 linhas
e 7.582 bytes. Foi aplicado ao checkout `third_party/smithay` e exportado como
`patches/smithay/0003-drm-probe-restore-ids-and-master-state.patch` (SHA-256
`065124022089ee3b9860c9933914b809acc3b6c178c78e30742b287ec0080655`).

## Correções aceitas na análise

1. A cadeia anterior "`FB_ID=160` não resolve → `fb=NULL` →
   `drm_atomic_plane_check`" não é a primeira parada. Em `v6.12.121`,
   `drm_atomic_set_property` chama `drm_property_change_valid_get` antes do
   dispatch; a função retorna falso para blob/objeto não-resolvido e o chamador
   devolve `-EINVAL` sem `drm_dbg`. Fonte:
   `docs/evidence/M4/linux-v6.12-drm-property-validation.txt` (complemento),
   `drm_atomic_uapi.c:1019-1021,1099-1100` e `drm_property.c:960-981`.
2. `FB_ID` não é o único alvo: `MODE_ID` (164/165) e `GAMMA_LUT` (174/175) também
   são IDs não-zero que precisam resolver. `unknown_property_ids=0` classifica
   IDs de propriedade, não IDs de valor.
3. O fato "o último `Arc<DrmDeviceFd>` morre no `Drop` do backend" era impreciso.
   `[m4] DRM destruído...` aparece antes de `Dropping device`, logo clones de
   gbm/EGL/allocator mantêm o fd depois do `drop(self.drm.take())`.
4. O exit 8 tem três caminhos no openvt, não dois: `change_vt`,
   `VT_DISALLOCATE` e `return retval` de `waitpid` (uma morte por sinal pode virar
   código 8). O strace termina com `+++ exited with 0 +++`, reforçando que o
   compositor saiu 0 e que o 8 veio do pai openvt.
5. Reciclagem de ID é possível: os quatro `ADDFB2` retornaram 170, 173, 176 e
   177 e não provam que um ID menor não tenha sido reusado. A sonda verifica
   conteúdo, não apenas existência.

## Consultas offline feitas antes de qualquer nova TTY

```console
$ journalctl -k --since '2026-12-12 19:49:06' --until '2026-12-12 19:49:10' | grep -iE 'drm|nvidia'
[sem saída]

$ tail -n 5 docs/evidence/M4/tty-20261212-194900.ioctl.strace
19:49:08.419834 ioctl(10</dev/nvidiactl<char 195:255>>, ...) = 0
19:49:08.420931 ioctl(10</dev/nvidiactl<char 195:255>>, ...) = 0
19:49:08.421032 ioctl(10</dev/nvidiactl<char 195:255>>, ...) = 0
19:49:08.429179 +++ exited with 0 +++

$ grep -nE 'CREATEPROPBLOB|DESTROYPROPBLOB' docs/evidence/M4/tty-20261212-194900.ioctl.strace
# vários pares em commits de limpeza bem-sucedidos; nenhum CREATEPROPBLOB
# entre aúltima limpeza e o restore falho
```

`journalctl` não trouxe mensagens do kernel/driver no intervalo da run. O
`strace` mostra `+++ exited with 0 +++` para a thread principal do shellkitd,
enquanto o launcher informou código 8.

## Instrumentação preparada

O patch 0003 só executa sob `tracing::enabled!(DEBUG)`:

- antes do commit, verifica os IDs guardados no snapshot: blob com tamanho e, se
  tiver 68 bytes, modo `hxv@refresh`; FB com dimensões e formato via `GETFB2`;
- fecha os handles GEM devolvidos por `GETFB2`;
- registra o estado de master via `AUTH_MAGIC` com magic 0 antes do commit, após
  o commit e antes de `DROP_MASTER`;
- não altera request, flags, ordem de teardown, scheduling, master nem qualquer
  valor enviado ao kernel.

Em `crates/shellkitd/src/session.rs`, foi acrescentado somente
`[m4] teardown concluído step={step:?}` após cada etapa existente. Isso permite
correlacionar `RemoveSessionSource` com o `Dropping device` e o estado de master.

## Verificação local (sem TTY)

```console
$ git apply --check /home/daniel/Downloads/restore-probe.diff   # em third_party/smithay
[-sem saída; exit 0]

$ cargo check -j 2 --lib --manifest-path third_party/smithay/Cargo.toml
Finished `dev` profile [unoptimized + debuginfo] target(s) in 33.06s

$ cargo test -j 2 --lib device::atomic --manifest-path third_party/smithay/Cargo.toml
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test -j 2 --lib --manifest-path third_party/smithay/Cargo.toml
test result: ok. 83 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo clippy -j 2 --lib --manifest-path third_party/smithay/Cargo.toml -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.93s

$ LIBCLANG_PATH=/home/daniel/.cache/shellkit/lib PATH=/usr/lib/llvm-19/bin:$PATH cargo check -j 2
Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.26s

$ cargo test -j 2 -p shellkitd
test result: ok. 36 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Integridade da série com os três patches aplicados em clone limpo do pin:

```text
tmp clone diff SHA-256: 00a4d4e2755d6ae96a1de9da664b1adf41bcd1a44936ca8b6be454e73f045379
third_party diff SHA-256: 00a4d4e2755d6ae96a1de9da664b1adf41bcd1a44936ca8b6be454e73f045379
2 files changed, 182 insertions(+), 12 deletions(-)
```

## Interpretação prevista

- `NAO-RESOLVE` em qualquer ID: falha silenciosa em
  `drm_property_change_valid_get`. Se for blob, snapshot por valor/reciação pode
  ser correção cirúrgica; se for `FB_ID`, restaurar fielmente um FB de outro
  processo vira decisão de design, não patch local.
- ID resolvido com formato/dimensão/modo inesperado: reciclagem.
- Todos resolvem e são coerentes: cai a hipótese de ID morto; o próximo dado é
  `drm.debug=0x10` no kernel/dmesg.

Nenhuma execução em TTY foi feita pelo agente. Qualquer nova run depende de
autorização do dono e deve usar `RUST_LOG` com DEBUG e, se aceito,
`drm.debug=0x10`.

## Correção pós-run `055100`

A primeira run com o binário da sonda não produziu `restore-probe`: o guard
original `tracing::enabled!(DEBUG)` consulta o dispatcher do crate `tracing`,
mas o processo usa o logger global do crate `log` via bridge. A guard passou a
`tracing::log::log_enabled!(tracing::log::Level::Debug)`. O commit Smithay foi
amendado para `815e330e`; o patch 0003 tem SHA-256
`bdd378a589ba92b97c3a9313815bd4ccf6e215cd40259fd39789afa23db57bdd`; o novo
binário debug tem SHA-256
`10ac2388305e68373b99020ba28fcd84c1a01b4a14e689bf77054cedf307422a`. A run
`055100` permanece válida apenas para reproduzir os erros e os logs de etapa,
não para medir IDs/master. Detalhes:
`docs/evidence/M4/tty-20261213-055100-invalid-guard.md`.

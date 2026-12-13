# Revisão externa — M4 DRM/KMS teardown

## Pedido a Claude

Diagnostique os três erros abaixo e proponha **uma correção cirúrgica ou, se a evidência ainda não bastar, um único próximo diagnóstico decisivo**. Não execute nem solicite outra run em TTY física agora. Primeiro entregue o raciocínio e, quando aplicável, o patch/instrumentação.

Retorne, de forma separada:

1. **Fatos, inferências e incógnitas**, apontando qualquer erro nesta análise.
2. Para o atomic restore, a cadeia mais provável até o `EINVAL`, com arquivo:linha; não apresente uma hipótese como linha comprovadamente executada.
3. **Uma destas duas saídas:**
   - se já houver evidência suficiente: um unified diff mínimo, o invariante preservado e a validação esperada; ou
   - se não houver: o menor patch de instrumentação que discrimine as causas candidatas, sem alterar o comportamento do restore, e a interpretação antecipada de cada resultado. Isso ainda não será uma correção.
4. Análise independente de `DROP_MASTER EINVAL` e `openvt exit 8`: podem ser consequência, falhas independentes ou ambos; não presuma encadeamento causal. Indique o dado que falta para fechar cada um.
5. Riscos e comandos de verificação. Não proponha uma bateria de tentativas físicas.

## Contexto mínimo

- shellkit: compositor Wayland em Smithay; o teardown em questão não depende do Servo.
- shellkit HEAD: `29f6ae78e1a727656b61db93386b2b28e2178b2b`.
- Smithay: `1271a70068510f7e8bc8097649a287745e0592bb`, com apenas os dois patches incluídos em `source/smithay-patches/`.
- Última run física: `tty-20261212-194900`, 5 s, NVIDIA GA106, `nvidia-drm.modeset=Y`.
- Binário SHA-256: `048683f883379ddca07c85a7ea7b1824b5541d91893be232bb7a146ba83123cb`.
- O dono relatou console visualmente restaurado, GNOME responsivo e ausência das antigas colunas duplicadas. Isso **não** prova sucesso do request: o ioctl de restore falhou, e outro compositor pode refazer o modeset depois.

## As três falhas na mesma run

| Falha | Evidência |
|---|---|
| Atomic restore | `19:49:08.317599 DRM_IOCTL_MODE_ATOMIC ... = -1 EINVAL` |
| Drop master | `19:49:08.350332 DRM_IOCTL_DROP_MASTER ... = -1 EINVAL`, cerca de 32,7 ms depois |
| Launcher | `shellkitd/openvt finalizado com código 8` |

O trace cobre **somente a thread principal**. Não há ioctl em `card0` nessa thread entre os dois `EINVAL`. O `SET_MASTER` inicial antecede o attach do tracer. Não há trace das demais threads nem do processo pai `openvt`; portanto, perda de master entre as chamadas e o ramo exato do exit 8 não estão provados.

## Fatos estabelecidos

1. O encerramento normal não chama `DrmDevice::pause`: `DrmBackend::drop` suspende input, remove o source DRM, limpa outputs, destrói o dispositivo e só depois remove o source da sessão. Assim `AtomicDrmDevice::drop` encontra `active=true` e tenta restaurar o snapshot antes do `InternalDrmDeviceFd::drop` liberar master.
2. O request efetivamente enviado tem **20 objetos / 320 propriedades**. A decodificação corrigida encontra **0 imutáveis, 0 `DPMS`, 0 IDs desconhecidos**. Os patches já excluem somente propriedades imutáveis e `DPMS` legado.
3. Há **172 ocorrências sem `DRM_MODE_PROP_ATOMIC`** e 148 com o bit. Esse número é classificação, não evidência de culpa; filtrar essas propriedades não é uma correção aceita.
4. Os planes ativos 61 e 80 trazem `FB_ID=160`, com `CRTC_ID=72` e `CRTC_ID=91`, respectivamente. O shellkit criou nesta run os FBs 170, 173, 176 e 177; seus quatro `RMFB` tiveram sucesso antes do restore.
5. O snapshot guarda valores brutos de propriedades, não uma referência ao framebuffer. `FB_ID=160` é, portanto, uma pista concreta de ID potencialmente ausente/stale no momento do restore.
6. O request usa `ALLOW_MODESET` e falha atomicamente. A run não contém um `TEST_ONLY` que localize a propriedade ou o check rejeitado.
7. `openvt -s -w`, no pai, espera o filho e depois pode sair 8 tanto em `change_vt(consfd, vtstat.v_active)` quanto em `VT_DISALLOCATE`. O `main` do shellkit concluiu o caminho scriptado e retornou `Ok`; exit 8 não deve ser tratado automaticamente como status interno do compositor.
8. As métricas desta run curta preservam `frames_lost=null`, `drm_sequence_valid=false`, `jitter_source="vblank_timestamps"` e zero amostras de latência. Ela não é gate de latência.

## Hipótese mais forte para o restore — com uma correção importante

**Cadeia candidata:** se `FB_ID=160` não mais resolver no momento do commit, `drm_atomic_plane_set_property` chama `drm_atomic_set_fb_for_plane(state, NULL)` sem retornar erro imediato; como o plane continua com CRTC ativo, `drm_atomic_plane_check` pode rejeitar em `if (crtc && !fb) return -EINVAL`.

**O que a fonte não permite afirmar:** a versão anterior da hipótese dizia que um framebuffer “foreign” necessariamente falha o lookup por pertencer a outro DRM file. No core `v6.12.121` incluído aqui, `__drm_mode_object_find` consulta `dev->mode_config.object_idr`, e a checagem de lease não inclui `DRM_MODE_OBJECT_FB`. Logo, **“foreign” por si só não implica `NULL`**. Para sustentar essa cadeia é preciso provar que o ID 160 não resolve naquele instante; se resolver, esta explicação cai.

Também permanecem abertas rejeições em outros checks do core, em propriedades específicas e no driver. Não há evidência para atribuir o erro ao driver NVIDIA sem localizar o caminho.

Para `DROP_MASTER`, o core mostra `EINVAL` quando o arquivo não é o master atual, quando `dev->master` está ausente ou para um lessee. O ioctl atomic tem flag `DRM_MASTER`, cuja falha de permissão seria `EACCES`; ainda assim, não transforme isso em prova do estado de master 32,7 ms depois. Explique quais transições são possíveis e qual observação as distingue.

## Caminhos rejeitados / fora dos limites

- Não suprimir ou esconder os erros.
- Não filtrar `FB_ID`, todas as propriedades sem `DRM_MODE_PROP_ATOMIC`, nem criar filtros especulativos equivalentes.
- A antiga “escada de restauração” em três níveis foi rejeitada/revertida; não a ressuscite.
- Não alterar ordem de teardown, CRTC scheduling ou apresentação sem evidência causal.
- Não usar readback, `glReadPixels`, `glFinish` ou maquiar métricas.
- Não propor novo patch no Servo: ele não é necessário para estes três erros.

## Decisões que devem permanecer

- **ADR-0013:** sem novos patches no Servo no trabalho corrente.
- **ADR-0016:** geometria autoritativa permanece no Rust.
- **ADR-0017:** gate commit→present é p95 ≤ 2 intervalos a 60 Hz; alinhamento a vblank e composição reativa permanecem.
- Domicile é somente referência comportamental, não autoridade para mudar estas decisões.

## Mapa do pacote

Comece por `evidence/run-194900-excerpts.txt` e pelo resumo de `evidence/restore-decoded.txt`. Consulte código conforme necessário:

- `source/shellkitd/session.excerpt.rs`: pause/resume, ordem e testes de teardown.
- `source/smithay/device/atomic.rs`: snapshot e restore completos.
- `source/smithay/device/mod.rs`, `fd.rs`: pause/activate e master no drop.
- `source/smithay/surface/atomic.excerpt.rs`: `clear_state`/drop das superfícies.
- `source/linux-v6.12.121/`: checks, lookup, permissões e drop master, com URL e linhas originais.
- `source/openvt-v2.7.1/exit-8.excerpt.txt`: os dois caminhos de exit 8.
- `source/drm-rs-0.14.1/`: APIs `get_framebuffer`/`get_planar_framebuffer`, caso uma instrumentação as utilize.
- `reproducer/`: launchers atuais, apenas para referência; não é um pedido de execução.

Arquivos `*.excerpt.*` são recortes, não arquivos compiláveis. `restore-request.json` e `property-metadata.json` preservam todos os arrays do request e os metadados de todos os IDs usados; os hashes dos arquivos brutos originais estão nos excerpts.

Verificação autocontida do decoder:

```bash
python3 tools/decode_restore.py --output /tmp/restore-decoded.txt
cmp evidence/restore-decoded.txt /tmp/restore-decoded.txt
```

## Nota pós-revisão

A revisão externa recebida em 2026-12-13 corrigiu a hipótese acima: IDs não-resolvidos
são rejeitados antes do `plane_check`, por `drm_property_change_valid_get`; `MODE_ID`
e `GAMMA_LUT` também precisam ser sondados. A instrumentação resultante e as verificações
offline estão em `docs/evidence/M4/claude-review-20261213.md` e no patch
`patches/smithay/0003-drm-probe-restore-ids-and-master-state.patch`.

# M5 áudio — perfis/portas com nomes amigáveis (2026-12-17)

## Problema

O dono comparou o Quick Settings do GNOME com o nosso:

- GNOME: `HDMI / DisplayPort – GA106 High Defini…`,
  `HDMI / DisplayPort 2 – GA106 High Defi…`, `Saída de linha – Starship/Matisse HD A…`,
  `Saída digital (S/PDIF) – Starship/Matisse…`.
- Nosso: apenas `alsa_output.pci-0000_07_00.1.hdmi-stereo` e
  `alsa_output.pci-0000_09_00.4.analog-stereo`.

Causa: `pactl list sinks` só devolve os sinks habilitados pelo perfil ativo de
cada placa. As quatro opções do GNOME são portas/perfis de placa, não sinks.

## Fontes consultadas

- Domicile `0acdbada…`: `reading.ts:87-107,346-359` (`cardSchema`, `card()`),
  `audio.ts:75-83` (`AudioCard`), `request.ts:39-43,111-112`
  (`Request.Profile` → `pactl -- set-card-profile`),
  `shells/manganese/bar-modules/volume/src/Mixer.tsx:461-493`
  (seletor de modos da placa).
- Context7 `/pulseaudio/pulseaudio`: `pactl set-card-profile`,
  `pa_card_info`, `pa_card_profile_info2`, `pa_card_port_info`.
- Saída real: `audio-cards-20261217.json` e `audio-list-20261217.json`.

## Implementação

- `read_audio` passou a ler `cards` de `pactl -f json list`.
- `profile_nodes` escolhe, por porta disponível, o perfil de saída de maior
  prioridade (`port.profiles` ∩ `card.profiles`, `available=true`, `sinks>0`),
  e publica um nó `kind="profile"` com:
  - id `profile:<card>:<profile>`;
  - nome `porta legível — descrição da placa`;
  - `default=true` quando o perfil é o ativo da placa.
- Rótulos humanos: `HDMI / DisplayPort`, `Saída de linha`, `Saída digital
  (S/PDIF)`, derivados de `port.description` ou `port.type`.
- `set_audio_default_output` aceita o ID `profile:` e chama
  `pactl -- set-card-profile <card> <profile>`, relendo e exigindo o perfil ativo.
- Quick Settings mostra as quatro opções com nomes amigáveis, esconde os sinks
  ALSA brutos quando há perfis e marca ✓ somente no perfil da placa do sink
  default (correção do check duplo).
- Volume/mudo continuam ligados ao sink real; o seletor apenas troca a rota.

## Evidência bruta

`audio-profiles-nested-run2-20261217.log:8` mostra no snapshot real:

```text
profile:alsa_card.pci-0000_07_00.1:output:hdmi-stereo
  name="HDMI / DisplayPort — GA106 High Definition Audio Controller"
profile:alsa_card.pci-0000_07_00.1:output:hdmi-stereo-extra1
  name="HDMI / DisplayPort 2 — GA106 High Definition Audio Controller"
profile:alsa_card.pci-0000_09_00.4:output:analog-stereo+input:analog-stereo
  name="Saída de linha — Starship/Matisse HD Audio Controller"
profile:alsa_card.pci-0000_09_00.4:output:iec958-stereo+input:analog-stereo
  name="Saída digital (S/PDIF) — Starship/Matisse HD Audio Controller"
```

Gates:

- `audio-profiles-services-tests-20261217.log`: services 3/3 e RPC idempotente
  do perfil ativo 1/1.
- `audio-profiles-react-20261217.log`: React 21/21.
- `audio-profiles-sdk-ci-20261217.log`: VERDE (typechecks, builds, import/render).
- `audio-profiles-clippy-20261217.log`: escopo concluído sem erro.
- `audio-profiles-fmt-gate-20261217.log`: VERDE.
- `audio-profiles-api-check-20261217.log`: 529 ok, 0 falhas.
- `audio-profiles-diff-check-20261217.log`: sem saída, exit 0.

## Aceite

O dono retestou o bundle reconstruído (`audio-profiles-final-20261217.log`) e
aprovou: **“agora está aprovado”** (`audio-profiles-approval-20261217.txt`).
Isso cobre as quatro saídas com nomes amigáveis, o ✓ único e o slider sem tremor.

## Honesto

Nenhum comando `set-card-profile` não idempotente foi executado pelo agente: o
teste RPC reaplicou somente o perfil já ativo. A troca efetiva de perfil cabe ao
dono pela UI; o aceite registrado é visual/funcional da lista e do seletor.

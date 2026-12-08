# ADR-0014: Camadas de DX — capacidades primeiro, componentes opcionais
Status: ACEITO (decisão do dono do produto ao solicitar esta camada)
Contexto: SPEC 7.2/7.3/7.4 definem hooks/convenções/cobertura, mas não a camada que torna o
SDK júnior-friendly (presets, componentes prontos, slots, headless, escape hatches, mock parity).
Decisão: adotar docs/SDK-DX.md como contrato: 3 camadas sobre o mesmo contrato; catálogo de
componentes prontos mapeado aos hooks 7.2; MockDesktop parity; gates de DX mensuráveis (§7).
Alternativas: só hooks (rejeitada: júnior teria que reimplementar barra/launcher/etc);
API separada por camada (rejeitada: vira APIs paralelas).
Consequências: packages/react implementa as 3 camadas; DX é JS/TS puro, sem patch Servo
(ADR-0013); cobertura da seção 1 do SPEC não pode encolher; congela em M7.

## Emenda v2 (2026-12-08, decisão humana — briefing da trilha JS)

A v1 punha o catálogo de **componentes prontos** como contrato. A v2 do
`docs/SDK-DX.md` (já no disco, complementar a SPEC 7.1–7.4) inverte a ênfase:

- **O contrato é o catálogo de capacidades (§3 do SDK-DX v2):** toda capacidade
  tem função imperativa pública (`getInstalledApps()`) **e** hook reativo
  (`useApps()`) sobre o MESMO core/store, com `status`/`supported`/`has*()`.
  Tipos de domínio gerados do `shellkit-protocol` (ts-rs), não escritos à mão no JS.
- **Componentes prontos (§4) são camada fina opcional, headless-first:** nenhum
  é o único acesso a uma capacidade; todo componente é construível do zero com
  as funções/hooks. Presets deixam de ser contrato e viram conveniência.
- **Lógica é do dev:** Context API, providers próprios, estado local e efeitos
  são liberados e esperados; não se impõe provider único. O contexto do
  `@shellkit/react` é opcional (sem ele, funções/hooks usam o shell padrão).
- **Gate novo:** um example **from-scratch** entrega um desktop completo usando
  APENAS funções/hooks + componentes próprios do dev (zero prontos), ao lado do
  `minimal` (preset). Paridade do MockDesktop cobre TODA função/hook do §3.
- **[P] do §3** (mídia MPRIS, captura, portais, lugares, drag-and-drop) só entra
  no contrato por novo ADR; ficam fora desta implementação.
- Escape hatch tipado: `shell.rpc(rota, args)` para o que não estiver no catálogo.

Consequências da emenda: o `packages/react` iniciado no P1 passo 5
(provider-first) é refeito capacidades-first; os passos 5–10 do P1 retomam
depois da trilha JS, consumindo o SDK novo (shell-ui vira o example minimal).
Sem patch Servo (ADR-0013); nada upstream (ADR-0010). Congela em M7.
# ADR-0014: Camadas de DX e componentes prontos como contrato
Status: ACEITO (decisão do dono do produto ao solicitar esta camada)
Contexto: SPEC 7.2/7.3/7.4 definem hooks/convenções/cobertura, mas não a camada que torna o
SDK júnior-friendly (presets, componentes prontos, slots, headless, escape hatches, mock parity).
Decisão: adotar docs/SDK-DX.md como contrato: 3 camadas sobre o mesmo contrato; catálogo de
componentes prontos mapeado aos hooks 7.2; MockDesktop parity; gates de DX mensuráveis (§7).
Alternativas: só hooks (rejeitada: júnior teria que reimplementar barra/launcher/etc);
API separada por camada (rejeitada: vira APIs paralelas).
Consequências: packages/react implementa as 3 camadas; DX é JS/TS puro, sem patch Servo
(ADR-0013); cobertura da seção 1 do SPEC não pode encolher; congela em M7.
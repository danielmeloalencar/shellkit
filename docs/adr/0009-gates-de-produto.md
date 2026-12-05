# ADR-0009 — Gates de produto e catálogo público como gate
Status: ACEITO (decisão do humano, 2026-12-05)
Contexto: o spec mede jitter (S3), mas não fixa alvo de latência ponta-a-ponta nem
gate de memória; o catálogo de hooks não é gate explícito; os riscos de mecanismo
(input sob transform, release de buffer, época, pacing) não estão nos critérios do
S4b; a restrição 2 não define o fluxo quando o orçamento de patch estoura.
Decisão: adotar as cinco adições — SPEC 7.3 (catálogo é gate), SPEC 6.x (latência),
SPEC 6.y (memória/fds), critérios extras do S4b e texto final da restrição 2 — com
os itens correspondentes no ROADMAP (M2, M3, M5, M7, M8 e nota do G3).
Alvos numéricos de latência são decisão de produto do humano. Teto de RSS será
fixado por ADR somente após a primeira medição real (M2); até lá o gate é
"sem crescimento", nunca um número estimado.
Alternativas: manter apenas jitter (rejeitada: "sem lag" e "leve" ficariam sem gate).
Consequências: gates mais fortes; nenhum número estimado vira gate antes de medido;
estouro de orçamento vira decisão do humano, nunca rebaixamento silencioso.
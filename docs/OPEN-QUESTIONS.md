# OPEN-QUESTIONS

Dúvidas de produto e decisões humanas (R6). Enquanto pendentes, seguir com a
opção reversível mais barata, registrada na coluna "Provisão".

| ID | Pergunta | Impacto | Provisão (opção reversível) | Status |
|---|---|---|---|---|
| OQ-1 | ADR-0001: qual leitura da restrição 1 vale — conservadora (clientes dentro da cena web) ou camadas no Rust com descritor de efeitos? | Gate G1: S4b não começa sem decisão humana | Leitura conservadora vale (spec 2.1); S4a concluído: rota A GO condicional (`docs/spikes/S4a/REPORT.md`) | PROPOSTO em `docs/adr/0001-leitura-restricao-1.md` — humano decide |
| OQ-2 | ADR-0002: licença do shellkit (Servo é MPL-2.0, Smithay MIT) | Gate G1: antes do primeiro código do `shellkitd` | Proposta: Apache-2.0 para código original; patches a montante seguem a licença do destino | PROPOSTO em `docs/adr/0002-licenca.md` — humano decide |
| OQ-3 | `sudo` exige senha nesta máquina: se o build do Servo precisar de pacotes apt ausentes (lista em `docs/evidence/S0/servo-apt-packages.txt`), quem instala? | Builds padrão do Servo (com GStreamer) e do anvil (com `udev`) | Contornado no S0: Servo com `--features default_base` (sem media) e anvil sem `udev` — S0 PARCIAL, não NO-GO. Comandos exatos: `docs/spikes/S0/REPORT.md` | PENDENTE — humano (opcional: torna S0 GO) |
| OQ-4 | ADR-0005: estratégia de CI do compositor (winit aninhado com GL por software vs. VM com GPU virtual — ambas NÃO VERIFICADAS) | Fim do M0 | Esta máquina tem sessão Wayland ativa e Mesa; smallvil abriu aninhado (S0); GL por software continua NÃO VERIFICADO | PROPOSTO em `docs/adr/0005-ci-compositor.md` — humano aprova |
| OQ-5 | Aceitação upstream da rota A exige abrir issue/discussão no servo/servo antes de codar (SPEC 5.1). Há conta GitHub/`gh` autenticado neste ambiente? | Plano de upstream do S4a | **RESOLVIDO 2026-12-05:** `gh` autenticado (conta `danielmeloalencar`); a issue sai na sessão 2, após ADR-0001 aprovado | RESOLVIDO |
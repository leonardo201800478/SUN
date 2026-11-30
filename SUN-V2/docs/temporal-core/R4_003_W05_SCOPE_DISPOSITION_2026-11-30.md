# R4-003 — disposição de escopo W05 / FUP-01

**Data:** 30/11/2026
**Finding:** R4-003 / W05 — rastreabilidade R2-T06/T15 e comparabilidade P-A/P-D
**Estado:** CLOSED — PARTIAL, ACCEPTED LIMITATION (owner decision 30/11/2026)
**R1/R2:** inalterados
**Produção CHRONOS/V2:** não autorizada

## 1. Pergunta a resolver

R4-003 não é um defeito único do algoritmo W05. É uma pendência de rastreabilidade/comparabilidade: a matriz FUP-01 cobre o contrato observável compartilhado, mas não demonstra equivalência um-a-um para todos os 80 testes R2-T06 e todos os casos R2-T15.

A pergunta correta é se as lacunas restantes pertencem ao contrato W05 comparável e devem receber testes adicionais, ou se são estados/operações sem contraparte no modelo P-D e precisam permanecer explicitamente NOT COMPARABLE / OUT OF SCOPE.

## 2. Evidência já existente

A matriz `R3_FUP01_W05_TRACEABILITY.md` inventaria os 80 métodos R2-T06 e os casos R2-T15 aplicáveis a W05. Ela distingue Direct, Partial, Absent e Out of scope, e registra as limitações por operação e formato de estado.

A cobertura comparável inclui, entre outros:

- publicação/admissão, progresso do proprietário, microstep e limites de orçamento;
- safe horizon, conjunto de participantes, conversões racionais exatas e divergência de watermark;
- fronteira A(E), cancelamento C/D, cancelamentos admitidos e arbitragem antes do fechamento de W;
- dispatcher atrasado, generation replacement, fencing de geração antiga e proteção de geração Dispatched;
- fechamento de watermark e rejeição de eventos Scheduled em D=W ou D<W;
- projeção de lifecycle comparável `close_watermark → Claimed → Dispatched → Completed`;
- rejeição atômica de containers/entries/cancelamentos malformados cobertos por fixtures nomeadas;
- corpus W05 e equivalência Linux/Windows dos artefatos para o SHA/CI registrados na própria matriz.

P-D é comparado diretamente com P-A; apenas testes explicitamente identificados como `matches_r2` comparam P-A diretamente com R2. Não inferir equivalência P-D↔R2 por transitividade quando as pré-condições/estados não são idênticos.

## 3. Lacunas que devem permanecer explícitas

| Lacuna | Classificação | Motivo para não fabricar equivalência |
|---|---|---|
| `Failed` em P-D | NOT REPRESENTED / NOT COMPARABLE | P-D não possui esse estado e a API W05 não define transição para Failed. Falha com efeitos parciais e recovery pertencem aos contratos W08/W09/TransactionBook, não devem ser atribuídos ao scheduler W05. |
| `claim_next()` sem watermark | CANDIDATE-LOCAL / NOT COMPARABLE | É um primitivo exploratório P-D, não o claim lógico R2/P-A. Dispatch/completion rejeitam esse caminho sem W; não promovê-lo a operação equivalente. |
| `schedule_microstep` | NOT COMPARABLE | R2 expõe operação sem contraparte direta no P-D contextual. Não criar operação fictícia apenas para aumentar a contagem de equivalência. |
| Identidade de profile e wrappers/clock-domain do R2 | NOT REPRESENTED em P-D | O modelo P-D não contém o mesmo tipo/campo. Rejeições específicas de profile ou wrapper não podem ser declaradas como parity sem representação semântica correspondente. |
| Algumas combinações malformed-book/descriptor e lifecycle | PARTIAL / ABSENT | A matriz nomeia os testes cobertos e os casos sem correspondência um-a-um; não extrapolar uma fixture para todas as operações. |

Os casos R2-T15 de TransactionBook, ResourceLedger, snapshot/IRQ acknowledge, replay e fronteiras de irreversibilidade permanecem com W08/W09/T11. Não ampliar W05 para absorver outros contratos.

## 4. Decisão técnica proposta

1. Manter FUP-01 e R4-003 como **PARTIAL**, não PASS e não equivalência integral.
2. Considerar atendida a rastreabilidade das operações W05 que têm contraparte observável e semântica comum demonstrada, conforme a matriz e os testes nomeados.
3. Preservar Failed, claim_next sem W, schedule_microstep e tipos ausentes como NOT REPRESENTED / NOT COMPARABLE.
4. Não adicionar enum Failed, API schedule_microstep, identidade de profile ou claim global artificial ao P-D durante R4 sem contrato, transição e semântica independentes.
5. Não reabrir o escopo de R3 para criar equivalência cosmética com R2.
6. Se o responsável exigir paridade integral, abrir novo trabalho com escopo/contratos próprios e critérios de aceite antes de alterar o modelo.

## 5. Critérios para encerrar a pendência de governança

R4-003 foi encerrado como **PARTIAL — ACCEPTED LIMITATION** por decisão explícita do responsável em 30/11/2026. A condição de revisão independente adicional foi dispensada pelo responsável para evitar repetição de findings já conhecidos. Permanecem obrigatórios os seguintes limites:

- a matriz cobre os casos W05 aplicáveis identificados e preserva as lacunas sem equivalência artificial;
- o responsável aceita explicitamente as limitações listadas;
- README, ROADMAP, closeout e matriz mantêm o status PARTIAL e não declaram equivalência integral;
- a decisão permanece vinculada às evidências, testes e CI já registradas, sem transferir resultados para SHAs não validados.

A decisão encerra a pendência de governança como **CLOSED — PARTIAL, ACCEPTED LIMITATION**. A limitação técnica permanece e só deve ser reaberta por evidência nova ou mudança de escopo.

## 6. Limites

- A matriz W05 não prova fase elétrica, precedência física ou microtiming SMS.
- W06 permanece UNKNOWN; W07 permanece UNKNOWN/BLOCKED.
- Benchmarks Python não validam Rust, runtime CHRONOS, hardware, frame pacing ou input-to-photon.
- R1 v0.3.18 e R2 permanecem imutáveis.
- Nenhum código de produção CHRONOS/V2 é autorizado antes de R5.

**Conclusão:** não há justificativa para transformar artificialmente os casos ausentes em PASS. A rastreabilidade dos casos comparáveis está encerrada; as lacunas permanecem NOT COMPARABLE e foram aceitas formalmente pelo responsável. R4 está CLOSED — APPROVED WITH ACCEPTED LIMITATIONS; R5 permanece BLOCKED.


## 7. Aceite explícito do responsável — closeout (30/11/2026)

O responsável aceita a disposição PARTIAL e encerra R4-003 sem exigir nova revisão Gemini. O aceite não altera a matriz, não cria contraparte para operações ausentes e não promove os casos NOT REPRESENTED / NOT COMPARABLE a PASS.

**Status final:** `CLOSED — PARTIAL, ACCEPTED LIMITATION`. A lacuna permanece registrada para eventual trabalho futuro somente se um contrato/escopo novo exigir paridade adicional.

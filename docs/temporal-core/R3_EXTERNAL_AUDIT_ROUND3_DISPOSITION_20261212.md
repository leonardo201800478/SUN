# SUN V2 — disposição da auditoria externa R3 (rodada 3)

**Data do parecer recebido:** 12/12/2026
**Snapshot solicitado e auditado:** `b6acdeb1f4cd0e1649b59bc714a57073e2c82266`
**Resultado:** `INCONCLUSIVE — INSUFFICIENT ACCESS / DELIVERY BLOCKED`
**Gate R3:** `HOLD / NOT APPROVED`
**R4:** `NOT STARTED`
**R5:** `NOT APPROVED`
**Seleção arquitetural:** `NO CANDIDATE SELECTED`

## 1. Decisão executiva

A terceira rodada não concluiu a auditoria técnica. O revisor recebeu o índice do lote complementar e apenas uma parte truncada do bundle `temporal-history-r4-r5-and-research`. Os seis bundles técnicos restantes não chegaram como conteúdo legível. O relatório confirma que nenhum código Rust (`.rs`) ou Python (`.py`) foi efetivamente inspecionado nesta rodada.

O resultado é uma **falha de entrega/ingestão**, não um defeito técnico confirmado no SUN. Não há base para aprovar ou reprovar tecnicamente P-A/P-D/P-E, a ponte Z80/barramento, WAIT/IRQ/NMI, nem a independência de implementação R2/R2-B a partir deste envio.

Esta disposição não fecha R3, não seleciona candidato, não inicia R4/R5 e não autoriza código de produção CHRONOS/V2.

## 2. Cobertura efetivamente declarada pelo auditor

| Material | Estado | Evidência declarada |
|---|---|---|
| Índice do lote 2 | `READ FULLY` | Índice dos sete bundles recebido integralmente. |
| Bundle `temporal-history-r4-r5-and-research` (cópia 1) | `READ PARTIALLY` | 14 documentos lidos integralmente; o 15º foi interrompido por truncamento; o bundle continha 40 documentos segundo seu índice interno. |
| Segunda cópia do bundle histórico | `READ PARTIALLY / DUPLICATE` | Duplicata do mesmo material, truncada ainda mais cedo; não constitui cobertura adicional. |
| `crates-vdp-z80` | `NOT RECEIVED / NOT READ` | Ausente do payload legível. |
| `benchmarks-implementation` | `NOT RECEIVED / NOT READ` | Ausente do payload legível. |
| `benchmarks-tests` | `NOT RECEIVED / NOT READ` | Ausente do payload legível. |
| `r2-independent-reference` | `NOT RECEIVED / NOT READ` | Ausente do payload legível. |
| `r2b-derived-candidate` | `NOT RECEIVED / NOT READ` | Ausente do payload legível. |
| `governance-r0-r3-closeouts` | `NOT RECEIVED / NOT READ` | Ausente do payload legível. |

A lista de 14 documentos lidos e as referências extraídas estão no relatório original da rodada 3. A leitura parcial do bundle histórico não autoriza conclusões sobre os arquivos restantes.

## 3. Método e resultados

- **Inspeção estática:** limitada ao índice e aos 14 documentos históricos lidos integralmente, mais um documento parcialmente lido. Nenhum fonte Rust ou Python foi recebido.
- **Execução:** `NOT RUN`. Nenhum compilador Rust, interpretador Python ou suíte de testes foi executado pelo auditor.
- **Validação criptográfica independente:** `NOT VERIFIED`. Os hashes mencionados foram lidos dos cabeçalhos/índice; não houve cálculo independente sobre os bytes brutos.
- **Hardware físico:** `NOT RUN / UNKNOWN`.

O auditor não emitiu parecer de aprovação técnica e declarou expressamente não poder atestar a ponte Z80/barramento, WAIT/IRQ/NMI, P-A/P-D/P-E ou R2/R2-B.

## 4. Reavaliação dos findings anteriores

| Finding | Disposição após a rodada 3 | Justificativa |
|---|---|---|
| F-AUD2-01 — divergência documental de SHA-256 | `OPEN — NOT VERIFIED` | A rodada não recalculou hashes. Os digests do índice não equivalem a validação criptográfica independente. |
| F-AUD2-02 — addenda históricos R4/R5 | `PARTIAL — NOT FULLY REASSESSED` | Alguns documentos históricos foram lidos, mas o bundle foi truncado e não houve reconciliação integral da governança. Preservar histórico; não reescrever addenda. |
| F-AUD2-03 — cobertura técnica parcial/ausência de execução | `CONFIRMED AS AUDIT-DELIVERY LIMITATION` | Os seis bundles técnicos não foram recebidos e não houve execução. Isso confirma a limitação de acesso desta rodada, não um defeito do código. |

## 5. Artefato correto disponível no GitHub

O problema de entrega pode ser contornado sem reconstruir ou anexar sete arquivos grandes. O próprio GitHub Actions gerou um pacote-fonte exato para o snapshot auditado:

- Repositório: https://github.com/leonardo201800478/SUN
- Branch: `main`
- SHA: `b6acdeb1f4cd0e1649b59bc714a57073e2c82266`
- Workflow: [CI #48894568219](https://github.com/leonardo201800478/SUN/actions/runs/48894568219)
- Job `R3 audit source package (exact commit)`: `SUCCESS`
- Artifact: `sun-v2-r3-source-b6acdeb1f4cd0e1649b59bc714a57073e2c82266`
- Artifact ID: `16578743908`
- Tamanho do artefato externo: `6,007,694 bytes`
- Digest reportado pela API de artefatos do GitHub: `sha256:1245b6de1524df389f048103423fbcb0efa24039dfb6858c45d321b119492615`
- Download do artefato: https://api.github.com/repos/leonardo201800478/SUN/actions/artifacts/16578743908/zip
- Árvore do snapshot: https://github.com/leonardo201800478/SUN/tree/b6acdeb1f4cd0e1649b59bc714a57073e2c82266/SUN-V2

O artefato está associado pelo GitHub ao evento `push`, branch `main` e HEAD exato `b6acdeb1f4cd0e1649b59bc714a57073e2c82266`. A existência do artefato e o sucesso do job não provam que o auditor externo o baixou, abriu ou leu.

**Retenção informada pelo GitHub:** até 10/01/2027. Se expirar antes da auditoria, regenerar o pacote a partir do mesmo SHA imutável, sem alterar o alvo da avaliação.

## 6. Estratégia obrigatória para a próxima entrega

1. Não reenviar as cópias truncadas nem dividir manualmente os mesmos bundles antigos como primeira opção.
2. Entregar ao auditor o link direto do artefato GitHub acima e o link da árvore do commit imutável.
3. Solicitar confirmação explícita de download, abertura e leitura do pacote. O índice sozinho não conta como recebimento.
4. Exigir uma matriz arquivo a arquivo com `NOT SENT`, `SENT`, `RECEIVED`, `READ PARTIALLY`, `READ FULLY`, `NOT VERIFIED` ou `BLOCKED`.
5. Priorizar inspeção integral de:
   - `SUN-V2/crates/chronos-time`
   - `SUN-V2/crates/observability`
   - `SUN-V2/crates/bus-core`
   - `SUN-V2/crates/chronos-coordinator`
   - `SUN-V2/crates/sms-memory`
   - `SUN-V2/crates/sms-psg`
   - `SUN-V2/crates/sms-vdp`
   - `SUN-V2/crates/z80-bus-adapter`
   - `SUN-V2/crates/z80-chronos-bridge`
   - `SUN-V2/crates/z80-core`
   - `SUN-V2/benchmarks/r3/` (implementações, testes, fixtures, corpora e runners)
   - `SUN-V2/verification/r2_reference/`
   - `SUN-V2/verification/r2b_candidate/`
   - workflows e documentos normativos/closeouts em `SUN-V2/docs/`.
6. Se o auditor não puder acessar o artefato GitHub, enviar um único grupo por vez, com confirmação de recebimento e leitura antes do próximo grupo. Fragmentar apenas o material que exceder a capacidade, preservando caminho, SHA-256, tamanho original, snapshot e numeração das partes.
7. Não alterar o SHA auditado durante a revisão. Correções posteriores exigem branch/PR, merge e novo SHA de auditoria.

## 7. Critério de retomada e encerramento de R3

R3 permanece `HOLD` até que exista cobertura integral ou justificadamente delimitada dos artefatos críticos, análise dos protótipos e oráculos, consistência contrato/modelo/implementação, findings dispostos, evidência de CI/testes vinculada aos SHAs exatos, matriz final de cobertura e parecer adversarial suficientemente completo.

O resultado final poderá ser `PASS`, `PASS WITH LIMITATIONS`, `FAIL` ou `INCONCLUSIVE`. Não converter falha de entrega em PASS ou FAIL técnico.

Após o parecer independente completo, o responsável registra decisão formal e closeout R3 no SHA correspondente. **Somente depois da aprovação formal de R3 e da autorização de início já concedida nesta continuidade, iniciar R4.** R4 deverá revisar adversarialmente R1, R2, o dossiê R3 e os riscos arquiteturais vigentes. R5 continua dependente de R4 aprovado. Nenhuma produção CHRONOS/V2 antes de R5 vigente aprovado.

## 8. Estado final desta disposição

- R0: `APPROVED`.
- R1 v0.3.22: `APPROVED`.
- R2 v0.3.22: `APPROVED`.
- R3: `HOLD / NOT APPROVED`.
- R4: `NOT STARTED`.
- R5: `NOT APPROVED`.
- P-A/P-D/P-E: nenhum candidato selecionado.
- W05/FUP-01: `PARTIAL`, conforme limites ratificados.
- W06: `UNKNOWN`.
- W07: `UNKNOWN / BLOCKED`.
- W09: `CANDIDATE-LOCAL`.
- C16: `SYNTHETIC_EXPERIMENT`; CPU-time `SKIPPED`.
- Produção CHRONOS/V2: bloqueada até R5 vigente aprovado.


---

## Addendum — disposição operacional posterior (12/12/2026)

O parecer INCONCLUSIVE permanece fiel ao que o auditor recebeu: não houve leitura dos seis bundles técnicos nem execução. Ele não é convertido em PASS, FAIL ou finding técnico. Pela política atual do responsável, não será solicitado novo acesso externo durante a fase. A lacuna técnica mensurável de C16 foi fechada por campanha interna vinculada ao SHA `1dce14e51407ff74855a020784a139cd29817b9b` / CI #48930902013. A necessidade de inspeção externa será reavaliada somente ao final de R4 e apenas se houver risco material que a revisão interna não consiga resolver.

# Disposição do responsável — continuidade de RestoreRegistry (R2-RA-009)

**Data:** 2026-12-10  
**Autoridade normativa relacionada:** R1 v0.3.22, §16.11.9  
**Escopo:** modelo de referência Python R2; composição T11/T12.  
**Classificação:** decisão de governança do proprietário; não altera contrato normativo nem reabre o Gate R2.

## 1. Decisão explícita

O responsável aceita que `RestoreRegistry` seja o estado imutável de continuidade pertencente ao proprietário/chamador da operação de restore.

A responsabilidade do proprietário é preservar e transportar a registry retornada por cada operação `restore()` bem-sucedida, fornecendo a continuidade atualizada às operações seguintes e à ponte T11/T12. O registro não é uma credencial criptográfica nem um armazenamento autenticado.

A decisão é compatível com R1 v0.3.22 §16.11.9: o contrato exige identidade estável de operação, retry idempotente para o mesmo snapshot e linha causal pai, rejeição de reutilização divergente e identidade distinta para forks independentes; a representação concreta e o mecanismo de geração/fornecimento do identificador permanecem fora do contrato.

## 2. Garantias e limites aceitos

1. **Continuidade sob proprietário confiável:** a garantia de detectar reutilização de `restore_operation_id` depende de o chamador preservar e reapresentar a registry completa e atualizada.
2. **Imutabilidade por valor:** cada restore bem-sucedido retorna uma nova registry; o chamador deve substituir a versão anterior pela versão retornada.
3. **Retry idempotente:** com a registry correta, o mesmo `restore_operation_id`, snapshot imutável e linha causal pai retorna a mesma linha restaurada, sem novo fork.
4. **Reutilização divergente:** com a registry correta, reutilizar o ID com snapshot ou linha pai divergente é rejeitado antes de mutação.
5. **Composição T11/T12:** a ponte recebe a registry proprietária e exige que o registro de operação informado seja membro dela, além de validar a identidade do snapshot e a linha filha derivada.
6. **Limite explícito:** perda, truncamento, rollback, substituição por registry antiga/vazia ou fabricação deliberada da registry pelo próprio chamador não são detectáveis nem cobertos por este modelo de confiança.
7. **Sem endurecimento criptográfico:** não se exige MAC, assinatura, chave, serviço externo, banco persistente, contador global ou mecanismo anti-rollback. Esses mecanismos seriam uma mudança de escopo e exigiriam decisão e contrato próprios.

## 3. Disposição de R2-RA-009

**Decisão do proprietário: ACEITO COM LIMITE DE CONFIANÇA EXPLÍCITO.**

O finding deixa de ser blocker arquitetural sob a premissa de proprietário confiável e continuidade correta da registry. A implementação candidata da PR #1626 permanece responsável por:
- exigir registry explícita em `restore()`;
- validar a registry integralmente;
- retornar registry atualizada em restore novo;
- preservar a mesma registry em retry idempotente;
- exigir membership do registro na ponte T11/T12;
- rejeitar registry estruturalmente inválida, registro ausente e associações divergentes.

A decisão não declara a PR integrada, não substitui revisão independente e não transfere resultados de CI entre SHAs.

## 4. Evidência e proveniência

- PR candidata: [#1626](https://github.com/leonardo201800478/SUN/pull/1626).
- CI [#48188765179](https://github.com/leonardo201800478/SUN/actions/runs/48188765179): sucesso no SHA de código/testes `6b143368ade5d9cbd94b73497b5ca0d51693fe04`; R2 primário 427/427, 85/85 mutantes KILLED; R2-B derivado 411/411, 26/26 mutantes KILLED; worktree limpo.
- A execução acima não valida automaticamente os commits documentais posteriores até o HEAD atual da PR `bdba7c5f60dea3635579dd26f01ed6dee142d148`. A CI deve ser vinculada ao SHA atual antes de qualquer integração.
- Os jobs Rust workspace, PowerShell, V1 isolation, R3, PSG e workflow validation foram SKIPPED nessa execução; não são PASS.
- A main atual no momento desta disposição é `a71529e8bcecff58b70e60e1941d698cc00b31e0`.

## 5. Estado dos gates e próximos passos

- R0, R1 v0.3.22 e R2 v0.3.22 permanecem APROVADOS conforme seus closeouts canônicos.
- Esta decisão é um esclarecimento de governança/hardening posterior ao closeout R2; não reabre nem altera retroativamente o gate.
- R3 permanece HOLD; R4 não iniciado; R5 não aprovado.
- Nenhum código de produção CHRONOS/V2 é autorizado antes de R5.
- A PR #1626 deve ser reconciliada com a main atual, receber CI no HEAD exato e revisão independente da fronteira de confiança e dos testes discriminantes antes de integração.
- A PR #1617 e seus achados de identidade devem ser tratados como follow-up pós-closeout, sem reclassificar o estado aprovado de R2.

## 6. Terminologia

Usar **registry-backed / owner-maintained continuity** e **deterministically derived causal-line identity**. Não descrever os registros como “cryptographically authenticated”, “tamper-proof” ou equivalentes: SHA-256 deriva identidade determinística, mas não autentica um chamador nem impede rollback da registry.

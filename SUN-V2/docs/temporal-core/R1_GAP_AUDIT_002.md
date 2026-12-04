# R1 — auditoria de lacunas de snapshot, replay e admissão

**Data:** 2026-12-04  
**Estado:** AUDITORIA PARCIAL — R1 v0.3.19 DRAFT / NÃO APROVADO  
**Baseline histórica:** R1 v0.3.18, SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`  
**Governança:** R0 APROVADO; R1 EM ELABORAÇÃO — NÃO APROVADO; R2–R5 NÃO APROVADOS.

## 1. Emendas incorporadas ao rascunho v0.3.19

### R1-AUD-006 — publicação de deadline no progresso do proprietário

- **Origem:** issue #1409 e PR #1408 (fechada sem merge; branch histórica).
- **Problema:** a exceção D=P_owner com microstep não definia claramente o progresso dos participantes não proprietários nem separava conjuntos de participantes por classe.
- **Correção no draft:** §3.4, §16.1 item 15, §16.5.14 e C06 distinguem `deadline_publish` de `deadline_cancel`. D deve ser estritamente maior que P_d de todo participante não proprietário; somente D=P_owner admite microstep explícito se W ausente ou W<D. D<=W permanece LateInput. Cancelamento continua usando A(E) completo da classe `deadline_cancel`.
- **Limite:** a regra é uma decisão lógica de contrato, não fase física. O código/testes R2 da PR #1408 não foram transplantados.
- **Estado:** INCORPORADO AO RASCUNHO; requer revisão independente e aprovação R1.

### R1-AUD-007 — composição snapshot/replay e cursor

- **Origem:** issue #1439.
- **Problema:** snapshot model preserva `input_cursor`, enquanto replay model preserva accepted inputs/ordem/applied IDs; os testes históricos não demonstram composição atômica entre ambos.
- **Correção no draft:** §16.10 item 11 exige snapshot/replay como composição causal única, com ROM/hash, perfil, estado inicial, versão de contrato/modelo, sequência ordenada de inputs, digest, cursor e identidade de linha causal; o artefato pode conter ou referenciar log imutável/versionado, mas capture/restore são atômicos.
- **Estado:** REQUISITO NORMATIVO PROPOSTO; R2-T11/T12 ainda precisam de teste composto real. Issue permanece aberta.

### R1-AUD-008 — retry idempotente versus fork de restore

- **Origem:** issue #1435.
- **Problema:** duas restaurações idênticas do mesmo snapshot/ciclo podem produzir tokens indistinguíveis; o contrato não distinguia retry de fork independente.
- **Correção no draft:** §16.11.9 define `restore_operation_id`: mesma identidade + mesmo snapshot/linha pai é retry idempotente e retorna a mesma linha; identidade diferente cria `causal_line_id` distinto. Tokens, deadlines, transações, eventos e entradas são escopados à linha. Snapshot imutável pode ser reutilizado em forks.
- **Limite:** representação concreta do identificador permanece em aberto; não escolher UUID, contador global ou codec.
- **Estado:** REQUISITO NORMATIVO PROPOSTO; requer revisão e teste independente em R2.

### R1-AUD-009 — snapshot do ciclo WAIT/TW

- **Origem:** issue #1456.
- **Problema:** R2-T09 modela WAIT/TW, mas R2-T11 não preserva `WaitCycle` completo; `wait_source` textual é insuficiente.
- **Correção no draft:** §16.10 item 10 exige fonte separada (`automatic_tw`, `external_wait`, `fixture_wait`), orçamentos TW requeridos/consumidos, amostragens, estado, próximo ponto e token/progresso.
- **Estado:** REQUISITO R1 EXPLÍCITO; R2 snapshot model permanece incompleto e deve ser revalidado depois de R1.

### R1-AUD-010 — payloads de CPU/VDP/PSG e consistência de INT acknowledge

- **Origem:** issues #1460 e #1463.
- **Problema:** R2-T11 não cobre CPU/microsequência, VDP, PSG, estado integral de IRQ/EI delay/transições; combinações inalcançáveis de acknowledge INT podiam ser aceitas no snapshot model.
- **Correção no draft:** §16.10 item 9 exige payload tipado/versionado de cada componente no mesmo corte; item 12 exige preservar IFF/EI delay/transições/acknowledge e rejeitar combinações impossíveis. `UnsupportedSnapshot` permanece obrigatório quando presença/fronteira física é UNKNOWN.
- **Limite:** payloads R2 devem ser abstratos/versionados, sem importar código V1/V2 ou inventar estado físico.
- **Estado:** REQUISITO R1 PROPOSTO; R2-T11 permanece NÃO APROVADO até cobrir a composição e os estados negativos/positivos.

## 2. Decisão ainda pendente do responsável

### R1-AUD-011 — atomicidade de `accept_batch()`

- **Origem:** issue #1451.
- **Observação:** o modelo atual pode admitir prefixo do lote e retornar estado parcial se item posterior falhar; R1 §§16.11–16.12 não definem explicitamente a semântica da chamada em lote.
- **Alternativas:** (a) lote atômico, pré-validando todo o lote e mantendo ReplayState pré-lote em qualquer rejeição; (b) prefixo durável, expondo prefixo aceito, índice/identidade rejeitada e cursor/token de continuação.
- **Recomendação técnica:** lote atômico. `accept_batch()` representa uma operação lógica; rejeição parcial oculta cria estado de retry mais difícil de auditar. Pré-validar identidades intra-lote e participantes/conversões antes de publicar qualquer estado.
- **Estado:** DECISÃO DO RESPONSÁVEL PENDENTE. Nenhuma alteração de implementação autorizada. R1-EXIT-02 não pode ser satisfeito enquanto a semântica permanecer indefinida.

## 3. Estado do modelo de referência R2

As issues #1435, #1439, #1451, #1456, #1460 e #1463 identificam lacunas reais no pacote R2 histórico:
- falta composição de snapshot + replay log/cursor/identidade;
- falta identidade de linha causal para retry/fork;
- falta snapshot completo de WAIT/TW;
- falta cobertura de payloads CPU/microsequência, VDP e PSG;
- falta consistência entre INT aceita, acknowledge ativo e vetor amostrado;
- falta decisão explícita para atomicidade de `accept_batch()`.

Essas lacunas não promovem R2. O pacote R2 existente permanece evidência histórica contra v0.3.18; deve ser revalidado contra R1 v0.3.19 somente após aprovação atual de R1. Não portar o código/testes de PRs históricas sem revisão do SHA e dos contratos.

## 4. Próximas ações

1. Obter decisão do responsável sobre `accept_batch()` (recomendação: lote atômico).
2. Revisar adversarialmente a exceção de deadline publication e a separação `deadline_publish`/`deadline_cancel`.
3. Revisar semântica de `restore_operation_id`, `causal_line_id` e escopo dos tokens.
4. Revisar o payload composto snapshot/replay e os invariantes WAIT/TW/IRQ.
5. Atualizar rastreabilidade C06/C08/C09/C10/C11/C13 e R2-T06/T08/T09/T10/T11/T12/T15.
6. Após fechamento dos achados, publicar versão candidata R1 para revisão independente no SHA exato. R1 só fecha com aprovação explícita.

## 5. Limites

- Nenhum código de produção CHRONOS/V2, CPU, VDP, PSG, mixer, CPAL ou host.
- Nenhuma alteração de implementação R2 antes de R1 vigente aprovado.
- Nenhum comportamento físico inferido de Ares/MAME/Gearsystem ou do próprio modelo R2.
- CI PASS de documentação não aprova R1/R2; SKIPPED não é PASS.

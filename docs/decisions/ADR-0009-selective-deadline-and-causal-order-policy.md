# ADR-0009 — política semântica de deadlines seletivos e ordem causal

- **Status:** ACCEPTED SEMANTICS FOR F — PHYSICAL SCHEDULER STRUCTURE DEFERRED.
- **Date:** 2026-12-14.
- **Gate:** R5.
- **Baseline:** R1 v0.3.22 / R2 v0.3.22.

> Esta ADR registra a semântica de deadlines e causalidade exigida por R1 e usada por F. Não seleciona estrutura física de agenda nem resolve UNKNOWN. Produção depende da publicação do pacote R5 revisado e do PASS dos checks aplicáveis.

## Política semântica aprovada

### Deadlines

Todo deadline deve preservar:
- owner e identidade estáveis;
- generation para invalidar eventos obsoletos;
- instante no domínio temporal definido pelo contrato;
- lifecycle explícito: Scheduled, Claimed, Dispatched, Completed, Cancelled ou Failed;
- erro/recovery explícitos e retry idempotente para identidade/descritor idênticos.

Claim lógico e despacho operacional são estados distintos. Watermark fechado não pode ser reaberto. Cancelamento/replace deve respeitar A(E) e a autoridade temporal global antes de qualquer mutação local.

### Ordem causal e simultaneidade

- Eventos simultâneos são agrupados pelo instante comum.
- Precedência somente decorre de relação causal software-visível documentada ou comutatividade demonstrada.
- Ordem de inserção, enum, thread, prioridade de software ou sequência do host não prova precedência física.
- Evento não comutativo sem relação causal conhecida permanece Indeterminate/Blocked.
- W06 permanece UNKNOWN; W07 permanece UNKNOWN/BLOCKED nos casos não resolvidos.

### Implementação adiada

Não selecionar BinaryHeap, BTreeMap, vetor ordenado, timing wheel, política de tombstones ou capacidade nesta ADR. A seleção depende de workload representativo, custos de insert/cancel/replace/dispatch, densidade, empates, memória, capacidade e snapshot.

## Consequências

A semântica separa identidade/lifecycle de representação física e evita que detalhes de implementação criem causalidade artificial. O suporte continua local ao perfil/operação efetivamente validado.

## Verificação pós-R5

Após autorização R5, validar deadlines, cancelamento, replace, geração, simultaneidade, erro/recovery, snapshot e replay contra R2 e comparadores de emulador quando houver comportamento software-visível discriminante. Sem base suficiente, preservar UNKNOWN/BLOCKED.

**Decisão:** semântica aceita como parte de F — identidade/lifecycle de deadlines e causalidade sem precedência por inserção; estrutura física adiada.
**R5:** APROVADO PELO RESPONSÁVEL; closeout documental e checks aplicáveis pendentes.
**Production CHRONOS/V2:** NOT AUTHORIZED até publicação dos documentos revisados e PASS dos checks aplicáveis.

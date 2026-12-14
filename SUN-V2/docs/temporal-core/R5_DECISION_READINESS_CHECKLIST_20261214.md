# R5 — checklist de prontidão para decisão arquitetural

**Data:** 2026-12-14
**Estado:** CHECKLIST DE PREPARAÇÃO — R5 NÃO APROVADO
**Baseline auditada:** `main` `5a763cccd021435a2e4dbe02f1dbfb8ef0505d48`
**Candidato temporal:** NONE SELECTED
**Produção CHRONOS/V2:** NOT AUTHORIZED.

## 1. Objetivo

Este checklist organiza as entradas requeridas para a decisão R5. Ele não é ADR aprovado, não seleciona candidato, não altera R1/R2 e não substitui a aprovação explícita do responsável. “Proposta” e “pronto para decisão” não significam “aceito”.

Os contratos normativos são R1 v0.3.22 e o oracle independente R2 v0.3.22. R3 está aprovado com limitações aceitas; R4 está aprovado com limitações aceitas e com gaps transferidos como precondições verificáveis. A matriz [`R4_R5_PRECONDITIONS_MATRIX_20261214.md`](R4_R5_PRECONDITIONS_MATRIX_20261214.md) permanece a fonte normativa das restrições.

## 2. Decisões a registrar em ADRs vigentes

| Área | Entrada documentada | Decisão ainda necessária | Critério verificável antes de aceite |
|---|---|---|---|
| Coordenação e ownership | `R5_CANDIDATE_COMPARISON_20261214.md` compara A–F; F é somente candidato preferencial para investigação | Selecionar modelo coerente para a primeira fatia SMS ou registrar alternativa | Mapear cada mecanismo às cláusulas R1 e propriedades R2; declarar casos não suportados; demonstrar como UNKNOWN fica bloqueado |
| Representação temporal | Inteiros locais, conversões racionais exatas, MachineTime(u128), RationalInstant e outras opções estão comparadas | Selecionar política e, se necessário, adiar tipo concreto explicitamente | Prova de limites/overflow, conversão exata, preservação de resto/fase e chunk invariance; não inferir clock/epoch físico |
| Avanço e horizonte | R1 exige avanço limitado e horizonte seguro; modelos R3 são candidate-local | Definir contrato do coordenador, participante e invalidação de horizon | A(E) completo com todos participantes e conversões; após admissão, invalidar horizontes afetados; traces comparáveis ao R2 |
| Deadlines | Interface semântica deve preservar owner, ID, generation, cancelamento e erros; estrutura física não selecionada | Decidir interface e manter a estrutura aberta ou selecionar com base em medição futura | Não despachar eventos obsoletos; simultaneidade não ganha precedência por inserção; política de capacidade/error explícita; benchmark só quando workload representativo existir |
| Barramento e CPU | BUS-A01/A04 são violações reproduzidas; modelos #1702/#1703 são abstrações separadas do adapter | Definir se a primeira fatia exclui operações dependentes ou quais condições de integração são obrigatórias | Prefixo SAMPLE/COMMIT; retry idempotente terminal; atomicidade ou estado parcial; recovery explícito; fronteira por operação; A(E) antes de mutação |
| Simultaneidade | W06 UNKNOWN; W07 UNKNOWN/BLOCKED | Delimitar operações que dependem de ordem desconhecida | Eventos comutativos podem usar ordem estável; não comutativos sem base causal ficam `Indeterminate/Blocked` |
| Snapshot/replay | W09 candidate-local; snapshot composto não implementado | Especificar cortes inicialmente suportados e os explicitamente recusados | Mesmo corte causal para CPU, bus, dispositivos, WAIT/TW, deadlines, IRQ/NMI, replay e efeitos; restore inválido atômico; `UnsupportedSnapshot` sem artefato/mutação |
| Perfil/operações SMS | Evidência N02 delimitada; várias operações ainda UNKNOWN | Escolher subconjunto de jogo/perfil e regras locais `BlockUnresolved` | Identidade de operação × device × profile × revisão × evidência; não herdar fronteira entre dispositivos |
| Concorrência/host | Host não tem autoridade temporal; serial é estratégia de referência, não decisão final | Decidir política inicial e condições para paralelismo | Reprodutibilidade e causalidade; workers não alteram tempo confirmado; VSync, OS, WGPU e CPAL não movem tempo virtual |
| Validação/performance | C16 sintético; sem benchmark integrado ou frame pacing validado | Fixar plano e gates posteriores sem promover métricas sintéticas | Diferencial R2, testes discriminantes, benchmark A/B com build SHA/ambiente/workload, p50/p95/p99; separar headless, frame pacing, input-to-photon e áudio |

## 3. Estado das entradas

| Entrada | Estado observado na baseline | Próxima ação admissível na deliberação |
|---|---|---|
| PR #1701 | Proposta de baseline e comparação A–F; nenhuma seleção | Revisão de claims e critérios; manter R5 aberto |
| PR #1702 | Modelo independente BUS-A01/A04; não altera produção | Revisão adversarial e comparação futura com adapter somente após autorização de implementação |
| PR #1703 | Modelo de composição/causalidade; fixtures não são evidência física | Revisão adversarial, manter BUS-A02..A08 e snapshot SMS sem PASS indevido |
| PR #1704 | Reconciliação de notas históricas | Verificar consistência documental e evitar autorização derivada de closeout antigo |
| Matriz R5 | Precondições BUS, W05–W09, WAIT/TW, IRQ e perfil em vigor | Usar critérios por item; não converter limitação em conformidade |
| C16/R3 | Workloads sintéticos/candidate-local | Não usar para selecionar runtime, provar 60 FPS ou frame pacing |

A mera conclusão dos PRs ou a aprovação de seus checks não satisfaz os critérios de aprovação abaixo.

## 4. Gate de aprovação formal

R5 permanece **NÃO APROVADO** até que o responsável faça revisão explícita de uma proposta final que:

1. declare arquitetura escolhida e alternativas mantidas/descartadas, com justificativa vinculada às evidências atuais;
2. vincule ADRs e plano de integração aos SHAs exatos e à baseline R1–R4 vigente;
3. preserve os gaps que não possam ser resolvidos e identifique as operações/perfis bloqueados;
4. diferencie PASS, FAIL, BLOCKED e NOT RUN; SKIPPED nunca conta como PASS;
5. defina critérios de validação da primeira fatia SMS e os gates que impedem congelar decisões sem prova;
6. registre a decisão do responsável e o escopo de autorização, se e somente se aprovada.

Até essa decisão explícita, não criar ou ampliar código de produção CHRONOS/V2. A primeira fatia vertical SMS permanece futura e condicionada à aprovação R5 vigente.

## 5. Estado final deste checklist

**Resultado:** preparação parcial; critérios e dependências estão organizados, mas nenhuma decisão arquitetural foi aprovada por este documento. Candidato NONE SELECTED. R5 IN PROGRESS — NOT APPROVED. Produção CHRONOS/V2 NOT AUTHORIZED.

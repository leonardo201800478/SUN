# R5 — checklist de prontidão para decisão arquitetural

**Data:** 2026-12-14
**Estado:** CHECKLIST DE PREPARAÇÃO — R5 NÃO APROVADO
**Baseline auditada:** `main` `5a763cccd021435a2e4dbe02f1dbfb8ef0505d48`
**Candidato temporal:** NONE SELECTED
**Produção CHRONOS/V2:** NOT AUTHORIZED.

## 1. Objetivo

Este checklist organiza as entradas requeridas para a decisão R5. Ele não é ADR aprovado, não seleciona candidato, não altera R1/R2 e não substitui a aprovação explícita do responsável. “Proposta” e “pronto para decisão” não significam “aceito”.

Os contratos normativos são R1 v0.3.22 e o oracle independente R2 v0.3.22. R3 está aprovado com limitações aceitas; R4 está aprovado com limitações aceitas e com gaps transferidos como precondições verificáveis. ADR-0004/0005 contêm decisões/aceites históricos de 30/11 explicitamente supersedidos pelo reset de 04/12; não são decisões R5 vigentes e não substituem nova ratificação do responsável. A matriz [`R4_R5_PRECONDITIONS_MATRIX_20261214.md`](R4_R5_PRECONDITIONS_MATRIX_20261214.md) permanece a fonte normativa das restrições.

## 2. Decisões a registrar em ADRs vigentes

| Área | Entrada documentada | Decisão ainda necessária | Critério verificável antes de aceite |
|---|---|---|---|
| Coordenação e ownership | [PR #1701 — R5_CANDIDATE_COMPARISON_20261214.md](https://github.com/leonardo201800478/SUN/blob/r5/r5-01-baseline-bus-a01-a04-20261214/SUN-V2/docs/temporal-core/R5_CANDIDATE_COMPARISON_20261214.md) compara A–F; F é somente candidato preferencial para investigação | Selecionar modelo coerente para a primeira fatia SMS ou registrar alternativa | Mapear cada mecanismo às cláusulas R1 e propriedades R2; declarar casos não suportados; demonstrar como UNKNOWN fica bloqueado |
| Representação temporal | Inteiros locais, conversões racionais exatas, MachineTime(u128), RationalInstant e outras opções estão comparadas | Selecionar política e, se necessário, adiar tipo concreto explicitamente | Prova de limites/overflow, conversão exata, preservação de resto/fase e chunk invariance; não inferir clock/epoch físico |
| Avanço e horizonte | R1 exige avanço limitado e horizonte seguro; modelos R3 são candidate-local | Definir contrato do coordenador, participante e invalidação de horizon | A(E) completo com todos participantes e conversões; após admissão, invalidar horizontes afetados; traces comparáveis ao R2 |
| Deadlines | Interface semântica deve preservar owner, ID, generation, cancelamento e erros; estrutura física não selecionada | Decidir interface e manter a estrutura aberta ou selecionar com base em medição futura | Não despachar eventos obsoletos; simultaneidade não ganha precedência por inserção; política de capacidade/error explícita; benchmark só quando workload representativo existir |
| Barramento e CPU | BUS-A01/A04 são violações reproduzidas; modelos #1702/#1703 são abstrações separadas do adapter | Definir se a primeira fatia exclui operações dependentes ou quais condições de integração são obrigatórias | Prefixo SAMPLE/COMMIT; retry idempotente terminal; atomicidade ou estado parcial; recovery explícito; fronteira por operação; A(E) antes de mutação |
| Simultaneidade | W06 UNKNOWN; W07 UNKNOWN/BLOCKED | Delimitar operações que dependem de ordem desconhecida | Eventos comutativos podem usar ordem estável; não comutativos sem base causal ficam `Indeterminate/Blocked` |
| Snapshot/replay | W09 candidate-local; snapshot composto não implementado | Especificar cortes inicialmente suportados e os explicitamente recusados | Mesmo corte causal para CPU, bus, dispositivos, WAIT/TW, deadlines, IRQ/NMI, replay e efeitos; restore inválido atômico; `UnsupportedSnapshot` sem artefato/mutação |
| Perfil/operações SMS | PR #1705 detalha o perfil diagnóstico SMS1 NTSC-U/Export e as operações PSG/VDP/RAM/INT com proveniência limitada; nenhum jogo foi selecionado | Selecionar um alvo gameplay-first da biblioteca local com título, região/revisão, perfil, ROM SHA-256, cenário e inputs; diagnósticos são fixtures auxiliares, não substitutos de gameplay | Identidade de operação × device × profile × revisão × evidência; fronteiras UNKNOWN ficam BlockUnresolved; não herdar boundary entre dispositivos |
| Concorrência/host | Host não tem autoridade temporal; serial é estratégia de referência, não decisão final | Decidir política inicial e condições para paralelismo | Reprodutibilidade e causalidade; workers não alteram tempo confirmado; VSync, OS, WGPU e CPAL não movem tempo virtual |
| Validação/performance | C16 sintético; sem benchmark integrado ou frame pacing validado | Fixar plano e gates posteriores sem promover métricas sintéticas | Diferencial R2, testes discriminantes, benchmark A/B com build SHA/ambiente/workload, p50/p95/p99; separar headless, frame pacing, input-to-photon e áudio |

### Regra vinculante de validação

- [x] Comparações experimentais exclusivamente entre emuladores; nenhum teste comparativo com hardware físico será realizado ou exigido.
- [x] Manuais, esquemas e documentos técnicos podem fundamentar FACT documental, sem alegação de medição física pelo projeto.
- [x] Divergências entre emuladores não serão resolvidas por maioria; registrar OBSERVATION/UNKNOWN e manter bloqueio local da operação/perfil sem evidência suficiente.
- [x] “Fronteira física UNKNOWN” não constitui pendência para ensaio em console real, placa, chip ou instrumento de laboratório.
- [x] Comparações devem fixar emulador/versão/commit, ROM e SHA-256, perfil, estado inicial, inputs, configuração e cenário.

## 3. Estado das entradas

| Entrada | Estado observado na baseline | Próxima ação admissível na deliberação |
|---|---|---|
| PR #1701 | Baseline/comparação A–F; HEAD `66896d370355ff6341e72fc8d7e899cb36e9a48a`; CI #49346679859 SUCCESS nos jobs aplicáveis | Revisar claims e critérios; nenhuma seleção de arquitetura |
| PR #1702 | Modelo BUS-A01/A04; HEAD `119e4ebcb5717055661c7283dbb9f4c8117fc540`; 26/26 Linux e Windows no workflow #49345408168; CI #49345408043 SUCCESS nos jobs aplicáveis | Revisão adversarial independente; produção BUS-A01/A04 permanece NOT FIXED/BlockUnresolved |
| PR #1703 | Modelo crítico; código/teste SHA `bf90f067d6043d595177a170b1a23607d5f53280`; docs disposition HEAD `bea279ab6de4ddb86412f9e6409674bbf9c2f432`; 45/45 Linux e Windows no workflow #49347455260; CI #49347455201 SUCCESS nos jobs aplicáveis | Revisão adversarial independente; manter T11/T12/R2-B como gaps, snapshot SMS sem PASS indevido |
| PR #1704 | Reconciliação documental; HEAD `305bdd757b8a8b4fee8d92e3e411a57901e4f53a`; CI #49345977255 SUCCESS, incluindo composição R4-N02 Linux/Windows | Conferir consistência com matriz vigente; closeout histórico de 30/11 não autoriza produção |
| PR #1705 | Matriz operação × dispositivo × perfil × fronteira; HEAD `ade9885e33c5455bf93b71e99406bfd10d063f36`; CI #49345857910 SUCCESS | Revisar proveniência e selecionar o alvo gameplay-first local com SHA-256; manter operações não demonstradas em BlockUnresolved |
| PR #1706 | Este checklist; HEAD validado antes desta atualização `5d62e73708537fd2c1f98656f49d37abdc261676`; CI #49347549276 SUCCESS; review automático Codex não executado | Atualização de rastreabilidade em andamento; revisão independente permanece necessária |
| PR #1707 | Proposta de decisão R5; HEAD validado antes desta atualização `853d8323e196d0759a2b82158e27b9d1519fc5b5`; CI #49347564977 SUCCESS | Revisar crosswalk R1/R2 e ambiguidade de fronteira das precondições; F continua proposta não aceita; responsável deve decidir explicitamente |
| Matriz R5 | Precondições BUS, W05–W09, WAIT/TW, IRQ e perfil em vigor; §§1, 5–6 classificam BUS-A01/A04 como precondições e mantêm operações bloqueadas até implementação/evidência, mas não explicitam se isso é gate de aprovação R5 ou gate de habilitação pós-R5 | Manter o finding BLOCKED até ratificação da fronteira R5 arquitetural × gates pós-R5 de implementação |
| C16/R3 | Workloads sintéticos/candidate-local | Não usar para selecionar runtime, provar 60 FPS ou frame pacing |


### 3.1 Limites de escopo ainda não decididos

- **Jogo de compatibilidade:** NONE SELECTED. Os alvos anteriores `zexall.sms`, `vdptest.sms`, diagnóstico PSG, Phantasy Star e Andre Agassi Tennis foram propostas, não execuções validadas; não transferir região, revisão ou SHA ausentes.
- **Escopo atualmente demonstrado:** diagnósticos PSG/VDP delimitados, envelope Z80 de escrita RAM e ciclo CPU-side INT acknowledge. Isso não é uma lista de compatibilidade de jogos.
- **Primeira fatia:** deve seguir gameplay-first e selecionar um jogo SMS da biblioteca local, com título, região/revisão, perfil, ROM SHA-256, cenário e inputs. ROMs diagnósticas são fixtures auxiliares, não substitutos de gameplay. Mapear todas as operações exigidas pelo jogo; a escolha não pode ampliar N02 por inferência.
- **R2-T11/T12/R2-B:** os modelos R5 não são equivalência diferencial integral com R2. Manter os gaps de cobertura/composição e não reabrir o gate R2 aprovado.

A mera conclusão dos PRs ou a aprovação de seus checks não satisfaz os critérios de aprovação abaixo. Os SHAs/CI das PRs #1706 e #1707 nesta tabela são o snapshot imediatamente anterior à atualização documental corrente; o novo HEAD desta checklist e os novos HEADs das branches devem ser revalidados após os commits.

## 4. Gate de aprovação formal

R5 permanece **NÃO APROVADO** até que o responsável faça revisão explícita de uma proposta final que:

1. declare arquitetura escolhida e alternativas mantidas/descartadas, com justificativa vinculada às evidências atuais;
2. vincule ADRs e plano de integração aos SHAs exatos e à baseline R1–R4 vigente;
3. preserve os gaps que não possam ser resolvidos e identifique as operações/perfis bloqueados;
4. diferencie PASS, FAIL, BLOCKED e NOT RUN; SKIPPED nunca conta como PASS;
5. ratifique se as precondições de implementação da matriz R5 são condições para a aprovação arquitetural ou para a habilitação de operações após R5, sem exigir implicitamente código de produção antes do gate;
6. defina os gates pós-R5 que impedem habilitar operação, snapshot/replay ou perfil sem evidência de integração;
7. defina critérios de validação da primeira fatia SMS e os gates que impedem congelar decisões sem prova;
8. registre a decisão do responsável e o escopo de autorização, se e somente se aprovada.

Até essa decisão explícita, não criar ou ampliar código de produção CHRONOS/V2. A primeira fatia vertical SMS permanece futura e condicionada à aprovação R5 vigente.

## 5. Estado final deste checklist

**Resultado:** preparação parcial; critérios e dependências estão organizados, mas nenhuma decisão arquitetural foi aprovada por este documento. Candidato NONE SELECTED. R5 IN PROGRESS — NOT APPROVED. Produção CHRONOS/V2 NOT AUTHORIZED.

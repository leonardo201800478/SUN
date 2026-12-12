# SUN V2 — plano de ações pós-auditoria externa (R3)

**Data:** 11/12/2026
**Estado:** PLANEJAMENTO — NÃO É APROVAÇÃO DE GATE
**Gate ativo:** R3 — HOLD / NÃO APROVADO
**Baseline:** main SHA `c84ef531c662de903978ff80e6bd83248cc7e8be`
**Parecer de entrada:** avaliação externa recebida em 11/12/2026; recomendação KEEP R3 ON HOLD por acesso insuficiente, sem defeito técnico confirmado.

## 1. Objetivo e autoridade

Converter o parecer inconclusivo em ações verificáveis, eliminar lacunas de acesso/rastreabilidade e preparar nova avaliação independente sobre um único SHA integralmente publicado na `main`.

Este plano não aprova R3, não inicia R4, não aprova R5, não seleciona P-A/P-D/P-E e não autoriza produção CHRONOS/V2. R0, R1 v0.3.22 e R2 v0.3.22 permanecem aprovados nos closeouts vigentes. A aceitação anterior dos limites residuais é aceitação de escopo, não aprovação do gate.

A avaliação não deve ser interpretada como FAIL técnico: o revisor declarou que não conseguiu examinar arquivos essenciais. A disposição permanece HOLD até a conclusão das ações abaixo.

## 2. Triagem V1–V6

| ID | Resultado | Evidência / ação |
|---|---|---|
| V1 — delta documental | **PASS (paths)** | Compare entre SHA executável `982d322be9c0295d6c69130481ae7c0e0c4e10d4` e HEAD documental `78ed831ec106ae82044d3827d6912755362a845a` contém somente cinco arquivos Markdown: ROADMAP, WORK_STATE, R3_CLOSEOUT, FUP-01 e R3 execution plan. Manter SHA executável e SHA documental separados. |
| V2 — isolamento R1/R2/produção | **PASS (paths)** | Compare da primeira-parent de #1642 (`c49acba3b38b1b0413fdaf553309fa4523320c6f`) até main atual não contém alterações em SUN-V2/crates, SUN-V2/verification/r2_reference, R1_TEMPORAL_CONTRACTS.md, native/ ou rust/. Inclui #1642–#1645. |
| V3 — schedule_microstep | **PARTIAL (global)** | Há R2→P-A e P-A→P-D nos casos funcionais declarados; P-D→R2 é relação transitiva, não segunda comparação independente. Preservar PARTIAL; operação fica fora do W05 lifecycle corpus e C16. |
| V4 — ResourceExhausted/atomicidade | **PASS — MUTATION CLASS EXERCISED** | CI #48864924040 matou a mutação persistente em `watermark_common` pelo teste P-A/R2; controle restaurado 538/538 PASS em #48865472824. Escopo limitado à classe executada. |
| V5 — FUP-01/aceitação | **RATIFICADO COM RESSALVAS** | FUP-01 continua PARTIAL e resíduos NOT COMPARABLE/CANDIDATE-LOCAL permanecem. Ratificação documental registrada para o SHA congelado `992581ced068d0f243355013aba553c20d12d46d`; não transforma aceitação de limites em aprovação R3. |
| V6 — baseline Rust existente | **PASS — INVENTÁRIO/DISPOSIÇÃO DOCUMENTAL** | Matriz `R3_POST_AUDIT_STAGE_A_EVIDENCE_20261211.md` cobre os 11 membros do workspace, PRs de origem, escopo, disposição e revalidação. Todos permanecem preservados como artefatos históricos; nenhum é adotado automaticamente. Revalidação técnica fica para fase autorizada. |

## 3. Findings e disposição planejada

| Finding | Severidade | Ação |
|---|---|---|
| F-01 — código Rust existente sob autorização histórica revogada | HIGH | **DISPOSTO DOCUMENTALMENTE:** inventário completo de 10 crates + 1 benchmark, com origem, escopo, KEEP/REVALIDATE e decisão explícita de não substituir/descartar/adotar nesta etapa. Ver matriz Stage A. |
| F-02 — equivalência transitiva em schedule_microstep | MEDIUM | Preservar PARTIAL; identificar fixtures compartilhados e arestas de comparação. Não alegar equivalência direta P-D↔R2. |
| F-03 — atomicidade ResourceExhausted | MEDIUM | **DISPOSTO PARA A MUTATION CLASS EXERCISED:** P-A/R2 matou a mutação persistente de `watermark_common` em #48864924040; controle no código restaurado passou 538/538 em #48865472824. Não generalizar a outras classes de mutação. |
| F-04 — proveniência CI/SHA | MEDIUM | **PASS — PROVENIÊNCIA DOCUMENTAL:** HEADs/CI das PRs #1646, #1648, #1649 e #1650 registrados; SHA de referência congelado `992581ced068d0f243355013aba553c20d12d46d`. CI de um HEAD não é transferida para outro SHA; jobs SKIPPED não são PASS. |
| F-05 — sincronização documental | LOW | **PASS — PUBLICAÇÃO NA MAIN:** PRs #1646, #1648, #1649 e #1650; proveniência e checks exatos registrados no WORK_STATE e addenda. |
| F-06 — relógio C16 | MEDIUM | **DISPOSTO:** `perf_counter_ns()` para wall-time; `thread_time_ns()` para CPU-time; unidade ns; limiar 10.000 ns; Windows Server 2025 x64/Python 3.14.10 observou 15.625.000 ns, logo CPU-time SKIPPED. A resolução empírica de wall-time não está documentada. |
| F-07 — overflow/horizonte Rust | MEDIUM | Registrar para R4/R5: checked arithmetic, overflow, saturação se aplicável, limites de conversão/horizonte e preservação de resto/fase. Python não prova inteiros finitos. |
| F-08 — closeout/limites aceitos | LOW | **RATIFICADO:** responsável confirmou a matriz e os gatilhos no SHA congelado `992581ced068d0f243355013aba553c20d12d46d`; ratificação de escopo, não aprovação R3. |

## 4. Sequência de execução

### Etapa A — rastreabilidade e provas focadas

1. Preservar os compares V1/V2 e anexar paths/resultados completos ao dossiê.
2. Revisar FUP-01 §§15–17 para explicitar R2→P-A direto, P-A→P-D direto nos casos declarados, P-D→R2 transitivo e PARTIAL global.
3. Revisar `test_schedule_microstep_chain_zero_one_two_then_rejects_over_limit_matches_r2` e `canonical_book`. Executar mutação discriminante que tente alterar estado antes de ResourceExhausted; exigir falha com mutante e PASS sem mutante. Se a infraestrutura não suportar o alvo, registrar BLOCKED; não alegar mutant-killed.
4. Inspecionar a tabela F-01. Deve listar crate/componente, PR de origem, SHA/autoridade histórica, estado, revalidação necessária, relação com P-A/P-D/P-E e decisão pendente para R4. Presença na main não equivale a aprovação.
5. Confirmar no código C16 os relógios efetivamente usados; documentar API, unidade, resolução, runner e métricas utilizáveis. Não usar percentis/CPU-time incompatíveis com a resolução.
6. Inserir F-07 no dossiê de riscos de R4. Não escolher u64/u128 nem política de overflow nesta etapa.
7. Atualizar F-04/F-05/F-08 com proveniência e consistência no SHA final. **F-08 ratificado** no SHA congelado `992581ced068d0f243355013aba553c20d12d46d`; preservar a decisão histórica de 09/12 sem reescrevê-la.

**Saída A:** V1–V6 com evidência; F-01–F-08 resolvidos ou formalmente dispostos; acesso incompleto não confundido com defeito técnico.

### Etapa B — validação proporcional

1. Executar testes focados alterados e suíte R3 completa no SHA executável exato.
2. Executar R2 independente se o diff/risco/matriz exigir; caso contrário, registrar SKIPPED/NOT RUN, nunca PASS.
3. Preservar W05: sete testes, 87 fixtures, 116 cortes, separados em 33 diferenciais e 83 propriedades. Não incluir schedule_microstep no corpus lifecycle.
4. Validar hashes, manifests, fixtures, runners e equivalência de corpora quando esses artefatos forem alterados.
5. Rodar higiene documental e checks aplicáveis. Alteração Python exige testes Python pertinentes; alteração apenas documental não exige testes Rust sem justificativa. SKIPPED continua SKIPPED.
6. Não repetir campanha C16 ampla sem mudança de código, hipótese de medição, contraexemplo ou lacuna decisória nova. e2cdeeb permanece referência histórica; C16 continua sintético, sem provar runtime Rust, RSS nativo, hardware SMS, frame pacing ou 60 FPS.

**Saída B:** CI e artefatos vinculados ao SHA exato, sem herança de resultados anteriores.

### Etapa C — closeout e preflight de nova auditoria

1. Atualizar R3_CLOSEOUT, FUP-01, C16 audit, execution plan, WORK_STATE, ROADMAP e README sem apagar addenda históricos.
2. Consolidar findings com ID, severidade, evidência, disposição, SHA e CI.
3. Fazer merge de todos os artefatos e congelar um SHA único da main.
4. Executar preflight de existência/acessibilidade: paths, links, conteúdo integral, fixtures, corpora, runners, workflows e ZIP gerado do mesmo SHA.
5. Não iniciar auditoria enquanto material obrigatório estiver ausente ou apenas em branch, PR, anexo ou conversa.
6. Exigir que o revisor declare arquivos efetivamente inspecionados, SHA examinado, limitações de acesso e evidência de cada finding.

**Saída C:** READY FOR EXTERNAL AUDIT; caso contrário, NOT READY / BLOCKED com pendências enumeradas.

### Etapa D — decisão formal R3

Após nova avaliação com acesso completo:
- **APPROVE R3 WITH CONDITIONS:** critérios materiais satisfeitos e limitações residuais explicitamente aceitas no SHA exato.
- **KEEP R3 ON HOLD:** evidência insuficiente ou finding material sem disposição.
- **REJECT R3:** defeito técnico/contratual reproduzível que invalide o pacote no escopo declarado.

A decisão é explícita do responsável, ligada ao SHA e acompanhada do closeout. CI verde ou parecer externo isolado não aprova R3.

### Etapa E — gates posteriores

1. R4 somente após R3 aprovado e autorização separada. Revisar R1, oracle R2, dossiê R3, baseline Rust, avanço limitado, causalidade/simultaneidade, deadlines, TW/WAIT, transações retomáveis, SAMPLE/COMMIT exactly-once, IRQ/NMI/acknowledge, snapshot/replay e isolamento do host.
2. R5 somente após R4 aprovado. Deliberar arquitetura, ADRs, interfaces, representação temporal, agenda/dispatch, overflow, UNKNOWNs, orçamento e plano SMS.
3. Somente R5 vigente aprovado libera nova produção CHRONOS/V2. Primeira fatia vertical SMS; SG-1000 somente após estabilização SMS.

## 5. Limites inalteráveis

- R1 v0.3.22 e oracle R2 v0.3.22 permanecem imutáveis; reabertura exige processo próprio.
- W06 físico = UNKNOWN.
- W07 relação física B/C = UNKNOWN/BLOCKED; não inferir precedência pela ordem de inserção.
- W09 snapshot/ledger = CANDIDATE-LOCAL onde identidade/owner/effect não foi demonstrada; não alegar snapshot integral SMS.
- FUP-01 = PARTIAL enquanto resíduos não comparáveis/candidate-local persistirem.
- C16 = SYNTHETIC_EXPERIMENT; não prova heap nativo/RSS/churn, runtime integrado, hardware SMS, frame pacing ou 60 FPS.
- NO CANDIDATE SELECTED; não ranquear P-A/P-D/P-E por microbenchmarks sintéticos.
- Nenhuma produção CHRONOS/V2 antes de R5; S0/OutRun permanece fora do escopo.
- Parecer de IA é evidência auxiliar, não autoridade de gate.

## 6. Critério de conclusão

1. V1–V6 fechados com evidência no SHA.
2. F-01–F-08 resolvidos ou formalmente dispostos.
3. Closeout, matriz e estado operacional coerentes.
4. Pacote integral publicado e preflight READY FOR EXTERNAL AUDIT.
5. Nova auditoria concluída e decisão explícita R3 registrada pelo responsável.

Até lá: **R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO.**


## 7. Atualização da Etapa A — inspeção documental (11/12/2026; snapshot inicial)

O relatório `R3_POST_AUDIT_STAGE_A_EVIDENCE_20261211.md` registra os resultados e limites da primeira inspeção:

- **F-01/V6:** inventário e disposição documental concluídos para os 11 membros do workspace. Todos são preservados como artefatos históricos; todos exigem revalidação antes de eventual reutilização. Nenhum é selecionado, substituído ou descartado nesta etapa.
- **F-02/V3:** grafo R2→P-A e P-A→P-D direto nos testes nomeados; P-D→R2 é transitivo. PARTIAL global permanece.
- **F-03/V4:** mutante persistente de `watermark_common` morto em CI #48864924040; controle no código restaurado passou 538/538 em #48865472824. Disposição limitada à classe de mutação executada; sem generalização.
- **F-06:** APIs e limiar identificados; CPU-time segue SKIPPED por resolução 15.625.000 ns acima do limiar 10.000 ns. Nenhuma resolução numérica de wall-time foi inventada.
- **F-07:** obrigações de checked arithmetic, overflow, horizonte, conversão e fase/resto registradas como riscos futuros, sem decisão u64/u128.
- **F-04/F-05:** proveniência e publicação na main registradas pelas PRs #1646/#1648/#1649/#1650; checks funcionais não aplicáveis permanecem SKIPPED. **F-08:** ratificado com ressalvas no SHA congelado `992581ced068d0f243355013aba553c20d12d46d`.

A Etapa A **não está concluída**. R3 continua HOLD / NÃO APROVADO; R4 não iniciado; R5 não aprovado; nenhum candidato selecionado.


## 8. Atualização de publicação e F-08 (11/12/2026; estado pré-ratificação)

As PRs #1646 e #1648 foram integradas à `main`:
- #1646 merge SHA `01e9f70ae45d4c5e2eb820830a616cfbf65df2b9`; CI #48866098223 SUCCESS no HEAD `c065e66f48e01fa049162fdd3ff346d3b40f1c6e`.
- #1648 merge SHA `e2ffc9c12f1266a4710172c54a8ab0eb7abcbaaf`; CI #48866646447 SUCCESS no HEAD `5b03708d8903017beab839462878336afa07d407`.

Em ambas, change-impact, documentação e supervisor quality/unit passaram. R2/R3/Rust e outros jobs não aplicáveis ficaram SKIPPED, não PASS. F-05 está publicado; F-04 tem proveniência dos HEADs/CI registrada. F-03 está disposto somente para a classe de mutação executada e controle correspondente; F-02 permanece PARTIAL; F-06 CPU-time SKIPPED; F-07 permanece risco futuro.

O addendum de F-08 em `R3_CLOSEOUT.md` enumera os limites herdados da aceitação de 09/12 e gatilhos de reabertura. **F-08 continua PROPOSTA DOCUMENTADA / AGUARDANDO RATIFICAÇÃO EXPLÍCITA NO SHA DE FECHAMENTO**; não declarar Etapa A concluída nem READY FOR EXTERNAL AUDIT até essa confirmação e o preflight integral.

R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED. Nenhuma produção CHRONOS/V2 autorizada.


## 9. Proveniência da publicação da proposta F-08 (11/12/2026; estado pré-ratificação)

A PR #1649 foi integrada por squash merge, SHA `27175847b288d95e3f7fd73879acf263b2fb5173`, a partir do HEAD documental `5a8d85f7a34c4c56e1e7e9d958f55340652ab722`; CI #48892227068 SUCCESS. Change-impact, hygiene documental e supervisor quality/unit PASS; workflows funcionais e verificações não aplicáveis SKIPPED, nunca PASS. F-08 e seus gatilhos de reabertura estão publicados na `main`, mas a ratificação explícita no SHA de fechamento permanece pendente. A Etapa A continua PARCIAL; R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED.


## 10. Ratificação F-08 e preflight inicial (11/12/2026; estado pré-pacote)

O responsável ratificou explicitamente a matriz F-08 e seus gatilhos de reabertura, tendo como referência congelada a `main` SHA `992581ced068d0f243355013aba553c20d12d46d`. A decisão aceita somente os limites residuais documentados; não aprova R3, não inicia R4/R5 e não autoriza produção CHRONOS/V2.

A inspeção inicial de acessibilidade encontrou três links locais inválidos nos documentos operacionais (dois em `WORK_STATE.md`, um em `ROADMAP.md`). Os caminhos foram corrigidos nesta PR. O preflight foi concluído no SHA `1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4`, com pacote fonte exato verificado pela CI #48893665651; detalhes no §11.

R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED.


## 11. Etapa A concluída e pacote READY FOR EXTERNAL AUDIT (11/12/2026)

No SHA `1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4`, CI #48893665651 SUCCESS gerou o artifact exato `sun-v2-r3-source-1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4` (ID `16577857915`). ZIP fonte interno: 6.274.483 bytes; SHA-256 `9f78ba9a5e739e994e0f7a51014ecff57f153bf7dcbb1d705756a8b8cefff607`; artifact externo SHA-256 `1f623a394b0005a695b98611d32da234503b8e407a980e26be4bf29cd6f8ef8b`. Proveniência `push`/`main`, checksum, integridade ZIP e igualdade 1.101 arquivos = 1.101 blobs conferidos. Árvore Git completa, 87 arquivos R3, 10 workflows e 16 documentos temporais relevantes; links locais dos documentos operacionais resolvidos.

**Etapa A CONCLUÍDA; READY FOR EXTERNAL AUDIT.** O parecer externo independente é o próximo passo. R3 continua HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED.


## 8. Atualização — auditoria externa rodada 3 bloqueada por entrega (12/12/2026)

O parecer recebido em 12/12 foi `INCONCLUSIVE — INSUFFICIENT ACCESS / DELIVERY BLOCKED`. O auditor recebeu o índice e parte truncada do bundle histórico; os seis bundles de crates, benchmarks, testes, R2, R2-B e governança não foram recebidos. Nenhum código Rust/Python foi lido, execução ficou `NOT RUN` e validação criptográfica independente ficou `NOT VERIFIED`. A ocorrência não confirma defeito técnico.

O problema de entrega tem solução já disponível no GitHub: o push da `main` no SHA `b6acdeb1f4cd0e1649b59bc714a57073e2c82266` executou CI #48894568219. O job `R3 audit source package (exact commit)` terminou SUCCESS e publicou o artifact ID `16578743908`, nome `sun-v2-r3-source-b6acdeb1f4cd0e1649b59bc714a57073e2c82266`, tamanho externo 6.007.694 bytes e digest GitHub `sha256:1245b6de1524df389f048103423fbcb0efa24039dfb6858c45d321b119492615`. Download: https://api.github.com/repos/leonardo201800478/SUN/actions/artifacts/16578743908/zip. A árvore imutável está em https://github.com/leonardo201800478/SUN/tree/b6acdeb1f4cd0e1649b59bc714a57073e2c82266/SUN-V2.

**Próxima execução:** entregar esses dois links ao auditor; exigir confirmação de download, abertura e leitura arquivo a arquivo; solicitar a matriz e o parecer conforme `R3_EXTERNAL_AUDIT_ROUND3_REQUEST.md`. Não reenviar duplicatas truncadas. Se o artefato não estiver acessível ao auditor, enviar grupos pequenos com confirmação explícita. Não alterar o SHA durante a avaliação.

**Estado:** Etapa A permanece CONCLUÍDA; a avaliação externa técnica permanece INCOMPLETA; R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO. A aprovação R3 exige parecer suficiente e decisão formal separada.


## 9. Política de revisão por fase e conclusão interna de C16 (12/12/2026)

O responsável determinou que inspeções externas sejam consideradas somente ao final de cada fase e apenas quando forem realmente necessárias. Portanto, a solicitação externa da rodada 3, que resultou INCONCLUSIVE por insuficiência de acesso, não será repetida nem ficará como dependência ativa. O registro histórico permanece preservado.

A lacuna mensurável de C16 foi resolvida internamente: PR #1657 adicionou a matriz P-A/P-D para publicação contextual, admissão/arbitragem de cancelamento, dispatch, completion e microstep admission. CI #48930902013 no HEAD `1dce14e51407ff74855a020784a139cd29817b9b` passou; 540/540 testes R3; 96 pontos C16 com saídas equivalentes. A PR foi integrada à main pelo merge SHA `96facb4635fd0b4a7f014df153633d1a9df88de1`. Detalhes em `R3_C16_RESOURCE_AUDIT.md` §14.

**Decisão de saída técnica:** FUP-01 PARTIAL, W06 UNKNOWN, W07 UNKNOWN/BLOCKED, W09 CANDIDATE-LOCAL, CPU-time SKIPPED_COARSE_RESOLUTION e C16 sintético permanecem limitações aceitas. Não há seleção de candidato. Nenhuma inspeção externa é necessária para fechar R3 no escopo dos protótipos descartáveis; o parecer incompleto da rodada 3 não é tratado como PASS nem FAIL técnico. Qualquer nova inspeção será avaliada somente no fechamento de R4, se uma questão material exigir independência externa.

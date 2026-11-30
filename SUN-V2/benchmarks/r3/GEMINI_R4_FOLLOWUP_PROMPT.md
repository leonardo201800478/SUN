# SUN V2 / CHRONOS — revisão Gemini de acompanhamento R4

**Objetivo:** revisar adversarialmente o candidato consolidado após as correções candidate-local de R4-010/C, R4-011 e R4-012, comparando o resultado com o relatório Gemini anterior. Este prompt não aprova R4/R5 e não autoriza código de produção.

## 1. Alvo imutável desta revisão

- Repositório: https://github.com/leonardo201800478/SUN
- PR: https://github.com/leonardo201800478/SUN/pull/1353
- Branch: `r4/consolidated-candidate-20261130`
- **SHA exato:** `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`
- **ZIP exato:** https://github.com/leonardo201800478/SUN/archive/d2425744d1c1c10bb2f2e3c6c5110cc437d913c9.zip
- Base `main` verificada: `54b67c642d60f1b4896be5f2040dc38affb5ab97`
- Comparação: 139 commits ahead / 0 behind.
- CI do SHA exato: https://github.com/leonardo201800478/SUN/actions/runs/46420151895 — SUCCESS; R3 490/490 Linux/Windows, R2 256/256 Linux/Windows, corpora equivalentes e artefatos R4 com expected_sha=head_sha.

**Primeiro passo obrigatório:** confirme que o ZIP contém exatamente o SHA acima. Se não conseguir confirmar, declare BLOCKED e não substitua o alvo por outro commit. Informe o modelo/versão Gemini e a data da revisão, se disponíveis.

O relatório Gemini anterior analisou o SHA `2fbfdb3412f6172902ba3cc330571ddb72ea4eab`. Ele deve ser tratado como histórico; este trabalho precisa verificar o candidato atual, não repetir conclusões sem inspecionar o novo código e o diff.

## 2. Governança que não pode ser alterada

- R0 aprovado; R1 v0.3.18 aprovado; R2 aprovado e imutável.
- R3 fechado como READY FOR R4 ADVERSARIAL REVIEW; NO CANDIDATE SELECTED.
- R4 IN PROGRESS — NOT APPROVED.
- R5 BLOCKED.
- Nenhum código de produção CHRONOS/V2 antes da aprovação explícita de R5.
- Não alterar R1 ou R2, não escolher candidato temporal, não inventar rollback, fases físicas, WAIT interno ou microtiming.
- Não exigir console físico. UNKNOWN deve permanecer UNKNOWN.
- Não transformar jobs SKIPPED em PASS.

## 3. Leitura obrigatória

Leia diretamente no ZIP, quando presentes:

1. `SUN-V2/PROJECT_INSTRUCTIONS.md`, `README.md` e `ROADMAP.md`.
2. `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md` v0.3.18.
3. Closeout, modelo e testes de R2 em `SUN-V2/verification/r2_reference/`.
4. `SUN-V2/docs/temporal-core/R3_CLOSEOUT.md`.
5. `SUN-V2/docs/temporal-core/R4_ADVERSARIAL_REVIEW.md`.
6. `R4_010_DISPOSITION_2026-11-29.md`.
7. `R4_011_S10_RESIDUAL_AUDIT.md`.
8. `R4_012_CANONICAL_SNAPSHOT_ENCODING.md` e `R4_012_SCOPE_DISPOSITION_2026-11-30.md`.
9. `R4_FINDINGS_REPRODUCTION_MATRIX.md`, `R4_INDEPENDENT_REVIEW_DOSSIER.md` e `R4_INDEPENDENT_REVIEW_PACKET.md`.
10. `SUN-V2/benchmarks/r3/r3_transaction_core.py`, `r3_candidate_snapshots.py`, `r3_resource_ledger.py`.
11. Todos os `test_r4_*.py` relevantes e `run_r4_validation.py`.
12. O diff integral de PR #1353 em relação à base indicada.

Registre o inventário real dos arquivos lidos. Se um arquivo obrigatório estiver ausente, registre-o; não presuma conteúdo.

## 4. Revalidar os sete achados do relatório anterior

Para cada ADV-R4-01..07, dê veredito explícito: CONFIRMED, PARTIALLY CONFIRMED, NOT REPRODUCED, DEFERRED ou UNKNOWN. Cite arquivo, função, linha, reprodução, teste e impacto.

- **ADV-R4-01:** confirmar se o candidato separa aplicação exactly-once de SAMPLE/COMMIT da fronteira explícita de irreversibilidade. Não exigir undo journal ou rollback sem base normativa.
- **ADV-R4-02:** verificar se os símbolos `TransactionCoordinator`, `ParticipantState`, `applied_mutators` e `rollback()` existem no alvo real. Não repetir o finding se o código citado não existir.
- **ADV-R4-03:** avaliar risco de common-mode specification failure entre R2/R3. Independência de código não prova independência de pressupostos. Verificar invariantes derivados diretamente de R1 sem modificar R2.
- **ADV-R4-04:** conferir o esquema real de `ResourceLedger`, a separação em relação ao `TransactionBook` e o que P-D/P-E serializam. Não inventar `transaction_id` ou reconciliação ausente do modelo.
- **ADV-R4-05:** procurar literalmente o caminho `max(participant.local_tick, tick)` e os tipos referidos. Não recomendar correção para símbolo inexistente.
- **ADV-R4-06:** confirmar que R3 é Python descartável. Avaliar vetores Rust como trabalho pós-R5, não como obrigação de produção durante R4.
- **ADV-R4-07:** confirmar limites sintéticos W00–W09. Não exigir cenários Mega Drive/Sega CD/32X nesta fase SMS.

## 5. R4-010 — alternativa C e fronteiras explícitas

Inspecione o código e os testes, não apenas a documentação:

- `TxMarker` não deve carregar a semântica de irreversibilidade como substituto da fronteira.
- `IrreversibilityBoundary(identity, effect_marker_identity, at_common)` deve ter identidade válida, alvo existente, instante exato e cronologia definida.
- SAMPLE/COMMIT aplicados são preservados exactly-once.
- Sem fronteira aplicada, cancelamento pode encerrar somente o sufixo pendente; nunca apaga o prefixo já aplicado.
- Fronteira aplicada bloqueia cancelamento como LateInput sem mutação.
- Fronteira antes do efeito, em instante divergente, duplicada ou com marcadores causais pendentes deve ser rejeitada atomicamente.
- Verifique o caso de empate no instante da fronteira: cancelamento não pode ganhar precedência por ordem de chamada; deve ficar BLOCKED até a resolução explícita.
- Verifique que `reach_next_marker()` não pula uma fronteira pendente e que capture/restore não persiste progresso posterior a uma fronteira não aplicada.
- Avalie criticamente a exigência `boundary.at_common > effect_marker.at_common`: ela é uma regra do modelo candidate-local autorizada, mas verifique se a restrição é compatível com R1 e se algum caso de mesma coordenada com relação causal explícita foi indevidamente excluído. Não invente microsteps ou fases para forçar igualdade.

## 6. R4-011 — S8/S9, preflight e atomicidade

Verifique o estado final, inclusive:

- S8: CANCELLED não conserva `ready_marker` nem `wait_source`.
- S9: `failure` após recovery é diagnóstico histórico; `state` governa lifecycle.
- Preflight global apenas em `submit`, `reach_next_marker`, `recover`, `capture` e `restore`.
- Demais mutadores validam somente o alvo e preservam irmãos inválidos literalmente.
- `_find()`/`_store()` não dereferenciam irmãos estruturalmente malformados.
- Verifique atomicidade para alvo inválido/irmão válido e alvo válido/irmão inválido.
- Confirme a correção S10: prefixo causal aplicado, predecessor pendente não pode ficar atrás do progresso, recovery valida antes de transicionar e o progresso não regride.
- Empates sem relação causal explícita permanecem sem precedência física inferida.

## 7. R4-012 — snapshots candidate-local

- Decoder rejeita frações não reduzidas e dados semanticamente inválidos mesmo com JSON canônico e SHA-256 recalculado.
- Restore incompatível preserva o estado ativo e não publica estado parcial.
- Replay inválido não chama callback nem avança cursor.
- Confirme que P-D/P-E são snapshots candidate-local, não snapshot integral SMS e não satisfazem por si só R1 C11.
- Não ampliar R3 artificialmente para serializar CPU/IRQ/VDP/PSG ausentes.

## 8. CI e proveniência

Para run #46420151895, conferir artefatos e jobs no SHA exato:

- Esperado PASS: R3 Linux/Windows, R2 independente Linux, R2 Python Windows, equivalência Linux/Windows dos corpora canônico/replayable/W05, change-impact, documentation hygiene e Rust quality/unit-regression meta-gate.
- Esperado SKIPPED/NOT RUN: workflow validation, CPAL, YM2413, scheduler stress, WGPU POC, SDL3, SMS frame pacing, Rust workspace, Z80, PSG e VDP, se assim constarem nos jobs.
- Não declarar hardware, concorrência real, runtime CHRONOS Rust ou 60 FPS como validados.
- Verifique que R1/R2 não foram alterados no candidato.

## 9. Mitigação adicional e pendências de escopo

O candidato inclui `SUN-V2/benchmarks/r3/test_r4_03_r1_axiomatic_invariants.py`, com sete propriedades derivadas diretamente de R1 e sem imports R2/P-A, e `SUN-V2/docs/temporal-core/R4_003_W05_SCOPE_DISPOSITION_2026-11-30.md`, que mantém FUP-01 PARTIAL com as lacunas não comparáveis. Revise ambos e não trate a suíte axiomática como prova de independência total.

### Pendências de escopo que devem permanecer visíveis

- **R4-003/W05:** PARTIAL; as lacunas PARTIAL/ABSENT/NOT COMPARABLE não podem ser apagadas por sucesso da suíte.
- **R4-006/W09:** candidate-local por disposição; não é snapshot integral SMS.
- **W06:** UNKNOWN.
- **W07:** UNKNOWN/BLOCKED.
- **R4-001:** esta revisão só satisfaz o acompanhamento se estiver vinculada ao SHA exato `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9` e tiver método/evidência suficientes.
- R4-010/011/012 só podem ser recomendados para fechamento após revisão do candidato e aceitação formal do responsável.

## 10. Formato obrigatório do relatório

1. Identidade do alvo: SHA completo, ZIP, branch, modelo/versão e data.
2. Inventário de arquivos efetivamente lidos.
3. Resumo executivo e veredito: APPROVE / CONDITIONAL / REJECT / BLOCKED (sem aprovar R4/R5).
4. Tabela ADV-R4-01..07 com estado, evidência e reprodução.
5. Disposições específicas de R4-010, R4-011, R4-012.
6. Matriz dos jobs CI: PASS / FAIL / BLOCKED / NOT RUN / SKIPPED.
7. Findings novos com severidade, arquivo/linha, comando de reprodução, resultado observado, impacto e correção recomendada.
8. Riscos residuais e itens UNKNOWN.
9. Lista explícita de critérios satisfeitos e não satisfeitos.
10. Conclusão inequívoca sobre se o candidato está tecnicamente apto a prosseguir para decisão de gate, sem declarar o gate aprovado.

Não altere o repositório. Não crie commits, PRs ou código corretivo. Não escolha candidato de produção. Não aprove R4/R5.

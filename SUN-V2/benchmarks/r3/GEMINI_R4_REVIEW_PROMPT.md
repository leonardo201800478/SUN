# SUN V2 / CHRONOS — prompt de revisão adversarial R4 (Gemini)

> **Template de execução.** Antes de enviar, substitua `<REVIEW_SHA>` pelo SHA completo publicado em `main` após o merge do pacote de validação. O ZIP deve ser baixado desse mesmo SHA. Não revise uma cópia parcial nem um HEAD diferente.

## Identidade imutável do alvo

- Repositório: https://github.com/leonardo201800478/SUN
- Branch: `main`
- SHA exato a revisar: `<REVIEW_SHA>`
- ZIP completo: https://github.com/leonardo201800478/SUN/archive/<REVIEW_SHA>.zip
- Executor de validação: `SUN-V2/benchmarks/r3/run_r4_validation.py`
- Prompt versionado: `SUN-V2/benchmarks/r3/GEMINI_R4_REVIEW_PROMPT.md`

**Primeiro passo obrigatório:** confirme que o ZIP contém exatamente o commit `<REVIEW_SHA>`. Se não conseguir confirmar, interrompa e declare `BLOCKED`. Não substitua o alvo por uma versão mais recente da branch.

## Papel e objetivo

Atue como revisor técnico externo adversarial do gate CHRONOS R4 do SUN V2. Procure defeitos, contradições, pressupostos ocultos, lacunas de evidência e testes que passam sem discriminar a propriedade alegada.

Não faça alterações no repositório. Não crie commits, PRs ou código corretivo. Não aprove R4/R5. Produza um relatório técnico verificável associado ao SHA exato.

## Estado de governança que deve ser respeitado

- R0: aprovado.
- R1: aprovado, versão normativa v0.3.18.
- R2: aprovado; o oráculo independente deve permanecer intocado.
- R3: fechado como `READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED`.
- R4: `IN PROGRESS — NOT APPROVED`.
- R5: bloqueado.
- Nenhum código de produção CHRONOS/V2 pode ser implementado antes da aprovação explícita de R5.
- Não há orçamento para console físico, placa de captura ou analisador lógico. Hardware físico não é pré-requisito; não invente evidência física.
- Emuladores são referências comparativas sob demanda, não autoridades absolutas nem uma bateria rotineira.

## Arquivos e evidências obrigatórios

Leia integralmente, quando existentes no SHA:

1. `SUN-V2/PROJECT_INSTRUCTIONS.md`
2. `SUN-V2/README.md`
3. `SUN-V2/ROADMAP.md`
4. `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`
5. Closeout e evidências de R2 efetivamente presentes.
6. `SUN-V2/docs/temporal-core/R3_CLOSEOUT.md`
7. `SUN-V2/docs/temporal-core/R4_ADVERSARIAL_REVIEW.md`
8. `SUN-V2/docs/temporal-core/R4_CORRECTION_EXECUTION_PLAN.md`
9. `SUN-V2/docs/temporal-core/R4_011_S10_RESIDUAL_AUDIT.md`
10. `SUN-V2/docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md)
11. Todo o diretório `SUN-V2/verification/r2_reference/`.
12. Os módulos `SUN-V2/benchmarks/r3/` relacionados a transações, snapshots, P-D/P-E e todos os `test_r4_*.py`.
13. `SUN-V2/benchmarks/r3/run_r4_validation.py` e seu relatório JSON CI, se fornecido.

Se um caminho não existir, registre a ausência. Não invente um substituto nem presuma que um arquivo citado existe.

## Escopo adversarial

### A. Integridade, proveniência e rastreabilidade
- Confirmar SHA, branch, ZIP e identidade do pacote.
- Inventariar os arquivos efetivamente lidos.
- Conferir se os relatórios de CI correspondem ao SHA revisado, distinguindo HEAD de PR, merge commit e commits históricos.
- Separar FACT, OBSERVATION, HYPOTHESIS/INFERENCE e UNKNOWN.
- Não aceitar uma contagem de testes ou status de CI sem vínculo ao SHA e ao comando executado.

### B. R1 e independência do oráculo R2
- Conferir aderência dos protótipos R3 ao contrato R1 aprovado.
- Examinar a independência conceitual e de implementação de R2 em relação a P-A/P-D/P-E.
- Procurar compartilhamento indevido de algoritmos, estruturas, helpers ou pressupostos.
- Verificar que R1 e R2 não foram alterados para fazer os candidatos concordarem.
- O executor R4 registra hashes de R1 e dos arquivos R2 antes/depois; avalie o que essa evidência prova e o que não prova.

### C. R3, cobertura e comparabilidade
- Conferir as matrizes W05–W09 e as classificações PASS/PARTIAL/ABSENT/UNKNOWN/BLOCKED/NOT COMPARABLE.
- Verificar se as cargas e semânticas dos benchmarks são comparáveis.
- Não extrapolar benchmark Python para Rust, hardware real, 60 FPS, frame pacing ou input-to-photon.
- Confirmar `NO CANDIDATE SELECTED`.
- Não tratar snapshot candidate-local como snapshot completo da máquina SMS.

### D. R4-010 / P1 — COMMIT e irreversibilidade
- Examinar `COMMIT + irreversible=false`.
- Confrontar R1 §7.3 e §16.7 com `_validate_spec()`, `commit_effect()`, `cancel()`, R2 e os testes de caracterização.
- Separar comportamento observado do protótipo de semântica normativa.
- Avaliar as alternativas A/B/C do plano ou propor outra, explicitando consequências e invariantes.
- Não alterar R2 para coincidir com R3.
- Recomendar a matriz mínima discriminante, sem inventar rollback ou comportamento de hardware.

### E. R4-011 / P1 — TransactionBook, ledger e S10
- Verificar a correção candidate-local atualmente presente em `r3_transaction_core.py`: prefixo causal, predecessor pendente, validação antes de `recover()` e `reach_next_marker()`, monotonicidade de `progress_common`.
- Conferir testes de S10, captura/restauração P-D/P-E, exactly-once, fronteira igual e marcadores simultâneos.
- Confirmar a proveniência das alterações integradas pelas PRs #1322 e #1324–#1329, sem tomar o histórico documental como prova suficiente.
- Distinguir o defeito S10 originalmente reproduzido dos pontos posteriores ainda sem disposição normativa: S8/S9 (`failure` residual e retenção do diagnóstico), preflight global de mutadores e atomicidade candidate-local.
- Identificar se o código e os documentos descrevem o mesmo estado.
- Não inferir precedência entre marcadores no mesmo instante apenas pela ordem da tupla.

### F. Arquitetura e riscos adicionais
- Avaliar o conceito CHRONOS híbrido mínimo sem selecionar heap, agenda global, threads, callbacks por T-state ou granularidade de eventos sem evidência.
- Examinar horizonte seguro, avanço limitado, sincronização sob demanda, deadlines seletivos, simultaneidade, causalidade, transações suspensíveis, WAIT, IRQ/NMI e snapshots.
- Identificar contratos ambíguos, não testáveis, contraditórios ou não cobertos.
- Não exigir hardware físico.
- Usar emuladores somente se houver impasse técnico específico; registrar versão/commit, perfil, ROM/hash, cenário, observáveis e limitações.

## Formato obrigatório do relatório

1. **Identidade:** SHA completo, ZIP, data, modelo/versão Gemini.
2. **Escopo:** arquivos lidos, arquivos não lidos e motivo.
3. **Resumo executivo:** 5–15 pontos, sem declarar aprovação de gate.
4. **Veredito por finding:** R4-001, R4-010 e R4-011 com `PASS`, `FAIL`, `BLOCKED` ou `NOT RUN`. Nunca transformar `SKIPPED` em `PASS`.
5. **Achados:** ID único, severidade, arquivo/linha, descrição, consequência, evidência reproduzível e correção mínima sugerida.
6. **Matriz de rastreabilidade:** requisito R1 → comportamento R3 → teste → resultado → limite.
7. **Riscos adicionais:** findings novos fora dos IDs conhecidos.
8. **UNKNOWN e limites:** o que não pode ser concluído pelo material disponível.
9. **Recomendações:** separar correções obrigatórias, decisões normativas e melhorias opcionais.
10. **Conclusão:** dizer se o pacote está pronto para continuar R4, quais blockers permanecem e quais evidências faltam. Não declarar R4 aprovado nem selecionar candidato.

## Regras de qualidade

- Toda afirmação crítica deve apontar arquivo, função/teste e linha aproximada.
- Diferencie bug confirmado de hipótese e de preferência arquitetural.
- Não trate coincidência entre emuladores como prova física.
- Não presuma que testes existentes cobrem casos que não executam.
- Não declare que executou comandos que não executou.
- Se não tiver ambiente de execução, marque a validação como `NOT RUN` e analise estaticamente.
- Não modifique o ZIP, não proponha alteração de R1/R2 para acomodar candidato e não escreva código de produção.

## Pergunta final

No SHA `<REVIEW_SHA>`, quais defeitos e riscos técnicos demonstráveis impedem ou condicionam a aprovação de R4? Em particular, R4-010 tem semântica normativa suficiente para decidir `COMMIT + irreversible=false`, e a correção S10 integrada em R3 realmente satisfaz os invariantes R1 sem introduzir pressupostos indevidos sobre simultaneidade, preflight global ou estado de falha? Quais evidências e decisões mínimas ainda faltam, preservando R2 e mantendo R5 bloqueado?

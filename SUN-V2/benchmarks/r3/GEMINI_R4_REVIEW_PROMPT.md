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
10. `SUN-V2/docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md`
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


## Escopo atualizado — candidato consolidado e decisões de 30/11/2026

Este bloco complementa as instruções anteriores. Deve ser aplicado ao SHA indicado no cabeçalho, nunca presumido a partir de um SHA histórico.

### G. Candidato consolidado e CI — conferir novamente no SHA de revisão

A PR #1353 reuniu as disposições R4-010/C, R4-011 e R4-012 em um candidato R3 descartável. O último HEAD conhecido antes da publicação deste prompt foi `a00ef5ef62e0f39a237d8dff5f513f9a6bc1d611`, CI #46341991551 SUCCESS. Esse registro é apenas uma referência histórica: **não transfira os resultados para outro SHA** e não trate o SHA da PR como publicado em `main` sem verificar.

No SHA exato a revisar, confira:
- R3: 482/482 Linux e 482/482 Windows;
- R2 independente Linux: 256 testes, mutation checks PASS;
- R2 Python Windows: 256 testes, mutation checks PASS;
- P-A: 211 testes por plataforma; W05: 7 testes por plataforma;
- corpora canônico, replayable e W05 byte-identical entre Linux/Windows;
- W06–W09 funcionais apenas dentro dos cenários sintéticos declarados;
- Windows CPU-time `SKIPPED_COARSE_RESOLUTION` e jobs hardware/runtime Rust SKIPPED não são PASS.

Confirme os relatórios JSON do runner R4, os artefatos CI e os hashes protegidos de R1/R2. Não aceite a descrição da PR como substituto da inspeção do código.

### H. R4-010/C — efeito aplicado versus irreversibilidade

A disposição do responsável em 29/11/2026 autorizou a alternativa C:
- aplicação SAMPLE/COMMIT exactly-once é separada da fronteira de irreversibilidade;
- a fronteira tem descritor próprio `IrreversibilityBoundary(identity, effect_marker_identity, at_common)` e ledger separado;
- aplicação requer efeito prévio correspondente, timestamp exato, cronologia monotônica e ausência de marcadores causais pendentes;
- retry idêntico é idempotente; retry divergente, fronteira duplicada ou fora do instante declarado é rejeitado atomicamente;
- cancelamento antes da fronteira preserva o prefixo aplicado e encerra apenas o sufixo pendente, sem rollback/compensação implícita;
- após fronteira aplicada, cancelamento é LateInput;
- cancelamento no instante de fronteira elegível ainda não resolvida é BLOCKED sem mutação;
- `reach_next_marker()` não pode pular fronteira pendente e snapshots não podem persistir progresso posterior a ela.

Audite o ledger, o validador, `apply_irreversibility_boundary()`, `cancel()`, `reach_next_marker()`, recovery e P-D/P-E. Verifique simultaneidade e igualdade de fronteira sem inferir precedência pela ordem de chamada ou inserção. A autorização do responsável não elimina a necessidade de verificar a implementação nem aprova R4.

### I. R4-011 — S8/S9, S10 e escopo de preflight

Disposição autorizada em 30/11/2026:
- S8: CANCELLED não retém `ready_marker` nem `wait_source`.
- S9: `failure` após recovery é diagnóstico histórico; `state` governa lifecycle.
- Preflight global somente em `submit`, `reach_next_marker`, `recover`, `capture` e `restore`.
- Os outros 11 mutadores públicos são target-local, incluindo `apply_irreversibility_boundary()`; validam apenas o alvo e preservam irmãos inválidos.
- `_find()`/`_store()` não podem dereferenciar irmãos estruturalmente malformados e devem preservá-los literalmente.
- A matriz deve cobrir alvo válido + irmão inválido, alvo inválido + irmão válido e irmãos malformados.

Não confunda atomicidade de rejeição com preflight global. Não generalize a política a mutadores além dos cinco designados. Verifique que a correção S10 original continua presente: prefixo causal, predecessor pendente, proibição de regressão de `progress_common`, igualdade de fronteira válida e recovery não mutante em livro inválido.

### J. R4-012 — W09 e snapshots candidate-local

- O decoder rejeita frações não reduzidas, exige denominador positivo e inteiros exatos.
- P-D/P-E restore/replay com digest recalculado deve rejeitar atomicamente payloads inválidos, preservar estado ativo e cursor.
- TransactionBook semanticamente inválido deve ser rejeitado mesmo com JSON canônico e SHA-256 válido.
- P-D/P-E são snapshots candidate-local, não snapshots integrais da máquina SMS. Não incluem CPU/Z80, barramento, IRQ/NMI, VDP/VRAM/CRAM, PSG, YM2413 ou host.
- Essa delimitação não satisfaz nem reduz R1 §7.4, §11, §16.10 ou C11 para snapshot integral da máquina; essa validação permanece posterior a R5.

Não tratar SHA-256 como autenticação ou prova semântica. Não expandir R3 para simular máquina SMS completa.

### K. Findings residuais e governança

Avalie explicitamente:
- R4-001: BLOCKER até relatório Gemini vinculado ao SHA completo publicado em main e disposição dos achados.
- R4-003: W05 permanece PARTIAL; não extrapolar para cobertura completa de deadlines/cancelamentos.
- R4-006: snapshot P-D/P-E candidate-local, sem equivalência integral P-D/P-E→R2.
- R4-007: W06 UNKNOWN; W07 UNKNOWN/BLOCKED.
- R4-GOV-001: sincronização de status e proveniência entre PROJECT_INSTRUCTIONS, README, ROADMAP, R4_ADVERSARIAL_REVIEW, este prompt, closeouts e PRs.

A tentativa de `@codex review` na PR #1353 falhou por limite de uso e não produziu parecer. Isso não é revisão limpa, aprovação ou ausência de findings. Gemini é o revisor externo padrão; não existe requisito de revisão humana. O parecer Gemini, por sua vez, não aprova automaticamente o gate: cada finding deve ser triado e a aprovação continua sendo decisão explícita do responsável.

### L. Diretrizes permanentes de produto — contexto, não expansão do R4

O responsável definiu também:
- não há orçamento para consoles físicos, placas de captura ou analisadores lógicos; não exigir hardware físico como gate;
- capturas públicas de vídeo/imagem/áudio podem complementar evidência, com origem, título, perfil/região, contexto, método e limitações registrados;
- emuladores são referências comparativas sob demanda para impasses semânticos, bugs e incompatibilidades, não bateria rotineira nem autoridade física;
- o objetivo futuro de compatibilidade inclui jogos comerciais, homebrew, ports, conversões e hacks;
- Mega Drive, Sega CD e 32X permanecem objetivos futuros. A atividade de Mega Drive/32X e os jogos que exploram áudio digital/CD devem ser considerados no roadmap, sem antecipar fases;
- PicoDrive deve ser usado quando for a referência prática principal/única para um título específico, registrando versão/commit e limitações;
- a sequência permanece SMS primeiro, SG-1000 após estabilização do SMS e demais sistemas somente após gates futuros.

Essas diretrizes não autorizam ampliar a implementação R3/R4, não alteram os gates e não justificam inventar hardware/timing.

## Formato obrigatório do relatório

1. **Identidade:** SHA completo, ZIP, data, modelo/versão Gemini.
2. **Escopo:** arquivos lidos, arquivos não lidos e motivo.
3. **Resumo executivo:** 5–15 pontos, sem declarar aprovação de gate.
4. **Veredito por finding:** R4-001, R4-003, R4-006, R4-007, R4-010, R4-011, R4-012 e R4-GOV-001, cada um com `PASS`, `FAIL`, `BLOCKED`, `PARTIAL`, `UNKNOWN` ou `NOT RUN`, conforme aplicável. Nunca transformar `SKIPPED` em `PASS`.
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

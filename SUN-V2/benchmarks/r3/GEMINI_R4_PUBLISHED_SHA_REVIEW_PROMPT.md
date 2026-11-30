# SUN V2 / CHRONOS — revisão Gemini do SHA publicado em main

**Objetivo:** executar revisão adversarial independente do candidato R4 consolidado no SHA efetivamente publicado em `main`. Este pedido não autoriza alterações, não escolhe candidato de produção e não aprova R4/R5.

## Alvo imutável

- Repositório: https://github.com/leonardo201800478/SUN
- PR que publicou o candidato: https://github.com/leonardo201800478/SUN/pull/1353
- SHA exato em `main`: `b4a3659a98cfd7efdae27e0f68591fca34f2fc40`
- HEAD validado da PR (pai do merge): `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`
- Base main anterior à publicação: `54b67c642d60f1b4896be5f2040dc38affb5ab97`
- ZIP completo do SHA exato: https://github.com/leonardo201800478/SUN/archive/b4a3659a98cfd7efdae27e0f68591fca34f2fc40.zip
- Diff da publicação: https://github.com/leonardo201800478/SUN/compare/54b67c642d60f1b4896be5f2040dc38affb5ab97...b4a3659a98cfd7efdae27e0f68591fca34f2fc40
- CI do HEAD da PR: https://github.com/leonardo201800478/SUN/actions/runs/46420151895 — SUCCESS. R3 490/490 Linux e Windows; R2 independente 256/256 Linux; R2 Python 256/256 Windows; corpora canônico/replayable/W05 equivalentes; documentation hygiene, change-impact e Rust quality/unit regression PASS. Jobs de runtime/hardware foram SKIPPED/NOT RUN e não são PASS.

**Gate de integridade:** antes de analisar, confirme que o ZIP realmente corresponde ao SHA completo acima. Se não puder confirmar, declare BLOCKED. Não substitua o alvo pelo HEAD da PR nem por outro SHA. Registre modelo/versão Gemini e data da análise.

## Governança

- R0/R1/R2 aprovados; R3 fechado como READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED.
- R4 permanece IN PROGRESS — NOT APPROVED; R5 BLOCKED.
- Nenhum código de produção CHRONOS/V2 antes de R5.
- Não alterar R1/R2; não inferir fases físicas, precedência elétrica, WAIT interno ou microtiming.
- SKIPPED != PASS. Não alegar validação de hardware, concorrência real, runtime Rust ou 60 FPS.
- Não alterar o repositório, não criar commits/PRs e não propor merge como parte da revisão.

## Leitura e inspeção obrigatórias

Leia o ZIP integral e registre inventário de arquivos efetivamente lidos. Priorize:
1. `SUN-V2/PROJECT_INSTRUCTIONS.md`, `README.md`, `ROADMAP.md`.
2. R1 v0.3.18 e R2 closeout/modelo/testes, sem modificar seus contratos.
3. `R3_CLOSEOUT.md`, `R4_ADVERSARIAL_REVIEW.md`, matriz de findings, dossier e packet de revisão.
4. Disposições R4-010/C, R4-011/S8/S9/preflight/S10, R4-012/W09 e disposição W05.
5. Código dos protótipos descartáveis, ResourceLedger, TransactionBook, snapshots e todos os testes `test_r4_*.py`.
6. Diff completo entre a base main anterior e o SHA publicado.
7. CI #46420151895 e artefatos: confirmar expected_sha/head_sha, proteção de R1/R2 e worktree limpo.

Se um arquivo ou artefato não estiver disponível, registre NOT AVAILABLE; não suponha seu conteúdo.

## Revisão adversarial

Reavalie ADV-R4-01..07 com veredito CONFIRMED, PARTIALLY CONFIRMED, NOT REPRODUCED, DEFERRED ou UNKNOWN, citando caminho, função, linha, teste e reprodução.

### R4-010/C
Verifique a separação entre aplicação exactly-once de SAMPLE/COMMIT e fronteira explícita de irreversibilidade; prefixo aplicado preservado; cancelamento do sufixo; LateInput após fronteira aplicada; atomicidade de rejeição; empate no instante da fronteira; impossibilidade de pular fronteira pendente por avanço/capture/restore. Avalie a restrição `boundary.at_common > effect_marker.at_common` sem inventar microsteps ou precedência física. Documente que eventos causais distintos no mesmo common coordinate podem ficar fora do modelo candidato.

### R4-011
Verifique S8 (CANCELLED sem ready_marker/wait_source), S9 (failure histórico versus state lifecycle), preflight global somente nas operações designadas, mutadores target-local, preservação literal de irmãos inválidos, segurança de _find/_store e correção S10.

### R4-012
Verifique canonicalização estrita, rejeição semântica mesmo com envelope/hash válidos, restore/replay atômicos e preservação do estado/cursor. Confirme que P-D/P-E são snapshots candidate-local, não snapshot integral SMS e não satisfazem R1 C11.

### Achados e limitações já conhecidos que exigem revalidação
- Relatório Gemini anterior do HEAD `d2425744...`: veredito CONDITIONAL.
- ADV-R4-03: parcialmente mitigado por sete axiomas R1; independência total não provada.
- FUP-01/W05: PARTIAL; não converter lacunas NOT REPRESENTED/NOT COMPARABLE em PASS.
- W06: UNKNOWN; W07: UNKNOWN/BLOCKED.
- R4-006/W09: snapshots candidate-local.
- ADV-R4-06: harness Python não valida Rust de produção; avaliar como deferimento pós-R5.
- ADV-R4-07: escopo atual SMS; não ampliar para Mega Drive/CD/32X.
- O relatório anterior não continha diff bruto integral nem logs JSON completos de CI. Não herdar seu veredito como prova suficiente para o SHA publicado.
- R4-010/011/012 precisam de disposição explícita do responsável; parecer técnico não aprova automaticamente o gate.

## Formato do relatório

1. Identidade do alvo: SHA, ZIP verificado, base/diff, modelo e data.
2. Inventário dos arquivos e artefatos efetivamente lidos.
3. Veredito geral APPROVE / CONDITIONAL / REJECT / BLOCKED, sem aprovar R4/R5.
4. Tabela ADV-R4-01..07 com evidência, reprodução e severidade.
5. Análise detalhada R4-010/C, R4-011 e R4-012.
6. Matriz de CI: PASS / FAIL / BLOCKED / NOT RUN / SKIPPED.
7. Findings novos: severidade, caminho/linha, reprodução, impacto e correção recomendada.
8. Riscos residuais e UNKNOWN.
9. Critérios satisfeitos e não satisfeitos.
10. Conclusão sobre aptidão técnica para decisão formal do gate, sem declarar R4/R5 aprovados.

O resultado deve ser independente, rastreável ao SHA publicado e explícito sobre limitações.
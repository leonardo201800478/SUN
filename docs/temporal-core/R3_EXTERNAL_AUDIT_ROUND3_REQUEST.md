# SUN V2 — brief de auditoria externa complementar R3 (entrega direta pelo GitHub)

## Identificação imutável

- Repositório: https://github.com/leonardo201800478/SUN
- Branch: `main`
- SHA obrigatório: `b6acdeb1f4cd0e1649b59bc714a57073e2c82266`
- Árvore: https://github.com/leonardo201800478/SUN/tree/b6acdeb1f4cd0e1649b59bc714a57073e2c82266/SUN-V2
- Pacote-fonte exato: workflow [#48894568219](https://github.com/leonardo201800478/SUN/actions/runs/48894568219)
- Job `R3 audit source package (exact commit)`: SUCCESS.
- Artifact: `sun-v2-r3-source-b6acdeb1f4cd0e1649b59bc714a57073e2c82266`, ID `16578743908`.
- Download direto: https://api.github.com/repos/leonardo201800478/SUN/actions/artifacts/16578743908/zip
- Tamanho externo reportado: 6,007,694 bytes.
- Digest reportado pelo GitHub: `sha256:1245b6de1524df389f048103423fbcb0efa24039dfb6858c45d321b119492615`.

O artefato foi gerado pelo workflow no evento `push`, branch `main`, HEAD `b6acdeb1f4cd0e1649b59bc714a57073e2c82266`. A confirmação do job não substitui a confirmação do auditor de que baixou, abriu e leu os materiais.

## Contexto da rodada anterior

A rodada 3 recebida em 12/12/2026 foi `INCONCLUSIVE — INSUFFICIENT ACCESS / DELIVERY BLOCKED`. O auditor leu o índice e 14 documentos de um bundle histórico, parcialmente o 15º, mas não recebeu seis bundles de código/testes/oráculos/governança. Nenhum fonte Rust/Python foi inspecionado; execução e hash independente foram NOT RUN/NOT VERIFIED.

A disposição completa está em [R3_EXTERNAL_AUDIT_ROUND3_DISPOSITION_20261212.md](R3_EXTERNAL_AUDIT_ROUND3_DISPOSITION_20261212.md). Não repetir o envio dos anexos antigos truncados. Use o pacote e a árvore GitHub acima.

## Objetivo

Realizar inspeção independente do snapshot exato `b6acdeb1f4cd0e1649b59bc714a57073e2c82266`, completando as lacunas de acesso registradas. Este brief não solicita aprovação automática de R3 nem seleção de arquitetura.

## Confirmação inicial obrigatória

Antes de emitir qualquer conclusão:
1. Confirme se o link do artefato foi acessado, baixado e aberto.
2. Confirme o SHA efetivamente examinado.
3. Informe quantidade e caminhos de arquivos realmente lidos, separando leitura integral e parcial.
4. Liste arquivos ausentes, inacessíveis ou truncados.
5. Se o artefato não puder ser acessado, pare a conclusão técnica e reporte `BLOCKED — INSUFFICIENT ACCESS`.

A árvore GitHub no SHA imutável é alternativa de navegação. Não confunda ver o índice, listar paths ou ler um manifesto com ler o conteúdo dos arquivos.

## Escopo de inspeção

### A. Crates Rust e fronteiras temporais

Leia os arquivos-fonte relevantes, manifests e testes dos crates:

- `SUN-V2/crates/chronos-time/`
- `SUN-V2/crates/observability/`
- `SUN-V2/crates/bus-core/`
- `SUN-V2/crates/chronos-coordinator/`
- `SUN-V2/crates/sms-memory/`
- `SUN-V2/crates/sms-psg/`
- `SUN-V2/crates/sms-vdp/`
- `SUN-V2/crates/z80-bus-adapter/`
- `SUN-V2/crates/z80-chronos-bridge/`
- `SUN-V2/crates/z80-core/`

Verifique separação entre contrato e implementação, determinismo, aritmética exata/overflow, fronteiras de barramento, transações suspensíveis/retomáveis, WAIT/TW, IRQ/NMI/acknowledge, continuidade e autoridade temporal. Não infira comportamento físico sem fonte primária ou medição.

### B. Protótipos P-A, P-D e P-E

Leia implementação, testes, fixtures, corpora e runners em `SUN-V2/benchmarks/r3/`. Examine causalidade, simultaneidade/UNKNOWN, avanço limitado, horizonte seguro, deadlines, cancelamento, gerações, atomicidade, transações, snapshots/restore/replay e limites de comparabilidade. Não selecione candidato por preferência ou microbenchmark sintético.

### C. R2 independente e R2-B derivado

Leia diretamente `SUN-V2/verification/r2_reference/` e `SUN-V2/verification/r2b_candidate/`. Verifique dependências/importações, fixtures, relatórios e isolamento real. R2 primário permanece o único oráculo independente aprovado; R2-B é derivado e não deve ser tratado como segundo oráculo independente nem como equivalente diferencial integral de snapshot/replay nos casos excluídos por AUD-005.

### D. Governança, contratos e workflows

Leia os documentos normativos, closeouts, matriz W05/FUP-01, findings e workflows do mesmo SHA. Confronte README, PROJECT_INSTRUCTIONS, ROADMAP, WORK_STATE, R1 v0.3.22, R2 v0.3.22 e R3. Preserve addenda históricos; classifique supersessão sem reescrever o passado. Examine path filters, SHA esperado, jobs, runners/toolchains e distinção entre PASS/SKIPPED.

## Evidência e método

Para cada conclusão use `FACT`, `OBSERVATION`, `HYPOTHESIS/INFERENCE` ou `UNKNOWN`. Separe:
1. inspeção estática;
2. execução de testes;
3. compilação;
4. validação de desempenho;
5. validação criptográfica;
6. evidência física/documental de hardware.

Não declare teste executado por ter lido seu código. Não declare hash recalculado por ter lido um digest do manifesto. Se não houver ambiente, marque `NOT RUN`.

## Findings anteriores e limites que devem permanecer visíveis

Reavalie F-AUD2-01/02/03 com evidência. Preserve:
- W05/FUP-01 `PARTIAL`, incluindo limites `NOT COMPARABLE` e `CANDIDATE-LOCAL`;
- W06 `UNKNOWN`;
- W07 `UNKNOWN/BLOCKED`;
- W09 `CANDIDATE-LOCAL`;
- C16 `SYNTHETIC_EXPERIMENT`; CPU-time `SKIPPED`;
- R2-B derivado, não independente;
- `SKIPPED` e `NOT RUN` nunca equivalem a `PASS`;
- `NO CANDIDATE SELECTED`.

Não inferir timing físico, snapshot integral de máquina SMS, 60 FPS, frame pacing ou desempenho de runtime Rust a partir dos protótipos Python.

## Formato obrigatório do relatório

1. SHA efetivamente examinado e confirmação de acesso.
2. Matriz de cobertura arquivo a arquivo: estado `READ FULLY`, `READ PARTIALLY`, `NOT VERIFIED` ou `BLOCKED`.
3. Integridade criptográfica por objeto: `PASS`, `FAIL` ou `NOT RUN`.
4. Análise técnica de P-A/P-D/P-E com caminhos e funções/testes.
5. Análise de independência R2/R2-B.
6. Análise dos crates Rust e limites de produção.
7. Análise de workflows/CI.
8. Execução e compilação, ou `NOT RUN` com motivo.
9. Findings por severidade, evidência, impacto e disposição.
10. Reavaliação F-AUD2-01/02/03.
11. Parecer final, escopo, limitações e itens não examinados.

## Restrições de governança

- O alvo é exclusivamente `b6acdeb1f4cd0e1649b59bc714a57073e2c82266`; não misture arquivos de outro commit.
- Não aprovar R3 automaticamente nem escolher P-A/P-D/P-E.
- Não iniciar R4/R5 dentro desta auditoria.
- Não modificar R1/R2 ou código de produção.
- Não promover UNKNOWN, NOT COMPARABLE, CANDIDATE-LOCAL, SKIPPED ou NOT RUN a PASS.
- Não inferir fidelidade física ou desempenho de runtime a partir de protótipos sintéticos.

## Critério de qualidade

Toda conclusão material deve apontar para arquivo, seção, função, teste ou log realmente examinado. Se o conteúdo não foi acessado, classifique como UNKNOWN/BLOCKED. O resultado pode ser `PASS WITH LIMITATIONS`, `PARTIAL` ou `INCONCLUSIVE`, conforme a cobertura real. O parecer não altera o estado formal do Gate R3; a decisão de gate é registrada separadamente pelo responsável.


---

## Nota de governança — pedido externo não ativo (12/12/2026)

Este brief permanece preservado como registro da tentativa de entrega da rodada 3. O responsável determinou que inspeção externa só seja solicitada ao final da fase e quando tecnicamente necessária. **Não enviar nem reabrir este pedido neste momento.** A conclusão de C16 e a decisão do Gate R3 seguem a evidência interna e o closeout vigente em `R3_CLOSEOUT.md`. Reconsiderar revisão externa somente ao final de R4, caso surja questão material que não possa ser resolvida adequadamente por CI, testes, rastreabilidade e revisão adversarial interna.

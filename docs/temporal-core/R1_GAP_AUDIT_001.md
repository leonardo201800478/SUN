# R1 — auditoria inicial de lacunas documentais

**Data:** 2026-12-04
**Estado:** AUDITORIA PARCIAL — NÃO APROVA R1
**Baseline:** R1 v0.3.18, SHA histórico `ac912f342ff303b3fdc554b90d00e85b23d86c76`
**Governança:** R0 APROVADO; R1 EM ELABORAÇÃO — NÃO APROVADO; R2–R5 NÃO APROVADOS.

## 1. Achados confirmados

### R1-AUD-001 — critério de saída sem identificador R1-EXIT-02

- **Classificação:** DOCUMENTATION / TRACEABILITY GAP.
- **Observação:** a seção 14 contém R1-EXIT-01 (taxonomia temporal) e R1-EXIT-03 (ciclo de vida transacional), mas o requisito de classificação normativa C01–C16 aparece como bullet sem ID.
- **Impacto:** a matriz de saída não tem identificador contínuo e rastreável para comprovar classificação MUST/SHOULD/MAY, proprietário, pré/pós-condições, erros, proveniência e vínculo com a etapa de validação aplicável (R2/R3/F6). C16 é SHOULD e aponta a benchmarks R3 e medição integrada F6; não deve receber propriedade R2 artificial.
- **Correção aplicada nesta revisão:** atribuído explicitamente o ID **R1-EXIT-02 — Classificação normativa e rastreabilidade** ao requisito existente. O escopo semântico não foi ampliado; foi formalizada a identidade do critério.
- **Estado:** CORRIGIDO DOCUMENTALMENTE; conteúdo da matriz 17.1 ainda requer auditoria adversarial e aprovação R1.

### R1-AUD-002 — status normativo divergente entre documentos

- **Classificação:** GOVERNANCE / DOCUMENTATION.
- **Observação:** `README.md`, `PROJECT_INSTRUCTIONS.md` e `ROADMAP.md` continham autorizações R5 e estados aprovados que divergiam do estado de governança atual; `R4_ADVERSARIAL_REVIEW.md` já registrava R4 como IN PROGRESS — NOT APPROVED.
- **Correção:** reset de governança publicado na PR #1555 e refletido no estado atual de `README.md`, `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md`, R1–R5 closeouts e ADR-0004/0005. Addenda anteriores foram identificados explicitamente como históricos.
- **Estado:** CORRIGIDO NA MAIN pelo merge SHA `13e868ac1ad94c50ae038c0451fe769ae3f1da1e`.

### R1-AUD-003 — baseline R1 v0.3.18 preservada como histórico

- **Classificação:** VERSIONING / GOVERNANCE.
- **Observação:** o conteúdo v0.3.18 e a aprovação histórica de 24/11/2026 continuam disponíveis, mas a sequência vigente exige R1 em elaboração.
- **Correção:** banner de estado atual em `R1_TEMPORAL_CONTRACTS.md`; registro da aprovação anterior preservado como histórico.
- **Estado:** CORRIGIDO DOCUMENTALMENTE; revisão integral do contrato ainda NÃO EXECUTADA.

### R1-AUD-004 — requisitos de desempenho atualizados após a baseline

- **Classificação:** TRACEABILITY / PERFORMANCE.
- **Observação:** C16/§18 de R1 remete a benchmarks R3 e à medição integrada futura; desde então foi registrado o teto de 8,00 ms/frame para SMS base sem FM em `docs/performance/SMS_PERF_BUDGET_001.md`.
- **Impacto:** a revisão R1 deve verificar se C16/§18 e o critério de aceitação do Temporal Core referenciam corretamente o orçamento de 8 ms sem confundir benchmark local, custo de frame e frame pacing.
- **Correção aplicada:** §18 agora distingue benchmark sintético R3, medição integrada de `step_frame()` e frame pacing; referencia `SMS_PERF_BUDGET_001.md` e mantém o teto de 8,00 ms como critério de máquina, sem promovê-lo a propriedade temporal isolada ou PASS medido.
- **Estado:** RESOLVIDO DOCUMENTALMENTE; a medição integrada continua BLOCKED / NOT RUN até a máquina SMS vertical completa.

### R1-AUD-005 — R1-EXIT-03 não contempla HYPOTHESIS/INFERENCE usado na matriz de fronteiras

- **Classificação:** NORMATIVE CONSISTENCY / EVIDENCE TAXONOMY.
- **Observação:** o critério R1-EXIT-03 exigia FACT/OBSERVATION ou UNKNOWN, mas a §7.5 classifica explicitamente a amostragem de leitura de memória não-M1 e a leitura de I/O como INFERENCE delimitada.
- **Impacto:** a matriz poderia satisfazer a classificação de evidência e ainda assim falhar literalmente no critério de saída; alternativamente, um revisor poderia tratar indevidamente a inferência como FACT.
- **Correção aplicada:** R1-EXIT-03 agora admite HYPOTHESIS/INFERENCE somente com justificativa, escopo e limitação explícitos, proibindo sua promoção a FACT e exigindo que a limitação afete a alegação de compatibilidade.
- **Estado:** CORRIGIDO DOCUMENTALMENTE; confirmar consistência na revisão integral de §7.5 e §16.15.

## 2. Pontos já cobertos na baseline, sujeitos à revalidação

A leitura inicial confirma que o contrato contém regras explícitas para:
- monotonicidade, conversões exatas e preservação de resto/fase;
- progresso local, horizonte seguro inclusivo, watermark e conjunto completo de participantes;
- deadlines com proprietário/ID/geração e cancelamento causal;
- simultaneidade, microsteps e UNKNOWN sem precedência por ordem de inserção;
- transações retomáveis, amostragem/commit separados, ledger e exactly-once;
- TW automático Z80, WAIT externo e WAIT de fixture;
- IRQ/NMI/acknowledge com fronteiras por perfil/dispositivo;
- snapshots suportados, eventos e transações pendentes, e `UnsupportedSnapshot` em cortes ambíguos;
- independência de áudio/vídeo/host e critérios de erro.

Esta confirmação é apenas uma inspeção documental inicial. Não demonstra completude, coerência integral, independência do R2 ou fidelidade física.

## 3. Próximas tarefas de R1

1. Auditar cada C01–C16 contra o texto normativo, proprietário, pré/pós-condições, falhas, proveniência e propriedades R2.
2. Verificar a matriz de fronteiras de barramento da §7.5, distinguindo FACT, INFERENCE e UNKNOWN por classe de operação/perfil.
3. Verificar consistência entre §§3–16, §17.1, §18 e os critérios R1-EXIT-01/02/03.
4. Preservar a separação entre o orçamento SMS de 8 ms, benchmark integrado de frame e medições device-local; reavaliar essa distinção se o orçamento ou o perfil de hardware mudar.
5. Revalidar a cobertura R2 existente somente como evidência histórica; não iniciar nova aprovação R2 antes da aprovação atual de R1.
6. Publicar a versão candidata de R1 em PR própria, com revisão independente no SHA exato e aprovação explícita do responsável.

## 4. Limites

- Não iniciar protótipos R3 nem código de produção CHRONOS/V2.
- Não transformar observações de Ares/MAME/Gearsystem em FACT físico.
- Não alterar política de fase, WAIT, commit de barramento ou snapshot sem evidência e rastreabilidade.
- CI documental PASS não aprova R1; SKIPPED não é PASS.


## Revalidação da R1-AUD-002 — sincronização de governança (2026-12-07)

A correção original da R1-AUD-002 foi publicada pela PR #1555 (merge SHA `13e868ac1ad94c50ae038c0451fe769ae3f1da1e`). A revalidação encontrou drift posterior nos documentos canônicos, portanto o finding foi reaberto para verificação documental, sem alterar o estado dos gates:

- `README.md` afirmava que R2 ainda não havia sido iniciado e descrevia somente a evidência histórica da PR #1283.
- `PROJECT_INSTRUCTIONS.md` repetia que R2 não havia sido iniciado e omitia a revalidação ativa na PR #1575.
- `ROADMAP.md` continha o mesmo status desatualizado nos resumos e na fase R2, apesar de já haver uma PR ativa de revalidação.
- `WORK_STATE.md` continha addenda mais recentes, mas seu banner inicial e a data de atualização não refletiam a CI #47704714004 nem a execução posterior #47749615694.
- PR #1575 permanece OPEN e não mesclada. HEAD consultado: `341998bf8226abae01ec81fa7e1cb90241f3036f`. CI #47749615694 terminou FAILURE no job de mutação do candidato R2-B; esse HEAD não deve ser tratado como integralmente validado.
- Última CI integral SUCCESS antes desse HEAD: #47704714004, SHA `ae9363bca1b521311c2ca6a3c2f95129b21191c9`: R2 371/371 e 57/57 mutantes KILLED; R2-B 395/395 e 23/23 mutantes KILLED; demais checks aplicáveis PASS. Essa evidência não é transferida para commits posteriores.

**Correção nesta branch:** sincronizados os resumos vigentes de `README.md`, `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md` e `WORK_STATE.md` com a situação real da PR #1575, preservando registros históricos e mantendo R2 BLOCKED / NÃO APROVADO. Nenhuma autorização R3–R5 ou de produção foi criada.

**Disposição final — CLOSED (2026-12-07):** os quatro documentos canônicos foram sincronizados e a alteração foi publicada pela PR #1576, merge SHA `2bb1ca569430a12e189c33e0b05b4f95e83515bf`. CI #47819969073 / run 13163 terminou **SUCCESS** no HEAD exato da PR `008e8a6d202b35c5087a0b8f41fdf3f76076f59a`: documentation patch hygiene PASS; Windows Rust fmt, Clippy, workspace tests e Release build PASS; PowerShell, V1 isolation, change-impact e quality/unit regression PASS. Workflow validation, R2, R3 e PSG ficaram SKIPPED por não serem escopo da mudança documental. A revisão do diff não encontrou whitespace excedente nas linhas adicionadas. A divergência documental AUD-002 está encerrada.

**Limite preservado:** o fechamento de AUD-002 não aprova R2. A PR #1575 continua independente e R2 permanece BLOCKED / NÃO APROVADO até correção da falha de mutação R2-B, revisão adversarial, closeout e aprovação explícita. R3–R5 e produção CHRONOS/V2 não foram promovidos.

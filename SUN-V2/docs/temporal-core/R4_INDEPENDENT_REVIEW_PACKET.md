# CHRONOS R4 — pacote para revisão independente

**Finalidade:** fornecer a um revisor independente o escopo, os artefatos e as perguntas discriminantes da revisão adversarial R4. Este pacote não é uma aprovação e não substitui o parecer do revisor.

## 1. Alvo imutável da revisão

- **Repositório:** `leonardo201800478/SUN`
- **Branch de referência:** `main`
- **Commit exato a revisar:** `0278ce58ecabeadd5d9166c1c646442f21d24a67`
- **Estado do gate:** R4 IN PROGRESS — NOT APPROVED
- **R3:** READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED
- **R5:** BLOCKED
- **Auditoria preliminar:** [R4_ADVERSARIAL_REVIEW.md](R4_ADVERSARIAL_REVIEW.md)
- **Backlog:** [R3_FOLLOWUP_BACKLOG.md](R3_FOLLOWUP_BACKLOG.md)
- **Contratos normativos:** [R1_TEMPORAL_CONTRACTS.md](R1_TEMPORAL_CONTRACTS.md)
- **Modelo independente:** [R2_REFERENCE_MODEL.md](R2_REFERENCE_MODEL.md), testes e closeout R2
- **Fechamento R3:** [R3_CLOSEOUT.md](R3_CLOSEOUT.md), matrizes W05/W03-W04/W08/W09, protótipos e CI #46217265563

O revisor deve trabalhar sobre o commit exato acima. Se `main` avançar antes do início, registrar o novo SHA e confirmar que o diff posterior é documental e não altera os objetos técnicos revisados. Não emitir aprovação para SHA diferente do efetivamente inspecionado.

## 2. Independência e método

A revisão preliminar foi feita pelo mesmo agente que preparou parte do pacote R3. Ela é auto-revisão e **não** satisfaz FUP-06/R4-001.

O revisor independente deve:
1. Ler R1, R2 e R3 diretamente, sem aceitar este pacote como substituto das fontes.
2. Tentar falsificar as conclusões e reproduzir os casos discriminantes.
3. Distinguir requisito normativo, propriedade do modelo, comportamento do protótipo e evidência física.
4. Não alterar R2 para fazer o candidato passar; divergências devem ser registradas e submetidas a decisão normativa.
5. Preservar W06 UNKNOWN, W07 UNKNOWN/BLOCKED e todos os limites PARTIAL/NOT COMPARABLE.
6. Registrar findings com severidade, arquivo/linha, reprodução, impacto, recomendação e SHA exato.
7. Emitir review formal no GitHub para o SHA revisado: APPROVED, COMMENTED ou REQUEST_CHANGES. Comentário sem review formal não fecha R4-001.

## 3. Findings prioritários para refutação

### R4-010 — semântica de COMMIT e irreversibilidade (P1)

**Arquivos:**
- `SUN-V2/benchmarks/r3/r3_transaction_core.py`
- `SUN-V2/verification/r2_reference/transaction_reference.py`
- `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`, §16.7

**Observação a verificar:**
- `TxMarker` possui o campo `irreversible`.
- `_validate_spec()` aceita `MarkerKind.COMMIT` com `irreversible=False`.
- `commit_effect()` documenta COMMIT como aplicação de efeito irreversível.
- `cancel()` bloqueia cancelamento quando existe qualquer identidade em `tx.committed`; o teste diferencial R2/R3 não detecta a semântica compartilhada.

**Perguntas ao revisor:**
1. O tipo `COMMIT` é, por definição, sempre irreversível no contrato R1 §16.7?
2. Se sim, `COMMIT + irreversible=false` deve ser rejeitado como descritor inválido?
3. Se não, qual semântica permite essa combinação sem representar rollback fictício e como o cancelamento deve tratá-la?
4. O atributo `irreversible` deve ser restrito a SAMPLE, generalizado a efeitos, ou removido/renomeado do modelo?
5. Quais casos de teste distinguem COMMIT irreversível, SAMPLE irreversível, SAMPLE observacional e cancelamento antes/depois do primeiro efeito irreversível?

**Limite:** R1 não define nominalmente o campo Python `TxMarker.irreversible`. Não presumir uma resposta normativa que o texto não contém. R2 permanece imutável até decisão explícita e versionada.

### R4-011 — invariantes semânticas do TransactionBook no snapshot/restore (P1)

**Arquivos:**
- `SUN-V2/benchmarks/r3/r3_transaction_core.py`, `_validate_book()`
- `SUN-V2/benchmarks/r3/r3_candidate_snapshots.py`, `_validate_candidate()`, `capture()`, `_decode_artifact()`, `restore()`
- `SUN-V2/benchmarks/r3/test_r3_candidate_snapshots.py`
- R1 §§16.7, 16.8 e 16.10

**Observação a verificar:** `_validate_book()` valida tipos, identidades e ledgers locais, mas não fecha relações entre `TxState` e os campos de controle. A revisão preliminar identificou que a validação atual não exige, por exemplo:
- WAITING com `wait_source` definido;
- READY com `ready_marker` válido e correspondente à fronteira pendente;
- FAILED com diagnóstico de falha preservado;
- COMPLETED com todos os marcadores e orçamentos de duração/TW satisfeitos;
- consistência de estados terminais com efeitos parciais e ledgers.

**Perguntas ao revisor:**
1. Quais invariantes cruzadas são exigidas diretamente por R1 e quais são decisões internas do protótipo?
2. O restore deve rejeitar atomicamente cada combinação impossível de estado/ledger?
3. Como representar falha seguida de recuperação explícita, preservando o erro histórico sem confundir o estado atual?
4. Como validar que READY aponta para o próximo marcador ainda não realizado?
5. Quais testes negativos cobrem estados forjados com checksum SHA-256 recalculado?
6. O conjunto de validações é suficiente para capture e restore, sem confundir integridade de bytes com validade semântica?

**Limite:** snapshot W09 é candidate-local, não snapshot de máquina SMS. Não exigir que este protótipo serialize CPU/IRQ/VDP/PSG que não fazem parte dos estados P-D/P-E.

## 4. Matriz de revisão restante

| Área | Pergunta adversarial mínima | Limite que deve ser preservado |
|---|---|---|
| W05 | Cancelamento, admissão, watermark, microsteps, gerações e operações sem contraparte estão cobertos? | Benchmark mede somente basic `close_watermark`; não declarar equivalência W05 integral |
| W03/W04 | P-E preserva dependências, participantes, horizontes e relações comutativas sem depender da ordem de inserção? | Comparação apenas para cenários efetivamente pareados |
| W08 | Retry, WAIT, sample/commit, falha parcial, recovery e bridge preservam identidade e exactly-once? | `IncomparableRecovery`; orçamento abstrato; bridge não é barramento SMS end-to-end |
| W09 | Capture/restore/replay preservam cortes, cursor, ledgers e falhas atomicamente? | Candidate-local; `cross_candidate_comparable=false`; não é snapshot completo de máquina |
| W06/W07 | Alguma conclusão tenta preencher lacunas físicas sem evidência? | W06 UNKNOWN; W07 UNKNOWN/BLOCKED |
| Performance | Os benchmarks comparam apenas saídas equivalentes e cargas idênticas? | Python sintético; Windows CPU-time SKIPPED; não prova Rust ou 60 FPS |
| R2 | O oráculo continua independente, imutável e protegido contra alterações oportunistas? | Não modificar R2 silenciosamente |

## 5. Critério de parecer

O parecer independente deve declarar explicitamente:
- SHA exato revisado e identidade do revisor;
- arquivos, contratos e testes inspecionados;
- findings confirmados, rejeitados ou reformulados com justificativa;
- casos reproduzidos e resultados;
- limitações que permanecem UNKNOWN/PARTIAL/NOT COMPARABLE;
- recomendação final: APPROVE R4, REQUEST CHANGES ou BLOCKED, com razões.

R4 só pode ser fechado após a revisão independente formal, tratamento dos blockers e registro de decisão para cada finding P1. R5 continua bloqueado até closeout R4 aprovado. Nenhum código de produção CHRONOS/V2 é autorizado antes de R5.

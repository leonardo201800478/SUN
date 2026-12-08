# R2 — matriz de rastreabilidade T01–T15


 > **ATUALIZAÇÃO VIGENTE — 08/12/2026:** R1 v0.3.22 APROVADO / CLOSED. PR #1617 HEAD `c8420c98b9f15d5d5fa9c28dc2722d2efaec4ce2`; CI #48174462005 SUCCESS no SHA exato `c8420c98b9f15d5d5fa9c28dc2722d2efaec4ce2`: R2 primário 425/425 testes, 83/83 mutantes KILLED; P_d/H_d 62/62; R2-B derivado 411/411, 26/26 mutantes KILLED; change-impact, doc hygiene e Windows x64 quality/unit regression PASS. PowerShell, Rust workspace, V1 isolation, R3, PSG e workflow validation SKIPPED. R2-RA-008 tecnicamente resolvido no candidato; revisão independente pendente. R2-RA-006 permanece NOT COMPARABLE / OUT OF DIFFERENTIAL SCOPE sob AUD-005. R2 BLOCKED / NÃO APROVADO; não transferir evidência entre SHAs.


> **Registro histórico — main após PR #1580:** merge SHA `ff187dd4b59b93593282bd7698078c4faf8df3ea`; CI #47833816043 validou aquele predecessor executável. As correções documentais/funcionais #1582–#1589 foram integradas depois, mas a auditoria Manus no HEAD `1518fea...` encontrou divergências residuais descritas no bloco vigente acima.

**Estado:** matriz de cobertura executável do candidato R2; não é aprovação do gate.
**Base normativa vigente:** R1 v0.3.22, blob normativo aprovado `f9e9ed6fa65051cd76844fb0e5a5b631a78111bc`; Gate R1 APROVADO / CLOSED em 08/12/2026. R1 v0.3.21 permanece como baseline histórica da auditoria S1, não como contrato vigente.
**Fontes normativas de rastreabilidade:** R1 §13 (propriedades R2), §16.17 (lacunas → propriedades), §17.1 (contratos C01–C16 e proprietário/condições).
**Código:** `SUN-V2/verification/r2_reference/`; oráculo de teste isolado, sem dependência da V1 ou de código de produção CHRONOS.

## Disposição independente — Manus, 07/12/2026

| Finding | Resultado no SHA auditado | Disposição atual |
|---|---|---|
| AUD-001 | FAIL no oracle `r2_reference` e também em R2-B: geração/terminalidade avaliada depois de participantes/tempo | Correção integral integrada por #1593/#1598 (CI #47894698682 PASS); reauditoria independente pós-correção pendente |
| AUD-002 | FAIL somente em R2-B: falha tardia em `accept_batch()` publica prefixo e ledger permite efeitos reservados ausentes | Correção candidate-local integrada pela PR #1596 (CI PASS); não altera R2 principal |
| AUD-003 | PASS focalizado (60 testes) | Não equivale à suíte completa |
| AUD-004 | Interpretação ratificada conforme R1 §16.1.9–10: conjunto ausente/vazio/incompleto/owner omitido → Blocked | Implementação no oracle primário em PR #1600; classes publish/cancel/replace separadas; CI e reauditoria pendentes |
| AUD-005 | OWNER-RATIFIED: exclusão da equivalência diferencial integral de snapshot/replay R2-B | R2-B é derivado; não alegar paridade T11/T12; projeção comum somente com semântica e fixtures pareadas comprovadas |
| AUD-006 | Interpretação ratificada: somente relação/evidência profile-owned prova ordem; ausência/incompatibilidade → IndeterminateCausalOrder | Implementação R2 + snapshot e alinhamento R2-B em PR #1601; CI e reauditoria pendentes |
| AUD-007 | PASS focalizado (19 testes por árvore) | Campanha completa de mutação NOT RUN |
| AUD-008 | FAIL documental | Atualizar matriz R2-B, marcar v0.3.19 como supersedida e reconciliar WORK_STATE/autoridade |

R2-B é candidato diferencial restrito, derivado de snapshot da referência; não é segundo oracle independente equivalente. Os resultados R2-B não transferem PASS para R2. A auditoria Manus não executou CI integral, suíte completa ou campanha integral de mutação no SHA auditado.

## 1. Matriz principal

| Propriedade | Seções R1 | Contratos | Testes executáveis | Positivo | Negativo | Fronteira / igualdade | Overflow / capacidade | Permutação |
|---|---|---|---|---|---|---|---|---|
| **T01 Monotonicidade** | §§3.1–3.2, 16.1–16.2, 16.12 | C01, C04, C15 | `test_temporal_core.py::R2T01InvalidStateTests`; `R2T01MonotonicityTests`; `test_atomicity.py::R2T15CrossSubsystemAtomicityTests.test_retrograde_advance_and_internal_regression_have_distinct_results` | Avanços crescentes e repetição idempotente | Avanço externo retroativo → LateInput; regressão interna → InvariantViolation; estado malformado → InvalidInput | T=F_d repetido sem trabalho; progresso/horizonte/W inconsistentes | Overflow aritmético não é representável em Fraction/int ilimitado; capacidade finita é verificada em T15 | Sequência gerada por seed fixa; não há precedência física derivada da ordem de execução |
| **T02 Chunk invariance** | §3.3, §16.13 | C03 | `test_temporal_core.py::R2T02ChunkInvarianceTests` | Avanço inteiro igual a partições permitidas | Divergência de estado entre partições falha a propriedade | Partição no H_d e na fronteira de obrigação; continuação após resolver obrigação | Overflow de representação não aplicável ao domínio racional ilimitado do oráculo | 100 seeds fixas; partições geradas deterministicamente; caso divergente registra trace, primeiro ponto divergente e reduz cortes por remoção determinística |
| **T03 Conversão sem deriva** | §§3.1, 16.4 | C02 | `test_temporal_core.py::R2T03ExactConversionTests` | Razões inteiras/não inteiras e composição exata | Conversão inválida/resíduo inconsistente é rejeitado pelo núcleo | Round-trip e composição direta/encadeada equivalentes; sessão longa | Inteiros/Fraction não têm overflow de máquina; limites de representação de runtime ficam fora de R2 e serão comparados em R3 | Não aplicável: a propriedade é algébrica e determinística |
| **T04 Limite seguro** | §§3.2, 16.1–16.2, 16.5 | C04, C06 | `test_temporal_core.py::R2T04SafeHorizonTests`; `R2T04WatermarkHorizonConsistencyTests`; `test_deadlines.py::R2BPublicationTests` | Reached quando todas as obrigações até H_d estão resolvidas | Blocked, StoppedAt ou InvariantViolation quando a fronteira impede conclusão | T=H_d com obrigação pendente → StoppedAt(T), não Reached; B<T e B=T distintos; D=P_d e D<=W | Limite finito de microsteps/capacidade é tratado em T14/T15 | Corridas e ordem de publicação/dispatch cobertas em T06 |
| **T05 Sincronização causal** | §4, §§16.3, 16.6 | C05 | `test_causal.py::R2T05CausalSynchronizationTests` (13 testes) | Leitura/commit sincroniza os participantes declarados e aplica dependências anteriores | Dependência ausente/ciclo/participante não declarado → Blocked; progresso retroativo → LateInput | Dependência no mesmo instante estabelece ordem lógica sem inventar fase física | Não aplicável à sincronização causal abstrata; limite de microstep em T14 | Permutações completas de até cinco eventos são exercitadas em T07 |
| **T06 Deadlines e cancelamento** | §§5–6, §§16.1, 16.5–16.6, 16.11 | C06, C07, C13 | `test_deadlines.py::R2BPublicationTests`, `R2BCancellationRaceTests`, `R2BReplacementTests`, `R2BCausalTieTests`, `R2T06DispatcherRaceClosureTests`; `test_replay.py::R2T12ReplayTests.test_concurrent_inputs_use_logical_order_not_batch_arrival_order` | Publicação futura, cancelamento C<D admitido e geração vigente | D<P_d, D<=W, C<=A(E), C>D e geração obsoleta não produzem efeito | D=P_d com/sem microstep; C=D com ordem explícita/UNKNOWN; W<D/W>=D; atraso do dispatcher | Limite de microsteps validado antes de claim; exaustão em T14/T15 | Permutação publicação/dispatch preserva resultado causal; ordem incidental não decide |
| **T07 UNKNOWN e ordem parcial** | §§6, 16.6, 16.15 | C07 | `test_partial_order.py::R2T07PartialOrderTests` (6 testes); `test_causal.py::test_same_instant_dependency_declares_order_without_physical_phase`; `test_deadlines.py::R2BCausalTieTests` | Dependência explícita e comutatividade permitem resultado determinístico | Fase/evidência incompatível ou empate não comutativo → IndeterminateCausalOrder sem mutação | Mesmo instante com/sem relação causal demonstrada | Limite de microstep é protegido em T14 | **Exaustivo:** 120 permutações para cinco eventos comutativos, 120 para cinco não comutativos UNKNOWN, 120 para cadeia causal explícita e 120 para ordem parcial com irmãos comutativos |
| **T08 Exactly-once e efeitos parciais** | §§7.2–7.6, 16.7 | C08 | `test_transaction.py::R2T08TransactionTests`; apoio de `test_resource.py::R2T15ResourceTests` | Transições válidas, amostragem/commit e retomada por marco | Transição proibida, ID divergente, cancelamento após efeito irreversível | Retry idêntico devolve estado/resultado sem reaplicar; falha antes/depois de cada efeito preserva ledger | Capacidade de efeitos em T15 | Ordem de marcos é explícita; não é usada como fase física |
| **T09 WAIT** | §8, 16.8 | C09 | `test_wait.py::R2T09WaitTests` | TW automático e WAIT ativo amostrado em T2/TWs | UNKNOWN → Blocked sem TW especulativo; fixture não é promovida a FACT | Cada TW adicional reamostra; ciclo não conclui antes do orçamento automático | Orçamento TW finito e excesso rejeitado | Não aplicável; amostragem segue os pontos definidos pelo contrato |
| **T10 IRQ/NMI/acknowledge** | §9, 16.9 | C10 | `test_irq.py::R2T10InterruptTests`; apoio de `test_atomicity.py` | INT boundary, NMI falling edge, EI delay, vetor amostrado uma vez | Linha tardia, borda incorreta, conflito simultâneo UNKNOWN; UnsupportedSnapshot quando commit é UNKNOWN | Antes/depois do ponto de amostragem; acknowledge e commit do dispositivo independentes | Não aplicável à linha de interrupção abstrata | Empate conflitante é indeterminado; nenhuma ordem de inserção vira precedência |
| **T11 Snapshot/restore** | §11, 16.10 | C11 | `test_snapshot.py::R2T11SnapshotTests` | Round-trip de todos os estados suportados, ledger e cursor | UnsupportedSnapshot/IncompatibleSnapshot e restore inválido sem substituição parcial | Corte entre sample/commit, acknowledge e deadlines em cada estado | Estado Failed e ledger parcial preservados; recursos finitos em T15 | Não aplicável: restauração compara o corte e a sequência exatos |
| **T12 Replay/admissão** | §12, 16.1, 16.11–16.12 | C13, C11 | `test_replay.py::R2T12ReplayTests`; `test_replay_snapshot_integration.py::R2T11T12ReplaySnapshotCompositionTests`; `replay_resume_reference.py::restore_replay_state_from_snapshot` | **Integração demonstrada no fixture delimitado:** admissão real via `replay()`, captura/restauração T11, validação entry-by-entry do log/cursor/efeitos e retomada do mesmo `replay()` sobre o sufixo | T<=A(E) → LateInput; conjunto incompleto → Blocked; conversão inválida → Indeterminate; ID divergente → InvalidInput; bridge rejeita cursor/prefixo e payload/log drift | T=F_d idempotente só sem nova entrada/obrigação; nova entrada no mesmo instante é LateInput; H_d invalidado exige recálculo | Sequência/ledger não pode ser truncada; capacidade geral em T15 | Permutação de lote usa ordem lógica; empates comutativos têm ordem canônica; não comutativos sem ordem são UNKNOWN; horizontes/metadados de lote permanecem no estado de admissão validado, fora do schema MachineState |
| **T13 Independência do host** | §§10, 16.13 | C12 | `test_host.py::R2T13HostIndependenceTests` | Core gera sequência digital independente da fila host | Drop/duplicação/overrun não retrocede nem altera o core | Diferentes tamanhos de bloco, drain, atraso, buffer cheio e recriação de dispositivo | Fila host tem capacidade finita e overrun explícito | Particionamento de blocos preserva sequência; ordem de consumo host não altera tempo virtual |
| **T14 Microstep finito** | §§5–6, 16.6, 16.14 | C06, C07, C14 | `test_microsteps.py::R2T14MicrostepCycleTests`; `test_deadlines.py::R2BMicrostepTests` | Filho no mesmo instante usa próximo microstep e resolve obrigação identificável | Repetição sem progresso/ciclo → Blocked ou ResourceExhausted, sem mutação parcial | Limite máximo inclusivo e tentativa excedente; estado repetido não conta como progresso | **Excesso de microsteps** e ciclo finito testados explicitamente | Permutação de obrigações comutativas não altera resultado; UNKNOWN não é ordenado |
| **T15 Overflow, erro e atomicidade** | §§12.1, 16.12, 16.14 | C01, C02, C04, C06, C08, C11, C14, C15, C16 | `test_resource.py::R2T15ResourceTests`; `test_atomicity.py::R2T15CrossSubsystemAtomicityTests`; casos de erro nos demais módulos | Reserva exatamente na capacidade, validação antes de admissão, recuperação explícita | InvalidInput/Blocked/Indeterminate/LateInput/InvariantViolation/UnsupportedSnapshot com estado preservado | Capacidade exatamente cheia vs excedida; cancelamento após commit; fronteiras W/D/P_d | **ResourceExhausted** atômico; aritmética do oráculo usa inteiros/Fraction ilimitados, logo overflow de máquina é limitação a comparar em R3, não simulado como wrap | Ordem de efeitos/ledger é explícita; não se usa ordem de inserção para desempate físico |

## 2. Casos exaustivos de ordem parcial

`test_partial_order.py` executa todas as (5! = 120) permutações em cada família:

1. Cinco eventos simultâneos comutativos: todas as permutações devem produzir a mesma ordem canônica.
2. Cinco eventos simultâneos não comutativos sem relação causal: todas as permutações devem retornar `IndeterminateCausalOrder`, sem avanço/mutação.
3. Cinco eventos não comutativos em cadeia de dependências explícitas: todas as permutações de entrada devem preservar a mesma ordem topológica.
4. Ordem parcial com raiz não comutativa, dois irmãos comutativos e descendentes dependentes: os irmãos podem ser canonizados sem romper as dependências; todas as permutações devem produzir a mesma ordem topológica.

Esses testes validam a independência da ordem incidental de apresentação. Não atribuem fase elétrica nem precedência física desconhecida.

## 3. Limites da matriz

- A matriz liga cada Txx aos contratos R1 e aos testes que exercitam as classes positivas, negativas e de fronteira.
- `Fraction` e inteiros Python são exatos e sem overflow de máquina; overflow de uma futura representação finita permanece para comparação R3, não é falsamente declarado validado.
- A saída de T13 é sintética e serve apenas para provar isolamento entre core virtual e pipeline host; não valida PSG físico, DAC, CPAL ou qualidade sonora.
- `PASS` significa que o oráculo abstrato satisfez a propriedade testada. Não demonstra fidelidade física universal nem compatibilidade de ROM/hardware.
- `UNKNOWN` permanece sem precedência inventada.
- Esta matriz não substitui revisão independente nem aprovação formal R2.


---

## 4. Overlay de rastreabilidade — R1 v0.3.21 / Sprint S1 (2026-12-05)

Este overlay prevalece sobre descrições históricas quando houver diferença. A classificação **FIXED IN CANDIDATE** indica que o oráculo/testes foram alterados na branch da PR #1575; não significa PASS de CI nem aprovação R2.

| Finding | Contrato R1 v0.3.21 | Modelo / arquivos | Regressões discriminantes | Estado candidato |
|---|---|---|---|---|
| R2-S1-001 — fronteira de deadline não proprietário | §3.4 / C06 | `deadline_reference.py::publish_deadline` | `test_deadlines.py::R2BPublicationTests.test_owner_microstep_is_rejected_when_non_owner_has_reached_deadline`; caso P_d<D | FIXED IN CANDIDATE |
| R2-S1-002 — lote atômico | §16.11.10 | `replay_reference.py::accept_batch`; `ReplayState.accepted_batches` | falha posterior sem prefixo; duplicidade intra-lote; retry parcial, subconjunto e retry integral; mutation tests T12 | FIXED IN CANDIDATE |
| R2-S1-003 — log/cursor/efeitos | §§16.10.11–13 | `ReplayLog`, `ReplayLogEntry`, `ReplayInputEffect`, `SnapshotArtifact` | cursor 123; cursor fora de faixa; prefixo divergente; digest/identidade; log ausente; efeito committed/pending transaction no mesmo corte | FIXED IN CANDIDATE |
| R2-S1-004 — restore lineage/forks | §16.11.9 | `RestoreRegistry`, `RestoreOperationRecord`, `LineToken` | retry idempotente; ID/snapshot/pai divergente; forks irmãos; token do pai/irmã rejeitado; snapshot fonte imutável | FIXED IN CANDIDATE |
| R2-S1-005 — WAIT/TW composto | §16.10.10 | `WaitCycleRecord`, `WaitSampleRecord`, `TransactionRecord` | TW automático; WAIT externo/fixture; UNKNOWN sem conversão de nível; budget/progresso/next sample; round-trip | FIXED IN CANDIDATE |
| R2-S1-006 — IRQ/NMI completo | §16.10.12 | `InterruptRecord`, `InterruptTransition`, `DeviceAckEffect` | IFF1/IFF2/EI delay; transições future/applied e sample boundary; NMI edge; acknowledge_started/active; vetor; efeitos independentes por dispositivo; UNKNOWN | FIXED IN CANDIDATE |
| R2-S1-007 — deadline owner/causal metadata | §§16.10.2, 16.10.6 | `DeadlineRecord`, `CancellationRecord`, `PendingMicrostepRecord` | owner/effect/commutative/phase evidence/microstep; mesma identidade em gerações; gerações antigas terminais; cancelamento supressor impede W fechar D; microsteps pendentes identificados e escopados à linha causal, renovados no restore | FIXED IN CANDIDATE |
| R2-S1-008 — payloads de componentes | §16.10.9 | `ComponentStatePayload`, `MachineState.required_components` | payload obrigatório ausente; digest/versão/profile revision; restore com revisão incompatível | FIXED IN CANDIDATE |
| R2-S1-009 — atomicidade transversal T15 | §§16.10–16.11 | `test_atomicity.py::R2T15CrossSubsystemAtomicityTests` | matriz de rejeição log/digest, componente ausente e IRQ UNKNOWN; estado ativo e registry imutáveis. Cancelamento/W é alvo T11 separado | FIXED IN CANDIDATE |
| R2-S1-010 — causal ordering no replay log | §§6, 16.6, 16.10.11, 16.11(3) | `snapshot_reference.py::_validate_replay_log` | grupos não comutativos exigem logical_order único/crescente; grupos comutativos exigem ordem canônica; casos ausente/duplicado/invertido e mutante dedicado | FIXED IN CANDIDATE — CI #47527021757 PASS |
| R2-S1-011 — replay identity vinculada à máquina | §§11, 16.10.8–13, 16.11.9 | `MachineState`, `_validate_replay_log`, `restore` | ROM SHA-256, initial-state SHA-256 e contract version comparados com o log e a máquina ativa; restore cross-identity rejeitado atomicamente | FIXED IN CANDIDATE — CI #47527021757 PASS |

### 4.1. Inventário e evidência pendente

- Inventário declarado no checkout candidato: **345 testes / 17 módulos**.
- Mutation inventory declarada: **36 snapshot/restore + 10 replay + 3 deadline = 49 mutantes**; cada mutante deve ser KILLED pelo AssertionError do teste-alvo.
- CI #47527021757 / run 13107 no SHA `5fa3ee235b646b36cc5fab47a59c88de0f3e5b30`: runner determinístico 345/345 em duas execuções; plain unittest 345/345; mutation suite 49/49 KILLED; `first_divergence=null`; worktree CLEAN.
- P_d/H_d isolado: 62/62 PASS. R2-B isolado: 384/384 PASS, 23/23 mutantes KILLED, `first_divergence=null`, worktree CLEAN.
- Windows Rust workspace fmt/Clippy/test/build Release, PowerShell, V1 isolation e docs hygiene: PASS. R3 prototypes, PSG diagnostic generator e workflow validation: SKIPPED. Linux executable suites: NOT RUN.
- Findings R2-S1-001..011: FIXED IN CANDIDATE; CI executável final PASS no SHA acima. Revisão adversarial independente/closeout/aprovação formal continuam PENDING.
- Gate R2: **BLOCKED / NÃO APROVADO**. R3–R5 permanecem não aprovados; nenhuma produção CHRONOS/V2 antes de R5.


### 4.2. Evidência de execução final — CI #47527021757

No SHA `5fa3ee235b646b36cc5fab47a59c88de0f3e5b30`, o runner R2 passou duas vezes com 345/345 testes em cada execução; `python -m unittest -v` passou 345/345; mutation suite 49/49 KILLED; `first_divergence=null`; worktree CLEAN. P_d/H_d passou 62/62 e R2-B 384/384, com 23/23 mutantes KILLED e `first_divergence=null`. Os jobs Windows Rust, PowerShell, V1 isolation e docs hygiene passaram. R3/PSG/workflow validation ficaram SKIPPED e Linux executable suites NOT RUN. A evidência automatizada não substitui revisão adversarial independente, closeout e aprovação explícita do gate R2.

## 5. Revalidação adversarial AUD-001–AUD-007 — PR #1575 (05/12/2026)

Esta seção atualiza a disposição dos findings da auditoria independente. As classificações descrevem a natureza original do finding; o status abaixo descreve a candidata validada. Não é closeout nem aprovação do gate.

| ID | Classificação | Superfície | Evidência discriminante | Disposição candidata (CI pendente) |
|---|---|---|---|---|
| AUD-001 | `CONFIRMED_DEFECT` | `snapshot_reference.py` — validação do owner em ReplayLog | `test_replay_log_owner_must_be_a_declared_participant`; mutante `B_snapshot_accepts_replay_owner_outside_participants` KILLED com fragmento esperado | Implementado e validado |
| AUD-002 | `CONTRACT_GAP` | `snapshot_reference.py` — `MachineState.input_contracts`, captura e restore | Testes de participante/restore e mutantes discriminantes no SHA predecessor; revisão estática adicional sem novo defeito confirmado | Sem alteração nesta candidata; revalidação integral pendente |
| AUD-003 | `FALSE_POSITIVE_RISK` | `run_mutation_tests.py` — resolução de alvo e classificação | 56/56 mutantes agora declaram fragmento discriminante; ausência retorna INVALID/BLOCKED; teste negativo para AssertionError genérico sem fragmento | Correção candidata; CI pendente |
| AUD-004 | `CONFIRMED_DEFECT` | `deadline_reference.py` — `_causal_order_is_known()` | `test_phase_order_with_distinct_evidence_does_not_close_watermark`; `B_deadline_orders_distinct_phase_evidence` KILLED com fragmento esperado | Implementado e validado |
| AUD-005 | `TEST_GAP` | `replay_reference.py` + `resource_reference.py` — `accept_batch()` / `ResourceLedger` | Nova validação de partição exata dos efeitos reservados; testes para efeito ausente/órfão/duplicado e rejeição atômica em `accept_batch()`; novo mutante dedicado | Correção candidata; CI pendente |
| AUD-006 | `CONFIRMED_DEFECT` | `snapshot_reference.py` — validação de deadlines | `test_cancelled_and_superseded_deadlines_reject_committed_effects_atomically`; mutante correspondente KILLED com fragmento esperado | Implementado e validado |
| AUD-007 | `CONFIRMED_DEFECT` | `snapshot_reference.py` — validação de transações | `test_cancelled_transaction_rejects_committed_effects_atomically`; `test_cancelled_transaction_preserves_suppressed_pending_effect_ledger`; mutante correspondente KILLED com fragmento esperado | Implementado e validado |

### 5.1. Semântica dos efeitos terminais

- `pending_effects` podem permanecer em deadlines `CANCELLED`/`SUPERSEDED` e transações `CANCELLED` como registros de ledger suprimidos e não executáveis.
- `committed_effects` são inválidos nesses estados terminais. A validação rejeita o snapshot sem mutação parcial.
- A correção não exige apagar o histórico pendente e não reclassifica registros pendentes como efeitos comprometidos.

### 5.2. Reserva de recursos em `accept_batch()`

- A admissão valida o lote inteiro antes da reserva; falha de validação ou `ResourceExhausted` preserva `ReplayState` e `ResourceLedger` originais.
- A identidade da reserva é determinística e vinculada ao perfil e ao descritor completo do lote. Retry idempotente exige o mesmo lote e a reserva correspondente.
- `resource_ledger` e `resource_amount` são fornecidos juntos; omitir ambos declara que o lote não requer reserva adicional no modelo.
- A reserva permanece pendente. Commit irreversível é operação separada; nenhum efeito é comprometido durante a admissão.
- Capacidades usadas nos testes são fixtures abstratas, não limites físicos do SMS.

### 5.3. Última execução validada (SHA predecessor) e limites

- CI #47590977317, HEAD `464450ea9aa285503b2431db9f036775ce2d46ac`: R2 367/367 PASS; 55/55 mutantes KILLED; P_d/H_d PASS; R2-B 384/384 PASS e 23/23 mutantes KILLED.
- Checks gerais: change impact classification, Windows Rust workspace regression, V1 legacy isolation, Windows PowerShell tooling e documentation patch hygiene PASS.
- `cargo fmt --check`, `cargo clippy` e regressão Rust do workspace PASS no mesmo SHA.
- `GitHub Actions workflow validation`, R3 disposable prototype tests e SMS1 PSG diagnostic ROM generator tests: SKIPPED; não são PASS.
- A CI #47590977317 valida somente o SHA predecessor `464450ea`; seus 55 mutantes KILLED não validam as alterações posteriores de AUD-005/AUD-003. A candidata atual configura 56/56 fragmentos discriminantes, mas ainda não possui execução CI.
- PR #1575 permanece OPEN, não merged e sem aprovação formal de review. R2 não foi aprovado. R3, R4 e R5 permanecem não aprovados.

**Conclusão de rastreabilidade:** AUD-002 permanece sem novo finding confirmado nesta revisão estática. AUD-003 e AUD-005 têm correções candidatas no SHA `edc734fb3527908191499ce57947ad5d3ca326c1`, ainda sem CI. AUD-001/004/006/007 mantêm evidência no SHA predecessor. R2 segue BLOCKED / NÃO APROVADO. Nenhum código de produção CHRONOS/V2 foi alterado.

---

## 6. Atualização adversarial — AUD-005-R1 e AUD-003 (2026-12-05)

- **AUD-005-R1:** a revisão encontrou que ResourceLedger aceitava reservas sem correspondência exata em pending/committed effects, incluindo efeitos órfãos e duplicados entre reservas. A candidata adiciona predicado global de integridade, testes unitários e teste de integração com accept_batch(), além de mutante dedicado.
- **AUD-003:** todos os 56 mutantes da candidata têm expected_failure_fragment; o runner rejeita configuração sem fragmento e o classificador bloqueia AssertionError genérico. A configuração foi cruzada estaticamente com os testes-alvo, inclusive subcasos em métodos compartilhados.
- **Código/teste candidato:** edc734fb3527908191499ce57947ad5d3ca326c1. **Documentação de auditoria:** S1_R2_V0_3_21_REVALIDATION_AUDIT.md.
- **CI:** NOT RUN no novo candidato. CI #47590977317 continua válida apenas para 464450ea e não pode ser promovida.
- **Gate:** R2 BLOCKED / NOT APPROVED. A revisão adversarial independente final, o closeout e a aprovação explícita continuam pendentes. R3–R5 não são promovidos.

---

## 7. Atualização adversarial — AUD-008 / RestoreRegistry (2026-12-06)

- **Contrato relacionado:** R1 v0.3.21, T11 — restore idempotente, identidade da operação, linha causal filha e fencing de tokens.
- **Finding:** `_validate_restore_registry()` aceitava `restored_causal_line_id` arbitrário desde que tivesse prefixo `line-`. No retry idempotente, o valor do registry era devolvido sem ser recomputado, permitindo forjar a linha causal filha.
- **Correção candidata:** validação agora deriva a linha esperada a partir de `restore_operation_id`, `parent_causal_line_id` e fingerprint; rejeita divergência e duplicidade de linha filha.
- **Regressão:** `test_restore_rejects_forged_registry_child_line_atomically`.
- **Mutante:** `B_restore_accepts_forged_registry_child_line`; espera falha por AssertionError com marcador discriminante exato.
- **Commits:** `b4aae79d`, `e0bc60d5`, `5189bfbe`.
- **Status:** FIXED IN CANDIDATE — CI PENDING. A evidência #47672973587 é do predecessor e não valida AUD-008.
- **Gate:** R2 BLOCKED / NÃO APROVADO; closeout e revisão adversarial independente final ainda pendentes. R3–R5 e produção CHRONOS/V2 continuam bloqueados.


## 8. Revalidação do executor R2-B — 2026-12-07

- O executor de mutação agora carrega exclusivamente os IDs fully-qualified declarados por cada mutante; a suíte integral R2-B é executada separadamente.
- O classificador permanece estrito: AssertionError no alvo + marcador discriminante exato; erro, skip, falha alheia ou alvo ausente não gera KILLED.
- Teste de regressão confirma que um teste alheio deliberadamente falho não é executado pelo subprocesso direcionado.
- CI #47830273489 no SHA `09fd9d1554e6b01cb2fe80ceab02da37bd0783f8`: R2 378/378 e 57/57 KILLED; R2-B 401/401 e 23/23 KILLED; P_d/H_d PASS; zero falhas/erros; `first_divergence=null`; worktree CLEAN. Rust/PowerShell/V1 isolation/change-impact/aggregate PASS. PSG, R3, workflow validation e docs hygiene SKIPPED.
- PR #1578 foi incorporada à branch de revalidação por merge SHA `d9eb58fc7fc8b74ab955e8043e795828aee12294`; não foi mesclada na main.
- **Gate:** a automação corrigida está validada no SHA da CI acima. R2 continua BLOCKED / NÃO APROVADO até revisão adversarial independente, closeout e aprovação explícita. R3–R5 não promovidos.


## Addendum — R2-AUD-001–008 (07/12/2026)

A revisão operacional identificou R2-AUD-001–008. As seis PRs funcionais #1582–#1587 foram integradas após CI PASS; AUD-002 passou em 397/397 testes e 58/58 mutantes KILLED. AUD-008 (#1588) reconcilia a documentação e aguarda CI no head final. Os SHAs e evidências estão em [R2_AUDIT_2026-12-07_CORRECTIONS.md](R2_AUDIT_2026-12-07_CORRECTIONS.md). R2 permanece BLOCKED / NÃO APROVADO.


## Addendum — estado das correções 07/12/2026

A rastreabilidade dos achados de auditoria registra os seis PRs funcionais integrados (#1582–#1587). AUD-002 (#1583) passou em 397/397 testes e 58/58 mutantes KILLED. A reconciliação documental (#1588) foi integrada, mantendo R1 v0.3.21 inalterada e R2 BLOCKED. Os resultados das PRs integradas estão registrados com seus merge SHAs e CI exata em [R2_AUDIT_2026-12-07_CORRECTIONS.md](R2_AUDIT_2026-12-07_CORRECTIONS.md). Não transferir evidência entre SHAs nem promover o gate R2 sem auditoria independente e closeout formal.


## Addendum — AUD-002 PASS / MERGED (07/12/2026)

PR #1583 foi integrada, merge SHA `27137db560cb8c933a6db2034f7b464d195daf0a`; CI #47868687909 SUCCESS no head exato `7981c780e87a224631f641387eb1196cb30b87bc`. Resultado R2: 397/397 testes PASS e 58/58 mutantes KILLED. AUD-001–007 estão integrados. AUD-008 (#1588) é a única PR documental aberta. R2 continua BLOCKED / NÃO APROVADO até auditoria independente e closeout.


## Addendum — AUD-008 MERGED (07/12/2026)

PR #1588 foi integrada no merge SHA `516d5c8737d3d03a1ff2aebd08647698d3785183`; CI #47870554968 SUCCESS. Todas as correções AUD-001–008 estão na main. R2 permanece BLOCKED / NÃO APROVADO somente até auditoria independente, closeout formal e aprovação explícita do responsável. A próxima evidência obrigatória é uma nova auditoria Antigravity no SHA final.


## Addendum — status final pós-merge (07/12/2026)

A PR #1589 sincronizou os resumos documentais após o merge de AUD-008. Merge SHA `3b5b639ea2dc71f3529f789df9da5bb4e10f5eb1`, CI #47871410288 SUCCESS. Todas as correções AUD-001–008 estão na main. R2 permanece BLOCKED / NÃO APROVADO até auditoria independente Antigravity, closeout formal e aprovação explícita. A nova auditoria deve usar o SHA atual acima.

## 6. Follow-up crosswalk — PR #1605 (08/12/2026)

| Finding / invariant | Implemented reference behavior | Directed evidence |
|---|---|---|
| AUD-004 — input participant classes | Separate `deadline_publish`, `deadline_cancel` and `deadline_replace` participant sets; absent/empty/owner-omitting class is `Blocked`; malformed descriptor/container is `InvalidInput`; replacement validates and commits atomically using its own class | `test_deadlines.R2AUD004ReplacementParticipantClassTests`; malformed-container mutation in the R2 campaign |
| AUD-006 — phase provenance | Phase order is usable only with a profile/revision-owned relation and evidence binding; relation scopes/source domains and binding scopes are non-empty; evidence source domain must belong to the relation | `test_partial_order.R2T07PartialOrderTests.test_phase_registry_requires_nonempty_scopes_and_source_domains`; corresponding snapshot registry test and four provenance mutations |
| Snapshot consistency | The snapshot model validates the same relation/evidence registry invariants and preserves the profile-owned provenance records | `test_snapshot.R2T11SnapshotTests.test_phase_registry_requires_nonempty_scopes_and_source_domains`; snapshot mutation cases |
| Deadline effect identity | Effect identity is unique in a deadline book and cannot be reused by publication or replacement; preconstructed invalid books are rejected atomically | `test_deadlines.R2DeadlineEffectIdentityTests`; three R2 and three R2-B mutation cases |
| Temporal admission precedence | `D<=W` and `C<=A(E)` are classified before phase/microstep evidence; malformed descriptors remain structural errors | R2 deadline regression suite and mutation campaign |

**Exact evidence:** PR #1605 candidate HEAD `75909450313bc01afca4f7b9077e37d3b42a9415`; merge SHA `c995684afcbfce9baa021398cff3941f5b98eab0`; CI #47995225770 SUCCESS. R2 416/416 + 70/70 mutants; R2-B derived 411/411 + 26/26 mutants. R2-B is not an independent oracle. AUD-005 scope was owner-ratified on 2026-12-08: R2 is the sole independent oracle; R2-B is derived and excluded from full snapshot/replay differential equivalence. Independent technical re-audit and R2 approval remain pending.


## 10. Reauditoria preliminar e resolução técnica — composição executável T11/T12 (2026-12-08)

**Finding R2-RA-001 — HIGH / OBSERVATION; RESOLVED TECHNICALLY on the exact candidate below.**

- **FACT histórico:** `ReplayState` e `MachineState` são abstrações distintas; os testes antigos não compunham `capture()/restore()` com a continuação do replay.
- **Correção:** `replay_resume_reference.py::restore_replay_state_from_snapshot` valida o log aceito entry-by-entry, perfil, contratos, watermark/progresso, cursor/prefixo e ledger de efeitos; reconstitui o estado de replay do prefixo restaurado.
- **Teste discriminador:** `test_replay_snapshot_integration.py::R2T11T12ReplaySnapshotCompositionTests.test_accepted_replay_prefix_survives_capture_restore_and_same_replay_resume` admite entradas via `replay()`, captura/restaura o corte T11, reconstrói o prefixo a partir do snapshot e retoma a mesma implementação `replay()` sobre o sufixo. O `ReplayState` final é igual ao replay contínuo.
- **Regressões negativas:** cursor/prefixo forjado e payload/log divergente são rejeitados sem mutação.
- **Mutação:** dois mutantes discriminadores verificam que cursor restaurado e ledger de efeitos são efetivamente usados.
- **Limite explícito:** a ponte recebe o `ReplayState` de admissão do mesmo corte para reter metadados de horizonte e fronteiras de lote que não existem no schema de `MachineState`; o fixture não tem obrigações pendentes nem recálculo de horizonte. Não se afirma serialização integral de campos auxiliares não representados no contrato do snapshot.

**Evidência exata:** PR #1610, SHA `d374a89ab3519ef98f5a68a7ac13aff5765bc999`, CI #48079712447 SUCCESS, merged as `31e2a4fab4685bd345fc5b41add8d72b4476f1aa`; 419/419 testes PASS, 72/72 mutantes KILLED, falhas/erros 0. Ver [R2_RA_001_006_RESOLUTION_2026-12-08.md](R2_RA_001_006_RESOLUTION_2026-12-08.md).

**Disposição:** R2-RA-001 está **RESOLVED TECHNICALLY**. A revisão adversarial independente continua sendo um critério separado de aprovação do gate; não é motivo para reabrir este finding sem um contraexemplo concreto à projeção documentada.


## 10. Ratificação de escopo AUD-005 — 08/12/2026

O responsável ratificou explicitamente que **R2 é o único oracle independente**. R2-B permanece candidato derivado e não é um segundo oracle independente.

- AUD-005 está **OWNER-RATIFIED**: excluir R2-B da equivalência diferencial integral de snapshot/replay T11/T12. R2-RA-006 está **RESOLVED** como NOT COMPARABLE / OUT OF DIFFERENTIAL SCOPE.
- Não alegar paridade de snapshot/replay, nem inferi-la por igualdade de `input_cursor`, round-trip candidate-local ou campos reduzidos.
- Comparação por projeção comum somente é admissível campo a campo, quando a semântica é equivalente e fixtures pareadas comprovam o mesmo perfil, versão de modelo e corte causal.
- Os fixtures default permanecem desalinhados: R2 primário agora usa `R1-0.3.22`; R2-B permanece em `R1-0.3.18`. Sob esta ratificação, a dimensão de versão é **NOT COMPARABLE / OUT OF DIFFERENTIAL SCOPE**; não é defeito a corrigir por reescrita de fixture e não transfere resultados R2-B para R2.
- Esta ratificação, isoladamente, não fechava R2-RA-001; a composição foi implementada e validada posteriormente, conforme a seção 10 acima.
- Gate R2 permanece BLOCKED / NÃO APROVADO até R1 formalmente aprovado, revisão independente do candidato R2, closeout formal e aprovação explícita. R1 e R3–R5 permanecem inalterados.


## 15. Re-audit resolution addendum — R2-RA-001 / R2-RA-006 (08/12/2026)

See [R2_RA_001_006_RESOLUTION_2026-12-08.md](R2_RA_001_006_RESOLUTION_2026-12-08.md). The new R2 primary integration tests compose actual `ReplayState` admission, the contractually shared immutable replay log/cursor/effect projection, T11 capture/restore, and suffix resume. The projection is intentionally bounded; it does not claim that admission-only helper fields such as accepted-batch boundaries or unresolved horizon-recalculation obligations are independently serialized by MachineState. R2-RA-001 technical evidence is PASS on the exact candidate SHA/CI above; independent gate review remains separate. R2-RA-006 is disposed as NOT COMPARABLE / OUT OF DIFFERENTIAL SCOPE under owner-ratified AUD-005: R2 v0.3.21 and R2-B v0.3.18 are not paired fixtures; no version rewriting or parity claim is permitted. R1 v0.3.22 is APPROVED / CLOSED; R2 remains BLOCKED pending independent review, closeout and explicit approval. No later gate promotion or production code authorization.


## Retarget de R2 para a baseline R1 aprovada — 08/12/2026

A aprovação de R1 v0.3.22 tornou obsoleta a identificação ativa de snapshot/replay como `R1-0.3.21`. A candidata desta branch atualiza `MachineState.contract_version`, fixtures T11 e a composição T11/T12 para `R1-v0.3.22` / `R1-0.3.22`. Isso é uma atualização de identidade contratual, não uma alteração das propriedades temporais do oráculo. A validação do predecessor `d374a89ab3519ef98f5a68a7ac13aff5765bc999` permanece vinculada ao CI #48079712447. O retarget foi validado separadamente no HEAD `aadb69d53c45b8f1bd2f126722bb64302bb2f33e`, CI #48125613048 SUCCESS: R2 419/419, 72/72 mutantes; R2-B 411/411, 26/26. R2-B permanece no baseline histórico `R1-0.3.18` e continua NOT COMPARABLE sob AUD-005.


## 16. R2-RA-007 — replay identity binding (08/12/2026)

A revisão adversarial interna posterior à composição T11/T12 identificou que `ReplayState` não carregava a identidade imutável do replay e, por isso, a ponte não podia compará-la integralmente com `MachineState`. Também faltava a comparação explícita de `replay_id` entre a máquina ativa e o snapshot em `restore()`. O finding e a correção candidata estão registrados em [R2_RA_007_REPLAY_IDENTITY_BINDING_2026-12-08.md](R2_RA_007_REPLAY_IDENTITY_BINDING_2026-12-08.md) e [Issue #1624](https://github.com/leonardo201800478/SUN/issues/1624).

A PR #1617 introduz `ReplayIdentity` com replay_id, ROM SHA-256, initial-state SHA-256, contract version, model version e profile revision; a ponte compara os seis campos com o snapshot restaurado, e `restore()` rejeita replay_id divergente. Os testes `test_restore_rejects_active_machine_with_different_replay_id` e `test_restore_bridge_rejects_foreign_admission_identity` cobrem as divergências.

**Estado da evidência:** CI #48169053753 SUCCESS no HEAD `9cde969727a0944640eb8025d4eed46b89271f5e` (R2 423/423, 81/81 mutantes KILLED; P_d/H_d PASS; R2-B derivado 411/411, 26/26). A revisão independente deve desafiar R2-RA-008: identidade da linha causal ausente de `ReplayState` e não comparada pela ponte com a linha de origem do snapshot. Issue #1624. R2 permanece BLOCKED / NÃO APROVADO.


## 17. R2-RA-008 — identidade da linha causal (08/12/2026)

**Classificação original:** OBSERVATION. **Disposição técnica no candidato:** RESOLVED TECHNICALLY, sem promoção de gate e sem alegação de revisão independente.

A implementação em `replay_reference.py` adiciona `causal_line_id` a `ReplayState`, com validação de texto não vazio. `machine_from_admission()` projeta essa identidade em `MachineState`. A ponte T11/T12 recebe o snapshot imutável e o `RestoreOperationRecord`, verifica metadados do snapshot, fingerprint, linha pai, derivação determinística da linha filha e correspondência integral do `restored_machine` ao fork esperado. A admissão deve estar na linha pai; o resultado é rebindado à linha filha.

**Casos discriminantes:** (1) mesma admissão e snapshot podem originar dois forks válidos com linhas irmãs distintas; (2) estado de admissão já rebindado à irmã A não pode ser usado na restauração B; (3) `MachineState` com linha divergente é rejeitado. Os dois mutantes dirigidos correspondentes foram KILLED.

**Evidência exata:** SHA `c8420c98b9f15d5d5fa9c28dc2722d2efaec4ce2`; CI #48174462005 SUCCESS — R2 425/425, 83/83 mutantes KILLED; P_d/H_d 62/62; R2-B derivado 411/411, 26/26. Jobs não executados permanecem SKIPPED, não PASS.

**Limite a ser desafiado na revisão independente:** a ponte confere a consistência de um `RestoreOperationRecord`, mas não recebe `RestoreRegistry` para validar membership/uniqueness global. O caminho `restore()` valida a registry; os fixtures usam os registros retornados por esse caminho. A revisão independente deve decidir se essa fronteira de confiança é suficiente para R1 §16.11.9 ou se a ponte deve exigir a registry. Não classificar essa questão como defeito confirmado sem contraexemplo normativo.

R2 permanece BLOCKED / NÃO APROVADO até revisão adversarial independente, disposição final dos findings, closeout e aprovação explícita.


## 18. R2-RA-009 — continuidade da RestoreRegistry e membership na ponte T11/T12 (08/12/2026)

**Classificação:** OBSERVATION / hardening candidate derivada da fronteira de confiança registrada na Issue #1624. **Severidade preliminar:** HIGH até revisão independente contra R1 v0.3.22 §16.11.9.

**Problema sob avaliação:**
- `snapshot_reference.restore()` aceitava `registry=None` e sintetizava uma registry vazia, permitindo omitir o estado de continuidade necessário à detecção de reutilização de `restore_operation_id` entre chamadas.
- `restore_replay_state_from_snapshot()` validava o vínculo estrutural do `RestoreOperationRecord` com snapshot/fingerprint/linha filha, mas não recebia a registry proprietária; não podia verificar membership nem unicidade global naquele limite.

**Correção candidata — branch `fix/r2-restore-registry-provenance-20261208`:**
- `restore()` exige `RestoreRegistry` explicitamente e não cria uma registry implícita.
- A ponte T11/T12 também exige a registry.
- A ponte valida a registry inteira com `_validate_restore_registry()` e exige que o registro fornecido seja membro dela.
- O chamador deve transportar a registry imutável retornada por cada restore bem-sucedido para a próxima operação.
- A fronteira é descrita como registry-backed e validada; não se afirma autenticação criptográfica de objetos Python.

**Evidência candidata adicionada:** rejeição atômica de registry ausente; rejeição de registro fora da registry fornecida; rejeição de registry com operação duplicada; preservação dos testes existentes de retry idempotente, divergência de snapshot/pai e forks irmãos. Dois mutantes dirigidos desafiam o fallback para registry vazia e o bypass de membership.

**Validação candidata no SHA exato `6b143368ade5d9cbd94b73497b5ca0d51693fe04`:** CI #48182157412 SUCCESS — R2 427/427 testes, 0 failures/errors, 85/85 mutantes KILLED; P_d/H_d 62/62; R2-B derivado 411/411 e 26/26 mutantes KILLED; change-impact, documentation hygiene e quality/unit PASS. Rust, PowerShell, V1 isolation, R3, PSG e workflow validation SKIPPED (não PASS). Worktree CLEAN. Esta evidência pertence somente a esse SHA; a sincronização documental atual exige nova CI no novo HEAD. Revisão adversarial independente permanece pendente. R2 continua BLOCKED / NÃO APROVADO; R2-B/AUD-005 e o contrato normativo R1 não foram alterados.

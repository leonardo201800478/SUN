# R3 — C16 resource-probe audit (historical artifacts)

**Classification:** OBSERVATION
**Workflow:** [CI #46217265563](https://github.com/leonardo201800478/SUN/actions/runs/46217265563)
**Executed R3 HEAD:** `e10fb58a8304bf449001ec74e1997a21077ed13d`
**Workflow branch:** `research/chronos-r3-fup05-benchmarks`
**Purpose:** establish exactly what the historical artifacts already measured before deciding what must be rerun under R1 v0.3.22.

These artifacts predate the current R1 v0.3.22 closeout. They are not a fresh C16 closeout and do not approve R3.

## 1. Artifact integrity and coverage

The downloaded ZIP bytes were independently SHA-256 checked against the GitHub artifact digests.

| Matrix | Artifact ID | Points | SHA-256 |
|---|---:|---:|---|
| P-A advance/catch-up (Linux) | 15292501704 | 75 | `096440d1b658f9a19562c181c6c9f968dc31319c531ca915c111b43c5349aa0e` |
| P-A deadline lifecycle (Linux) | 15293000353 | 180 | `ecf8d74a3dc9d77883ed4e6ebf8e58f2ecf7b49b459a9f718904129b8f7c6b85` |
| P-A causal sync (Linux) | 15292063424 | 30 | `d32a51435daf55230bf17647f46d05c3b81dddf0073f8ae428e3f1c465f4c3ff` |
| P-A W06 (Linux) | 15292004074 | 24 | `c0fc6ab2d7ff48ceb1e5c3013236d211ee7c1819d5f042798138d89b8900fe30` |
| P-A W07 (Linux) | 15292073282 | 12 | `2ed8b6787cbdc259583d3440fb068afb00809317b0317268f9a9378f5776fe38` |
| P-A W08 (Linux) | 15291994086 | 10 | `64759e3b078ef211d6e9192a7aafde42ce4e39ca75f0f86f35ef7ae2d2f04801` |
| P-A W09 (Linux) | 15292526661 | 20 | `e8bf8503fdb87be7319e06cbd5dbcf86a57e3e3678c1060a3f382e2c3679f961` |
| P-D/P-E paired (Linux) | 15292004107 | 40 | `9c9eb98827856e5e4f00f7d425ed290cdac8d0cff18c8ad9a3b0638fc001d7b2` |
| P-D/P-E paired (Windows) | 15292013965 | 40 | `4701344ee4f198a98b3fd28525c6859b8d8b119c6ad247b8bfd1f4aedfc6f9c2` |

The inspected artifacts contain `peak_tracemalloc_bytes_separate_probe` values. The P-A drivers also preserve workload-specific operation counts (for example participants/obligations, calls/applied transitions, claims, microstep pending/resolved counts, transaction markers and W09 state cardinalities). P-D/P-E preserve claimed/applied counts, operation counts and candidate-local W09 operation records.

## 2. Historical peak traced-memory observations

The following are min / median / max of the single per-point peak-memory probe across the stated matrix. They are bytes traced by Python `tracemalloc`, not process RSS and not native allocations.

| Matrix / candidate | Points | Min | Median | Max |
|---|---:|---:|---:|---:|
| P-A advance/catch-up | 75 | 1,709 | 4,877 | 12,456 |
| P-A deadline lifecycle | 180 | 1,136 | 2,224 | 38,752 |
| P-A causal synchronization | 30 | 4,910 | 9,174 | 1,385,112 |
| P-A W06 ordering | 24 | 856 | 2,264 | 4,648 |
| P-A W07 microsteps | 12 | 1,392 | 2,416 | 7,719 |
| P-A W08 transactions | 10 | 2,977 | 4,059 | 7,472 |
| P-A W09 snapshot/replay | 20 | 10,875 | 29,021 | 109,560 |
| P-A paired P-D W01/W02 close path | 18 | 3,512 | 8,960 | 38,752 |
| P-D W01/W02 close path | 18 | 4,408 | 18,284 | 309,094 |
| P-A paired P-E W03/W04 sync | 18 | 5,150 | 9,546 | 1,141,842 |
| P-E W03/W04 sync | 18 | 1,696 | 4,612 | 55,117 |

The paired P-D/P-E JSON also contains:
- W08 shared TransactionBook single fixture: P-A 6,224 bytes; P-D 6,712 bytes; P-E 7,224 bytes.
- W08 standalone ResourceLedger vs R2 single fixture: R2 1,344 bytes; R3 1,464 bytes.
- W09 candidate-local single-fixture peaks:
  - P-D: capture 112,830; restore 156,138; replay 154,846 bytes.
  - P-E: capture 92,829; restore 145,118; replay 144,998 bytes.

The P-D/P-E paired artifact has matching resource-probe values between Linux and Windows for the common candidate/fixture points in the inspected subset. This is not evidence of equal process memory or equal runtime performance.

## 3. What this evidence does and does not satisfy

**Already present in historical artifacts:**
- One peak `tracemalloc` byte value per measured point, taken outside timed samples.
- Latency vectors and p50/p95/p99/max for the benchmarked operations.
- Workload counters for the operations listed above.
- Sparse/dense parameterization for the P-A/P-D deadline workloads.
- Exact benchmark SHA, environment manifest and retained CI artifacts.

**Not present in the historical JSON schema:**
- Current traced bytes retained at operation return.
- Net-positive retained allocation block count and bytes.
- Total allocation churn (not derivable from a snapshot delta).
- Native allocations or process RSS high-water.
- A statistical distribution of memory probes; each point has one separate probe, not 30 memory samples.

Therefore the historical evidence provides a peak Python-traced-memory proxy and useful workload counters, but only partial allocation/capacity observability for C16. It does not justify a claim that all allocation behavior or total process memory has been measured.

## 4. R3 instrumentation change

The current R3 work branch adds `allocation_probe.py` and uses it in P-A and P-D/P-E benchmark drivers. The new probe reports:
- peak traced bytes;
- current traced bytes after operation;
- net-positive traced allocation blocks;
- net-positive traced allocation bytes.

The snapshot-delta values are explicitly **net retained allocations grouped by traceback**, not cumulative allocation events/churn. The probe remains outside latency samples and verifies deterministic output where the paired harness has an expected result. Unit tests cover successful measurement, exception cleanup and nested-tracing rejection.

**Validation status:** first CI attempt failed before benchmark execution; see §5. No fresh C16 benchmark artifacts were produced. The helper's three tests are included in the suite, but the suite-wide FAIL means no aggregate PASS can be claimed.

## 5. First current-branch CI attempt — BLOCKED before benchmarks

- **Workflow:** [CI #48217219048](https://github.com/leonardo201800478/SUN/actions/runs/48217219048).
- **Executed SHA:** `b7c309f9f97bde4eebafb9e4e099808356d8e019` (the initial PR #1632 HEAD, before later documentation/diagnostic commits).
- **Runner:** Windows Server 2025, CPython 3.14.10.
- **R3 unittest suite:** `493` tests, `38` failures, `4` errors; duration 1.138 s. Overall `FAIL`.
- **Protected R1/R2 content:** `PASS`; exact checkout identity: `PASS`; worktree before/after: `PASS`.
- **Benchmark matrices:** P-A baseline, deadline lifecycle, causal sync, W06/W07/W08/W09 and paired P-D/P-E were all `SKIPPED` because the R3 suite failed. Their artifact uploads consequently failed due to missing files; these are downstream effects, not independent benchmark failures.
- **Documentation hygiene:** `FAIL` due to trailing spaces in the newly added audit/plan metadata and the R3 closeout note. Those whitespace defects were removed in subsequent commits; they still require a fresh exact-HEAD CI check.

The visible failure families in the retained report include P-A snapshot tests, P-D/R2 snapshot projection, P-E/R2 snapshot-envelope audit, replay-boundary audit, transaction snapshot projection and W06 replayable phase-basis fixtures. Several expected R2 results now differ because the R2 snapshot/replay model validates complete replay identity, replay-log availability, profile-owned phase evidence and accepted-input batch boundaries. These R3 fixtures were authored against an earlier R2 model and must be revalidated; do not weaken or modify the approved R2 oracle to make them pass.

The first report retained only the last 12,000 output characters, so the complete list of 38 failure and 4 error names was not available. The R3 validation runner has now been changed to emit structured `failure_cases`, counts and a 50,000-character output tail. A fresh PR CI run is required to obtain the full failure inventory on the updated runner. Until then, the exact distribution of all failures remains UNKNOWN.

**Corrective work in the follow-up branch:** P-A snapshot unit tests no longer assert full R2 snapshot equivalence; they validate candidate-local round-trips. P-D/P-E/transaction projection fixtures now supply a valid synthetic R2 replay log and restore-operation identity. Replay-boundary fixtures supply accepted-input batch partitions. P-A/W06 phase fixtures register synthetic profile-owned relations and evidence bindings rather than bypassing R2's validation. W09 now builds a synthetic replay identity/log aligned to the input cursor and accepted batches; comparisons remain limited to shared projections and do not claim physical replay equivalence.

**Disposition:** the allocation-probe implementation has not yet been exercised by the benchmark matrices. No C16 completion claim, candidate ranking or R3 approval is supported by CI #48217219048.


## 6. Current exact-HEAD execution — CI #48225343237 (09/12/2026)

**Validated code SHA:** `1d647326faf487ee778484fdaa5b9a502fc61b6e` on `research/r3-r1-v0322-c16-20261209c`. **Workflow:** [SUN V2 CI #48225343237](https://github.com/leonardo201800478/SUN/actions/runs/48225343237) — SUCCESS. This addendum supersedes the earlier statement in §§4–5 that the current-branch allocation probe had not yet been exercised. The historical artifact findings above remain historical and are not rewritten.

### Fresh execution and benchmark scope

- R3 disposable tests: **494/494 PASS on Linux and 494/494 PASS on Windows**, zero failures/errors.
- Independent R2: **419/419 PASS** on each platform; mutation checks PASS; oracle SHA-256 identical: `94eaaa482d37d86e8d23b4db7db182f29374f5b55f7e56ba2b18d7063400792f`.
- R2-B candidate: **411/411 PASS** on each platform; mutation checks PASS. Linux/Windows oracle and runner hashes are identical.
- Windows x64 benchmark matrices: P-A baseline 75 points; P-A deadlines 180; P-A causal 30; W06 24; W07 12; W08 10; W09 20; paired P-D/P-E 40. Each point has 30 wall-time samples.
- Paired P-D/P-E: 38/38 comparable points had equivalent output; two W09 points were excluded as explicitly non-comparable.
- Canonical P-A trace, replayable P-A and W05 crosswalk artifacts were emitted on Linux and Windows; the corpus byte-equivalence job passed.

### Timer limitation

Observed Windows timer resolution was **15,625,000 ns**, above the required **10,000 ns** threshold. CPU-time is therefore `SKIPPED_COARSE_RESOLUTION`; only wall-time was retained. Wall-time outliers may include host scheduler effects and must not be interpreted as stable throughput or CPU cost.

### Fresh separate tracemalloc observations

The following are maximum values from the separate Python `tracemalloc` probe, outside timed samples. They are not native Rust heap, process RSS, total allocation churn or a distribution of 30 memory samples.

| Experiment | Peak traced bytes | Current traced bytes | Net-positive retained blocks |
|---|---:|---:|---:|
| P-A baseline | 12,624 | 2,821 | +26 |
| P-A deadlines | 38,944 | 24,680 | +141 |
| P-A causal | 1,568,006 | 1,085,396 | +9,214 |
| W06 | 4,816 | 3,520 | +23 |
| W07 | 8,023 | 2,735 | +39 |
| W08 | 7,868 | 5,932 | +80 |
| W09 | 109,696 | 22,636 | +344 |
| P-D/P-E paired — P-A | 1,141,978 | 776,776 | +5,514 |
| P-D/P-E paired — P-D | 309,318 | 4,824 | +29 |
| P-D/P-E paired — P-E | 54,293 | 4,992 | +31 |

The P-A causal retained-memory peak and the P-A paired observation are investigation topics for a future adversarial review, not automatic R3 blockers. Fixture construction and JSON serialization were outside the timed region. All measurements remain `SYNTHETIC_EXPERIMENT`; no candidate winner, Rust runtime performance, SMS hardware behavior, frame pacing or 60 FPS result is established.

**Disposition:** the new probe and matrices were exercised successfully at this exact SHA. C16 has a fresh synthetic Python evidence package with explicit limitations; it is not a production-memory or integrated-performance closeout. R3 remains NOT APPROVED and FUP-01 remains PARTIAL.


## 7. Current R1 v0.3.22 benchmark and C16 package — CI #48303873664

**Code/test HEAD:** `9b03993a1e70671fc0caba684dd974fc6ef95b38` on `research/r3-r1-v0322-c16-20261209c`.
**CI:** [#48303873664](https://github.com/leonardo201800478/SUN/actions/runs/48303873664) — SUCCESS.
**Environment:** Windows x64, Python 3.14.10, 30 wall-time samples per benchmark point.

### Executed matrix

| Experiment | Points |
|---|---:|
| P-A baseline | 75 |
| P-A deadlines | 180 |
| P-A causal | 30 |
| W06 | 24 |
| W07 | 12 |
| W08 | 10 |
| W09 | 20 |
| P-D/P-E paired | 40 |

P-D/P-E produced **38/38 equivalent outputs** for the points with a comparable output. Two W09 candidate-local snapshot/restore/replay points were explicitly excluded from cross-candidate equivalence. The paired comparison scope is limited: basic atomic `close_watermark` path only; participant-context checks, cancellation arbitration, unwatermarked `claim_next()` and `schedule_microstep` are excluded.

### Timer limitation

Observed Windows CPU-clock resolution was **15,625,000 ns**, above the required **10,000 ns** threshold. CPU-time is therefore `SKIPPED_COARSE_RESOLUTION`; only wall-time was retained. Outliers may include host scheduler effects and must not be interpreted as stable throughput or CPU cost.

### Refreshed separate Python `tracemalloc` maxima

The following are maxima across the points in each experiment, measured by the separate allocation probe outside the timed samples. Net-positive blocks/bytes are retained-difference observations, not total allocation churn.

| Experiment | Peak traced bytes | Current traced bytes | Net-positive blocks | Net-positive traced bytes |
|---|---:|---:|---:|---:|
| P-A baseline | 12,624 | 2,821 | +26 | 2,653 |
| P-A deadlines | 38,944 | 24,680 | +141 | 24,512 |
| P-A causal | 1,568,006 | 1,085,396 | +9,214 | 1,538,798 |
| W06 | 4,816 | 3,520 | +23 | 3,352 |
| W07 | 8,023 | 2,735 | +39 | 2,495 |
| W08 | 7,868 | 5,932 | +80 | 5,580 |
| W09 | 109,696 | 22,636 | +344 | 22,468 |
| P-D/P-E paired — P-A | 1,141,946 | 776,744 | +5,513 | 1,036,252 |
| P-D/P-E paired — P-D | 310,430 | 4,824 | +29 | 4,656 |
| P-D/P-E paired — P-E | 54,293 | 4,992 | +31 | 4,824 |

The P-A causal retained-memory peak and P-A paired observation remain investigation topics for a future adversarial review, not automatic R3 blockers. These are Python-traced bytes/blocks only; they are not native Rust heap, process RSS, total allocation churn or a distribution of 30 memory samples.

### Current corpus outputs

All artifacts identify `git_head=9b03993a1e70671fc0caba684dd974fc6ef95b38`.

| Corpus | Fixtures | Cuts | Differential cuts | Property cuts | Digest |
|---|---:|---:|---:|---:|---|
| P-A trace | 199 | 1,660 | 1,590 | 70 | `bdc83ba49d8e38f1a63ed6cb3921090f93a426155219978bf0676b02e69aaed7` |
| P-A replayable | 30 | 141 | — | — | `817234d9c762695d97ca117c2c0cb76b6f16bd0e8d105f769dfb5772e892399e` |
| W05 crosswalk | 87 | 116 | 33 | 83 | `0acbb725545a736be79498daa7da970419ac4645d4a4d6ecd678dd64e78efd3a` |

P-A trace and W05 report `all_equal=true`. Linux/Windows corpus equivalence passed byte-for-byte. The equivalence artifact reports identical SHA-256 values for each OS pair: P-A trace `077f971a9b68d17bfa5e3eb2149009ac511a747b7204399f8a36baab4ccd47d5`; P-A replayable `7769fa4f2ef91ba553a2a1426989bcea38e418287905008eea8d04b88a45d061`; W05 `c030e23bd7dbde8945e9373292adb86564becbd60a79493715479d8724801915`.

P-A replayable preserves the same four divergences: `W06_DISTINCT_SYNTHETIC_PHASE_BASES_KEEP_P_A_UNKNOWN`, `W07_PENDING_COMMUTATIVE_SIBLING_OVERTAKE`, `W09_AGGREGATE_ACK_STATE_IS_NOT_R2_PER_DEVICE_COMPARABLE`, and `W09_GENERATIONS_AND_PARTIAL_EFFECT_LEDGERS_CANDIDATE_LOCAL`.

**Disposition:** all measurements remain `SYNTHETIC_EXPERIMENT`. No candidate winner or adoption decision is selected. No Rust runtime performance, SMS hardware timing, native memory, frame pacing, input-to-photon latency or 60 FPS result is established. The P-D `schedule_microstep` operation is covered by functional P-A/R2 and P-D/P-A tests, including the chained 0→1→2 boundary follow-up, but is explicitly excluded from the paired benchmark matrix; no performance claim is made for it. R3 remains HOLD / NOT APPROVED; FUP-01 remains PARTIAL.


## 8. Revalidação dos artefatos C16 no HEAD 4b1dc24 (09/12/2026)

**HEAD:** `4b1dc24e544451389ae5a0e4d9d77ed0567c257a`.
**CI:** [#48304610521](https://github.com/leonardo201800478/SUN/actions/runs/48304610521) — SUCCESS. A execução anterior #48303873664 permanece válida para o SHA executável `9b03993a1e70671fc0caba684dd974fc6ef95b38`; #48304610521 repetiu os jobs pertinentes no HEAD documental 4b1dc24.

### Artefatos e corpora

| Artefato | ID Actions | Conteúdo |
|---|---:|---|
| P-A baseline Windows | 16285805043 | 75 pontos, 30 amostras |
| P-A deadlines Windows | 16285780074 | 180 pontos, 30 amostras |
| P-A causal Windows | 16285044701 | 30 pontos, 30 amostras |
| W06 Windows | 16285402966 | 24 pontos |
| W07 Windows | 16285299841 | 12 pontos |
| W08 Windows | 16285389785 | 10 pontos |
| W09 Windows | 16285394620 | 20 pontos |
| P-D/P-E pareado Windows | 16285384822 | 40 pontos |
| P-A trace Linux / Windows | 16283708780 / 16284784789 | 199 fixtures / 1.660 cuts |
| P-A replayable Linux / Windows | 16283189470 / 16284788298 | 30 fixtures / 141 cuts |
| W05 Linux / Windows | 16283139619 / 16283988398 | 87 fixtures / 116 cuts |
| Equivalência de corpora | 16285795332 | Comparação dos três pares |

Os JSONs de trace, replayable e W05 foram baixados dos artefatos e comparados byte a byte. Seus SHA-256 idênticos entre Linux/Windows são, respectivamente, `5f21c5c3e741a7b22b9fc4824386c10085b69c9d02fe07f3b08280be7376d26e`, `5b34f51c350538aa184242a55b5c4014ee65c263747f572bed1d8414fdecae42` e `136423fabadc40413b3481d18484004f40e313e9447aee76351835073a0189b9`. Todos os JSONs identificam o HEAD 4b1dc24.

### Observações de desempenho pareado

Os ratios abaixo são a mediana, entre 18 pontos de workload comparáveis, da razão entre os P50 de wall-time do candidato e do P-A no mesmo ponto. Não são throughput nem prova de ganho no runtime:

| Matriz | Mediana das razões P50 | Pontos com wall-time P50 menor |
|---|---:|---:|
| P-D / P-A — basic watermark close | 0,823 | 15/18 |
| P-E / P-A — causal synchronization | 0,879 | 13/18 |

A dispersão importa: a razão P50 variou de 0,464 a 1,341 para P-D e de 0,246 a 1,155 para P-E. Há workloads em que cada candidato foi mais lento que P-A. No único ponto compartilhado TransactionBook, P50 foi 128.150 ns para P-A, 474.800 ns para P-D e 495.300 ns para P-E. Esse ponto isolado não sustenta generalização, mas impede alegar vantagem universal.

Dos 40 pontos pareados, 38 tiveram saída equivalente nas comparações definidas (18 P-D, 18 P-E e dois W08); os dois pontos W09 são candidate-local e não cross-comparáveis. O escopo P-D continua limitado ao basic atomic `close_watermark`; participant-context checks, cancelamento/arbitragem, `claim_next()` sem W e `schedule_microstep()` não entram na comparação pareada.

### Limitações e disposição

- Ambiente: Windows Server 2025 x64, Python 3.14.10, 30 amostras por ponto, quantis Hyndman-Fan Type 7.
- A resolução de `thread_time_ns` foi 15.625.000 ns, acima do limite de 10.000 ns; CPU-time permanece `SKIPPED_COARSE_RESOLUTION`. Somente wall-time foi considerado.
- `tracemalloc` é probe separado de memória Python; não mede heap nativo Rust, RSS nem churn total.
- Outliers de wall-time podem refletir o scheduler do host.
- Todos os resultados continuam `SYNTHETIC_EXPERIMENT`; não demonstram performance Rust, temporização física SMS, frame pacing, input-to-photon ou 60 FPS.

**Conclusão C16:** há comparações localizadas com saídas equivalentes e quantis reproduzíveis, mas os dados não selecionam P-A, P-D ou P-E como arquitetura vencedora. O conjunto é suficiente para registrar limites e submeter uma decisão com ressalvas, não para inferir desempenho de produção.


## 9. Rerun C16 vinculado ao HEAD 9abb33f (09/12/2026)

**Execução:** CI [#48312641430](https://github.com/leonardo201800478/SUN/actions/runs/48312641430), SUCCESS no HEAD `9abb33f44f46c6ac532bdb71a906ec9b50406730`. Este addendum supersede os números e IDs de artefatos do §8 quando houver divergência; os valores do §8 permanecem como registro histórico da execução 4b1dc24.

### Artefatos desta execução

| Artefato | ID Actions |
|---|---:|
| P-A baseline | 16290131938 |
| P-A deadlines | 16290726278 |
| P-A causal | 16290191390 |
| W06 | 16290541392 |
| W07 | 16290906299 |
| W08 | 16291101939 |
| W09 | 16291486718 |
| P-D/P-E pareado | 16290481422 |
| P-A trace Linux / Windows | 16291066182 / 16290196324 |
| P-A replayable Linux / Windows | 16290316268 / 16291006745 |
| W05 Linux / Windows | 16290861184 / 16290196320 |

Todos os JSONs listados declaram `git_head=9abb33f44f46c6ac532bdb71a906ec9b50406730`.

### Resultados pareados atualizados

Recalculados a partir dos 40 pontos do artefato P-D/P-E, usando a mediana das razões P50 candidato/P-A em cada um dos 18 pontos por família:

| Família | Pontos | Mediana da razão P50 | Pontos com P50 candidato inferior |
|---|---:|---:|---:|
| P-D / P-A — basic watermark close | 18 | 0,8275 | 14/18 |
| P-E / P-A — causal synchronization | 18 | 0,8767 | 13/18 |

Intervalos observados das razões por ponto: P-D 0,4653–1,3474; P-E 0,2454–1,1474. Portanto, existem workloads em que os candidatos são mais lentos; a mediana agregada não constitui superioridade universal.

No ponto W08 shared TransactionBook lifecycle (14 operações, saída equivalente no escopo medido), P50: P-A 127.300 ns; P-D 469.850 ns; P-E 488.000 ns. O bridge ResourceLedger/TransactionBook e IncomparableRecovery permanecem excluídos. No W08 standalone ResourceLedger, R2 P50 34.150 ns e R3 P50 30.100 ns; esse resultado cobre apenas reserve/commit/fail/recover abstratos, sem a composição bridge.

A matriz contém 38 pontos comparáveis com saída equivalente (18 P-D, 18 P-E e dois W08); os dois pontos W09 permanecem candidate-local e não cross-comparáveis.

### Limites mantidos

- Python 3.14.10, Windows Server 2025 x64, warmup 5, 30 amostras por ponto, quantis Hyndman-Fan Type 7.
- `thread_time_ns` resolução observada 15.625.000 ns, acima do limite 10.000 ns: CPU-time `SKIPPED_COARSE_RESOLUTION`.
- `tracemalloc` continua probe Python separado, não heap nativo/RSS/churn.
- Medição sintética, não runtime Rust, hardware SMS, frame pacing ou input-to-photon.
- W06/W07 continuam testes de conformidade, não benchmark temporal físico; W09 permanece candidate-local.

**Disposição:** o rerun atualiza as observações C16, mas não muda a conclusão: nenhum candidato é selecionado e os benchmarks não provam desempenho de produção.

## 10. Campanha C16 mais recente — HEAD e603087 (09/12/2026)

**Execução:** CI [#48332327912](https://github.com/leonardo201800478/SUN/actions/runs/48332327912), SUCCESS no HEAD `e603087d37842b95fabfdbc87a12add6e36649df`. Este addendum supersede os valores de §§8–9 para a campanha mais recente; aqueles permanecem como registros de execuções anteriores.

### Artefatos

| Artefato | ID Actions |
|---|---:|
| P-A baseline | 16299506717 |
| P-A deadlines | 16299706512 |
| P-A causal | 16297424786 |
| W06 | 16297424790 |
| W07 | 16299990962 |
| W08 | 16300201567 |
| W09 | 16298957445 |
| P-D/P-E pareado | 16298757765 |
| P-A trace Linux / Windows | 16299596514 / 16299816161 |
| P-A replayable Linux / Windows | 16299331882 / 16299237108 |
| W05 Linux / Windows | 16297469495 / 16299691470 |

Os JSONs relevantes declaram `git_head=e603087d37842b95fabfdbc87a12add6e36649df`.

### Resultados pareados atualizados

Razões calculadas como P50 candidato dividido pelo P50 P-A em cada ponto comparável; mediana das 18 razões por família:

| Família | Pontos | Mediana da razão P50 | Pontos com P50 candidato inferior |
|---|---:|---:|---:|
| P-D / P-A — basic watermark close | 18 | 0,8531 | 12/18 |
| P-E / P-A — causal synchronization | 18 | 0,8576 | 14/18 |

Intervalos observados das razões por ponto: P-D 0,4656–1,3513; P-E 0,2492–1,1620. Há pontos em que cada candidato foi mais lento.

W08 shared TransactionBook lifecycle (14 operações, saída equivalente no escopo medido): P50 P-A 184.900 ns, P-D 766.550 ns, P-E 790.250 ns. W08 standalone ResourceLedger (operações abstratas isoladas): P50 R2 55.400 ns, R3 47.650 ns. A composição bridge e IncomparableRecovery permanecem excluídas.

Dos 40 pontos do artefato, 38 são comparáveis e têm saída equivalente (18 P-D, 18 P-E e dois W08); dois pontos W09 são candidate-local e não cross-comparáveis.

### Variabilidade entre execuções

A campanha anterior 9abb33f mediu P-D/P-A 0,8275 (14/18 inferiores), P-E/P-A 0,8767 (13/18 inferiores) e W08 TransactionBook P50 127.300/469.850/488.000 ns (P-A/P-D/P-E). A campanha e603087, sem mudança dos protótipos ou scripts de benchmark entre os SHAs, mediu 0,8531/0,8576 e 184.900/766.550/790.250 ns.

A diferença demonstra variabilidade entre execuções no ambiente medido; a evidência disponível não isola sua causa. Não classificar a diferença como regressão de código, nem escolher uma execução isolada como prova de superioridade.

### Limites

Windows Server 2025 x64, Python 3.14.10, warmup 5, 30 amostras por ponto, Hyndman-Fan Type 7. `thread_time_ns` teve resolução de 15.625.000 ns frente ao limite de 10.000 ns: CPU-time `SKIPPED_COARSE_RESOLUTION`. `tracemalloc` não mede heap nativo/RSS/churn. Os resultados continuam sintéticos, não runtime Rust nem hardware SMS; W06/W07 são testes de conformidade, não medições físicas; W09 permanece candidate-local.

**Disposição:** nenhum candidato é selecionado. C16 é evidência comparativa localizada com variabilidade observada, não benchmark de produção.

## 11. Campanha C16 de referência — HEAD e2cdeeb (09/12/2026)

**Execução:** CI [#48333343949](https://github.com/leonardo201800478/SUN/actions/runs/48333343949), SUCCESS no HEAD `e2cdeebfd23008a9b885b3fe59ddde20f496af63`. Esta é a campanha de referência consolidada para a decisão R3; §§8–10 permanecem como histórico das campanhas anteriores.

### Artefatos

| Artefato | ID Actions |
|---|---:|
| P-A baseline | 16298383658 |
| P-A deadlines | 16298538608 |
| P-A causal | 16300367751 |
| W06 | 16300332859 |
| W07 | 16300602460 |
| W08 | 16300607479 |
| W09 | 16300597572 |
| P-D/P-E pareado | 16300372829 |
| P-A trace Linux / Windows | 16298054325 / 16300177910 |
| P-A replayable Linux / Windows | 16300592277 / 16300502636 |
| W05 Linux / Windows | 16298288584 / 16298253699 |

Os JSONs de benchmark/corpus declaram `git_head=e2cdeebfd23008a9b885b3fe59ddde20f496af63`.

### Resultados C16

Razão = P50 do candidato dividido pelo P50 P-A por ponto; reporta-se a mediana das 18 razões:

| Família | Pontos | Mediana da razão P50 | Pontos com P50 candidato inferior |
|---|---:|---:|---:|
| P-D / P-A — basic watermark close | 18 | 0,8292 | 13/18 |
| P-E / P-A — causal synchronization | 18 | 0,8824 | 14/18 |

Intervalos das razões por ponto: P-D 0,4683–1,3341; P-E 0,2444–1,1686.

W08 shared TransactionBook lifecycle (14 operações): P50 P-A 129.300 ns, P-D 476.800 ns, P-E 492.700 ns; saída equivalente no escopo medido. W08 standalone ResourceLedger: P50 R2 34.500 ns e R3 30.100 ns, somente operações abstratas isoladas. Bridge e IncomparableRecovery seguem excluídos.

Dos 40 pontos, 38 são comparáveis com saída equivalente (18 P-D, 18 P-E e dois W08); os dois W09 são candidate-local e não cross-comparáveis.

### Variabilidade entre campanhas

- 9abb33f: P-D/P-A 0,8275 (14/18 inferiores); P-E/P-A 0,8767 (13/18); TransactionBook 127.300/469.850/488.000 ns.
- e603087: P-D/P-A 0,8531 (12/18); P-E/P-A 0,8576 (14/18); TransactionBook 184.900/766.550/790.250 ns.
- e2cdeeb: P-D/P-A 0,8292 (13/18); P-E/P-A 0,8824 (14/18); TransactionBook 129.300/476.800/492.700 ns.

Os protótipos/scripts não mudaram entre esses SHAs; os resultados variam entre execuções. A causa não foi isolada. Essa variabilidade impede alegação de vencedor universal e recomenda tratar os benchmarks como observações sintéticas localizadas, não como evidência de desempenho de produção.

CPU-time permanece `SKIPPED_COARSE_RESOLUTION` (15.625.000 ns vs limite 10.000 ns). `tracemalloc` não mede heap nativo/RSS/churn. Sem hardware SMS, runtime Rust, frame pacing ou input-to-photon. Nenhum candidato selecionado.


## 12. W05 microstep-chain functional follow-up — CI #48409063344 (09/12/2026)

The W05 corpus was regenerated on executable HEAD `b917a2b634b116013ae335f4ac89e832706a37ae`, CI [#48409063344](https://github.com/leonardo201800478/SUN/actions/runs/48409063344) SUCCESS. The added `schedule_microstep()` chain test is now selected by the W05 emitter and covered by the Linux/Windows x64 byte-identical corpus (8 tests, 88 fixtures, 117 cuts; JSON SHA-256 `cbd3742b9eddde827598257074a92b7f62421669775e56016ad1bcf5f0b36342`).

This is **functional evidence only**. `schedule_microstep()` remains excluded from the paired C16 performance matrix. No performance conclusion, native allocation claim, Rust runtime result, hardware SMS timing, frame pacing or 60 FPS evidence is inferred from the added test. Existing C16 reference campaign e2cdeeb and its measurement limits remain unchanged; the new W05 run does not replace or silently rerun that benchmark campaign.


## 13. Clock API and resolution provenance — post-audit inspection (11/12/2026)

Source inspection of `bench_p_a.py`, `bench_p_d_p_e.py` and `benchmark_statistics.py` on main SHA `c84ef531c662de903978ff80e6bd83248cc7e8be` confirms:

- Wall-time samples use `time.perf_counter_ns()` and are recorded in nanoseconds.
- CPU-time samples use `time.thread_time_ns()` (current thread CPU time), also in nanoseconds.
- `cpu_clock_resolution_ns()` estimates the CPU clock's observed resolution by polling `thread_time_ns()` while bounding the observation window with `perf_counter_ns()` for up to 100 ms; it returns the first positive delta observed.
- `MAX_CPU_CLOCK_RESOLUTION_NS` is `10_000` ns. `cpu_clock_is_usable()` accepts only a positive integer resolution at or below that threshold.
- The reference campaign reports Windows Server 2025 x64, Python 3.14.10, and observed `thread_time_ns` resolution of `15_625_000` ns. Therefore CPU-time is correctly `SKIPPED_COARSE_RESOLUTION`; only wall-time is retained.
- The report does not provide a separate empirical resolution value for `perf_counter_ns()`. No numeric wall-clock resolution is inferred here.
- Wall-time outliers may include host scheduler effects. These synthetic measurements are not production Rust performance, native heap/RSS, hardware SMS timing, frame pacing or 60 FPS evidence.

This addendum closes identification of the APIs and the CPU-time rejection rule only. It does not upgrade CPU-time evidence or alter the C16 disposition: `SYNTHETIC_EXPERIMENT`.


## 14. Paired P-A/P-D lifecycle and microstep matrix — CI #48930902013 (12/12/2026)

**Validated code HEAD:** `1dce14e51407ff74855a020784a139cd29817b9b` (PR #1657).
**Published main merge SHA:** `96facb4635fd0b4a7f014df153633d1a9df88de1`; Git tree is identical to the validated PR HEAD.
**Workflow:** [CI #48930902013](https://github.com/leonardo201800478/SUN/actions/runs/48930902013) — SUCCESS for all applicable jobs.
**Artifact:** `chronos-r3-pd-lifecycle-windows-48930902013`, ID `16598226597`, 30,074 bytes, GitHub digest and independently recalculated ZIP SHA-256: `ec5b35cfcbe7ae05385836cc5047da96a26e2451a99e8435b8537168969c3e4b`. JSON SHA-256: `a36a641aafa2682c396ad7e2d43fdb4a07171c2e7074b4e766101508a1495e9a`. Retention through 11/01/2027.
**Environment:** Windows Server 2025 x64, CPython 3.14.10; 5 warmups and 30 wall-time samples per point. Observed `thread_time_ns` resolution: 15,625,000 ns; CPU-time correctly `SKIPPED_COARSE_RESOLUTION`.

### Coverage

The matrix contains **96 points**:
- 18 points each for contextual publication, cancellation admission, cancellation arbitration, dispatch and completion. Each operation crosses 1/4/16 participants × 8/32/128 deadlines × sparse/dense workload.
- 6 microstep-admission points at chain depths 1, 4, 8, 16, 31 and 32. Depth 31 accepts microstep 32; depth 32 returns `ResourceExhausted` without mutating the input state.
- P-A/P-D outputs were equivalent in all 96 points. The shared projection includes identity, generation, owner, common instant, effect, status, microstep, commutativity, pending cancellations and watermark.
- Each point records p50/p95/p99/maximum, workload cardinalities and a separate `tracemalloc` probe (peak/current traced bytes and net-positive retained blocks/bytes). Fixture construction, JSON serialization and allocation probes are outside latency samples.

### Relative p50 observations

Ratio = P-D p50 / P-A p50, calculated per fixture; the table reports the median of the per-point ratios.

| Operation | Points | Median ratio | Range | Points where P-D p50 was lower |
|---|---:|---:|---:|---:|
| Contextual publication | 18 | 1.9763x | 1.2563–2.4164x | 0/18 |
| Cancellation admission | 18 | 1.3964x | 0.8366–1.8296x | 3/18 |
| Cancellation arbitration | 18 | 1.7854x | 1.2908–2.1084x | 0/18 |
| Dispatch | 18 | 1.5028x | 1.3056–1.8535x | 0/18 |
| Completion | 18 | 1.5391x | 1.2877–1.8533x | 0/18 |
| Microstep admission | 6 | 1.5708x | 1.1221–1.9710x | 0/6 |

### Interpretation and limits

- In this Windows/Python synthetic workload, P-D has higher p50 cost than P-A for most measured lifecycle operations and all six microstep points. Cancellation admission is mixed (P-D lower in 3/18 fixtures). This is a localized observation, not a universal performance ranking or a reason to select P-A.
- **NO CANDIDATE SELECTED** remains. No P-D/P-E/P-A candidate is promoted by these measurements.
- P-E remains the causal synchronization candidate; this matrix does not benchmark P-E deadline lifecycle. Watermark claim/close remains in the existing paired P-D/P-A matrix.
- Microstep timing measures only synthetic admission cost. W06 physical phase remains UNKNOWN; W07 physical B/C relation remains UNKNOWN/BLOCKED. No physical ordering, microtiming or hardware behavior is inferred.
- CPU-time was skipped due coarse timer resolution. `tracemalloc` is not total allocation churn, native heap, process RSS or Rust allocation evidence.
- This is not production Rust performance, SMS hardware timing, integrated runtime, frame pacing, input-to-photon or 60 FPS evidence.

**C16 disposition:** the previously missing paired synthetic measurement for P-D `schedule_microstep()` and contextual deadline lifecycle is now present. The accepted limits on native memory, total churn, CPU-time and hardware/runtime remain. This section supersedes earlier statements that no paired microstep benchmark existed; it does not change W06/W07 physical UNKNOWNs.


## 15. R4 adversarial audit of p50/p95/p99 and workload equivalence — 14/12/2026

This addendum re-opened the retained raw artifacts, recomputed quantiles/ratios from per-point samples and verified comparability. It does not change the historical R3 gate decision or select a candidate.

### P-A/P-D lifecycle — 96 points

- **Workflow:** #48930902013 SUCCESS; code HEAD `1dce14e51407ff74855a020784a139cd29817b9b` (published main merge `96facb4635fd0b4a7f014df153633d1a9df88de1`).
- **Artifact:** #16598226597; ZIP SHA-256 `ec5b35cfcbe7ae05385836cc5047da96a26e2451a99e8435b8537168969c3e4b`; JSON SHA-256 `a36a641aafa2682c396ad7e2d43fdb4a07171c2e7074b4e766101508a1495e9a`.
- Windows Server 2025 x64, CPython 3.14.10, 5 warmups and 30 wall-time samples per point; Hyndman–Fan Type 7 quantiles. All 96 P-A/P-D points have `equivalent_output=true`; fixture construction, JSON serialization and allocation probes are outside timed regions. CPU-time is `SKIPPED_COARSE_RESOLUTION`.
- Recomputed median of per-point P-D/P-A ratios:

| Quantile | Median ratio | Per-point range | P-D lower |
|---|---:|---:|---:|
| p50 | 1.5776 | 0.8366–2.4164 | 3/96 |
| p95 | 1.6224 | 0.7504–2.3804 | 7/96 |
| p99 | 1.5518 | 0.5711–3.0132 | 3/96 |

### P-D/P-E paired matrix — 40 points

- **Workflow:** #48304610521 SUCCESS; HEAD `4b1dc24e544451389ae5a0e4d9d77ed0567c257a`.
- **Artifact:** #16285384822; ZIP SHA-256 `be5fdbd2f1dc1f31fba4ad88c4be1e75176ce3d0c36e7eb6250ed776652a2921`; JSON SHA-256 `36bc717caeba0bbdf8a8703cf73e27a0c2f7821b2402424411f4b8862a7cb5f6`.
- Windows x64, CPython 3.14.10, 5 warmups and 30 wall-time samples per point; Hyndman–Fan Type 7. CPU-time is `SKIPPED_COARSE_RESOLUTION`.
- Composition: 18 P-D/P-A basic atomic `close_watermark` points; 18 P-E/P-A causal synchronization points; one W08 shared TransactionBook point; one W08 standalone ResourceLedger point; two W09 candidate-local snapshot/replay points. The two W09 points are explicitly non-comparable. All **38 comparable points** have equivalent outputs; 2 W09 points are excluded from cross-candidate equivalence.
- Recomputed median of per-point candidate/P-A ratios:

| Family | Quantile | Median ratio | Per-point range | Candidate lower |
|---|---|---:|---:|---:|
| P-D basic watermark close | p50 | 0.8227 | 0.4643–1.3414 | 15/18 |
| P-D basic watermark close | p95 | 0.8198 | 0.4531–1.3460 | 13/18 |
| P-D basic watermark close | p99 | 0.8394 | 0.4869–1.4099 | 13/18 |
| P-E causal synchronization | p50 | 0.8788 | 0.2461–1.1545 | 13/18 |
| P-E causal synchronization | p95 | 0.8314 | 0.2366–1.2579 | 13/18 |
| P-E causal synchronization | p99 | 0.4994 | 0.1317–1.1608 | 15/18 |

- W08 shared TransactionBook single-point quantiles (ns): P-A p50/p95/p99 = 128,150 / 134,040 / 146,896; P-D = 474,800 / 499,710 / 500,297; P-E = 495,300 / 524,615 / 532,421. This is one synthetic point, not a generalization.

### Comparability and disposition

- P-D paired comparison is limited to the basic atomic `close_watermark` path. Participant-context checks, cancellation arbitration, unwatermarked `claim_next()` and `schedule_microstep()` are excluded.
- P-E measures the stated causal synchronization workload; it does not benchmark P-E deadline lifecycle.
- The 96-point P-A/P-D lifecycle matrix and 40-point paired matrix are distinct campaigns/SHAs and must not be merged into one homogeneous sample population.
- p50/p95/p99 are wall-time quantiles of synthetic Python workloads. `tracemalloc` is not native heap/RSS or total allocation churn; CPU-time is skipped due coarse resolution. No Rust runtime, gameplay, throughput, frame pacing, audio, 60 FPS or production performance conclusion is supported.
- **No candidate winner is selected.** The p50/p95/p99 data are retained as synthetic observations with per-workload variance; they do not authorize architecture selection or R5 implementation.
- Any historical use of the term “physical” in W06/W07 context is not a hardware validation requirement. W06/W07 remain UNKNOWN/BLOCKED only because no software-visible causal discriminator was established in the retained reference evidence. No console or electrical validation is used or required.

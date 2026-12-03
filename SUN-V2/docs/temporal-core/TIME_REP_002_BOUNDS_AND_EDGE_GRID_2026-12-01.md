# TIME-REP-002 — Bound proof and edge-grid analysis

**Date:** 2026-12-01
**Status:** IN PROGRESS — historical Linux/Windows evidence from PR #1390 is retained for traceability; consolidated acceptance on the current baseline is Windows x64 only (PR #1394, CI #46591288395 and benchmark #46591288406 SUCCESS). Conditional u128/PAL bounds, local u64-vs-u128 A/B, and RationalInstant-key agenda comparison were subsequently measured in sections 6 and 8 and the companion report. Production width/agenda selection, session policy, profile/phase evidence and capacity/OOM remain open.
**Scope:** SUN V2 temporal representation only. No production representation or profile clock is frozen by this note.

## 1. Evidence classification

| Statement | Classification | Basis / limitation |
|---|---|---|
| The NTSC service-manual test values list VDP clock 10.738635 MHz ±100 Hz and CPU clock 3.579545 MHz ±30 Hz. | FACT (documented nominal/test values) | Sega SMS Service Manual, clock test points recorded in R0 closeout. Tolerances do not establish exact phase. |
| The ratio of those nominal values is 3:1. | FACT (arithmetic over nominal values) | (10.738635 = 3 \times 3.579545). This alone does not prove reset phase or a shared oscillator. |
| Pixel clock is VDP clock / 2; nominal pixel:CPU ratio is 3:2. | FACT as documented relationship; profile application remains conditional | R0 clock-domain evidence. |
| PSG input clock follows the Z80 clock; Japanese SMS YM2413 input is documented at the Z80 nominal clock. | FACT within the cited profile/source scope | Does not establish YM2413 presence in every SMS profile. |
| PAL CPU frequency candidates 3.546893 MHz and 3.546895 MHz. | OBSERVATION / SOURCE DISCREPANCY | Preserve both candidates; do not silently select one. PAL VDP ratio and phase still require profile-level evidence. |
| PAL service-reference VDP/CPU candidate ratio 10,640,684 / 3,546,893 = 3.000001409684476… | FACT (arithmetic over documented candidate values); profile application remains conditional | Preserve separately from the MAME 3:1 model; this is a candidate ratio, not a board-wide physical assertion. |
| PAL-M physical oscillator/phase. | UNKNOWN | MAME model values are comparison evidence only, not hardware proof. |
| VDP/CPU reset phase and phase alignment to any proposed integer sub-tick grid. | UNKNOWN | No phase is inferred from nominal frequencies. |

Primary references already inventoried in R0/R1:

- [Sega Master System Service Manual (PAL mirror)](https://segaretro.org/images/7/7b/SMSServiceManualEU.pdf) — test-point frequencies and board schematics; use the manual as the source, not the mirror as an authority.
- [Zilog Z80 CPU User Manual, UM0080](https://www.zilog.com/docs/z80/um0080.pdf) — WAIT and interrupt timing diagrams; R1 records the relevant observation edges.
- [SMS Power — Clock Rate](https://www.smspower.org/Development/ClockRate) — secondary community documentation, useful for discrepancy tracking, not sole hardware proof.
- `SUN-V2/docs/temporal-core/R0_CLOSEOUT.md`
- `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`
- `SUN-V2/docs/temporal-core/R5_ARCHITECTURE_DECISION_DOSSIER.md`

## 2. Common-time candidates and Z80 edge observations

R1 requires preserving the Z80 clock-edge observations: WAIT is sampled at the falling edge in T2/Tw, while interrupt observation is associated with the rising edge specified by the Z80 timing contract. Therefore a time representation must not silently collapse both edges into one T-state boundary.

Assume only for this mathematical comparison that one common unit is one Z80 T-state and that the nominal ratios are VDP:Z80 = 3:1 and pixel:Z80 = 3:2:

| Event interval | In Z80 T-states | On a 6-tick/T-state grid |
|---|---:|---:|
| Z80 full T-state | 1 | 6 ticks |
| Z80 half-cycle observation interval | 1/2 | 3 ticks |
| VDP input-clock cycle | 1/3 | 2 ticks |
| Pixel-clock cycle | 2/3 | 4 ticks |

**INFERENCE:** Six ticks per T-state is the smallest integer grid that represents these three nominal intervals as integer tick counts, provided their initial phases align to that grid. This is a mathematical result, not evidence that the physical SMS clocks reset on that grid.

### The 15-tick hypothesis

The earlier 15-ticks-per-T-state candidate is not rejected as a common unit if rational timestamps remain supported. It does **not**, however, make the Z80 half-cycle observation an integer tick: half a T-state is 7.5 of those ticks. The candidate therefore still needs an exact fractional timestamp for the falling-edge observation, or a finer grid.

### The 30-tick hypothesis

Thirty ticks per T-state would encode the half-T-state observation as 15 ticks, the VDP cycle as 10 ticks and the pixel cycle as 20 ticks. It is a possible finer mathematical grid if a 15-oscillator-cycle relationship and its phase are established. Those physical premises are not established here; 30 is not selected.

### Current rational representation

The current `RationalInstant` model (integer whole coordinate plus reduced u64 numerator/denominator) can represent the CPU half-cycle, VDP and pixel edges exactly without choosing 6, 15 or 30 integer sub-ticks per T-state. This is presently the least-assumptive candidate while phase evidence remains UNKNOWN. It is not yet a production freeze.

## 3. Conditional u128 session-horizon proof

Current implementation facts:

- `MachineTime` stores an unsigned u128 common-time coordinate.
- `ClockRatio` stores a positive reduced u64 numerator/denominator.
- `convert_elapsed` divides elapsed time by the denominator before multiplying the quotient by the numerator, then adds the bounded remainder/phase term.
- `ClockDomain::advance_to` previews and validates the complete next state before commit; arithmetic overflow does not partially mutate the domain.
- `RationalInstant` compares fractional parts by cross multiplication in u128. Since each factor is u64, \\((2^{64}-1)^2 < 2^{128}-1\\), so the fractional comparison product fits u128.

For a domain with ratio 3/1 and initial phase zero:

\[
H_{128,3:1} = \left\lfloor\frac{2^{128}-1}{3}\right\rfloor
= 113427455640312821154458202477256070485
\]

At \\(H_{128,3:1}\\) common ticks, the domain has exactly \\(3H_{128,3:1}=u128::MAX\\) local cycles. The next common tick must return `ArithmeticOverflow` without changing state.

The PAL service-reference values recorded by R0 yield a separate candidate ratio:

\[
r_{PAL} = \frac{10{,}640{,}684}{3{,}546{,}893}
= 3.000001409684476\ldots
\]

For a positive reduced ratio \\(n/d\\), initial phase \\(p\\) with \\(0\\le p<d\\), and a u128 local-cycle counter, the largest integer common-time coordinate whose converted cycle count is still representable is:

\[
H(n,d,p) = \min\left(u128::MAX,\left\lfloor\frac{(u128::MAX+1)d-1-p}{n}\right\rfloor\right)
\]

The outer minimum also enforces the `MachineTime` coordinate limit; for ratios below 1, the time-coordinate ceiling may be reached before the local-cycle counter. The expression is evaluated without forming the overflowing product \\((u128::MAX+1)d\\): write \\(u128::MAX=qn+r\\), then compute \\(qd+\lfloor(rd+d-1-p)/n\rfloor\\) with checked/clamped intermediate arithmetic.

For the PAL service candidate with initial phase zero:

\[
H_{128,PAL,0} = 113427402341363411364250564294314787173
\]

With the maximum legal initial phase \\(p=d-1\\), the conservative phase-independent horizon is:

\[
H_{128,PAL,worst} = \left\lfloor\frac{u128::MAX\cdot d}{n}\right\rfloor
= 113427402341363411364250564294314787172
\]

The two bounds differ by one common tick. At the worst-phase bound, the domain has \\(u128::MAX-2\\) local cycles and phase remainder 2,887,011; the next common tick would require three more cycles and must fail atomically. Since cycle conversion is monotonic in the initial phase, this maximum-phase case is the conservative bound for every legal phase. The PAL candidate boundary test checks both phase zero and maximum legal phase, snapshot/restore, and atomic failure.

The zero-phase PAL bound is 53,298,949,409,790,207,638,182,941,283,312 common ticks below the 3/1 horizon; the worst-phase bound is one tick lower again (53,298,949,409,790,207,638,182,941,283,313 ticks below). This is arithmetic over candidate values, not a measured hardware phase.
The 3/1 test in `sun-chronos-time` additionally checks that the \\(u128::MAX\\)-th future 3/1 edge maps exactly to \\(H_{128,3:1}\\). This edge-index result is separate from the conversion horizon.

**Conditional candidate-set bound:** if the common coordinate is one Z80 T-state and the currently recorded nominal candidates are the complete supported set, the PAL service-reference ratio is the largest ratio and therefore gives the shortest u128 conversion horizon. This is arithmetic over candidate values, not proof that PAL boards share those exact frequencies or phases. NTSC and the MAME PAL/PAL-M comparison models use 3/1; PAL source discrepancy and PAL-M physical oscillator remain unresolved. Reset phase remains UNKNOWN.

At the nominal NTSC CPU rate 3.579545 MHz, \\(H_{128,3:1}\\) corresponds to approximately \\(1.004\\times10^{24}\\) years. At the PAL service candidate CPU rate 3.546893 MHz, the conservative \\(H_{128,PAL,worst}\\) corresponds to approximately \\(1.013\\times10^{24}\\) years. These are arithmetic scale illustrations, not physical lifetime requirements.

For comparison, a u64 common coordinate under the PAL service candidate ratio supports \\(H_{64,PAL}=6{,}148{,}911{,}801{,}894{,}680{,}140\\) T-states, approximately 54,935 years at 3.546893 MHz. Range alone still does not justify u128 over u64; performance and storage require an A/B benchmark.

## 4. Benchmark coverage and remaining gaps

The existing TIME-BENCH-001 report measures u128 exact-time operations and integer-key agenda candidates. This follow-up adds explicit 2/1 (half-edge event rate) and 3/1 (nominal VDP rate) clock-ratio scenarios, alongside the earlier fractional and boundary stress cases.

### Results on PR #1390

- Exact measured HEAD: `89534a033daefa9ae563c1771ae7dbd4b5202f12`.
- Main CI #46584353469: SUCCESS — fmt, Clippy, tests and release build Linux/Windows, PowerShell tooling, V1 isolation and docs hygiene PASS. Conditional R2/R3 jobs were SKIPPED.
- Benchmark workflow #46584353378: SUCCESS on Linux and Windows; 53 unique result rows, three process runs per OS, 101 measured samples and three warm-ups per case.
- All 53 digests were stable across the three processes. Linux/Windows digests matched in all 159 paired process comparisons. All time-operation rows reported zero allocations.
- Artifact SHA-256:
  - Linux: `29d5a3d18bf2d2a5017e18f674cb2b8b6421753bb8f1d68d17d809631a5c6748`
  - Windows: `86dea482c0e3bc2091c4e946c0f1af7decb6df191b996e1127c149e935605c41`

Median p50 ns/op for the new profile-relevant ratios:

| Operation | Ratio 2/1 Linux | Ratio 2/1 Windows | Ratio 3/1 Linux | Ratio 3/1 Windows |
|---|---:|---:|---:|---:|
| advance | 8.21 | 11.11 | 8.22 | 11.11 |
| preview | 18.21 | 17.98 | 18.21 | 17.97 |
| future edge | 11.52 | 14.61 | 13.17 | 15.98 |
| snapshot/restore | 7.46 | 11.73 | 7.47 | 11.68 |
| rational compare | 1.18 | 1.19 | 1.80 | 1.91 |

The 3/1 future-edge p50 range across the three processes was 13.17 ns on Linux and 15.98–16.03 ns on Windows. This is a measurement of the current u128 implementation, not a comparison against u64 and not a frame-time claim.

The extreme `u64_edge_ratio` future-edge case varied between separate workflow runs (Linux p50 41.68 ns in TIME-BENCH-001 and 61.16 ns here; Windows 45.90 ns and 42.32 ns). Treat it as environment-sensitive until isolated profiling; do not infer a specific division bottleneck from these figures.

### PAL service-candidate follow-up

- Exact measured HEAD: `2739ae91db04a6b76627a474d9c89c27a151bb0d`.
- Main CI #46585119943: SUCCESS — Linux/Windows Rust workspace regression, fmt/Clippy/tests/release, PowerShell tooling, V1 isolation, change classification and documentation hygiene PASS. Conditional R2/R3 jobs and workflow validation were SKIPPED, not PASS.
- Benchmark workflow #46585119912: SUCCESS on Linux and Windows; 58 unique result rows, three process runs per OS, 101 measured samples and three warm-ups per case. This produced 174 rows per OS / 348 process-result rows.
- All 58 case digests were identical across all six process runs (three Linux + three Windows); zero digest mismatches. All time-operation rows reported zero allocations.
- Toolchain: Rust/Cargo 1.99.1. Runner CPU differed: Linux Intel Xeon Platinum 8370C @ 2.80 GHz; Windows AMD EPYC 9V74 80-Core. Absolute Linux/Windows timings are not an OS-only comparison.
- Artifact SHA-256:
  - Linux: `e9bec935a076febeb85788555660783e01b340f3bb8864a046b3c9b260f181dd`
  - Windows: `f06c234524361fbaeabcf602c9c1efa8cb77a2edba29a2ddaa946a50f1adc937`

Median run-level percentiles for the PAL service candidate ratio `10,640,684 / 3,546,893` (ns/op):

| Operation | Linux p50 | Linux p95 | Linux p99 | Windows p50 | Windows p95 | Windows p99 |
|---|---:|---:|---:|---:|---:|---:|
| advance | 11.28 | 11.82 | 12.26 | 11.11 | 12.25 | 20.39 |
| preview | 15.61 | 16.89 | 17.38 | 17.73 | 19.35 | 21.15 |
| future_edge | 74.34 | 75.19 | 75.72 | 51.78 | 54.99 | 56.85 |
| snapshot_restore | 11.34 | 12.36 | 12.79 | 11.72 | 13.83 | 13.96 |
| rational_compare | 2.64 | 2.73 | 3.72 | 1.91 | 1.91 | 2.70 |

Within the same run and runner, `future_edge` p50 for the PAL service candidate was about 3.83× the integer 3/1 candidate on Linux (74.34 vs 19.42 ns/op) and 3.21× on Windows (51.78 vs 16.10 ns/op). This is a repeatable **OBSERVATION** for the current u128 implementation and candidate ratio. It does not establish the cause, nor justify optimizing before isolated profiling and a u64/u128 A/B comparison. The Windows `advance` p50 range was 11.10–19.82 ns across processes, so its median hides one outlier.


Historical status before the local follow-up (01/12/2026): the first two items below were measured later; their results are recorded in the width A/B section and the companion rational-agenda report.

**Still open after the recorded measurements:**

- Production queue capacity, allocation failure/OOM, reservation and heap compaction policy;
- Measured SMS reset phase and profile-specific PAL/PAL-M clock ratios;
- A complete production snapshot/restore and machine-level agenda workload.

No agenda or time representation is selected by this document. No production runtime code is changed by the benchmark scenarios.

### u64/u128 width A/B follow-up

- Exact measured HEAD: `c120eba66130632da72989beb074863ab7dd8a33`.
- Main CI #46586186105: SUCCESS. Linux/Windows Rust workspace regression, fmt/Clippy/tests/release, PowerShell tooling, V1 isolation, change classification and documentation hygiene PASS. Conditional R2/R3 and workflow validation were SKIPPED, not PASS.
- Benchmark workflow #46586186103: SUCCESS on Linux and Windows. The width harness added 50 rows (five operations × five ratios × two widths) to the 58 existing time/agenda cases: 108 unique result rows, three processes per OS, 101 samples and three warm-ups per case; 324 rows per OS / 648 process-result rows total.
- All 108 case digests were stable across all six process runs (three Linux + three Windows); zero digest mismatches. Each u64 and u128 width candidate digest also matched the production `ClockDomain` result for the same operation/ratio. All width rows reported zero allocations.
- Environment: Rust/Cargo 1.99.1; both runners reported AMD EPYC 7763 64-Core Processor. Same CPU model reduces one confounder, but Linux/Windows toolchain targets and host scheduling still differ.
- Artifact SHA-256: Linux `95e4402024f66dc42a1d8478f28436aeafa1f31ec42aa629a71508b2bf3916db`; Windows `a06caa51132d8e5138b1c699759bc7ed9f7e6f4b2f9deccf50c11ed4f446199e`.
- Candidate layouts: `WidthSnapshot<u64>` 40 bytes vs `WidthSnapshot<u128>` 64 bytes; `WidthRationalInstant<u64>` 24 bytes vs `WidthRationalInstant<u128>` 32 bytes. These are minimal benchmark candidate structs, not the complete production snapshot layout.
- The width benchmark uses native checked u64 or u128 arithmetic for quotient/remainder conversion and edge construction. Rational fractional cross-products remain u128 in both candidates. The harness asserts semantic digests against production `ClockDomain` and between widths.

Median p50 ns/op aggregated across the five tested ratios (median of the three process-level p50 values for each ratio, then median across ratios):

| Operation | Linux u64 | Linux u128 | Windows u64 | Windows u128 |
|---|---:|---:|---:|---:|
| advance | 3.39 | 5.36 | 3.39 | 8.03 |
| preview | 4.28 | 4.65 | 4.25 | 6.24 |
| future edge | 9.25 | 9.61 | 9.38 | 10.28 |
| minimal snapshot copy/restore | 0.62 | 0.62 | 0.62 | 0.62 |
| rational compare | 1.86 | 2.47 | 1.85 | 2.48 |

Within this minimal harness, u64 p50 was lower for advance (36.8% Linux / 57.8% Windows), preview (8.0% / 31.9%), future-edge construction (3.7% / 8.8%) and rational comparison (24.7% / 25.4%). Snapshot copy/restore was indistinguishable at p50. These are **OBSERVATIONS**, not a width-selection decision.

The width candidate's `snapshot_restore` case measures only copying/restoring its minimal state struct; it does not execute the validation performed by production `ClockDomain::restore`. Do not interpret the 0.62 ns result as production restore latency. The benchmark also does not measure a complete machine snapshot or scheduler workload.

**Decision:** no u64/u128 or agenda choice is made. The u64 candidate is smaller and faster in these narrow kernels, while the exact supported session horizon, full production snapshot contract, production agenda implementation, capacity/OOM behavior and profile-specific phase constraints remain open. The u64 PAL candidate horizon is approximately 54,935 years at the nominal CPU value, but the project has not approved a numeric minimum session requirement.

## 5. Next discriminating work

1. **Concluído:** u64/u128 A/B local com workloads 1/1, 2/1, 3/1, 3/2 e limites adicionais; resultados na seção 6.
2. **Concluído:** comparação de agendas com chaves RationalInstant; resultados no relatório companheiro, seção 8.
3. Resolver razões de clock e reset phase por esquemas/medições primárias; manter discrepâncias PAL/PAL-M como UNKNOWN explícito.
4. Definir horizonte máximo de sessão e contrato de falha como dados de perfil; revisar evidência adversarialmente antes de qualquer freeze de representação.


**Governance note (2026-12-03):** this is a dated evidence record. R3 remains CLOSED — NO CANDIDATE SELECTED and R5 is approved; none of the measurements below selects a production time width, profile clock, phase, or agenda. Use current `PROJECT_INSTRUCTIONS.md`, ADRs and closeouts as gate authority.

## 6. A/B local u64/u128 em Windows x64 (2026-12-01)

**SHA testado:** `d8c04c72c7852821600f4d7d3e63f203dfc4c25f`.
**Ambiente:** Windows 11 Pro build 26300, AMD Ryzen 5 5600 (6C/12T), 32 GiB RAM, rustc/cargo 1.99.1, PowerShell 7.6.10.
**Artefato:** `sun-v2-temporal-bench-20261201-072850.zip`; SHA-256 `e9fa11bba18791b7d01a82c163e2f0b483a698390a18e4a9a934fb49081e4edb`.
**Método:** três processos independentes, três warmups e 101 amostras por caso; cinco razões, cinco operações e duas larguras.

| Operação | u64 p50 | u64 p95 | u64 p99 | u128 p50 | u128 p95 | u128 p99 |
|---|---:|---:|---:|---:|---:|---:|
| advance | 2,54 | 2,73 | 3,04 | 5,89 | 6,73 | 7,16 |
| preview | 3,23 | 3,51 | 3,79 | 5,02 | 6,56 | 8,25 |
| future edge | 6,96 | 7,55 | 7,66 | 7,57 | 8,81 | 10,05 |
| snapshot mínimo | 0,46 | 0,48 | 0,48 | 0,46 | 0,47 | 0,48 |
| rational compare | 1,35 | 1,41 | 1,67 | 1,80 | 2,03 | 2,33 |

Os candidatos tiveram digests equivalentes em 25/25 pares (razão × operação), sem divergência entre os três processos. Todas as linhas reportaram zero alocações. Layouts mínimos: `WidthSnapshot<u64>` 40 B versus 64 B; `WidthRationalInstant<u64>` 24 B versus 32 B.

**OBSERVATION:** u64 foi mais rápido nesses kernels mínimos, com diferenças maiores em advance/preview e menores em future-edge. O snapshot medido é cópia/restauração de struct mínimo e não executa a validação de `ClockDomain::restore`. O resultado não determina a largura de produção.

### Estado após a medição local

A evidência A/B local complementa os resultados de runner hospedado. Ainda faltam: requisito explícito de horizonte operacional, snapshot/replay composto, workloads reais de agenda da máquina SMS, orçamento de memória e evidência física de razão/fase por perfil. O PAL service candidate e sua fase máxima continuam candidatos aritméticos; PAL-M e reset phase permanecem UNKNOWN. **Nenhuma largura, razão, grade, fase ou agenda foi selecionada.**

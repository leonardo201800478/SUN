# TIME-REP-002 — Bound proof and edge-grid analysis

**Date:** 2026-12-01
**Status:** IN PROGRESS — conditional arithmetic bound is tested on Linux/Windows and 2/1 + 3/1 benchmark coverage passed; profile/phase evidence, u64-vs-u128 and rational-agenda comparison remain open.
**Scope:** SUN V2 temporal representation only. No production representation or profile clock is frozen by this note.

## 1. Evidence classification

| Statement | Classification | Basis / limitation |
|---|---|---|
| The NTSC service-manual test values list VDP clock 10.738635 MHz ±100 Hz and CPU clock 3.579545 MHz ±30 Hz. | FACT (documented nominal/test values) | Sega SMS Service Manual, clock test points recorded in R0 closeout. Tolerances do not establish exact phase. |
| The ratio of those nominal values is 3:1. | FACT (arithmetic over nominal values) | (10.738635 = 3 \times 3.579545). This alone does not prove reset phase or a shared oscillator. |
| Pixel clock is VDP clock / 2; nominal pixel:CPU ratio is 3:2. | FACT as documented relationship; profile application remains conditional | R0 clock-domain evidence. |
| PSG input clock follows the Z80 clock; Japanese SMS YM2413 input is documented at the Z80 nominal clock. | FACT within the cited profile/source scope | Does not establish YM2413 presence in every SMS profile. |
| PAL CPU frequency candidates 3.546893 MHz and 3.546895 MHz. | OBSERVATION / SOURCE DISCREPANCY | Preserve both candidates; do not silently select one. PAL VDP ratio and phase still require profile-level evidence. |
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
H_{128} = \left\lfloor\frac{2^{128}-1}{3}\right\rfloor
= 113427455640312821154458202477256070485
\]

At \\(H_{128}\\) common ticks, the domain has exactly \\(3H_{128}=u128::MAX\\) local cycles. The next common tick would require adding three more local cycles and must return `ArithmeticOverflow`. The state must remain unchanged.

The new boundary test in `sun-chronos-time` checks all of the following:

1. Advancing a 3/1 domain to \\(H_{128}\\) succeeds and returns exactly `u128::MAX` cycles.
2. Snapshot/restore preserves that exact terminal state.
3. Advancing one more common tick returns `ArithmeticOverflow` and leaves the snapshot unchanged.
4. The \\(u128::MAX\\)-th future 3/1 edge maps exactly to \\(H_{128}\\), with zero fractional remainder.

**Conditional profile bound:** if the selected SMS common coordinate is one Z80 T-state and no supported domain has a numerator greater than 3, \\(H_{128}\\) is a conservative common-time horizon. The 3/1 VDP candidate is the limiting domain; 3/2 and 1/1 have no smaller conversion horizon. This does not prove that the profile ratio is exactly 3/1 or that PAL/PAL-M use the same profile.

At the nominal NTSC CPU rate 3.579545 MHz, \\(H_{128}\\) corresponds to approximately \(1.004 \times 10^{24}\) years. At the PAL candidates 3.546893/3.546895 MHz, it is approximately \(1.013 \times 10^{24}\) years. These are arithmetic scale illustrations, not physical lifetime requirements.

For comparison, a u64 common coordinate under the same 3/1 bound would support \\(\lfloor(u64::MAX)/3\rfloor\\) T-states, approximately 54.4 thousand years at the nominal NTSC rate. That is already far beyond any plausible emulator session, so range alone does not justify u128 over u64. The u64-vs-u128 performance and storage trade-off still needs an A/B benchmark.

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

Still not measured:

- u64 versus u128 counter, phase, and rational-instant representations;
- `RationalInstant` as an actual deadline key inside each agenda candidate;
- bounded queue capacity, allocation failure/OOM, reservation and heap compaction policy;
- measured SMS reset phase and profile-specific PAL/PAL-M clock ratios.

No agenda or time representation is selected by this document. No production runtime code is changed by the benchmark scenarios.

## 5. Next discriminating work

1. Benchmark u64 and u128 time representations with identical 1/1, 2/1, 3/1 and 3/2 workloads, including `size_of`, allocations, p50/p95/p99 and checked-overflow boundaries.
2. Add a rational-deadline agenda comparison so rational timestamp storage/comparison is measured in the same workload as integer deadlines.
3. Resolve profile clock ratios and reset phase from primary schematics or measurements; retain PAL and PAL-M discrepancies as explicit UNKNOWNs until then.
4. Define the maximum supported session horizon and the failure contract as profile data, then review the evidence adversarially before any representation freeze.

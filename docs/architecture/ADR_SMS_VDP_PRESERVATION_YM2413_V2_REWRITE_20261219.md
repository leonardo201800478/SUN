> **Atualização de pré-condições — 30/12/2026 (sem alterar a decisão):** desde a baseline desta ADR, a PR #2223 integrou a fatia executável F1 Z80/CHRONOS/SMS; PR #2243 integrou perfis SMS1/SMS2, caminhos VDP estendidos e mappers admitidos; PR #2244 integrou a sessão de áudio PSG-only, DSP/resampling e saída WASAPI. Portanto, a ausência total de runtime/PSG capture descrita no contexto original deixou de ser o bloqueio para pesquisa e implementação isolada do core YM2413 V2: o core independente pode ser desenvolvido e refinado sem inventar timing. A integração de FM no runtime continua condicionada a contrato explícito de clock/timestamp do YM2413 por perfil, decode/admission das portas FM, causalidade CHRONOS, composição PSG/FM, snapshot/replay e validação de áudio/performance. O perfil SMS1 atual modela PSG advancement sob CHRONOS como software-compatibility contract; isso não prova relação física de clock/phase para YM2413. A PR #2134 permanece Draft e não integrada. O VDP atual possui renderização scanline e caminhos SMS2 224/240, mas não deve ser descrito como raster híbrido completo nem como timing físico validado.

---

# ADR — SMS VDP preservation and independent YM2413 V2 implementation

- **Status:** OWNER-DIRECTED DECISION — recorded for repository review; this ADR does not claim implementation or measured performance.
- **Date:** 2026-12-19.
- **Decision scope:** SUN V2 SMS video and optional integrated FM audio paths.
- **Decision owner:** SUN V2 project owner.
- **Baseline:** `main` at `3630acb422c58a4082903203c6766f5dfea65005`.

## Context

The V1 implementation is a behavioral and diagnostic reference, not a source tree to copy wholesale into V2. V2 must preserve determinism, causal ordering, explicit UNKNOWNs and the single temporal authority.

The owner reports that the V1 YM2413/FM path consumed approximately half of emulator performance in observed use. This is an **OBSERVATION reported by the owner**, not a profiler result reproduced in this ADR. No benchmark artifact, profiler capture, controlled workload, or before/after measurement is asserted here. The report is sufficient to record the owner's explicit direction to build the V2 FM implementation independently with performance as a primary design constraint; it is not sufficient to claim a measured 50% cost or a quantified speedup.

No equivalent evidence has been presented that the V1 SMS VDP is a performance bottleneck. The V1 scanline-oriented renderer has known accuracy limitations for intra-line changes, but an accuracy limitation is not proof of a performance problem. The V2 `sms-vdp` crate currently provides device state and port/register behavior; it is not yet a complete rasterizer or gameplay-ready video pipeline. Do not describe the V2 VDP as a completed hybrid renderer.

## Decision

### 1. SMS VDP: preserve, validate, and evolve incrementally

1. Do **not** rewrite the VDP by default.
2. Preserve validated V1 behavior as reference evidence and retain the existing V2 VDP device-state implementation.
3. Add or refactor rendering functionality only when a reproducible accuracy defect, a required game-visible behavior, or measured performance evidence justifies the change.
4. Where rendering work is authorized, evaluate a hybrid strategy: line/segment bulk processing where no intra-line dependency exists, and dot/pixel-granular handling only where observable intra-line causality requires it. This is a design direction, not an assertion that the current V2 VDP already implements it.
5. Do not infer physical write commit points, line phases, clock ratios, reset semantics, or microtiming from source code or scanline abstractions. Preserve UNKNOWNs until supported by accepted evidence.
6. Keep CHRONOS as the sole machine-time authority. The GUI must not emulate, schedule hardware cycles, or advance VDP time.

### 2. YM2413/FM: independent V2 implementation, performance-led

1. Implement a **new, independent V2 YM2413 core**. Do not wholesale-port or copy the V1 implementation. V1 may be used as a behavioral reference, test oracle candidate, and source of observations; every reused algorithmic idea must be independently reviewed and validated.
2. Preserve the serial operator dependency and temporal causality of the YM2413 pipeline. Do not reorder dependent operators, feedback, envelope, phase, LFO, rhythm, or output stages merely to increase throughput.
3. Design for compact state, preallocated/fixed-capacity buffers, no hot-path allocation, minimal redundant per-slot work, and static dispatch where appropriate. Any SIMD or parallelism must be limited to mathematically independent work, justified by profiling, and proven equivalent; it must not violate serial dependencies or determinism.
4. Model register writes and synthesis progression with timestamped causal ordering under the machine's temporal authority. Do not substitute arbitrary sample-rate stepping for chip clocks or invent a clock ratio/phase.
5. Treat instrument/preset identity, rhythm behavior, envelope/phase modulation, output/DAC characteristics, and hardware revision details as CONFIRMED, PROBABLE, or UNKNOWN only when supported by evidence. Do not promote V1 behavior to physical truth.
6. The V1 reported cost is a motivation for the independent design, not a V2 performance baseline. Before claiming improvement, establish a reproducible release benchmark and profiler baseline for the relevant V1/V2 workloads, with exact source/build/configuration provenance.

## Sequencing and prerequisites

- Continue the currently authorized SMS vertical-slice work first. The independent FM core is not a reason to bypass unfinished SMS machine composition, PSG integration, or the audio path's timing contract.
- Before implementing the V2 YM2413 synthesis core, establish a deterministic audio/PSG integration baseline and define the machine clock relationship only from accepted profile evidence. If those prerequisites remain unresolved, FM integration remains blocked; isolated algorithm research may not invent machine timing.
- VDP rendering work and YM2413 work remain separate changes with separate tests, benchmarks, and evidence.
- One production PR at a time. Each PR must branch from the verified current `main`, carry exact-HEAD review and applicable CI PASS, and be followed by post-merge CI SUCCESS on the exact merge SHA. `SKIPPED` is not `PASS`.

## Acceptance evidence

### VDP change (only when justified)

- Reproducible failing diagnostic or game-visible accuracy case, or a release profiler/benchmark proving the relevant VDP path is a material bottleneck.
- Exact profile/revision and test input provenance; no ROM/BIOS committed.
- Differential tests for unaffected behavior and the corrected behavior.
- Release benchmark and profiler before/after for performance changes.
- Explicit treatment of unresolved intra-line write semantics and timing UNKNOWNs.

### YM2413 V2 implementation

- A reproducible release benchmark corpus with fixed register-write traces, clock/sample configuration and exact build provenance.
- Profile captures identifying synthesis hot paths; report cycles/time per generated sample or equivalent stable work unit, throughput, and allocation behavior.
- Differential validation against an independently pinned reference (including Nuked-OPLL where applicable) and targeted unit tests for register semantics, PG/EG, LFO, feedback/operator ordering, rhythm, snapshots and output.
- Deterministic replay/snapshot tests and proof that optimizations preserve serial dependencies and timestamped writes.
- Before/after measurements with confidence/repeatability information and an explicit performance budget. No numerical target is invented by this ADR; define it from a measured baseline before implementation acceptance.
- Separate software-visible correctness claims from analog/DAC or physical-chip claims.

## Consequences

- VDP engineering effort is directed toward demonstrated correctness and performance needs, not a speculative rewrite.
- YM2413 V2 is a clean independent implementation and may have different internal structure from V1, while maintaining externally validated behavior.
- The owner-reported V1 FM cost remains OBSERVATION until independently profiled.
- No gate, runtime capability, I/O authorization, device clock, hardware profile, or gameplay compatibility status is changed by this ADR.
- No ROM or BIOS is stored in the repository.

## Evidence classification

| Statement | Classification | Treatment |
|---|---|---|
| Owner reports V1 YM2413 consumed approximately half of emulator performance in observed use. | OBSERVATION | Motivation only; not a reproducible profiler measurement. |
| V1 VDP is a proven performance bottleneck. | UNKNOWN / NOT ESTABLISHED | No such conclusion is made. |
| V1 scanline rendering can miss intra-line changes when state is sampled only at scanline completion. | OBSERVATION | Accuracy concern; not evidence of a throughput bottleneck. |
| V2 currently has a complete hybrid dot/scanline renderer. | FALSE | Current V2 VDP is not a complete rasterizer. |
| Independent YM2413 V2 implementation is the owner's chosen direction. | FACT (project decision) | Authorized by this owner-directed ADR; implementation still requires the acceptance evidence above. |
| Physical YM2413 timing, analog output and revision-specific behavior are fully characterized. | UNKNOWN | Must remain unresolved absent accepted evidence. |

## References

- `docs/architecture/sun-v2-architecture-charter.md` — preservation, performance and evidence policy.
- `SUN-V2/WORK_STATE.md` — current subsystem and gate state.
- `SUN-V2/PROJECT_INSTRUCTIONS.md` — serial production workflow, evidence discipline and SMS-first scope.
- `SUN-V2/crates/sms-vdp` — current V2 VDP device-state implementation (not a complete renderer).
- V1 YM2413 implementation and audit materials — behavioral/reference evidence only; not a source to port wholesale.

---

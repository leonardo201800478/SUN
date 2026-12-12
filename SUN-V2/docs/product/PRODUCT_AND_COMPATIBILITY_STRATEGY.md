# SUN V2 — product, performance and compatibility strategy

**Status:** owner-authorized project strategy, documented 12/12/2026  
**Scope:** SUN V2 product direction, prioritization, compatibility and engineering trade-offs  
**Precedence:** complements `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md` and the risk-proportional governance policy. It does not modify R0–R5 contracts, closeouts or approvals.

## 1. Product objective

SUN is a Sega multi-system emulator whose primary product outcome is **reliable, enjoyable gameplay across a growing body of software**, including original commercial releases and the contemporary community ecosystem.

The engineering objective is not maximum theoretical hardware detail in isolation. It is to reproduce the hardware behavior that software can observe, at the fidelity needed for correct gameplay, audiovisual output, deterministic execution and compatibility, while meeting practical performance and usability targets.

The product must balance four coupled outcomes:

1. **Compatibility:** games boot, progress, behave correctly and remain playable, including relevant homebrew, ports, conversions, translations and hacks.
2. **Functional fidelity:** CPU, memory, mapper, VDP, audio, input and interrupt behavior match the observable requirements of the target hardware/profile.
3. **Performance and responsiveness:** stable frame delivery, bounded latency, continuous audio and efficient resource use on the supported desktop target.
4. **Determinism and diagnosability:** a fixed ROM, profile, initial state and input sequence reproduce the same digital state and outputs, with enough evidence to identify regressions.

These outcomes are jointly optimized. No single metric is a substitute for the others.

## 2. Engineering trade-off policy

### 2.1 Fidelity is gameplay-led, not detail-led

- Implement a behavior when it is required by a supported game, a discriminating test, a documented software-visible contract or a necessary compatibility path.
- Add finer temporal or electrical detail only when it changes an observable result, resolves a material uncertainty, or protects a supported behavior.
- Do not build a dot/fetch/micro-operation model merely because a reference emulator has one.
- Do not omit a known observable behavior solely because a coarser implementation is easier.
- When a detail is not needed by the current target set, classify it as isolated, deferred or UNKNOWN with a reopening trigger.

This is not permission to approximate critical behavior arbitrarily. The evidence and invariants in the temporal, CPU and device contracts remain binding.

### 2.2 Performance is a product requirement

- The desktop target remains stable 60 FPS presentation (16.67 ms per presented frame) on the declared target environment.
- A 60 FPS claim requires integrated frame-pacing evidence; headless throughput alone is insufficient.
- Measure core throughput, frame pacing, input-to-photon latency, audio continuity/underruns and memory behavior separately.
- Optimize only against a measured bottleneck or a concrete budget.
- A faster implementation that changes deterministic observable behavior is not an accepted optimization.
- A more detailed implementation that causes avoidable frame-time or audio regressions must be reconsidered, optimized or scoped to profiles/software that need it.
- Host clocks, VSync, WGPU, CPAL and the operating system never become the authority for virtual hardware time.

### 2.3 Non-negotiable correctness constraints

The product balance does not weaken these invariants:

- deterministic execution for identical ROM/profile/state/input;
- one virtual-time and causal authority in the backend;
- exact time-domain conversion with residual phase preserved;
- correct observable CPU, bus, VDP, PSG/FM and interrupt semantics;
- exactly-once application of effects where the hardware contract requires it;
- explicit distinction between Z80 automatic TW, external WAIT and fixture WAIT;
- no physical precedence inferred from insertion order;
- snapshots/replay consistent with pending obligations and transactions;
- no frontend/host control of emulated hardware time;
- no regression of accepted behavior without evidence and disposition.

### 2.4 Evidence discipline

Every nontrivial technical claim must be classified as:

- **FACT:** supported by a primary source, a verified source-code property, or a contract/test within its stated scope;
- **OBSERVATION:** reproducible behavior from a game, ROM test, hardware capture or emulator implementation;
- **HYPOTHESIS / INFERENCE:** a reasoned explanation not yet established;
- **UNKNOWN:** insufficient evidence or unresolved contradiction.

A source-code fact about an emulator is not automatically a hardware fact. Agreement between emulators is evidence of implementation compatibility, not physical proof. See [reference emulator research policy](../research/REFERENCE_EMULATOR_RESEARCH_POLICY.md).

## 3. Product scope and order

The development order remains strict:

1. **Sega Master System:** first complete and validated product slice; explicit board/ASIC and regional profiles.
2. **SG-1000:** second generalization pilot only after SMS stabilization.
3. **Game Gear:** later profile, with its own hardware distinctions and acceptance cases.
4. **Mega Drive / Genesis:** later phase with a dedicated 68000/VDP/PSG/YM2612 compatibility plan.
5. **Sega CD:** later phase; CD transport, sub-CPU, CDC/CDD, PCM and media-state correctness require their own contracts.
6. **32X:** later phase; SH-2, VDP composition, PWM and cartridge/CD interactions require dedicated evidence and validation.

The broader long-term goal must influence research and compatibility planning now, but it does not authorize implementation out of sequence or change the R0–R5 gates.

## 4. Compatibility is broader than the original commercial catalog

The target ecosystem includes:

- original commercial releases and regional revisions;
- unlicensed releases and known alternative dumps;
- homebrew and technical demonstrations;
- ports from other platforms;
- conversions between Sega systems;
- fan translations and localization patches;
- gameplay, graphics or audio hacks;
- modern releases that exploit mapper, VDP, audio or timing edge cases.

These categories are not automatically equal in priority. Selection must be justified by relevance, expected users, hardware coverage, reproducibility and the value of the behavior being tested.

A ROM hack is a distinct test artifact when its bytes or behavior differ. Record its exact SHA-256, patch provenance where known, base ROM identity, region/profile and scenario. Do not treat a title name alone as a unique test identity.

## 5. Compatibility-driven prioritization

Prioritize candidate software using these dimensions:

| Dimension | Question |
|---|---|
| Gameplay impact | Does failure prevent boot, progression, controls, game logic or completion? |
| Hardware coverage | Does it exercise an otherwise uncovered CPU, mapper, port, VDP, audio or interrupt behavior? |
| Discriminating value | Does it distinguish competing implementation hypotheses or detect a known regression? |
| Ecosystem relevance | Is it a representative commercial title, widely used homebrew, port, conversion or notable hack? |
| Reproducibility | Can the ROM, profile, input trace and expected observation be identified and rerun? |
| Cost and risk | What is the implementation/validation cost and what other behavior could regress? |

P0/P1/P2 are impact labels, not a demand to implement every edge case. The compatibility matrix records the decision and evidence.

## 6. Definition of a compatibility result

A compatibility claim must state its scope. Examples:

- boots to title;
- reaches gameplay;
- controls and game logic operate;
- specified level/scene completed;
- full playthrough completed;
- audio/video regression scenario passed;
- behavior verified only against emulator comparators;
- profile or feature not supported.

Do not use “100% compatible” without a bounded corpus, exact revisions, test method and result definitions. “Starts”, “in-game”, “completable” and “full playthrough” are different outcomes.

## 7. Performance and compatibility acceptance

A new feature or fidelity refinement should have:

1. a named game, test, observable behavior or architectural property it enables/protects;
2. an evidence class and source/revision;
3. a bounded implementation scope and explicit UNKNOWNs;
4. a discriminating test or reproducible game scenario;
5. a performance impact assessment proportionate to its risk;
6. regression coverage for existing accepted behavior.

If a feature has no demonstrated compatibility or correctness value and consumes material performance/complexity budget, defer it. If a coarse model causes a demonstrated gameplay failure, refine only the necessary boundary and profile.

## 8. Relationship to gates and governance

This strategy does not reorder, merge, skip or approve R0–R5. The risk-proportional governance policy remains authoritative for test depth and evidence sufficiency. R4/R5 state is governed only by their current plans and closeouts.

No production CHRONOS/V2 implementation is authorized before current R5 approval. Product strategy does not create an exception.

## 9. Operational documents

- [Reference emulator research policy and coverage matrix](../research/REFERENCE_EMULATOR_RESEARCH_POLICY.md)
- [Genesis Plus GX technical audit](../research/GENESIS_PLUS_GX_TECHNICAL_AUDIT.md)
- [Game compatibility matrix and test record schema](../testing/GAME_COMPATIBILITY_MATRIX.md)
- [Risk-proportional governance](../governance/RISK_PROPORTIONAL_GOVERNANCE.md)
- [Validation and external review policy](../validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md)
- [SMS game compatibility regressions](../testing/SMS_GAME_COMPATIBILITY_REGRESSIONS.md)

# SMS Differential Validation Protocol

**Status:** normative execution protocol for G4 preparation; it does not approve G4 or any production hardware operation.
**Scope:** SUN V2, first vertical slice Sega Master System (SMS). SG-1000 remains deferred until SMS is stable.

## 1. Purpose and evidence boundary

The roadmap already requires an independent reference model, cross-tests in each vertical slice, selective emulator oracles (F4), and differential hardening (F6). The missing deliverable was an executable method connecting those intentions to the SMS runtime, fixtures, comparators, acceptance criteria, and CI evidence.

This protocol closes that planning gap. It does not change hardware authorization, timing contracts, gates, or production behavior.

Evidence labels are mandatory:

- **FACT** — supported by an accepted primary source or a formally accepted project contract, within its stated profile and scope.
- **OBSERVATION** — result observed in a named software implementation, test ROM, trace, or reproducible SUN run. It is not automatically a hardware fact.
- **HYPOTHESIS** — explanation or prediction awaiting a discriminating test or stronger source.
- **UNKNOWN** — unavailable, conflicting, unaccepted, or not observable evidence. Preserve it; do not fill it by consensus.

Agreement among emulators is not proof of physical hardware behavior. No physical SMS capture is available as a project prerequisite. Never infer electrical edges, phases, reset values, clock ratios, or microtiming from emulator internals.

## 2. Validation levels

Keep these levels distinct in reports and PR descriptions.

| Level | What is tested | What a PASS establishes | What it does not establish |
|---|---|---|---|
| L0 — unit | Pure functions, registers, arithmetic, state transitions | Local contract for the tested cases | Subsystem integration |
| L1 — subsystem | Z80, CHRONOS, bus/memory, VDP, PSG independently | The named subsystem contract and negative cases | Full SMS behavior |
| L2 — differential subsystem | Same stimuli and comparable observations in SUN and one or more pinned references | Agreement/disagreement for the named observables | Physical truth or gameplay compatibility |
| L3 — vertical integration | CPU + CHRONOS + bus + memory + VDP + PSG + input in one executable SMS machine | Deterministic integrated execution for the tested synthetic workload | General game compatibility |
| L4 — software compatibility | Diagnostic ROMs and then selected games on the integrated SUN runtime | Compatibility for the named software/profile/checkpoints | Universal compatibility or physical accuracy |

L2 reference-only work is useful preparation, but cannot be reported as SUN validation. G4 compatibility acceptance requires L3 and actual SUN-vs-reference runs. G1/gameplay remains deferred until an executable runtime exists.

## 3. Subsystem coverage matrix

Every PR that changes a subsystem must identify the rows it affects, add or reference discriminating fixtures, and state untested rows explicitly.

| Subsystem | Required observables | Directed cases / negative cases | Reference strategy |
|---|---|---|---|
| Z80 | Opcode result, all affected flags, PC/SP/register state, M-cycles/T-states, WAIT continuation, interrupt boundary where implemented, snapshot continuation | Taken/not-taken branches, wraparound, carry/borrow/half-carry/overflow, unsupported opcode, WAIT at each supported suspension point, restore at each legal boundary | ZiLOG manual and independent CPU test suites as primary contracts; Mesen2/ares traces only where their observable boundary is comparable |
| CHRONOS | Rational time, ordering, grant identity, owner/generation, closed watermark, cancellation/completion, deterministic replay | Equal/retrograde deadlines, simultaneous events, stale owner/generation, cancellation races, chunk-invariance, unresolved participant | Independent R2 oracle and R3 crosswalk for the exact temporal contract; do not treat R3 W05 as SMS emulator validation |
| Bus and memory | Address, direction, data, transaction identity, grant/WAIT, committed effects, partial effects, block reason | Boundary addresses, ROM/RAM windows, read-only targets, unresolved I/O, partial multi-write, duplicate/stale transaction, no mutation on preflight block | Contract tests and synthetic traces; reference emulators only for software-visible outcomes they expose |
| VDP | Control/data port sequence, command latch, address, read buffer, VRAM/CRAM mutation, status side effects, counters/IRQ only when contractually observable, framebuffer | W03/W04/W05, one-byte control operations, read-ahead, status read between writes, wrap, repeated status, sprite/scroll/IRQ tests when fixtures exist | Pinned Mesen2 and ares, plus Gearsystem 3.9.28 as the third implementation; MAME is outside the current harness after its bounded SMS-only build attempt exceeded the limit |
| PSG | Register/latch sequence, tone/noise state, divider state, sample stream and chunk-invariance | Latch/data sequence, channel changes, volume-only writes, noise mode/period boundaries, split-vs-contiguous advancement | Accepted software-visible N02 fixtures, pinned emulator outputs and algorithmic vectors; no inference of physical write edge, analog response, or unknown phase |
| SMS machine | Ordered CPU/bus/device events, frame count, framebuffer, audio samples, input response, deterministic restart | Cold start, repeated execution, frame boundaries, blocked operation, reset/restart, save/restore only when composed contract exists | SUN runtime compared to pinned Mesen2/ares/Gearsystem runs on the same diagnostic program and explicit profile |

A row marked UNKNOWN or blocked stays out of production admission. Differential work must not weaken the nine-field hardware identity requirement or BlockUnresolved.

## 4. Reference emulator policy

### 4.1 Selection is scenario-specific, not a universal accuracy ranking

Do not claim one emulator is globally “most accurate.” Choose the reference that exposes the behavior under test and has a reproducible, inspectable implementation. For SMS VDP readback, start with:

1. **ares v148** — primary reference already used by the existing readback harness.
2. **Mesen2 2.1.1** — independent reference and internal-state instrumentation.
3. **Gearsystem 3.9.28** — third implementation, pinned to source commit `7191b4357f31cc113c3a898c6880e65e04ce9cd8`; use the official Ubuntu 26.04 x64 prebuilt release and its headless MCP interface. The upstream documents ZEXALL and SMS VDP Test coverage, plus VDP/I/O trace, RAM inspection and hardware-status tools.

The order above is an execution preference for this harness, not a universal hardware-accuracy ranking. The existing comparison report demonstrates why: ares and the prior Sega Emulator disagree on VDP data, sprite, HCounter and scroll-latch tests; neither implementation wins every category. Keep per-test results and disagreements, not a majority vote.

### 4.2 Bounded build policy

- Reuse pinned binaries/build caches when their source commit, instrumentation hash, toolchain identity, configuration and binary digest are verified.
- A cache is an optimization, never a PASS or a substitute for fixture execution.
- Prefer official prebuilt releases when they are pinned, hash-identified and expose the required deterministic/headless observables; do not compile a reference emulator merely to obtain a binary if a suitable official build exists.
- MAME SMS-only was attempted for this harness; the build ran for approximately 24 minutes and then failed because the generic OSD SDL font module could not find SDL2/SDL_ttf.h. It also compiled unrelated device/CPU sources despite the SMS-only system target. MAME was removed from the critical path; no MAME build/runtime PASS is claimed. Do not resume MAME build troubleshooting for these fixtures unless a future mismatch requires it and the bounded build can be completed promptly.
- Gearsystem 3.9.28 is downloaded from its official Ubuntu 26.04 x64 release URL, not compiled. The release tag points to signed commit 7191b4357f31cc113c3a898c6880e65e04ce9cd8. The Ubuntu 26.04 x64 asset archive SHA-256 is pinned as ac25efa19ee70f2420cbcb5e8ec42a64509519a0ea2239cdba68c3b374341471; the runner verifies the archive, executable version, executable SHA-256 and dynamic library resolution.
- If the Gearsystem binary or MCP runner is unavailable, continue with ares + Mesen2 and explicitly mark the third reference unavailable. Two independent references are sufficient to proceed with diagnostic analysis; they do not create a hardware truth oracle.

### 4.3 Pinning

For each run, record emulator name/version, immutable source commit, build configuration, compiler/toolchain identity, executable SHA-256, instrumentation patch hash, OS/architecture, fixture source revision, generated stimulus SHA-256, and run ID. Never rely on a floating release tag alone.

## 5. Fixture and stimulus contract

Each fixture must have a stable ID and contain:

- subsystem and behavior under test;
- source provenance, license/redistribution status, and immutable source revision;
- explicit hardware/software profile and known initial state;
- ordered stimulus with exact addresses, values, instruction boundaries, and virtual-time coordinates where supported;
- expected observable values and the source that justifies each expectation;
- output capture points and normalization rules;
- negative cases and expected block/fault behavior;
- evidence classification and known limitations.

Use original diagnostic programs generated from source in the repository or locally supplied, legally usable diagnostic ROMs. Generated binaries and run manifests belong in ignored/temp output. Never commit commercial ROMs, BIOS, firmware, copyrighted test binaries, or dumps.

Existing VDP fixtures are:
- W03 — vram-back-to-back-readback;
- W04 — write-status-write-readback;
- W05 — write-then-read;
- one-byte control-read-address;
- one-byte control-write-address.

These are software-visible readback scenarios. Their CPU instruction timestamps do not identify a physical VDP sample/commit edge. The current W03/W04/W05 set is not an exhaustive VDP suite and does not establish scanline, sprite, IRQ, counter, or gameplay correctness.

## 6. Capture, normalization, and comparison

Capture raw evidence before deriving normalized views. Keep original traces and hashes.

For each fixture, preserve:

1. stimulus/ROM identity and ordered CPU I/O operations;
2. readback bytes and memory ranges;
3. device state snapshots at named software events, when the emulator exposes them;
4. VRAM/CRAM mutations, read-buffer state, address changes and status side effects as separate event classes;
5. frame pixels and PCM only when the fixture explicitly exercises them;
6. first divergent event, preceding context, and minimal reproduction.

Normalization may canonicalize field names, numeric width, endianness, and equivalent event labels. It must not erase event order, combine distinct read/write operations, invent missing timestamps, or force different emulator scheduling models onto a shared physical timeline.

Compare only common observables. If an implementation does not expose an internal state, mark that field unavailable; do not synthesize it. Keep emulator-specific traces alongside the common projection.

For deterministic fixtures, run at least three independent cold starts per implementation. Require identical stimulus hashes and stable output hashes across cold starts before comparing implementations. A flaky reference run is INCONCLUSIVE, not a SUN failure or PASS.

## 7. Divergence triage and acceptance

For every mismatch:

1. identify the earliest differing observable and the exact fixture/event;
2. reproduce it in at least three cold starts;
3. check fixture identity, initial state, profile, instruction sequence, build identity and capture correctness;
4. compare the relevant manual/specification and independent diagnostic expectations;
5. classify the result as FACT, OBSERVATION, HYPOTHESIS or UNKNOWN;
6. add a minimal regression fixture before changing production code;
7. state whether the correction changes visible behavior, timing, state serialization, or only instrumentation.

Do not resolve a mismatch by majority vote. When references disagree and no accepted primary evidence discriminates them, preserve the disagreement as OBSERVATION and leave the hardware behavior UNKNOWN.

A differential case is PASS only when:
- the exact fixture and reference identities are pinned;
- all applicable runs complete and are reproducible;
- expected values are independently justified;
- the compared observable projection matches, or a documented and accepted disposition explains a known difference;
- no required check is SKIPPED and represented as PASS;
- the report is tied to the exact PR HEAD SHA.

A subsystem PR cannot claim broader coverage than its fixtures. Reference-only success does not close G4.

## 8. CI and PR evidence contract

Every differential workflow must:
- run on the exact PR HEAD and record that SHA in every artifact;
- validate fixture generation and runner syntax;
- verify source commit, executable identity, instrumentation hash and ROM/stimulus hash;
- execute all required cold starts;
- upload raw traces, normalized projections, comparison report and binary identity;
- fail on missing required artifacts, inconsistent stimulus, nondeterministic output, unexpected readback, or comparator error;
- publish a concise summary of PASS/FAIL/INCONCLUSIVE/UNAVAILABLE per fixture and emulator;
- keep SKIPPED, CANCELLED, missing, and not-run jobs distinct from PASS.

Required checks before merge remain the repository's applicable Rust/workspace, format, Clippy, tests, diff hygiene, classification and documentation gates. A documentation-only PR does not pretend to validate runtime behavior.

## 9. Current placement in the roadmap

- **R2** validates an independent temporal reference model. R3 W05/FUP-01 crosswalks temporal lifecycle contracts; it is not a Z80/VDP/PSG or SMS emulator differential.
- **F4 / G4** is where subsystem traces and software-visible compatibility comparisons become product evidence. It requires the SUN runtime for SUN-vs-reference comparisons.
- **F6** adds long-run, restore/replay and diagnostic/game workload hardening after the integrated runtime exists.
- **G1** remains deferred until the SMS runtime is executable. Do not run gameplay ROMs or declare game compatibility before that point.
- **PR #1878** is reference-harness preparation only: it executes Mesen2/ares/Gearsystem and does not execute SUN. Its success cannot be counted as G4 acceptance.

## 10. Immediate execution sequence

1. Finish PR #1878's reference-only VDP fixtures using pinned Mesen2, ares and Gearsystem 3.9.28. MAME is no longer in the critical path after its SMS-only build exceeded the bounded attempt.
2. Publish this protocol and link it from the roadmap and operational project instructions.
3. Build the first executable SMS vertical slice in SUN: Z80/CHRONOS, bus/memory and explicit machine context. Keep unimplemented operations fail-closed.
4. Add VDP/PSG only through contracts with accepted identity and temporal evidence; never invent a clock map or phase.
5. Execute original synthetic diagnostics in SUN; only then run L2 SUN-vs-reference comparisons.
6. Expand to L3 frame/audio/input and then L4 diagnostic ROMs/gameplay. Promote no gate until its criteria and exact-HEAD CI pass.

## 11. Non-goals

This protocol does not authorize:
- changing the nine-field hardware identity requirement;
- populating production I/O registries or bypassing BlockUnresolved;
- inventing reset values, clocks, ratios, phases, electrical drive masks, edges, or microtiming;
- making GUI/host code responsible for emulation cycles;
- copying V1 implementation into V2;
- committing ROMs, BIOS, firmware, proprietary dumps, or non-redistributable artifacts;
- declaring G1/G3/G4/F4/F6 or gameplay complete based on reference-only tooling.

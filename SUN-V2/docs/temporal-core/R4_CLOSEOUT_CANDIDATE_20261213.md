# SUN V2 — R4 closeout record

**Gate:** R4 APROVADO COM LIMITAÇÕES ACEITAS; R5 IN PROGRESS — NÃO APROVADO (decisão do responsável registrada no §12, 14/12/2026)
**Evidence baseline (before PR #1697):** `main` at `4eb1c6ffa0a1e99ca3aeb0975477550bd3009436` (PR #1698 merge; verified 14/12/2026).
**Historical starting point:** `914067f546a9071a2c6fbe319462542683b93fe6` (BUS probe integration before PR #1694/#1695).
**Purpose:** consolidate adversarial R4 evidence, bounded software-reference campaigns, accepted limitations and R5 preconditions. Sections 1–11 preserve the evidence and their then-current status; §12 records the owner decision that supersedes pending-status statements.
**Production:** no CHRONOS/V2 production implementation is authorized before R5 approval.

> **Historical status notice — 14/12/2026:** this R4 closeout preserves the decision to open R5 and its status at that time. Its R5 `IN PROGRESS — NOT APPROVED`, `NONE SELECTED` and production-authorization statements were superseded by `R5_CLOSEOUT_20261214.md`. The R4 evidence boundary and accepted limitations remain historical evidence; current R5 production conditions are in the later closeout.

## 1. Executive result

R4-A through R4-F were reviewed against the current R1/R2/R3 evidence. The project owner closed R4 with accepted limitations on 14/12/2026; §12 records the decision and its scope. No temporal candidate is selected.

N02 is accepted only for the tested PSG 12T volume-latch sequence and the five VDP readback fixtures. Untested operation/profile behavior and physical internal edges remain UNKNOWN or NOT RUN as listed in the N02 disposition.

BUS-A01 and BUS-A04 remain confirmed, reproducible gaps in the candidate adapter. They were not corrected by the evidence reviewed here. The owner transferred these and the other matrix items to R5 as explicit preconditions, with `BlockUnresolved` restrictions and objective acceptance tests. R5 is IN PROGRESS — NOT APPROVED; production CHRONOS/V2 remains unauthorized until formal R5 approval.

## 2. Consolidated dispositions

| Area | Disposition | What is established | Residual boundary |
|---|---|---|---|
| R4-A — time representation | PASS WITH LIMITATION | Checked `u128` arithmetic, rational ordering and boundary vectors pass on the reviewed candidate. | Profile time unit, epoch, ratio bounds and maximum session horizon remain R5 decisions. |
| R4-B — deadlines/causality | PASS WITH ACCEPTED LIMITATION | R2/R3 comparisons preserve conservative UNKNOWN/Indeterminate behavior for W06/W07. | W06 phase UNKNOWN; W07 B/C relation UNKNOWN/BLOCKED. |
| R4-C — transactions/WAIT | REVIEWED; R5 PRECONDITIONS | R1/R2 abstractions and R3 lifecycle tests distinguish automatic TW, external WAIT and fixture WAIT. | Rust adapter source audit identifies BUS-A01..A08; see §4. No integrated machine/device exactly-once proof. |
| R4-D — snapshot/restore/replay | ACCEPTED — CANDIDATE-LOCAL | P-D/P-E canonical snapshots preserve the fields represented by their disposable models. | No full CPU+bus+device+CHRONOS snapshot. W09 remains candidate-local. |
| R4-E — performance/evidence | OBSERVATION — SYNTHETIC | C16 compares equivalent synthetic P-A/P-D workloads and records p50/p95/p99. | No inference to Rust runtime, 60 FPS, frame pacing, audio or whole-machine performance. |
| R4-F — host isolation | PASS BY STRUCTURAL SEPARATION | The V2 workspace keeps hardware/time authority out of Slint/WGPU/CPAL/host code. | Desktop host is not yet integrated; runtime isolation is not claimed as executed. |

### Prior findings

- N01: PASS WITH LIMITATION; profile time-base decisions remain for R5.
- N02: OWNER-ACCEPTED — PASS WITH ACCEPTED LIMITATION for the exact PSG 12T stimulus and five VDP fixtures; untested operations/profiles remain UNKNOWN or NOT RUN.
- N03: PASS WITH ACCEPTED LIMITATION; preserve W06/W07 UNKNOWN.
- N04: ACCEPTED — candidate-local snapshots only.
- N05: SYNTHETIC OBSERVATION; no candidate winner.
- N06: PASS WITH SCOPE; R2 remains the only independent oracle.
- N07: PASS BY STRUCTURAL SEPARATION.
- N08: PASS WITH SCOPE; device-specific WAIT/IRQ/acknowledge semantics remain profile/device preconditions.
- N09: PASS WITH SCOPE for the tested disposable lifecycle; it does not prove the Rust adapter or integrated SMS runtime.
- R4-011/S8-S9 and R4-012 remain limited to the documented candidate-local dispositions; neither establishes full-machine transaction recovery or snapshots.

## 3. R4-N02 — evidence and bounded disposition

**Current status:** R4-N02 is CLOSED WITH ACCEPTED LIMITATIONS under §12. This section preserves the supporting analysis; statements below that N02 is OPEN/HIGH or awaits the Mesen2/VDP runtime comparison are superseded by the completed evidence and §12. The accepted boundary remains the exact PSG 12T stimulus and five VDP readback fixtures listed in the current N02 disposition.

### Established

1. The disposable `verification/r4_n02/` model validates the abstract composition of global A(E) and a local operation boundary: 27/27 tests on Windows x64 and 27/27 on Ubuntu 24.04 (PR #1671 and exact-SHA CI recorded in the N02 semantics document).
2. The SMS1 operation/device/profile matrix distinguishes CPU bus envelopes, software-visible interface behavior, implementation observations and device-internal behavior that remains unknown.
3. The PSG reference campaign is software compatibility evidence only. It must be evaluated through pinned emulator source and runtime behavior; implementation call order is not promoted to a physical timing fact. The discrete TI SN76489AN 32-clock READY handshake is a different device interface and must not be imported into the integrated SMS1 PSG. No physical latch edge or WAIT behavior is inferred.

   **Volume DATA-byte implementation divergence:** Mesen2's pinned SMS PSG source applies `value & 0x0F` to the volume register for either byte form; ares v148's generic SN76489 source ignores non-latch writes when the latched type is volume; Gearsystem's pinned SMS PSG source updates the low four bits for either form. This is a source-level implementation comparison. The discrete TI SN76489AN datasheet describes a different chip interface and does not settle integrated SMS1 PSG behavior; keep device profiles separate.

   **12T fastest-OUT runtime:** the corrected fast-burst ROM uses six consecutive `OUT (C),r` writes per port, 12T between OUT starts, and distinct expected volume states 15,0,15,5,15,10. Gearsystem 3.9.27 completed 12/12 state checks on ports 7E and 7F; ROM SHA-256 `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`, artifact digest `sha256:a766c476735194ed7cd4eb216963e5873e73d14408a714f83f46be201d63622d`, workflow #49196280138. Exact-SHA SUN V2 CI #49196280200 passed the generator tests and ROM generation. ares v148 run #49196280195 completed the fast-burst job with 6/12 state matches while all 12 writes were dispatched: the six latch bytes matched, but all six continuation DATA bytes left the previous volume at 15. The run pinned ares v148 source `0aafd85789215e84e1e43415c07d4c88461b7899` and resolved `[Sega] Master System (NTSC-U)` / `Model::MasterSystemI` preference. This is an implementation divergence, not proof of an internal device edge. The result is emulator software evidence only.
4. The VDP source audit compares three pinned implementations: Mesen2 queues VRAM/CRAM writes for a modeled available slot; MAME and ares v148 mutate VRAM/CRAM synchronously in their software data-write handlers. This is a software implementation divergence, not a vote: none of the three implementations is treated as an absolute authority. The ares cross-check and VDP access-rate evidence were added to PR #1685 HEAD `7a76c7841fef821571e819dd9fe21608656f92d2`. Later runtime differential #49219133294 passed five bounded fixtures on Mesen2/ares portable; it does not cover active-display phase or general scheduling. The Mark III manual Rev. 1 page 12 specifies software access intervals of 16T during VBlank and 29T during active video, including VRAM, CRAM and internal registers. These values constrain the diagnostic stimulus; they do not select the emulator's internal scheduling model. Existing VDP-W03 emits 29T between OUT starts and does not synchronize display state/phase, so it is not an active-display phase test.
5. VDP status/data reads have documented or implementation-observed software-visible effects; the internal timing relationship between CPU SAMPLE and destructive device-state mutation remains UNKNOWN.

### Still UNKNOWN / BLOCKED

- The exact PSG 12T stimulus produced 12/12 state checks in Gearsystem 3.9.27 and Mesen2 2.1.1 and 6/12 in ares v148. Source audit explains the tested ares volume-DATA divergence. The owner accepted N02 only for this stimulus; other PSG registers/aliases and physical latch edges remain UNKNOWN.
- VDP data/control write scheduling differs across pinned source implementations. The five named readback fixtures pass in Mesen2 2.1.1 and ares v148 portable; this does not establish active-display phase, exhaustive read-ahead, status-flag behavior or a universal scheduling model.
- Destructive read effects, gate-array/mapper/peripheral behavior and device-side INT-acknowledge semantics remain to be classified per supported operation/profile from available documentation and emulator evidence.
- Composition of established operation-local software boundaries with the complete participant frontier A(E) must remain consistent with R1/R2.
- Internal device edges not exposed by the software evidence remain UNKNOWN; they are not treated as missing required tests.

**Disposition:** R4-N02 is CLOSED WITH ACCEPTED LIMITATIONS for the tested PSG 12T sequence and five VDP fixtures. Keep `BlockUnresolved` for operation/profile behavior that remains uncharacterized; do not claim support beyond the accepted evidence boundary. The remaining UNKNOWN/NOT RUN items are R5 preconditions, not a reopened N02 blocker.

## 4. Rust bus-adapter source audit — BUS-A01..A08

Source audit: PR #1687, updated HEAD `2e38e4101b6cb5a01cdfb48b0780da9e513ba9a0`; source review only, no production changes or runtime execution claimed.

| Finding | Result | Required R5 treatment |
|---|---|---|
| BUS-A01 | Ordered multi-marker prefix is not enforced by the candidate ledger. | Add order/prefix validation and snapshot-between-markers discriminants. |
| BUS-A02 | Device-effect atomicity is a caller/owner obligation; partial mutation on error is not represented. | Define an atomic device-effect boundary or explicit partial-effect/Fault state. |
| BUS-A03 | Candidate irreversibility is transaction-wide/commit-coupled, not per marker. | Represent SAMPLE/COMMIT reversibility and coincident/later boundaries per operation. |
| BUS-A04 | Adapter clears terminal records; retries return terminal rejection, not the prior result. | Define bounded terminal-result retention or another R1-compatible idempotency mechanism. |
| BUS-A05 | Core has failure state; adapter does not expose fail/recover. | Define adapter/owner failure and explicit recovery semantics. |
| BUS-A06 | Adapter snapshot is ledger-local, not a composite CPU/device/CHRONOS cut. | Keep full-machine restore blocked until composition is designed and validated. |
| BUS-A07 | Device/profile identity and boundary provenance are incomplete. | Bind boundary tokens to profile/device/source evidence before using them. |
| BUS-A08 | Adapter cancellation does not receive or compute global A(E). | Temporal coordinator must decide global admission before local cancellation. |

The associated BUS-M01/M02/M03, BUS-E02, BUS-T01/T02/T03, BUS-F01, BUS-S01, BUS-W01 and BUS-AE01 discriminants are **NOT RUN**. These are not claimed as PASS. They belong in the R5 implementation validation plan; no candidate is selected in R4.

**New adversarial reproduction:** PR #1690, HEAD `261aa8e0ab16d9b2e2031c44cad6bde8cec3ee61`, ran three isolated probes directly against the current bus-core/adapter crates. Workflow #49194820141 and root CI #49194820105 both completed SUCCESS. The probes CONFIRMED BUS-A01 (later sample/commit markers accepted before prefix, including across snapshot/restore) and BUS-A04 (terminal identical retry returns `TransactionAlreadyTerminal`; conflicting same-identity descriptor receives the same rejection). These are confirmed implementation gaps, not physical hardware defects. No production crate changed. BUS-A02/A03/A05/A06/A07/A08 remain source-audit preconditions.

## 5. Evidence integrated into main

The following evidence is already integrated into the current `main` snapshot and is part of this R4 review:

- **PR #1685 — VDP operation-boundary source audit:** validated HEAD `88001e8bbc133b10cab763e89824309438ed06d2`, merged as `d3af8509b0ec1ae3124523c8315b710f3d5fcfe4`; source audit only. Later runtime differential #49219133294 passed five bounded fixtures; see §11 and the current N02 disposition.
- **PR #1686 — VDP diagnostic fixtures:** merged as `33c3e28006ce4171731f0f7d48e873c846bf4194`; generator tests and fixture generation passed. Later execution in #49219133294 passed five fixtures on Mesen2/ares portable.
- **PR #1687 — bus transaction/restore source audit:** merged as `b0c1a28e24db4bf71a3e798b6fb8a9823676b291`. BUS-A01..A08 remain documented candidate findings/preconditions; no production implementation was changed by the audit.
- **PR #1688 — VDP diagnostic quality-gate correction:** included through the #1686 integration (`3f9950e2d9eb7e0c69c979b0fb231f7bd57d575c`).
- **PR #1690 — adversarial bus probes:** merged with main at `914067f546a9071a2c6fbe319462542683b93fe6`. BUS-A01 and BUS-A04 were reproduced; a probe PASS means the candidate gap was reproduced, not that the adapter conforms. BUS-A02/A03/A05/A06/A07/A08 remain source-audit findings/preconditions.
- **PSG fast-burst PR #1691:** validation-only, stacked on the research branch, not integrated into main. Tested snapshot `f7db89bca1fcf93f2e62da06effc12845a95a553`; ROM SHA-256 `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`. Gearsystem 3.9.27 passed 12/12 state checks; ares v148 passed 6/12 while dispatching all 12 writes. The result is a software implementation divergence. The current #1691 branch is stacked and not a mainline integration candidate.
- **PSG research PR #1676:** branch diverged from main and is not to be merged as-is. Preserve its pinned source/runtime evidence; do not transfer results between SHAs.
- **PSG reference PRs #1677–#1679:** Mesen2 2.1.1 steady Tone 0/volume-latch PCM capture job passed on HEAD `bd9b4ce762230b95ccef2f0f067a105009228ce9`, workflow #49121618716. This is emulator-output OBSERVATION only.
- **PR #1680:** paired Mesen2/GPGX throughput benchmark is not an R4 exit criterion.

The software-reference policy remains selective: use a pinned implementation when it addresses a concrete discrepancy; do not run broad emulator surveys or decide by majority. Every result remains tied to its ROM SHA, profile, emulator version/commit, initial state, stimulus and observable output.

## 6. R5 preconditions arising from N02

N02 is closed with accepted limitations for the exact PSG 12T stimulus and five VDP readback fixtures. The remaining work is not an R4 blocker. It is R5 implementation and compatibility work for uncharacterized operations and profiles.

- Preserve the observed PSG results: Gearsystem 3.9.27 and Mesen2 2.1.1 returned 12/12 states; ares v148 returned 6/12 because of its tested volume-DATA behavior. Do not generalize beyond the named stimulus.
- Preserve the five VDP fixture results and the source-level scheduling differences. They do not establish active-display phase, exhaustive read-ahead, status-flag behavior or a universal scheduling model.
- Classify destructive-read, mapper, gate-array, peripheral, external WAIT and device-side INT-acknowledge behavior only for supported gameplay operations and profiles. Use documentation/source evidence and targeted probes when a material ambiguity remains.
- Keep `BlockUnresolved` for each operation/profile whose deterministic software behavior is not established. Do not claim support for unresolved behavior.
- Keep internal device edges UNKNOWN where software evidence cannot expose them. Physical captures and hardware comparisons are not required.

R4 is CLOSED — APPROVED WITH ACCEPTED LIMITATIONS. R5 is IN PROGRESS — NOT APPROVED. These are R5 preconditions, not a reopened N02 finding or a temporal-candidate selection.

## 7. Gate status

- R0: APPROVED.
- R1 v0.3.22: APPROVED.
- R2 v0.3.22: APPROVED.
- R3: APPROVED WITH ACCEPTED LIMITATIONS.
- R4: CLOSED — APPROVED WITH ACCEPTED LIMITATIONS. N02 is limited to the exact tested PSG/VDP cases; BUS-A01/A04 remain confirmed, unrepaired gaps.
- R5: IN PROGRESS — NOT APPROVED. The matrix records its required criteria.
- Candidate: NONE SELECTED.
- Production CHRONOS/V2: NOT AUTHORIZED until formal R5 approval.

This closeout records R4 approval with accepted limitations. It does not approve R5 or select a temporal candidate.


## 8. Addendum — N02 software-visible evidence completed (14/12/2026)

This addendum supersedes the earlier “smallest next actions” and N02 status only where stated below. The complete evidence and operation map are in [R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md](R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md).

### Completed evidence increments

1. **PSG 12T volume-latch DATA sequence:** Gearsystem 3.9.27 run #49196280138 = 12/12; ares v148 run #49196280195 = 6/12; Mesen2 2.1.1 run #49210458053 = 12/12. All use ROM SHA-256 `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`. The ares mismatch is reconciled as an implementation limitation for this SMS1 integrated-PSG behavior using the SMS Power software-visible observation and pinned source paths; no majority vote and no physical latch-edge claim.
2. **VDP readback:** run #49217162916 at exact SUN HEAD `e559ebd6256c50fac93be93773ad786cc9e717c3` PASS. Five exact-ROM scenarios, three cold starts per emulator, Mesen2 2.1.1 and ares v148 all match expected results. ROM SHA-256 values and artifact digests are in the N02 disposition document.
3. Runtime dependencies are now installed independently of cache misses; both pinned VDP binaries were cache hits in run #49217162916. No emulator rebuild was performed in that campaign.

### Updated N02 disposition

**N02 is OWNER-ACCEPTED — PASS WITH ACCEPTED LIMITATION for the tested PSG/VDP software-visible cases.** The tested behaviors are reconciled for this bounded baseline. Non-software-visible internal PSG/VDP boundaries, active VDP status-flag clearing, exhaustive multi-byte read-ahead, untested PSG registers/aliases, mapper-specific operations, advanced peripherals, external WAIT, device-side INT acknowledge and full-machine pending-transaction snapshot/restore remain UNKNOWN or NOT RUN. Keep `BlockUnresolved` for each uncharacterized operation/profile; do not generalize a characterized operation to another device.

MAME remains SOURCE-ONLY / NOT BUILT / NOT RUN. For the current VDP discriminant, Mesen2 already represents the pending-slot model and ares the synchronous model; the inspected MAME handler adds no distinct scheduling class. This is a deliberate no-build decision, not a MAME runtime PASS.

**Historical gate snapshot before reference identity audit:** R4 READY FOR OWNER REVIEW / NOT APPROVED; superseded by §11 and the later executable-identity addendum. The aggregate CI for the final PR HEAD must be PASS before integration; SKIPPED jobs remain SKIPPED, not PASS.


## 9. Ares binary portability qualification — resolved (14/12/2026)

The native cached ares binary used by #49217162916 later failed with SIGILL on another runner in #49217630918. This was a cache portability defect, not a VDP semantic mismatch. The pinned source defaults `ARES_BUILD_LOCAL=ON` and applies `-march=native` in Release builds.

The correction is complete:
- Run #49218216596 built ares v148 with `ARES_BUILD_LOCAL=OFF` and `ARES_ENABLE_MINIMUM_CPU=ON` (x86-64-v2). Portable binary artifact #16719726694, archive SHA-256 `986cfc7f451cc7ab7957a54c14a72a5d3bd8853b390e829622caacfcc770a78f`; binary SHA-256 `d84f19ea5da36682efcdb646373d2dbc4aabffb2412332e1280695da7e82744e`.
- Build identity records GCC 13.3.0, CMake 3.31.6, Ninja 1.13.2 and runner CPU Intel Xeon Platinum 8573C.
- Final VDP run #49218763768 at exact HEAD `fef5cba24c9a46bf74f112b06fde2bfaa7463931` restored and validated the portable binary, skipped all build steps, migrated the cache to the corrected `cmake331-ninja113` key, and passed all five exact-ROM scenarios in both Mesen2 and ares.

The old native cache is runner-specific and must not be reused. The portable x86-64-v2 artifact is the accepted reusable ares reference for this exact source/instrumentation/build configuration. Runtime dependencies remain installed and checked on every cache hit.


## 10. Final portable VDP evidence — 14/12/2026

This exact-SHA VDP run supersedes the provisional result referenced in §8 and the pending portable rerun in §9; the later fixture campaign is recorded in §11.

- Portable ares v148 binary built in run #49218216596 with `ARES_BUILD_LOCAL=OFF`, `ARES_ENABLE_MINIMUM_CPU=ON`, x86-64-v2. Artifact #16719726694; archive SHA-256 `986cfc7f451cc7ab7957a54c14a72a5d3bd8853b390e829622caacfcc770a78f`; binary SHA-256 `d84f19ea5da36682efcdb646373d2dbc4aabffb2412332e1280695da7e82744e`.
- Final runtime differential [#49218763768](https://github.com/leonardo201800478/SUN/actions/runs/49218763768), exact code HEAD `fef5cba24c9a46bf74f112b06fde2bfaa7463931`: five selected fixtures PASS in Mesen2 2.1.1 and portable ares v148, three cold starts per scenario.
- ares cache restore validated source/instrumentation identity, x86-64-v2 baseline, CMake 3.31.6, Ninja 1.13.2 and binary SHA; it skipped compilation and migrated the cache to `cmake331-ninja113`. Mesen2 was also a cache hit. No emulator rebuild occurred in the final differential run.
- Final SUN V2 CI #49218763789 passed the aggregate required status. Rust workspace regression was SKIPPED because no Rust source changed; it is not classified as PASS.

**Historical gate snapshot before the Mesen2/Gearsystem executable identity audit:** R4 technical evidence was marked READY FOR OWNER REVIEW, NOT APPROVED. This snapshot is superseded by the final N02 identity addendum and §11. R5 remains BLOCKED; no candidate is selected and no production CHRONOS/V2 code is authorized.


## 11. Adversarial continuation — bus probes and PSG executable identity (14/12/2026)

### BUS-A01 / BUS-A04 probe result

PR #1690 was merged in `914067f546a9071a2c6fbe319462542683b93fe6`. Its isolated probes ran against the candidate bus-core/adapter on HEAD `261aa8e0ab16d9b2e2031c44cad6bde8cec3ee61`; workflow #49194820141 and root CI #49194820105 completed SUCCESS. The probe PASS is **reproduction of the gap**, not conformance:

- BUS-A01 SAMPLE and COMMIT: later marker accepted before marker 0; out-of-order state survives snapshot/restore.
- BUS-A04: identical terminal retry returns `TransactionAlreadyTerminal`; conflicting same-identity descriptor receives the same rejection.

R1 §16.7(2)/(4)/(8) requires idempotent identical retries, InvalidInput for conflicting descriptors, and resume from the first unperformed marker. These are confirmed candidate violations. The current R4-C disposition does not rely on these candidate capabilities as integrated SMS guarantees; they may be transferred only as explicit R5 preconditions with operation-local `BlockUnresolved` restrictions and the acceptance tests in [R4_R5_PRECONDITIONS_MATRIX_20261214.md](R4_R5_PRECONDITIONS_MATRIX_20261214.md). No production adapter integration or full-machine guarantee is claimed.

### PSG executable identity

The original ares PSG 12T run #49196280195 did not record executable SHA-256 and used the default build configuration, unlike the later portable VDP build. The result 6/12 remains a source-pinned software observation, but executable identity is UNKNOWN. PR #1696 corrected workflow #49277015324 on HEAD `2d7446c46c320a986e5805d59ff0e360fc855bd8` completed SUCCESS. Portable ares v148 PSG executable SHA-256 `336a4f138cdaa0619f771d561541e85a59089f37312152a4206c76ef5ea88d5d`; ROM SHA-256 `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`; 12 writes/12 states, 6/12. Artifact #16745393430 digest `3fc2289f5731d404c6e72e86fb97e052bd353367ded5d3c6ec9514187ca7ee8f`; trace SHA-256 `e59e884e1d9be9eea4f51c28d3a8b1f5f3e1bc38451a2620b45aebef7b7fe3ac`. The 6 failures are volume DATA bytes; pinned ares source ignores DATA when volume latch is selected, unlike Mesen2/Gearsystem and SMS Power's documented protocol. This rerun and source-level discrepancy are reconciled; the owner accepted N02 only within the bounded limitation recorded in §12.

### Updated status

- R4-A: PASS WITH LIMITATION.
- R4-B: PASS WITH ACCEPTED LIMITATION; W06 UNKNOWN and W07 UNKNOWN/BLOCKED remain.
- R4-C: REVIEWED; BUS-A01..A08 are candidate implementation preconditions; BUS-A01/A04 are confirmed gaps, not passes.
- R4-D: ACCEPTED — CANDIDATE-LOCAL; no full-machine snapshot.
- R4-E: OBSERVATION — SYNTHETIC; no runtime Rust/gameplay extrapolation.

R4-E/C16 raw artifacts were independently reopened and recomputed: P-A/P-D lifecycle 96/96 equivalent points (CI #48930902013, artifact #16598226597); P-D/P-E paired 38/38 comparable outputs with two W09 candidate-local exclusions (CI #48304610521, artifact #16285384822). Both matrices have 5 warmups/30 samples per point and p50/p95/p99 (Hyndman–Fan Type 7). Median per-point ratios: P-A/P-D lifecycle p50/p95/p99 = 1.5776/1.6224/1.5518; P-D/P-A basic close = 0.8227/0.8198/0.8394; P-E/P-A causal sync = 0.8788/0.8314/0.4994. All remain SYNTHETIC_EXPERIMENT; CPU-time SKIPPED_COARSE_RESOLUTION, tracemalloc is not native heap/RSS/churn, and no candidate is selected.
- R4-F: PASS BY STRUCTURAL SEPARATION; runtime host integration NOT RUN.
- N02: OWNER-ACCEPTED — PASS WITH ACCEPTED LIMITATION for the exact PSG 12T stimulus and five VDP fixtures. Gearsystem, Mesen2 and ares identities/results are recorded in §§9–11 and the N02 disposition. Other operations/profiles remain UNKNOWN or NOT RUN.

**Gate:** R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS; R5 IN PROGRESS — NOT APPROVED. BUS-A01/A04 remain unrepaired gaps and mandatory R5 preconditions. No candidate is selected; no production CHRONOS/V2 is authorized before formal R5 approval.

Physical-console validation, electrical measurements and hardware captures are excluded from the project validation criteria. The software evidence basis is normative contracts, technical documentation and reproducible pinned emulator comparisons.


## 12. Owner decision — R4 closed with accepted limitations; R5 opened (14/12/2026)

### Decision record

The project owner instructed: “correções feitas, finalize a R4 alterando dados se necessário for via Pr e tenha liberdade de publicação na Main, habilite a ultima fase R5 para fechar o projeto e iniciar a programação em si”. This instruction is recorded as approval to close R4 **WITH ACCEPTED LIMITATIONS** and to start R5. It authorizes documentary publication through the existing PR, not a claim that every source finding has been corrected.

The owner accepts the bounded N02 disposition in `R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md`: PSG evidence is limited to the exact 12T volume-latch stimulus; VDP evidence is limited to the five named readback fixtures. The remaining UNKNOWN, NOT RUN and excluded hardware evidence stays as listed in that disposition. No universal PSG/VDP or physical-timing guarantee is made.

The owner accepts transfer of the BUS findings to R5 as explicit, testable preconditions in `R4_R5_PRECONDITIONS_MATRIX_20261214.md`. This transfer is not a waiver of R1 and does not classify any candidate gap as conforming. In particular, BUS-A01 and BUS-A04 remain confirmed, reproducible implementation gaps. No code correction is established by the current evidence. Operations that depend on their missing guarantees remain `BlockUnresolved` until R5 criteria are met and validated. BUS-A02/A03/A05/A06/A07/A08 and the other UNKNOWN/NOT RUN items retain the matrix's stated scope and criteria.

### Final gate disposition

- R4: **CLOSED — APPROVED WITH ACCEPTED LIMITATIONS**. N02 is accepted within its stated evidence boundary. R4 does not select a temporal candidate.
- R5: **IN PROGRESS — NOT APPROVED**. Architectural review, ADRs, interfaces and validation plan remain to be completed.
- BUS-A01/A04: **CONFIRMED GAPS — NOT FIXED**. They are mandatory R5 preconditions with objective acceptance tests.
- Candidate: **NONE SELECTED**.
- Production CHRONOS/V2: **NOT AUTHORIZED** until formal R5 approval.
- Hardware/host/runtime: physical hardware measurement is not required; integrated Rust runtime, host/frame pacing, full-machine snapshot/replay and 60 FPS remain NOT RUN/NOT VALIDATED where applicable. SKIPPED and NOT RUN are not PASS.

### Evidence anchors

- PR #1698 merged to main as `4eb1c6ffa0a1e99ca3aeb0975477550bd3009436`; exact Gearsystem/Mesen2 PSG executable identity and 12/12 checks: workflow #49278370721. Gearsystem upstream compiler/build flags remain UNKNOWN.
- ares portable PSG rerun: PR #1696, workflow #49277015324; executable SHA-256 `336a4f138cdaa0619f771d561541e85a59089f37312152a4206c76ef5ea88d5d`; 6/12, source-level volume-DATA behavior explained. This discrepancy remains a scoped limitation, not a majority vote.
- VDP: workflow #49219133294, five fixtures PASS for Mesen2/ares portable; exact hashes and raw artifact digests in the N02 disposition.
- BUS probes: PR #1690 / workflow #49194820141 reproduce BUS-A01 and BUS-A04; probe PASS means reproduction of the gap, not conformance.

This section supersedes the earlier pending-owner-acceptance and R5-BLOCKED status statements in §§1–11 where they conflict with the decision, including the N02 OPEN/HIGH and pending Mesen2/VDP-runtime statements in §3. Those entries retain historical evidence only. PR #1697 published this closeout by squash merge `f42cfa60890ab97aa9e7e790c8393569a65b285f` to `main`, based on pre-PR baseline `4eb1c6ffa0a1e99ca3aeb0975477550bd3009436`. Final PR-head CI #49289573887 passed on `ba0ad8f4a141f890f6d6ec8aefb3ef84c5b3a8f0`; post-merge CI #49289902629 passed on the merge SHA. The ten out-of-scope jobs remained SKIPPED, not PASS.

# SUN V2 — R4 closeout candidate (13/12/2026)

**Gate:** R4 IN PROGRESS — NOT APPROVED
**Base:** `main` at `d24acfd58a46ec0da2d0b437ce9660526dd29ec6`
**Purpose:** consolidate the adversarial review and expose the single owner decision required to close R4.
**Production:** no CHRONOS/V2 production implementation is authorized before R5 approval.

## 1. Executive result

R4-A through R4-F have been reviewed to the extent supported by the current R1/R2/R3 evidence and the source audits listed below. The review does **not** select a temporal candidate.

The remaining gate blocker is **R4-N02: operation/device/profile compatibility boundaries**. The abstract A(E)+local-boundary model is validated, but the software-visible SMS1 operation mapping is not yet reconciled. The PSG reference campaign contains a reproducible implementation divergence; the VDP source audit identifies different write-scheduling models. The task is to establish a deterministic compatibility model from documentation, pinned emulator implementations and reproducible software differentials. An unobservable internal silicon edge remains UNKNOWN and is not an R4 prerequisite.

The new bus-adapter audit also identifies eight candidate implementation gaps (BUS-A01..A08). They are recorded as R5 implementation preconditions, not silently treated as proof of a hardware defect. The required discriminating tests are explicitly NOT RUN.

## 2. Consolidated dispositions

| Area | Disposition | What is established | Residual boundary |
|---|---|---|---|
| R4-A — time representation | PASS WITH LIMITATION | Checked `u128` arithmetic, rational ordering and boundary vectors pass on the reviewed candidate. | Profile time unit, epoch, ratio bounds and maximum session horizon remain R5 decisions. |
| R4-B — deadlines/causality | PASS WITH ACCEPTED LIMITATION | R2/R3 comparisons preserve conservative UNKNOWN/Indeterminate behavior for W06/W07. | W06 physical phase UNKNOWN; W07 physical B/C relation UNKNOWN/BLOCKED. |
| R4-C — transactions/WAIT | REVIEWED; R5 PRECONDITIONS | R1/R2 abstractions and R3 lifecycle tests distinguish automatic TW, external WAIT and fixture WAIT. | Rust adapter source audit identifies BUS-A01..A08; see §4. No integrated machine/device exactly-once proof. |
| R4-D — snapshot/restore/replay | ACCEPTED — CANDIDATE-LOCAL | P-D/P-E canonical snapshots preserve the fields represented by their disposable models. | No full CPU+bus+device+CHRONOS snapshot. W09 remains candidate-local. |
| R4-E — performance/evidence | OBSERVATION — SYNTHETIC | C16 compares equivalent synthetic P-A/P-D workloads and records p50/p95/p99. | No inference to Rust runtime, 60 FPS, frame pacing, audio or whole-machine performance. |
| R4-F — host isolation | PASS BY STRUCTURAL SEPARATION | The V2 workspace keeps hardware/time authority out of Slint/WGPU/CPAL/host code. | Desktop host is not yet integrated; runtime isolation is not claimed as executed. |

### Prior findings

- N01: PASS WITH LIMITATION; profile time-base decisions remain for R5.
- N03: PASS WITH ACCEPTED LIMITATION; preserve W06/W07 UNKNOWN.
- N04: ACCEPTED — candidate-local snapshots only.
- N05: SYNTHETIC OBSERVATION; no candidate winner.
- N06: PASS WITH SCOPE; R2 remains the only independent oracle.
- N07: PASS BY STRUCTURAL SEPARATION.
- N08: PASS WITH SCOPE; physical WAIT/IRQ/acknowledge boundaries remain profile/device preconditions.
- N09: PASS WITH SCOPE for the tested disposable lifecycle; it does not prove the Rust adapter or physical bus.
- R4-011/S8-S9 and R4-012 remain limited to the documented candidate-local dispositions; neither establishes full-machine transaction recovery or snapshots.

## 3. R4-N02 — remaining blocker

### Established

1. The disposable `verification/r4_n02/` model validates the abstract composition of global A(E) and a local operation boundary: 27/27 tests on Windows x64 and 27/27 on Ubuntu 24.04 (PR #1671 and exact-SHA CI recorded in the N02 semantics document).
2. The SMS1 operation/device/profile matrix distinguishes CPU bus envelopes, software-visible interface behavior, implementation observations and physical device acceptance.
3. The PSG reference campaign is software compatibility evidence only. It must be evaluated through pinned emulator source and runtime behavior; implementation call order is not promoted to a physical timing fact. The discrete TI SN76489AN 32-clock READY handshake is a different device interface and must not be imported into the integrated SMS1 PSG. No physical latch edge or WAIT behavior is inferred.

   **Volume DATA-byte divergence:** Maxim's SMS Power 2002 experiment reports that a bit-7-clear DATA byte updates the currently latched register; for volume, the low four bits update attenuation. The board/ASIC revision is unspecified, so this is OBSERVATION. Mesen2's pinned SMS PSG source applies `value & 0x0F` to the volume register for either byte form; ares v148's generic SN76489 source ignores non-latch writes when the latched type is volume. Gearsystem's pinned SMS PSG source updates the low four bits for either form. The discrete TI SN76489AN datasheet's single-byte attenuator procedure does not settle the integrated Sega VDP behavior; keep device profiles separate.

   **12T fastest-OUT runtime:** the corrected fast-burst ROM uses six consecutive `OUT (C),r` writes per port, 12T between OUT starts, and distinct expected volume states 15,0,15,5,15,10. Gearsystem 3.9.27 completed 12/12 state checks on ports 7E and 7F; ROM SHA-256 `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`, artifact digest `sha256:a766c476735194ed7cd4eb216963e5873e73d14408a714f83f46be201d63622d`, workflow #49196280138. Exact-SHA SUN V2 CI #49196280200 passed the generator tests and ROM generation. ares v148 run #49196280195 completed the fast-burst job with 6/12 state matches while all 12 writes were dispatched: the six latch bytes matched, but all six continuation DATA bytes left the previous volume at 15. The run pinned ares v148 source `0aafd85789215e84e1e43415c07d4c88461b7899` and resolved `[Sega] Master System (NTSC-U)` / `Model::MasterSystemI` preference. This is an implementation divergence, not proof of the physical edge; the ares workflow's separate GEAR-004 job was still cleaning up at the time of this update. This remains emulator evidence only, not a physical acceptance-edge measurement.
4. The VDP source audit compares three pinned implementations: Mesen2 queues VRAM/CRAM writes for a modeled available slot; MAME and ares v148 mutate VRAM/CRAM synchronously in their software data-write handlers. This is a two-model software divergence, not a vote: none of the three establishes the physical 315-5124 COMMIT edge. The ares cross-check and VDP access-rate evidence were added to PR #1685 HEAD `7a76c7841fef821571e819dd9fe21608656f92d2`; runtime VDP differential remains NOT RUN. The Mark III manual Rev. 1 page 12 directly specifies 16T during VBlank and 29T during active video, including VRAM, CRAM and internal registers; this constrains software access cadence, not the internal COMMIT edge. SMS Power's 26T corruption threshold remains a profile-limited OBSERVATION. Existing VDP-W03 emits 29T between OUT starts and does not synchronize display state/phase, so it is not an active-display phase test.
5. VDP status/data reads have documented or implementation-observed software-visible effects, but the physical relationship between CPU SAMPLE and destructive device-state mutation remains UNKNOWN.

### Still UNKNOWN / BLOCKED

- Software-visible compatibility semantics for the SMS1 PSG fast DATA-write sequence remain divergent between pinned implementations (Gearsystem 3.9.27 versus ares v148); the same 12T stimulus still needs an equivalent Mesen2 runtime result.
- VDP data/control write scheduling differs in pinned source implementations; the existing diagnostic fixtures still need controlled runtime comparison for the discriminating write/read sequences.
- Destructive read effects, gate-array/mapper/peripheral behavior and device-side INT-acknowledge semantics remain to be classified per supported operation/profile from available documentation and emulator evidence.
- Composition of established operation-local software boundaries with the complete participant frontier A(E) must remain consistent with R1/R2.
- Internal physical acceptance edges not exposed by the evidence remain UNKNOWN; they are not treated as missing required tests.

**Disposition:** R4-N02 remains OPEN / HIGH because software-visible compatibility behavior is not yet reconciled for the supported SMS1 scope. Keep `BlockUnresolved` for an operation/profile whose deterministic software behavior is not established; this does not require disconnecting operations already characterized. Do not claim support for an unresolved operation or claim full SMS1 compatibility from the current evidence.

## 4. Rust bus-adapter source audit — BUS-A01..A08

Source audit: PR #1687, updated HEAD `2e38e4101b6cb5a01cdfb48b0780da9e513ba9a0`; source review only, no production changes or runtime execution claimed. Source review only; no production changes or runtime execution claimed.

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

## 5. Evidence package in review

These PRs/branches are supporting evidence, not merged mainline evidence until their exact SHAs are integrated and reviewed:

- #1685 — SMS1 VDP operation-boundary source audit, HEAD `88001e8bbc133b10cab763e89824309438ed06d2`; exact-SHA CI #49196693377 completed SUCCESS (documentation hygiene, source package and aggregate quality). No VDP hardware/runtime execution is claimed.
- V1 baseline addendum — `docs/architecture/V1_BASELINE_EVIDENCE_MATRIX.md` now distinguishes NTSC and PAL VA1 clock sources and records the PAL-M 315-5124 pin-35 schematic conflict (`!N-L` in Tec Toy PAL-M versus `!H-L` in Sega PAL VA1 manual). This remains UNKNOWN for PAL-M and does not alter SMS1 NTSC-U scope; documentation-only update on this closeout branch.
- #1686 — deterministic VDP diagnostic fixtures, HEAD `bad55d6e54bf277ee679a08993b2883c572937f1`; exact-SHA CI #49195536186 completed SUCCESS. VDP diagnostic generator tests and batch fixture generation passed; runtime execution remains NOT RUN.
- #1688 — VDP diagnostics quality-gate correction, HEAD `9c07729610bfe1752fe6ef170716550062aaaef6`; exact-SHA CI #49116934286 completed SUCCESS.
- #1687 — bus transaction exactly-once/restore source audit, HEAD `2e38e4101b6cb5a01cdfb48b0780da9e513ba9a0`; exact-SHA CI #49195062684 completed SUCCESS.
- #1690 — disposable BUS-A01/BUS-A04 adversarial probes, HEAD `261aa8e0ab16d9b2e2031c44cad6bde8cec3ee61`; workflow #49194820141 and root CI #49194820105 completed SUCCESS. Three probes reproduced BUS-A01/BUS-A04; probe PASS means reproduction of the candidate gap, not candidate conformance.
- #1691 — stacked validation-only PSG fast-burst PR, current HEAD `1cb5a126f3906b69745ed6d16e229c774949da99`; tested snapshot `f7db89bca1fcf93f2e62da06effc12845a95a553` against parent research-branch snapshot `602697e91b18184340747dcdb21454d095ef2678`. Root CI #49196280200 completed SUCCESS; Gearsystem 3.9.27 fast-burst job #49196280138 completed SUCCESS (12/12); ares v148 fast-burst job #49196280195 completed with differential FAIL (6/12, all 12 writes dispatched). Current HEAD adds only documentation and an artifact-upload step after the tested snapshot; no PSG instruction logic changed. The parent branch subsequently advanced, so #1691 is no longer mergeable; retain the exact run as validation evidence, not a mainline integration PR.
- PSG research PR #1676 currently points to HEAD `bdd3ff3bc7510fdf5d5f501c0a841e38b7e20021`; its branch is DIVERGED from main (133 ahead / 3 behind) and is not mergeable. The fast-burst source was validated at the #1691 merge snapshot above; subsequent parent-branch changes were documentation/provenance updates. Do not merge the divergent research branch as-is.
- PSG reference PRs #1677–#1679 add address/protocol/PCM observations. Mesen2 2.1.1 build plus steady Tone 0 period-254 and volume-latch PCM captures passed on PR #1678 HEAD `bd9b4ce762230b95ccef2f0f067a105009228ce9`, workflow #49121618716. This closes the capture-job execution status only; waveform interpretation remains OBSERVATION, not physical SMS1 evidence.
- #1680 paired Mesen2/GPGX throughput benchmark is not an R4 exit criterion and is excluded from this closeout decision. A crash/benchmark result must not delay R4 unless it reveals a material temporal-contract issue.

## 6. R4 exit decision — one owner disposition required

R4-N02 remains OPEN/HIGH while the software compatibility discrepancies above remain unresolved. Continue with the smallest discriminating software work already identified by the project:

1. Run the exact 12T PSG fast-burst ROM against the pinned Mesen2 build, using the same ROM SHA, SMS1 NTSC-U profile, reset path and state assertions used for Gearsystem/ares. Compare the result with the existing Gearsystem 3.9.27 and ares v148 artifacts. Do not decide by majority; reconcile runtime results with the pinned source paths and the documented software-visible register protocol.
2. Execute the already-generated VDP diagnostic fixtures against the pinned Mesen2/MAME/ares implementations, prioritizing the back-to-back write and write-then-read/status cases that distinguish queued and synchronous software models. Record exact ROM SHA, emulator revision, profile, state and observable deltas. Do not decide by majority.
3. Keep destructive-read, mapper, gate-array, peripheral and acknowledge behavior limited to operations relevant to the supported SMS gameplay scope; use existing source/documentation evidence and targeted software probes only where a material ambiguity remains.
4. Preserve `BlockUnresolved` for an operation/profile whose deterministic software behavior is not established. Do not claim that an unresolved operation is supported. This does not require disconnecting unrelated, characterized operations.
5. Keep physical internal edges UNKNOWN where they are not observable. Do not plan physical capture, acquire hardware or treat physical measurement as a gate criterion.

These are evidence tasks within the existing R4 scope, not new gates or new project rules. R4 can close only after its existing exit criterion is met: the adversarial review is complete and material findings are resolved or explicitly accepted by the project owner with the residual limitation recorded. No candidate is selected by this closeout candidate.

## 7. Gate status

- R0: APPROVED.
- R1 v0.3.22: APPROVED.
- R2 v0.3.22: APPROVED.
- R3: APPROVED WITH ACCEPTED LIMITATIONS.
- R4: IN PROGRESS — NOT APPROVED; blocked by the owner disposition of N02.
- R5: BLOCKED.
- Candidate: NONE SELECTED.
- Production CHRONOS/V2: NOT AUTHORIZED.

This document is a closeout candidate, not an approval. It records the remaining software evidence work and preserves the existing R4 exit criterion. It does not request an artificial A/B choice, add a physical-hardware prerequisite, approve R4/R5 or select a temporal candidate.

# R4-N02 — SMS1 software-visible compatibility disposition (2026-12-14)

**Status:** OWNER-ACCEPTED — PASS WITH ACCEPTED LIMITATION, limited to the exact software-visible cases listed in §§2–3

**Gate status at disposition time:** R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS; R5 was in progress. Current R5 status and production conditions are in [R5_CLOSEOUT_20261214.md](R5_CLOSEOUT_20261214.md).

**Scope:** SMS1 software-visible operation semantics and operation-local COMMIT/irreversibility abstraction. No physical edge claim, no production integration, no temporal candidate selection.

## 1. Decision question

R4-N02 asks whether the software-visible effects of relevant SMS1 operations can be mapped to deterministic operation-local boundaries without confusing them with the global A(E) admission frontier.

The R4 abstract model already exercises reversible COMMIT, coincident irreversible boundaries, strictly later boundaries, cancellation before/at/after the local boundary, and A(E) precedence. That validates the candidate-local model, not a physical device edge.

The remaining R4 question was whether the relevant PSG and VDP software-visible behaviors could be reconciled from technical documentation and pinned, reproducible emulator differentials. The evidence below closes that bounded software-compatibility question while preserving UNKNOWN for internal ASIC acceptance timing and untested operation/profile combinations.

## 2. PSG volume-latch DATA-byte behavior

### 2.1 Exact stimulus and results

The diagnostic ROM has SHA-256:

`6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`

It performs six consecutive `OUT (C),r` instructions per low-byte port variant (`0x7E` and `0x7F`), with exactly 12 Z80 T-states between OUT starts and no intervening instruction. The volume-latch/data sequence is `0x9F,0x00,0x9F,0x05,0x9F,0x0A`; expected Tone-0 volume after the six writes is `15,0,15,5,15,10`.

| Reference | Exact revision | Runtime evidence | Result |
|---|---|---|---|
| Gearsystem 3.9.27 | `7babc530c30b5bfd06f300a899e44074f8cadcbc` | Run [#49196280138](https://github.com/leonardo201800478/SUN/actions/runs/49196280138), PR #1691 tested snapshot `f7db89bca1fcf93f2e62da06effc12845a95a553` | 12/12 expected states |
| ares v148 | `0aafd85789215e84e1e43415c07d4c88461b7899` | Run [#49196280195](https://github.com/leonardo201800478/SUN/actions/runs/49196280195), same ROM SHA | 6/12; all 12 writes dispatched, all six latch writes matched, all six DATA continuation writes left volume at 15 |
| Mesen2 2.1.1 | `137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1` | Run [#49210458053](https://github.com/leonardo201800478/SUN/actions/runs/49210458053), PR #1693 exact HEAD `9514bd6e5c8d12427859df870695247c115db964`; artifact #16715659957, SHA-256 `685199c5cf0ad0461c753793ff6dd09be2e4b5b4e1b85973fdac1baad677ec6c` | 12/12 expected states |

The PR #1691 current HEAD `1cb5a126f3906b69745ed6d16e229c774949da99` added documentation/artifact handling after the tested snapshot; the PSG instruction stimulus was not changed after the exact runtime run. The result remains an emulator implementation observation, not physical hardware evidence.

### 2.2 Technical interpretation

The [SMS Power SN76489 development notes](https://www.smspower.org/Development/SN76489?from=Development.PSG) describe that a DATA byte continues to update the currently selected volume register while the volume latch remains selected; the page also records the audible consequence of ignoring such bytes in *Alex Kidd in Miracle World*.

Classification:

- **OBSERVATION:** SMS Power's reverse-engineering documentation describes the software-visible latch/data behavior.
- **OBSERVATION:** Gearsystem and Mesen2 reproduce the expected state sequence in the exact 12T diagnostic stimulus.
- **OBSERVATION:** the pinned ares v148 generic SN76489 path differs for the six DATA continuation bytes.
- **HYPOTHESIS/INFERENCE:** for the tested SMS1 volume-latch sequence, the compatibility contract should apply DATA bytes to the selected volume register. This is supported by the technical observation and two independently implemented runtime paths; it is not a majority vote.
- **UNKNOWN:** the physical 315-5124 latch acceptance edge, setup/hold requirements, and the exact silicon instant at which the volume state becomes irreversible.

ares remains useful as a differential implementation, but its generic path is not an authoritative reference for this specific integrated SMS1 volume-latch behavior. This finding does not generalize to every PSG register, all port aliases, analog output, or physical timing.

## 3. VDP software-visible readback differential

### 3.1 Exact runtime campaign

Workflow [#49217162916](https://github.com/leonardo201800478/SUN/actions/runs/49217162916), exact tested SUN HEAD `e559ebd6256c50fac93be93773ad786cc9e717c3`:

- Mesen2 2.1.1 source: `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`.
- ares v148 source: `0aafd85789215e84e1e43415c07d4c88461b7899`.
- Five generated ROMs; three independent cold starts per scenario and per reference.
- The portable ares binary was first built in run #49218216596; the final run #49218763768 restored it through the previous portable cache key, validated its manifest and SHA-256, skipped compilation, and saved it under the corrected toolchain key. Mesen2 was also a cache hit. No emulator rebuild occurred in the final run.
- Runtime dependencies were installed independently of the build-cache miss path on every run.

| Scenario | ROM SHA-256 | Mesen2 vs expected | ares vs expected | Result |
|---|---|---|---|---|
| `vram-back-to-back-readback` | `ab2452f0f65435e8077a785f09196b40266108cb520f53ea43de7d32876340f6` | Match | Match | PASS |
| `write-status-write-readback` | `3fef637912a9bdbb7a6185be4ec85e7e04c9d6daf53e72a09b844395c9c0b5dc` | Match | Match | PASS |
| `one-byte-control-read-address` | `175855a09a7a7ae8170e2e8c157b7cbc93dfb13148d8f57f0212694af948b948` | Match | Match | PASS |
| `one-byte-control-write-address` | `380a87697080ccd75afbccb988e294e03f25fbe192bf13e24a539016ca8ccef8` | Match | Match | PASS |
| `write-then-read` | `1dd18e6a79bb12c162463007ffae221219928b862579a67d5e1396c2a3415885` | Match | Match | PASS |

Artifacts:
- Portable ares SMS binary: artifact #16719726694, archive SHA-256 `986cfc7f451cc7ab7957a54c14a72a5d3bd8853b390e829622caacfcc770a78f`; binary SHA-256 `d84f19ea5da36682efcdb646373d2dbc4aabffb2412332e1280695da7e82744e`.
- ares build identity: source `0aafd85789215e84e1e43415c07d4c88461b7899`; `ARES_BUILD_LOCAL=OFF`; `ARES_ENABLE_MINIMUM_CPU=ON`; CPU baseline `x86-64-v2`; runner CPU `Intel Xeon Platinum 8573C`; GCC 13.3.0; CMake 3.31.6; Ninja 1.13.2. The archive contains `BUILD_IDENTITY.txt` and `BUILD_DEPENDENCIES.txt`.
- Mesen2 trace: #16719883281, SHA-256 `54dc883a558e52a2062f8bd738331b77b8ddcfac2c5fe82cdeee8b1b43e4a1df`.
- ares trace: #16719534989, SHA-256 `e8ad174ae21b719483d5fad987117b97dab8399a3fb371f61e80a43cd27c5e3c`.
- exact-ROM comparison: #16719339084, SHA-256 `650e455f60de82abd7dc8baaee12e0dd1c3545c1dacb5d884469532f77c490dd`.

The VDP generator's `back-to-back` writes begin 29 T-states apart (17 T from the prior OUT end to the next OUT start); they are not adjacent OUT instructions or a minimum-spacing stress test. The campaign establishes only the listed software-visible results at the generated instruction cadence.

### 3.2 Interpretation and limits

The pinned source audit found different internal implementation models: Mesen2 retains a pending-write/available-slot path, while ares applies the write synchronously in its handler. The five exact-ROM comparisons did not expose a software-visible readback difference for the tested sequences.

- **OBSERVATION:** both pinned runtimes match the expected readback for all five selected fixtures and all three cold starts.
- **OBSERVATION:** the internal scheduling paths differ in source.
- **HYPOTHESIS/INFERENCE:** both implementation models are compatible with the tested software-visible sequences; R4 does not need to select one internal model.
- **UNKNOWN:** the physical 315-5124 write-acceptance edge, slot phase, display-phase relationship, and behavior outside the tested cadence.

MAME remains **SOURCE-ONLY / NOT BUILT / NOT RUN**. Its inspected VDP write path is in the same synchronous implementation class as ares for this question. Since the current comparison already exercises the synchronous and pending-slot classes, a MAME runtime would not add a distinct scheduling model to the present discriminant. This is a cost/benefit inference, not a claim that MAME is equivalent to ares. If a future fixture distinguishes those models or requires a third runtime observation, build only the SMS1 machine/driver target; never build full MAME for this purpose.

The `write-status-write-readback` fixture places a status read between writes but does not first raise VINT/HINT/sprite flags. It therefore tests ordering/readback, not the destructive clear of active status flags. The `write-then-read` fixture verifies the selected readback sequence but is not an exhaustive multi-byte read-ahead campaign. These remain explicit limits.

## 4. Operation-local boundary disposition

The following table separates a software compatibility event from a physical internal acceptance edge. A proposed event is an architectural abstraction for R5, not a claim about the ASIC.

| Operation | Software-visible result established in R4 | Candidate operation-local event for R5 | Residual |
|---|---|---|---|
| Ordinary RAM write | Z80 write envelope and destination update contract in R1 | Memory-write COMMIT at WR deactivation, per R1 | Internal memory-chip acceptance edge remains device-specific/UNKNOWN |
| PSG volume latch/DATA write | Tested 12T sequence and selected `0x7E/0x7F` port variants | Treat the completed I/O write as one atomic compatibility operation; selected register state must be visible before the next dependent operation | Non-software-visible internal PSG boundary and untested registers/aliases UNKNOWN |
| VDP data write | Five selected readback scenarios match Mesen2/ares | Treat the completed I/O write as an operation-local compatibility event; do not invent an intermediate slot phase | Non-software-visible VDP boundary and untested phase/cadence UNKNOWN |
| VDP control write | One-byte read-address and write-address fixtures pass | Preserve partial-control state as an operation-local state transition; status-read interaction remains separate | Full status-toggle/reset discriminant not runtime-tested |
| VDP data read | Selected write-then-read result matches | Return the current buffered value and apply the associated buffer/address transition atomically at the software operation boundary | Exhaustive multi-byte read-ahead and physical SAMPLE/effect order UNKNOWN |
| VDP status read | Documentation/source audit describes status and interrupt-clear behavior; interleaved fixture covers ordering only | Model returned status and its documented clear effect as one destructive read operation; do not expose an invented intermediate state | Active-flag clear not exercised by this runtime fixture; exact SAMPLE/clear edge UNKNOWN |
| Mapper/cartridge register write | No mapper-specific differential in this R4 package | No universal boundary selected; use profile-specific operation contract | `BlockUnresolved` until the game/mapper/profile is selected and evidenced |
| Gate-array/controller/peripheral I/O | Basic standard-pad software interface is documented; no advanced peripheral fixture in this package | Sample ordinary pad input at the CPU read sample point; device writes require profile-specific contract | TH latch, lightgun, Sports Pad and other unselected devices remain `BlockUnresolved` |
| Z80 interrupt acknowledge / device response | CPU-side acknowledge contracts are scoped by R1/R4-N08 | No device-side acknowledgement effect is invented | Device-side INT acknowledge behavior remains UNKNOWN; `BlockUnresolved` if a selected profile depends on it |
| External WAIT / cartridge wait | No physical SMS1 measurement in this package | No default external WAIT behavior is assumed | Unsupported/unselected WAIT profiles remain `BlockUnresolved` |

### Boundary rules retained

1. A(E) remains the global admission frontier. It is not replaced by any device-local event.
2. A software-visible operation event is not a physical pin edge. Do not label a VDP/PSG event as T3, generic WR deactivation, a Mesen2 slot, or an ares handler timestamp without evidence.
3. Where the software-visible result is established but the internal edge is not, use an explicit operation-local abstraction and preserve the physical edge as UNKNOWN.
4. For any uncharacterized operation/profile, retain `BlockUnresolved`; do not allow an unknown operation to silently inherit another device's boundary.
5. A destructive read must return the documented pre-clear value and apply the documented post-read effect as one deterministic operation. The exact internal ordering remains UNKNOWN unless an observable discriminant establishes it.
6. No snapshot/restore/replay guarantee for a real pending SMS1 device transaction is claimed by these emulator runs.

## 5. N02 disposition accepted by the project owner

**Decision:** close the R4-N02 finding as **PASS WITH ACCEPTED LIMITATION** within the tested scope; owner acceptance is recorded in §10.

Rationale:
- The material PSG volume-latch DATA-byte discrepancy is reconciled for the tested SMS1 software-visible sequence by technical documentation, pinned source inspection and three runtime observations. The ares deviation is retained as an implementation limitation, not voted away.
- The material VDP pending-write versus synchronous-handler source divergence has been exercised through exact-ROM readback fixtures. Both implementations produce the expected software-visible results for all five selected sequences.
- The R4 abstract A(E)/local-boundary model is already validated independently. The device map now has a bounded compatibility event for the tested operations without claiming a physical ASIC edge.
- Remaining UNKNOWNs are explicit and scoped to untested operations/profiles. They can be fenced with `BlockUnresolved` until a selected game/profile requires them.

**Accepted residual risk if approved:** the current R4 package does not establish physical 315-5124/PSG/gate-array acceptance edges; active VDP status-flag clearing, exhaustive multi-byte read-ahead, all PSG registers/aliases, mapper-specific writes, advanced peripherals, device-side INT acknowledge, external WAIT and real device snapshot/restore remain unvalidated.

**Reopening triggers:**
- A selected game/profile requires a mapper, peripheral, WAIT or device-acknowledge behavior not covered here.
- A new discriminating fixture produces a software-visible mismatch between pinned references or against technical documentation.
- A game regression shows that the proposed operation-local event is too early/late for the observed software contract.
- New physical evidence makes an internal edge software-visible or changes the operation model.
- Snapshot/restore/replay integration needs to preserve an actual pending device transaction.

## 6. R5 preconditions and gate state at disposition time

This section preserves the state before the later R5 closeout. The R4 evidence boundary and accepted limitations remain in force; current R5 approval and production conditions are in `R5_CLOSEOUT_20261214.md`.

The owner accepted the bounded R4 disposition on 14/12/2026. R5 may proceed with architectural approval work only; this document does not approve R5 or authorize production code.

R5 must:
- map the selected game/profile's required operations to the operation-local event and explicit UNKNOWN/BlockUnresolved policy;
- compose local device operations with real A(E) participants and resumable bus transactions;
- verify sample/commit exactly-once, cancellation before/at/after the boundary, and snapshot/restore/replay of pending operations;
- retain separate evidence for VDP, PSG, mapper, gate array, controller and interrupt behavior;
- select no temporal candidate until the R5 adversarial review and approval are complete.

**Historical gate snapshot at disposition time:** R4 READY FOR OWNER REVIEW / NOT APPROVED; superseded by the owner decision in §10. At that time, R4 was subsequently closed with accepted limitations and R5 was in progress. The later R5 closeout supersedes this status snapshot.


## 7. Cached ares portability audit — resolved (14/12/2026)

The first VDP cache design was defective: the pinned ares source defaults `ARES_BUILD_LOCAL=ON` and applies `-march=native` in Release builds. The old cache key omitted CPU baseline. The cached binary passed on one runner in #49217162916 but later terminated with SIGILL (exit 132) on another runner in #49217630918. The old binary is not accepted as a portable artifact.

The correction was validated:
- Run #49218216596 built ares with `ARES_BUILD_LOCAL=OFF` and `ARES_ENABLE_MINIMUM_CPU=ON`, producing the x86-64-v2 binary recorded above.
- Run #49218763768 restored that exact portable artifact through a one-time restore-key migration, validated source/instrumentation identity, baseline, CMake 3.31.6, Ninja 1.13.2 and binary SHA-256, skipped all build steps, then saved the cache under the corrected `cmake331-ninja113` key.
- The five exact-ROM VDP fixtures passed again in #49218763768. The binary is now accepted as the reusable portable ares reference for this pinned source/instrumentation/build configuration.

The initial native cache remains runner-specific and must not be reused. Runtime dependencies continue to be installed and checked on every cache hit.


## 8. Portable PSG rerun and source-level reconciliation (14/12/2026)

### Exact portable ares evidence

PR #1696 HEAD `2d7446c46c320a986e5805d59ff0e360fc855bd8`; workflow #49277015324 **SUCCESS**. The same fast-burst ROM and stimulus were executed against a portable ares v148 build:

- ares source commit: `0aafd85789215e84e1e43415c07d4c88461b7899`.
- ROM SHA-256: `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`.
- Instrumentation script SHA-256: `2376f16d8e3bc04f4abe2797fc7a1d16e44442307e4928300a2c3faa967dc039`.
- Build: Release, SMS core, `ARES_BUILD_LOCAL=OFF`, `ARES_ENABLE_MINIMUM_CPU=ON`, x86-64-v2; GCC 13.3.0, CMake 3.31.6, Ninja 1.13.2; runner AMD EPYC 7763.
- **PSG-instrumented executable SHA-256:** `336a4f138cdaa0619f771d561541e85a59089f37312152a4206c76ef5ea88d5d`.
- Artifact #16745393430, ZIP SHA-256 `3fc2289f5731d404c6e72e86fb97e052bd353367ded5d3c6ec9514187ca7ee8f`.
- JSON SHA-256 `59c3d13afbc4090a4b1a7300feb09e4964f7cd5bb2426af0bfad04cff391d4a1`; raw trace SHA-256 `e59e884e1d9be9eea4f51c28d3a8b1f5f3e1bc38451a2620b45aebef7b7fe3ac`.
- Result: 12 writes matched, 12 post-write states checked, 6 PASS / 6 FAIL. The six failures are the six DATA bytes following volume latches; the six LATCH bytes pass. The result is an OBSERVATION of ares behavior, not a conformance PASS.

The PSG executable is a distinct instrumented build from the VDP executable SHA `d84f19ea5da36682efcdb646373d2dbc4aabffb2412332e1280695da7e82744e`; hashes must not be conflated. Both are portable x86-64-v2 builds for their respective instrumentation.

### Source-level explanation — not a vote count

The 6/12 discrepancy is explained by the pinned emulator source:

- **ares v148** `ares/component/audio/sn76489/sn76489.cpp`, blob `f023c0979d4932ab77b3a4518207cb9cde98e153`, `SN76489::write()`: after a volume latch sets `latch.type=1`, a subsequent DATA byte reaches `else if(!latch.type)`; therefore the DATA byte is ignored for a volume-latched register. This directly matches the six post-write state mismatches.
- **Mesen2 2.1.1** `Core/SMS/SmsPsg.cpp`, blob `54014d9f9ee85ced57e25f9e7c141042de43af63`, `SmsPsg::Write()`: the selected register is retained; when `volReg` is true, every write updates the volume register from the low four bits, including DATA bytes.
- **Gearsystem 3.9.27** `src/audio/Sms_Apu.cpp`, blob `72f0ead3b40b3b1a6905127dc7ea132837bad811`, `Sms_Apu::write_data()`: when the latched register is volume, every write updates both `volume` and `volume_reg` from the low four bits.
- SMS Power's SN76489 software reference explicitly states that a DATA byte updates the low four bits of a volume register and gives a volume-latch + DATA example; it also describes the DATA byte as not ignored. <https://www.smspower.org/Development/SN76489>

Therefore, this is not evidence of an SMS physical timing edge or a need to infer silicon microtiming. It is a **software-visible implementation divergence in ares v148's volume-DATA handling**, reproduced with an exact portable binary and explained by its source. Gearsystem and Mesen2 implement the documented register protocol for this case. The disposition is not based on a two-to-one vote.

### Reference executable identity follow-up

Gearsystem 3.9.27 exact executable identity is now complete from PR #1698 / workflow #49278370721 (HEAD `db2c8221ec93f74ea44ee8e91613537fdcde2d68`): release tag/source reference commit `7babc530c30b5bfd06f300a899e44074f8cadcbc` (not independently established as the compiler commit), official release ZIP SHA-256 `ea12ab58bcb79a37ea222607d071a99884b7e922088a98ac1fc99005f9ed0ee7`, extracted executable SHA-256 `edda57b9e37bf2cd5d39b1d2724a3350d50015826553b4b22ee0699fa5aacdbe`, artifact #16747411460 (ZIP SHA-256 `4dc46eb7984416fa8e31b6915d5b774e8ca44f2d4fb727905b030848e5c6525a`), report JSON SHA-256 `4f8b0ad3ee367497ae3a988443c1bcedeb80619caef1e78ba0bf87ce16630b9b`; result 12/12. The Gearsystem asset is an upstream prebuilt release: its executable identity and release origin are exact, but upstream compiler/build flags are not published in the artifact and remain UNKNOWN; no local rebuild is substituted for the release binary. Mesen2 PSG exact identity is now complete in PR #1698 / workflow #49278370721 (SUN HEAD `db2c8221ec93f74ea44ee8e91613537fdcde2d68`): source commit `137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1`, PSG instrumentation SHA-256 `db7e37a9522caa0da7985c56b524945607f60f3e69fa42e1f8220bc18414ef0a`, executable SHA-256 `2dc13fb47911468cec34c2bf66181bee51c0db5084c75d22a65363bec27e0fe7`, Ubuntu 22.04, .NET CLI SDK 11.0.100, GCC 11.4.0, GNU Make 4.3, Release Linux x64 single-file, LTO=false, STATICLINK=false. Artifact #16746617969 ZIP SHA-256 `93cea5385ebf9b8ff6028afeea3c081fb9cd565883291763f3c67ddc57f39d37`; JSON SHA-256 `d2365531ac964b9dc66d9a13cdfde25e1247b19b0cab4b9a34964131e6cf47aa`; trace SHA-256 `a7b0424330fe4ea2ee2227d6c9b763d97a99ae574854445caf4d1580bc39a682`; result 12 writes/12 states, 12/12. The earlier #49210458053 artifact remains historical trace evidence, not the source of the new executable hash.

### Updated N02 disposition

**PASS WITH ACCEPTED LIMITATION — CANDIDATE FOR EXPLICIT OWNER ACCEPTANCE.** The ares discrepancy is bounded to the tested volume-DATA behavior and identified as a reference-emulator implementation defect relative to the software protocol description and the pinned source comparisons. The N02 claim remains limited to the PSG fast-burst fixture and five VDP readback scenarios; it does not generalize to all PSG registers, VDP flags, read-ahead, or internal phases.

The following remain UNKNOWN / NOT RUN and retain `BlockUnresolved`: other PSG register/alias behaviors not exercised; active VDP status flags; exhaustive multi-byte read-ahead; uncharacterized VDP phase/cadence; destructive-read SAMPLE coupling outside the five fixtures; and uncharacterized mapper/peripheral operations. The VDP result remains exactly five scenarios, three cold starts per reference, on SUN HEAD `e2ee16689cee618f4a9d93361ac485f5dd0db8e0`, workflow #49219133294 SUCCESS.

No physical console, electrical capture or hardware comparison is part of this disposition. The evidence is contracts, software documentation, pinned source and reproducible emulator behavior. This paragraph records the status before the owner decision; §10 supersedes its pending-acceptance statement. The limitation is now accepted only within the scope stated in §10.


## 9. VDP raw artifact audit and executable identity

Workflow #49219133294 ran on SUN HEAD `e2ee16689cee618f4a9d93361ac485f5dd0db8e0`; its comparison job and root CI #49219133276 both completed SUCCESS.

**Exact executables**
- ares v148 source `0aafd85789215e84e1e43415c07d4c88461b7899`; portable x86-64-v2 executable SHA-256 `d84f19ea5da36682efcdb646373d2dbc4aabffb2412332e1280695da7e82744e`; build artifact #16719726694, archive SHA-256 `986cfc7f451cc7ab7957a54c14a72a5d3bd8853b390e829622caacfcc770a78f`.
- Mesen2 2.1.1 source `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`; GCC, `LTO=false`, `STATICLINK=false`, single-file Linux x64 publish; executable SHA-256 `33e22338dbc7ddf7f64b2817a8071c8a0f792b8e3230d8ff74fa1160167f1ce4`, verified in the exact #49219133294 Mesen2 job log. The run restored a cache built from the pinned source/parameters and re-hashed the executable before execution.

**Downloaded artifact audit**
- ares raw captures: artifact #16719439347, 20 JSON files, ZIP SHA-256 `860505c178409195ed94705f2eb032fe39052f563a9d6053144790556c58734a`.
- Mesen2 raw captures: artifact #16720067199, 20 JSON files, ZIP SHA-256 `8fb30563c3dc7add6f4cbf28192b752443a6e9d15d9a4579680113eb32e5d42c`.
- Comparison artifact #16720276736, ZIP SHA-256 `581268de46f5a357db9a3a886672f151ad0a0bcd9bcd7591ff8f29e4870c6af1`; comparison JSON SHA-256 `a9ffbb0f0f8d29a84d2710b81609143ada0bc1a22f127f7488b42cee50d07034`.
- Each reference archive contains five scenario summaries and 15 per-cold-start captures. Independent validation found 5 × 3 × 2 = 30 raw runs; every observed byte sequence matched its expected sequence and the other reference for the same fixture. No mismatch/false positive was found within these fixtures.

| Scenario | ROM SHA-256 | Readback bytes |
|---|---|---|
| one-byte-control-read-address | `175855a09a7a7ae8170e2e8c157b7cbc93dfb13148d8f57f0212694af948b948` | `5A` |
| one-byte-control-write-address | `380a87697080ccd75afbccb988e294e03f25fbe192bf13e24a539016ca8ccef8` | `A5` |
| vram-back-to-back-readback | `ab2452f0f65435e8077a785f09196b40266108cb520f53ea43de7d32876340f6` | `12 34 56 78` |
| write-status-write-readback | `3fef637912a9bdbb7a6185be4ec85e7e04c9d6daf53e72a09b844395c9c0b5dc` | `A5 5A` |
| write-then-read | `1dd18e6a79bb12c162463007ffae221219928b862579a67d5e1396c2a3415885` | `A5` |

This evidence is strictly bounded to these five fixtures. Active VDP status flags, exhaustive multi-byte read-ahead, untested control/data aliases, internal phases/cadence and destructive-read SAMPLE coupling outside these fixtures remain UNKNOWN/NOT RUN and require `BlockUnresolved`. No universal VDP guarantee is inferred.


## 10. Owner acceptance and gate status at R4 disposition (14/12/2026)

The project owner instructed: “correções feitas, finalize a R4 alterando dados se necessário for via Pr e tenha liberdade de publicação na Main, habilite a ultima fase R5 para fechar o projeto e iniciar a programação em si”. This is recorded as explicit acceptance of the bounded N02 limitation described here, not as acceptance of untested behavior or a claim of physical fidelity.

The accepted scope is limited to the PSG 12T volume-latch diagnostic and five VDP readback fixtures. It does not cover active VDP status-flag clearing, exhaustive read-ahead, untested PSG registers/aliases, mapper/peripheral operations, external WAIT, device-side INT acknowledge, internal physical acceptance edges, integrated runtime or full-machine snapshot/restore. Each uncharacterized operation/profile remains `BlockUnresolved` as applicable. The ares 6/12 result remains a documented implementation divergence for the tested sequence. Gearsystem upstream compiler/build flags remain UNKNOWN.

At this R4 disposition, R4 was **CLOSED — APPROVED WITH ACCEPTED LIMITATIONS** and R5 was **IN PROGRESS — NOT APPROVED**. The BUS-A01/A04 findings remain confirmed and unrepaired; they were transferred to R5 with the objective criteria in `R4_R5_PRECONDITIONS_MATRIX_20261214.md`. This disposition does not itself approve a temporal candidate or authorize production CHRONOS/V2 code. The later R5 closeout records the current approval and conditions.

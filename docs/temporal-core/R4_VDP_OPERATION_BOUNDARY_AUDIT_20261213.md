# R4 — VDP operation-boundary source audit (SMS1 / 315-5124)

**Date:** 2026-12-13
**Gate:** R4 IN PROGRESS — NOT APPROVED
**Finding:** R4-N02 OPEN — HIGH / R5 PRECONDITION
**Main baseline:** `d24acfd58a46ec0da2d0b437ce9660526dd29ec6`
**Scope:** source-level comparison of SMS VDP data/control/status operations and pending-operation state. No emulator build, runtime ROM execution, physical hardware capture, or production code change is claimed.

## 1. Purpose and evidence policy

Continue the SMS1 operation × device × profile inventory after the PSG emulator-evidence stage. This increment isolates the VDP 315-5124 port operations that can apply state changes or queue work:

- data-port write ($BE / mirrored data class);
- first and second control-port bytes ($BF / mirrored control class);
- VRAM-read command and buffered data read;
- status read and its state-clearing effects;
- VRAM/CRAM write completion and pending-write state;
- snapshot/restore of pending VDP-side operations.

Evidence classes:

- **FACT:** a statement directly established by the cited normative source, within its stated scope.
- **OBSERVATION:** behavior visible in a pinned emulator implementation or prior software test result.
- **HYPOTHESIS/INFERENCE:** a bounded interpretation not directly established by the source.
- **UNKNOWN:** the available evidence does not establish the claim.

A pinned emulator implementation is not a hardware oracle. Do not promote method-call order, a software free-slot callback, or a saved field to a physical 315-5124 acceptance edge.

## 2. Pinned source set

| Source | Exact revision | Inspection | Status |
|---|---|---|---|
| Mesen2 SMS VDP | `SourMesen/Mesen2` commit `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`, `Core/SMS/SmsVdp.cpp` | `WritePort`, `ReadPort`, `Exec`, `ProcessVramAccess`, `ProcessVramWrite`, `Serialize` | SOURCE-ONLY |
| MAME SMS VDP | `mamedev/mame` commit `20d278a27f121c8ef0ca561622267775fa9cab9d`, `src/devices/video/315_5124.cpp` | `data_read`, `control_read`, `write_memory`, `data_write`, `control_write`, `device_start` state registration | SOURCE-ONLY |
| ares SMS VDP | `ares-emulator/ares` v148 commit `0aafd85789215e84e1e43415c07d4c88461b7899`, `ares/ms/cpu/memory.cpp`, `ares/ms/vdp/io.cpp` | `CPU::out`, `VDP::data`, `VDP::control`, `VDP::data` read, `VDP::status` | SOURCE-ONLY |
| SUN device-state contract | `SUN-V2/docs/sms/VDP_SMS1_001.md` at main baseline above | Existing port, command, buffer, status and integration limits | DOCUMENT REVIEW |
| SUN I/O decode evidence | `SUN-V2/docs/sms/SMS_IO_DECODE_EVIDENCE.md` at main baseline above | Software-visible ports and unresolved internal write edge | DOCUMENT REVIEW |
| Existing diagnostic observation | User-provided SMS VDP Test v1.31 comparison report | One-byte command-write address tests and other VDP test results | OBSERVATION; no new execution |

No Mesen2 or MAME binary was built or run for this increment. No source was copied into SUN.

## 3. Shared software-visible behavior

### 3.1 Two-byte control command

Both inspected implementations use a two-byte control-port sequence:

1. The first byte updates the low eight address bits and leaves a first-byte-pending/toggle state.
2. The second byte supplies the upper address bits and operation code.
3. Code 0 selects VRAM read; code 1 selects VRAM write; code 2 writes a VDP register; code 3 selects CRAM write.

This is an **OBSERVATION** from two pinned software implementations, consistent with the Sega Mark III Software Reference Manual's documented command interface. It does not identify when the 315-5124 physically captures either byte.

The existing SUN regression for the first control byte is narrower: it verifies low-address update without premature read-ahead/address increment. It does not establish the write-data acceptance edge.

### 3.2 Buffered data read

Both implementations return the old VDP read buffer, then load a new value from VRAM at the current address and increment the address. Both reset the two-byte control sequence on a normal data-port read.

Classification: **OBSERVATION** corroborated by two pinned implementations and the reverse-engineering VDP notes. The exact relationship among CPU I/O SAMPLE, buffer replacement and address increment remains **UNKNOWN** for the physical 315-5124.

### 3.3 Status read

Both implementations treat a normal status read as destructive state access rather than a pure peek:

- Mesen2 composes the status byte, clears vertical-blank and scanline IRQ pending state, clears sprite overflow/collision, resets the control-byte toggle and overflow index, and updates IRQ state.
- MAME first resolves pending status flags, returns the status byte, then clears the pending control-write latch, HINT occurrence and status flags, and clears the asserted INT line where applicable.

Sega's Mark III Software Reference Manual documents that reading status clears the VDP interrupt request. The more detailed flag-clearing behavior above is an **OBSERVATION** of the pinned implementations / reverse-engineering notes. The physical sample-versus-clear edge and exact set of silicon-side flags cleared remain **UNKNOWN**.

Do not conflate the CPU's returned status SAMPLE with the VDP's destructive state COMMIT.

## 4. Material implementation divergence: data writes

### 4.1 Mesen2 pending-slot model

At the pinned Mesen2 revision:

- A data-port write resets the control-byte toggle and loads the VDP buffer with the written byte.
- For SMS VRAM/CRAM modes, it records `_writePending` rather than applying the memory/palette mutation in `WritePort()`.
- `SmsVdp::Exec()` calls `ProcessVramAccess()` only in modeled CPU-available VDP slots.
- `ProcessVramAccess()` dispatches the pending write to `ProcessVramWrite()`; that function mutates VRAM/CRAM, increments the address and clears `_writePending`.
- The source itself contains a TODO questioning behavior when a new data write arrives while a previous write is still pending.

This is a software **OBSERVATION** of Mesen2's scheduling model. Its available-slot callback is not evidence of a physical silicon acceptance edge.

### 4.2 MAME synchronous-handler model

At the pinned MAME revision:

- `data_write()` clears the pending control-byte latch, calls `write_memory(data)`, then increments the address.
- `write_memory()` updates VRAM or CRAM synchronously in that handler and loads the data buffer with the written byte.
- There is no corresponding pending VRAM/CRAM data-write queue in the inspected SMS VDP path.
- The two-byte control sequence is also handled synchronously; a completed code-0 command fills the read buffer and increments the address in `control_write()`.

This is a software **OBSERVATION** of MAME's callback model. It does not prove that physical VRAM/CRAM changes at the CPU callback instant. MAME's broader scheduler/device synchronization is not equivalent to a measured 315-5124 latch edge.

### 4.3 Consequence

The two references do not provide a common internal event that can safely be named as the physical VDP write COMMIT:

| Question | Mesen2 observation | MAME observation | R4 classification |
|---|---|---|---|
| Data-port buffer update | At `WritePort()` | In `write_memory()` called by `data_write()` | OBSERVATION |
| VRAM/CRAM mutation | Deferred to a modeled available VDP slot | Synchronous in the data-write handler | OBSERVATION / divergent models |
| Address increment | When pending write is processed | In `data_write()` after `write_memory()` | OBSERVATION |
| Back-to-back data write while prior write pending | Explicit TODO; behavior not resolved by source comment | Each handler applies its write synchronously | UNKNOWN for hardware; discriminating test required |
| Write followed by status/control/data access before a free slot | Pending state may interact with subsequent operations | No equivalent queued data-write state | UNKNOWN for hardware |
| Physical WR-to-315-5124 acceptance edge | Not established | Not established | UNKNOWN / BLOCKED |

**Adversarial conclusion:** choosing Mesen2's next free slot or MAME's synchronous handler as the production COMMIT event would select an emulator's internal scheduling abstraction, not a demonstrated hardware boundary. Neither reference currently closes R4-N02 for VDP writes.


## 4.4 Third pinned implementation: ares v148

A third independently maintained implementation was inspected at ares v148 commit `0aafd85789215e84e1e43415c07d4c88461b7899`:

- `ares/ms/cpu/memory.cpp`: `CPU::out()` dispatches VDP data writes when `(address & 0xc1) == 0x80`, and control writes when `(address & 0xc1) == 0x81`.
- `ares/ms/vdp/io.cpp`: `VDP::data(n8)` clears the control toggle, loads `latch.vram`, immediately writes VRAM for code 0..2 or SMS CRAM for code 3, and increments `io.address`.
- The same file's `VDP::control(n8)` latches the first byte; the second byte updates address/code and performs the read-buffer prefetch for code 0.
- `VDP::status()` returns the composed status byte, clears the overflow index, collision, overflow, frame and line pending flags, then polls IRQ state.

This is a pinned **OBSERVATION** about ares's software state transition. The VDP data method has no explicit CPU timestamp parameter in this call path; the method call must not be promoted to a physical 315-5124 acceptance edge.

### Three-implementation comparison

| Operation | Mesen2 (pinned) | MAME (pinned) | ares v148 (pinned) | Classification |
|---|---|---|---|---|
| Data-port write: buffer | Updated in `WritePort()` | Loaded by `write_memory()` | Loaded by `VDP::data()` | OBSERVATION |
| VRAM/CRAM mutation | Deferred to modeled CPU-available slot | Synchronous in `data_write()` path | Synchronous in `VDP::data()` path | Two software models; physical edge UNKNOWN |
| Address increment | When queued write is processed | In `data_write()` handler | In `VDP::data()` handler | OBSERVATION |
| Back-to-back write with pending write | Source TODO leaves behavior unresolved | Handler applies each write | Handler applies each write | UNKNOWN for hardware |
| Status-read destructive effects | Clears VBlank/HINT/sprite status and updates IRQ | Clears pending status/IRQ state in handler | Clears overflow/collision/frame/line pending and polls IRQ | OBSERVATION; exact silicon SAMPLE/COMMIT relation UNKNOWN |

The MAME and ares source paths agree on synchronous software mutation, while Mesen2 models a queued CPU-slot mutation. This is **not a vote** and does not establish that the physical VDP is synchronous or queued. It narrows the software implementation comparison and makes VDP-W03/W04/W05 the highest-value runtime discriminants.

### Updated next actions

1. Keep the existing original SUN ROM fixtures and manifests unchanged as the common stimulus corpus.
2. Add a disposable ares v148 runtime trace alongside the planned Mesen2 trace; pin exact commit, build identity, SMS1 model/region, BIOS/reset path and ROM SHA.
3. Capture separate events for CPU I/O dispatch, control-toggle/address/code changes, VDP buffer update, VRAM/CRAM mutation, address increment, status effects and readback. Do not collapse these into one callback timestamp.
4. Run VDP-W03, VDP-W04 and VDP-W05 first, with at least three cold starts each. Then run W01/W02/R01/C01/S01. VDP-SNAP01 remains unimplemented until the harness can stop and restore at named internal states.
5. Only after runtime traces identify a stable observable compatibility event may a software COMMIT event be proposed. Physical silicon timing remains UNKNOWN absent direct measurement or primary device timing specification.

**New source status:** ares v148 source inspection PASS for the named functions at the exact commit. ares VDP ROM runtime differential remains NOT RUN. No ares source is copied into SUN.


## 4.5 VDP access-rate evidence — throughput constraint, not COMMIT edge

The external documentation adds a useful constraint for designing the next fixtures, but it does not resolve the internal 315-5124 write edge:

- **FACT — Sega Mark III Software Reference Manual Rev. 1, page 12:** VDP accesses must be separated by 16 Z80A T-states during VBlank and 29 Z80A T-states during active video. The manual explicitly applies the constraint to VRAM, CRAM and internal VDP registers, and says consecutive IN/OUT instructions must be separated by at least a NOP. This is a host-visible minimum access interval; it does not state the internal latch/VRAM acceptance edge. [Manual scan/OCR](https://www.shadow-eclipse.net/tipus_manuals/consoles/sega/Sega%20Master%20System%203%20Manual.pdf#page=13).
- **OBSERVATION — SMS Power forum, 2014 test reported in the 2016 VDP Timing Constraints discussion:** the contributor reports corruption for VRAM/CRAM writes faster than 26 Z80 cycles, while address-register writes did not show the same problem. The post does not identify a complete board/ASIC/region profile or publish raw traces, so it cannot override the Sega manual or be generalized to all SMS1 revisions. [Discussion](https://www.smspower.org/forums/16298-VDPTimingConstraints).
- A separate 2003 SMS Power discussion quotes the 29T active-display rule for VRAM, CRAM and register access and references a test on an SMS2. Keep profile identity explicit; the Mark III manual remains the direct normative source for 16T/29T.

### Consequence for the existing SUN fixtures

The current `build_sms1_vdp_diag.py` helper emits each `OUT (C),A` through `LD BC,nn` (10T), `LD A,n` (7T) and `OUT (C),A` (12T). For adjacent calls in `vram-back-to-back`, the OUT instruction start-to-start interval is therefore **29 T-states**, with 17 T-states from the end of one OUT to the start of the next. This is not an immediately adjacent OUT stream and is not a minimum-possible Z80 spacing fixture.

The ROM does not program a known display-enable/VDP mode or synchronize the first write to a measured active-display phase. Consequently, the current VDP-W03 result is only a deterministic 29T CPU-stimulus sequence; it does not test the 16T VBlank case, the 29T active-display case under controlled phase, the reported 26T corruption threshold, or a physical acceptance edge.

### Required fixture refinement

1. Preserve the existing ROM/hash as the baseline stimulus; do not silently change its meaning.
2. Add separate explicitly named spacing variants for the documented 16T and 29T intervals, plus a clearly labelled below-limit stress case only where the VDP display state and phase are controlled.
3. Record OUT start-to-start and end-to-start intervals separately; include the exact instruction sequence and manifest calculation.
4. Add an active-display synchronization preamble and a blanking/display-disabled control only after their VDP register state, region and line/phase synchronization are independently validated.
5. Treat any corruption threshold as a functional throughput observation. It can constrain a compatibility model's safe write cadence but cannot identify the physical internal latch edge or irreversible COMMIT instant.

**Classification:** the manual's 16T/29T software access limits are normative within its Mark III manual scope; the 26T/28T forum values are OBSERVATIONS with incomplete profile/provenance. None closes R4-N02.

## 5. Pending operations and save-state implications

Mesen2 serializes the VDP's `_readPending` and `_writePending` flags, along with address, code, control toggle, VDP buffer, VRAM/CRAM, cycle/scanline state and related rendering state. This is an **OBSERVATION** about Mesen2's own save-state model.

MAME registers the VDP address/mode, buffer, pending control-write latch and other VDP state for save states. Its inspected SMS data-write path applies VRAM/CRAM synchronously and does not require a corresponding queued data-write flag.

These models are not directly snapshot-equivalent. A save-state field proves only that the emulator preserves its own internal representation; it does not prove which state is physically pending in SMS1.

For SUN, any future composite snapshot must preserve the exact distinction between:
- first control byte accepted but second byte not yet accepted;
- complete command selected but read-ahead not yet applied;
- data byte sampled/held but VRAM/CRAM mutation not yet committed;
- write effect applied and address advanced;
- status byte sampled and destructive status effects applied.

If a supported cut cannot distinguish these states, the relevant snapshot/restore interval remains unsupported under R1. Do not serialize a guessed state as if it were a proven physical phase.

## 6. Discriminating test matrix required next

The following are **test requirements**, not results. Use a deterministic reset point, fixed ROM SHA-256, exact SMS1 profile/revision, and a trace that records CPU I/O cycle completion, device callback, state transition, resulting readback and first visible consequence separately.

| ID | Stimulus | State to observe | Purpose |
|---|---|---|---|
| VDP-W01 | One VRAM data write at controlled active-display phase offsets | Buffer, address, VRAM readback, pending/visible memory | Distinguish immediate handler from queued-slot behavior |
| VDP-W02 | One CRAM data write at the same phase offsets | Buffer, address, CRAM readback, first affected output pixel | Keep CRAM effects separate from VRAM |
| VDP-W03 | Two or more data writes with the minimum legal CPU spacing | Every byte, address, buffer and memory result | Resolve the Mesen2 pending-write TODO without assuming the hardware follows either implementation |
| VDP-W04 | Data write followed by status read before/around the next available VDP slot | Status, pending write, buffer, address, memory | Detect interaction between destructive status read and pending write |
| VDP-W05 | Data write followed by control first/second byte and by data read | Toggle, command code, address, buffer, VRAM/CRAM | Detect reordering, cancellation or lost effects |
| VDP-R01 | Complete VRAM-read command followed by consecutive data reads | Old buffer, prefetched byte, address after each operation | Confirm software-visible read-ahead sequence |
| VDP-C01 | First control byte only; status read; second control byte | Low address, toggle, code, read buffer and address | Preserve the already documented one-byte command boundary |
| VDP-S01 | Status read with independently pending VINT, HINT and sprite flags | Returned byte, each pending flag, INT line | Separate SAMPLE from each destructive state effect |
| VDP-SNAP01 | Snapshot/restore before and after each pending/applied state above | Full VDP state plus bus transaction ledger | Detect duplicate, omitted or reordered effects |

For emulator differential, pin at least two independently developed SMS1-capable implementations and record their exact profile, region, source revision, build identity and trace clock. A result where references disagree is a valid **OBSERVATION** and a reason to retain UNKNOWN; do not majority-vote software implementations into hardware truth.

The user-provided VDP Test v1.31 result remains useful for functional regression: it records two one-byte control-write address failures in the compared Sega Emulator build and ares passing those cases. It does not measure the 315-5124 data-write acceptance edge, pending-slot behavior or a physical bus timestamp.

## 7. R4-N02 disposition

- **Z80 envelope:** WR deactivation remains the R1 memory-write envelope where applicable. It is not a universal internal 315-5124 acceptance edge.
- **VDP data/control write COMMIT:** **UNKNOWN / BLOCKED**. No device-specific compatibility event is selected.
- **VDP status read:** destructive status effects are software-visible/documented, but physical SAMPLE/clear coincidence remains **UNKNOWN**.
- **VDP data read:** buffered return/prefetch/address increment are OBSERVATION-backed; their physical internal ordering relative to CPU SAMPLE remains **UNKNOWN**.
- **Irreversibility:** no VDP operation in this audit receives a physical irreversible-boundary timestamp.
- **A(E):** remains a separate global admission rule. This VDP source audit does not calculate or replace the complete participant frontier.
- **R4:** IN PROGRESS — NOT APPROVED.
- **R5:** BLOCKED.
- **Production CHRONOS/V2:** NOT AUTHORIZED.

### Smallest next actions

1. Build the disposable VDP diagnostic fixture set for VDP-W01 through VDP-SNAP01; do not modify production code.
2. Run the same fixtures against pinned Mesen2 and MAME (or another independently developed SMS1-capable reference with a verified profile), recording per-implementation traces. Source-only MAME remains source-only until a runtime run is explicitly completed.
3. Compare the traces with the existing SUN device-state API and the SMS VDP Test v1.31 cases; record every divergence and non-comparable field.
4. Only if a bounded compatibility event is consistently discriminated, propose it as a software compatibility event with explicit limitations. Otherwise keep VDP writes blocked.
5. After this VDP operation pass, continue the R4 bus transaction resumability/exactly-once and pending-transaction restore/replay review.

## 8. References

- Sega, *Software Reference Manual for the SEGA Mark III Console*, Rev. 1, VDP programming and I/O port sections: https://segaretro.org/images/d/d6/SoftwareReferenceManualForSegaMarkIIIEU.pdf
- Zilog, *Z80 CPU User Manual* UM008011-0816, I/O machine-cycle timing: https://www.zilog.com/docs/z80/um008011-0816.pdf
- Charles MacDonald, *Sega Master System VDP documentation*, repository commit `b7615f379f6685788a42100d71ba9474e82f783e`: https://github.com/franckverrot/EmulationResources/blob/b7615f379f6685788a42100d71ba9474e82f783e/consoles/sms-gg/Sega%20Master%20System%20VDP%20documentation.txt
- Mesen2 `SmsVdp.cpp`, pinned commit `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`: https://github.com/SourMesen/Mesen2/blob/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/Core/SMS/SmsVdp.cpp
- MAME `315_5124.cpp`, pinned commit `20d278a27f121c8ef0ca561622267775fa9cab9d`: https://github.com/mamedev/mame/blob/20d278a27f121c8ef0ca561622267775fa9cab9d/src/devices/video/315_5124.cpp
- SUN V2 device-state core: `SUN-V2/docs/sms/VDP_SMS1_001.md`
- SUN V2 I/O decode ledger: `SUN-V2/docs/sms/SMS_IO_DECODE_EVIDENCE.md`
- SUN V2 Mesen2 comparative audit: `SUN-V2/docs/temporal-core/R4_MESEN2_COMPARATIVE_AUDIT.md`
- User-provided VDP test comparison: `comparativo_de_testes_vdp_sega_emulator_vs_ares.md`

## 9. Validation record

- Source inspection at exact Mesen2, MAME and ares v148 commits: **PASS** for the functions listed in Section 2.
- SUN V2 production Rust changes: **NONE**.
- R1/R2 changes: **NONE**.
- Mesen2 build/runtime differential: **NOT RUN**.
- MAME build/runtime differential: **NOT RUN**.
- ares v148 build/runtime VDP differential: **NOT RUN**.
- SMS VDP Test v1.31 re-execution: **NOT RUN**.
- Physical SMS1/315-5124 capture: **NOT RUN**.
- Documentation patch hygiene and PR CI: pending exact branch/HEAD validation.

This document records a bounded source audit and a test plan. It does not close R4-N02, select a temporal candidate, or authorize VDP I/O integration.


## 10. Runtime differential addendum — 14/12/2026

The previously listed Mesen2/ares runtime items were NOT RUN at the time of the 13/12 source audit. They are now executed for the bounded fixture subset below; this addendum supersedes those NOT RUN entries only for these named cases.

- Workflow: [#49217162916](https://github.com/leonardo201800478/SUN/actions/runs/49217162916), exact SUN HEAD `e559ebd6256c50fac93be93773ad786cc9e717c3`.
- Mesen2 2.1.1 commit `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`; ares v148 commit `0aafd85789215e84e1e43415c07d4c88461b7899`.
- Five exact-ROM scenarios, three cold starts per scenario per reference: `vram-back-to-back-readback`, `write-status-write-readback`, `one-byte-control-read-address`, `one-byte-control-write-address`, `write-then-read`. All five comparison statuses PASS; exact ROM hashes and artifact digests are in [R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md](R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md).
- Mesen2 artifact #16719272173 (SHA-256 `bfdf09315cd0e4ae3f7cd4c8081c54b713fdcc4c80f7ec8c2e2104ae7dcbf5e0`); ares artifact #16718997336 (SHA-256 `daef7ef19b3169219e0ecede9a9b52ab86a39306cf76b5da96deda80cc4f9a01`); comparison artifact #16719666174 (SHA-256 `2f57761e70606c002eb8e7d0939e891e61daa57687b08b21d8e0f1f5e481a91d`).
- The cached Mesen2/ares binaries were reused; runtime dependencies were installed on cache hits. No emulator rebuild was performed in this run.

**Interpretation:** Mesen2's pending-write model and ares's synchronous handler produce matching software-visible results for the selected sequences. This does not make their internal models identical and does not establish the physical 315-5124 acceptance edge. The VDP fixture OUT starts are 29T apart, not adjacent OUT instructions or a minimum-spacing stress test. The status interleave case does not raise active VINT/HINT/sprite flags; it does not validate destructive clearing. The write-then-read case is not an exhaustive multi-byte read-ahead campaign.

**MAME:** SOURCE-ONLY / NOT BUILT / NOT RUN. The inspected MAME handler is in the same synchronous implementation class as ares for this question. No third runtime build was justified by the present discriminant; if a future test separates these paths, compile only the SMS1 driver/machine target.

**Updated disposition:** selected VDP software-visible read/write/control sequences are OBSERVATION-backed; internal acceptance and destructive-read timing remain UNKNOWN. N02 is a candidate for PASS WITH ACCEPTED LIMITATION pending owner acceptance. R4 remains NOT APPROVED; R5 BLOCKED. No production integration is authorized.


## 11. Ares binary portability qualification — 14/12/2026

The PASS comparison in #49217162916 used a cached ares binary that subsequently terminated with SIGILL (exit 132) on another runner in #49217630918. Pinned ares v148 CMake defaults `ARES_BUILD_LOCAL=ON` and applies `-march=native` in Release builds; the old cache key omitted CPU baseline. The #49217162916 ares result is therefore a runner-local OBSERVATION, not portable-artifact acceptance.

The workflow now forces `ARES_BUILD_LOCAL=OFF` and `ARES_ENABLE_MINIMUM_CPU=ON` (x86-64-v2), adds the baseline/toolchain to the cache key, and archives a build identity plus dynamic dependency manifest. The portable rebuild and VDP differential are PENDING. Until they pass, the five-fixture VDP result remains provisional for cross-runner reuse.


## 12. Final portable runtime qualification — 14/12/2026

The pending portable rerun from section 11 is complete. [Run #49218763768](https://github.com/leonardo201800478/SUN/actions/runs/49218763768), exact SUN HEAD `fef5cba24c9a46bf74f112b06fde2bfaa7463931`, PASS for all five selected fixtures in Mesen2 2.1.1 and ares v148, three cold starts per scenario. ares was the x86-64-v2 binary from artifact #16719726694 (binary SHA-256 `d84f19ea5da36682efcdb646373d2dbc4aabffb2412332e1280695da7e82744e`); the run validated the manifest/hash, skipped build steps and migrated the cache to `cmake331-ninja113`. Mesen2 was also a cache hit.

The earlier `-march=native` cached binary and its #492171 result remain runner-local and are superseded for portable reference use. The final artifacts and build identity are recorded in the N02 disposition document. The five selected software-visible results are now portable/reproducible for the pinned build; physical 315-5124 acceptance edges, active status-flag clearing, exhaustive read-ahead and other untested cases remain UNKNOWN/NOT RUN.

Final SUN V2 CI run #49218763789 at the same code SHA passed the aggregate required status. Rust workspace regression was SKIPPED because no Rust source changed; it is not reported as PASS.

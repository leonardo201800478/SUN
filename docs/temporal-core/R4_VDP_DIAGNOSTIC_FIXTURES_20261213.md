# R4 — SMS1 VDP diagnostic fixture set 001

**Date:** 2026-12-13
**Status:** GENERATOR AND STATIC TESTS ADDED; REFERENCE RUNTIME NOT RUN
**Gate:** R4 IN PROGRESS — NOT APPROVED
**Related:** [R4 VDP operation-boundary source audit](https://github.com/leonardo201800478/SUN/pull/1685), PR #1685
**Profile:** SMS1 NTSC-U / VDP 315-5124
**Branch baseline:** `d24acfd58a46ec0da2d0b437ce9660526dd29ec6`

## 1. Deliverables

- Generator: `SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py`
- Tests: `SUN-V2/tools/vdp-reference/test_build_sms1_vdp_diag.py`
- Usage: `SUN-V2/tools/vdp-reference/README.md`
- Generated ROMs and JSON manifests: local only, default output `SUN-V2/tests/roms/`, never committed.

The generator is original SUN-authored stimulus and uses only the Python standard library. It emits a 32 KiB SMS ROM with a `TMR SEGA` header and checksum, a stable PC=$0200 scenario marker, a manifest SHA-256, and an ordered list of Z80 I/O events.

## 2. Scenario mapping

| Fixture | Stimulus | R4 audit question | Coverage |
|---|---|---|---|
| VDP-W01 | VRAM write, two bytes | Data-port write path and address advancement | Base stimulus |
| VDP-W02 | CRAM write, three bytes | CRAM versus VRAM path | Base stimulus |
| VDP-W03 | Four consecutive VRAM data writes | Multiple writes at 29 T-states OUT-start-to-OUT-start in the current builder | Base stimulus; not a minimum-possible Z80 interval or phase sweep |
| VDP-W04 | Write, status read, write | Status read interleaved with data writes | Base stimulus |
| VDP-W05 | Write, new VRAM read command, two data reads | Write/control/read interaction | Base stimulus |
| VDP-R01 | VRAM read command, three data reads | Buffered return, prefetch and address sequence | Base stimulus |
| VDP-C01 | First control byte, status read, second byte | Control-byte toggle reset/command interpretation | Base stimulus |
| VDP-WRAP01 | Write at $3FFF followed by another byte | Address wrap at 14-bit boundary | Base stimulus |
| VDP-S01 | Two consecutive status reads | Destructive status-read behavior | Base stimulus only; flags are not independently raised by this ROM |
| VDP-SNAP01 | Snapshot before/after pending/applied operation states | Exactly-once restore/replay | Local typed `SmsVdpSnapshotV1` v1 round-trip and pending-control continuation implemented; external reference harness and exactly-once machine/bus replay NOT IMPLEMENTED |

The fixture IDs map to the requirements in the VDP source audit. They do not claim those requirements have passed.

## 3. Generated instruction and trace contract

The builder emits only a small Z80 subset:

- `DI`, `LD SP,nn`, `JP nn`, `LD BC,nn`, `LD A,n`;
- `OUT (C),A` for VDP data/control writes;
- `IN A,(C)` for VDP data/status reads;
- `LD (nn),A` to preserve returned bytes in RAM;
- `HALT`.

The manifest records:
- operation kind (IN/OUT), stage label and full 16-bit I/O address;
- OUT data byte or IN result-store address;
- ROM offset of the I/O instruction;
- instruction start/end T-states relative to the $0200 marker;
- total program T-states, scenario identity and ROM SHA-256.

The manifest deliberately does not name a physical SAMPLE or COMMIT edge. The Z80 instruction boundary is not the 315-5124 internal acceptance boundary.

## 4. Static validation

The test module validates:
- all nine scenarios build deterministically;
- SMS ROM size, header signature, region/checksum byte and checksum;
- manifest SHA-256 and ordered event timestamps;
- exact command bytes for VRAM and CRAM;
- immediate back-to-back write sequence;
- status read placement between writes/control bytes;
- three consecutive data reads and unique RAM storage slots;
- wrap fixture address command;
- generated machine-code I/O schedule against manifest events;
- injected IN values are stored at the declared RAM locations.

These tests establish generator correctness for the emitted subset and manifest. They do not validate Z80 silicon timing, the VDP, or any emulator implementation.

## 5. Reference execution plan

The next runtime increment must be performed only in disposable, pinned reference builds:

1. Pin Mesen2 and MAME (or another independently developed SMS1 reference) to exact commits and record binary SHA-256.
2. Run each fixture from a cold start with BIOS state, SMS1 profile and region explicitly recorded.
3. Instrument separately: CPU I/O callback entry/exit, VDP command latch, data buffer, pending-write state, VRAM/CRAM mutation, address increment, status flags and first observable readback.
4. Capture raw event traces and the exact ROM/manifest hashes. Do not infer internal event order from screenshots or host PCM.
5. Repeat each fixture at least three cold starts to distinguish deterministic behavior from harness noise.
6. Run VDP-W03/W04/W05 as first priority because the source audit found a pending-write model in Mesen2 and a synchronous handler in MAME.
7. Use VDP-R01/C01/S01 as separate read-side discriminants; do not combine them into a generic port test.
8. The V2 VDP core now has an in-memory device-local `SmsVdpSnapshotV1` with atomic validation-before-restore. The external reference harness must still stop at named internal states and compare uninterrupted versus restored traces; until that exists, VDP-SNAP01's differential/exactly-once replay acceptance remains NOT IMPLEMENTED.

The base ROMs are not phase-sweep fixtures. A separate, controlled delay/phase generator should be added only after the first callback-level traces identify useful discriminating intervals. Do not assume a VDP free slot or display phase before the evidence defines it.

## 6. Current result and limits

- Generator source added: **PASS — source publication only**.
- Static Python tests: **PENDING CI** at PR HEAD.
- ROM generation in clean temporary output: **PENDING CI**.
- Mesen2 runtime differential: **NOT RUN**.
- MAME runtime differential: **NOT RUN**.
- SMS VDP Test v1.31 re-execution: **NOT RUN**.
- Physical SMS1/315-5124 capture: **NOT RUN**.
- SUN V2 production integration: **NOT AUTHORIZED**.
- VDP data/control write acceptance edge: **UNKNOWN / BLOCKED**.
- R4-N02: **OPEN / HIGH**.
- R4: **IN PROGRESS — NOT APPROVED**.
- R5: **BLOCKED**.

No production Rust, CHRONOS, R1, R2, V1, GUI, audio, or scheduler source is changed by this fixture increment.


## 7. Access-rate and phase limitation addendum — 13/12/2026

The current builder emits each OUT as `LD BC,nn` (10T), `LD A,n` (7T), then `OUT (C),A` (12T). Consecutive data writes therefore begin 29 T-states apart (17 T from the prior OUT end to the next OUT start). The phrase “back-to-back” means no additional I/O operation or explicit delay is inserted; it does not mean adjacent OUT instructions or minimum hardware spacing.

The Sega Mark III Software Reference Manual Rev. 1 gives 16T during VBlank and 29T during active video as software access intervals. SMS Power's 26T forum report is an OBSERVATION with incomplete board/profile provenance. None identifies the internal 315-5124 acceptance edge. The present ROM does not establish display-enabled state or synchronize to a measured active-display phase; its 29T trace is a deterministic CPU stimulus only.

Do not alter the existing baseline ROM bytes. A follow-up fixture increment should add separately named 16T/29T cadence variants and a below-limit stress case only after display state/phase synchronization is validated. Record OUT start-to-start and end-to-start independently. Corruption/readback loss is a throughput observation, not proof of COMMIT timing.


## 8. Selected runtime fixture results — 14/12/2026

Workflow [#49217162916](https://github.com/leonardo201800478/SUN/actions/runs/49217162916) executed the following subset against pinned Mesen2 2.1.1 and ares v148, with three independent cold starts per scenario and per emulator:

- `vram-back-to-back-readback` — PASS
- `write-status-write-readback` — PASS
- `one-byte-control-read-address` — PASS
- `one-byte-control-write-address` — PASS
- `write-then-read` — PASS

The exact ROM SHA-256 values, emulator commits and artifact digests are recorded in [R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md](R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md).

This is a selected runtime subset, not completion of all nine generated scenarios. The following remain NOT RUN in the differential comparator: `control-first-status-second`, exhaustive `read-ahead`, `vram-wrap`, `cram-write`, active-flag `status-repeat`, and VDP snapshot/restore. Static generator tests do not turn these into runtime PASS. The current write cadence is 29T start-to-start; no active-display phase sweep or below-limit stress case was executed.

All outputs are emulator software-visible OBSERVATIONS. No physical 315-5124 edge or real-device snapshot guarantee is established. N02 candidate disposition and remaining limits are in the linked closeout document.


## 9. Portable ares rerun required — 14/12/2026

Although #49217162916 passed the selected fixtures, its cached ares executable was built with `-march=native` and later produced SIGILL on another runner (#49217630918). The fixture outputs remain a runner-local observation; they are not the final portable reference result. The workflow now rebuilds ares with `ARES_BUILD_LOCAL=OFF` and `ARES_ENABLE_MINIMUM_CPU=ON` (x86-64-v2), with a new cache identity. Re-run all five fixtures and three cold starts per reference before treating the VDP differential as final R4 evidence.


## 10. Final portable fixture result — 14/12/2026

The five selected runtime fixtures were rerun in [#49218763768](https://github.com/leonardo201800478/SUN/actions/runs/49218763768) at exact SUN HEAD `fef5cba24c9a46bf74f112b06fde2bfaa7463931`. All five PASS in Mesen2 2.1.1 and ares v148, three cold starts per scenario. The ares binary was the x86-64-v2 portable artifact #16719726694; its manifest and binary SHA-256 were validated from cache, and the run skipped compilation. The cache was migrated to the `cmake331-ninja113` key. Mesen2 was also reused from cache.

This resolves the portability qualification in section 9. It does not expand the runtime subset: `control-first-status-second`, exhaustive `read-ahead`, `vram-wrap`, `cram-write`, active-flag `status-repeat` and VDP snapshot/restore remain NOT RUN. Static generator tests remain distinct from runtime PASS. No physical hardware edge is established.

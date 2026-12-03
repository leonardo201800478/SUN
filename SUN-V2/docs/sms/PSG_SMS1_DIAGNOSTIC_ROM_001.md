# SMS1 PSG — diagnostic ROM generator 001

**Date:** 2026-12-03
**Status:** GENERATOR / STATIC VALIDATION PASS — EMULATOR EXECUTION NOT RUN
**Target:** SMS1 NTSC-U, integrated PSG in VDP 315-5124
**Source plan:** PSG_SMS1_DIFFERENTIAL_EXECUTION_PLAN_001.md
**Local output:** SUN-V2/tests/roms/ (Git-ignored)

## 1. Deliverables

- Generator: SUN-V2/tools/psg-reference/build_sms1_psg_diag.py
- Unit tests: SUN-V2/tools/psg-reference/test_build_sms1_psg_diag.py
- Usage: SUN-V2/tools/psg-reference/README.md
- The exact generator/test source revision is pinned by the PR HEAD and CI run; sample ROM SHA-256 values below are content hashes of generated binaries.

The generator uses only Python's standard library and emits original SUN-authored Z80 code. It does not copy third-party diagnostic ROM data.

## 2. ROM format and synchronization

- 32 KiB, mapperless image.
- SMS header signature TMR SEGA at $7FF0; region/size byte 0x42 (SMS export, 32 KiB).
- Reset vector at $0000 jumps to bootstrap $0100.
- Bootstrap disables interrupts, sets SP=$DFF0, then jumps to scenario entry $0200.
- $0200 is the stable synchronization marker in instrumented traces. The manifest records every OUT (C),A instruction's ROM offset and start/end T-states relative to this entry.
- These T-states describe Z80 instruction boundaries only. They do not claim the physical PSG latch edge or a particular internal commit subphase.
- BIOS must be disabled/absent, or independently verified to have made no earlier PSG writes, for both first-data scenarios.
- reset-first-data uses the same ROM bytes as cold-start but a distinct manifest reset procedure; the harness must execute and record the emulator reset/software-init path. The ROM cannot trigger or identify the internal reset implementation.

## 3. Scenario isolation

Each invocation emits one scenario image so phase-sensitive fixtures can start from the same cold state:

| Scenario | Parameter | Purpose |
|---|---|---|
| cold-start | none | First data byte before any latch byte; selected-register discriminator |
| reset-first-data | none | Same first-data bytes after an explicit emulator reset/software-init path; distinct manifest reset procedure |
| volume-data | none | Data-byte writes after selecting tone-0 attenuation |
| address-matrix | none | $40-$7F aliases, B high-byte variants, $C0/$C1 negative controls |
| tone-period | 0, 1, 2, 3, 0x3FF | Tone-0 boundary/ordinary period cases, one ROM per value |
| tone2-boundaries | none | Tone-2-derived noise active while Tone-2 periods 0, 1 and 2 are written |
| noise-control | E0, E1, E2, E4, E5, E6 | Fixed periodic/white noise settings, one ROM per value |
| tone2-steady | E3, E7 | Tone-2-derived periodic/white noise steady state |
| tone2-rewrite | gap 18–4096 T-states | Tone-2 rewrite while Tone-2-derived noise is active |
| noise-control-rewrite | gap 18–4096 T-states | Rewrite the same noise control at a controlled offset |

For the candidate Tone-2 period 64 model, the full candidate 2 * N * 16 interval is 2048 T-states. Generate gaps 18 through 2065 inclusive, one ROM per cold-start run. The OUT instruction start gap is the supplied gap plus 17 T-states for the following LD BC,nn and LD A,n instructions. The same 2048-gap batch is available for noise-control rewrites. These are explicit software stimulus schedules, not physical latch-time claims.

For each fixed-noise mode, continue the instrumented reference run after the ROM enters HALT until at least 65,536 LFSR shifts are captured or a complete repeated state cycle is established. The ROM's initial delay loop is not a full-cycle capture guarantee.

## 4. Static validation

Local validation on the generated source:

- Previous generator revision: 12/12 static tests PASS, including the 162-write address-matrix opcode-subset check. The reset-first-data, Tone-2 boundary and noise-control batch additions are pending final CI on this PR HEAD. This is builder bytecode validation, not ares/MAME or hardware evidence.
- ROM image size: 32,768 bytes.
- Header signature and size/region byte: PASS.
- Header checksum: PASS.
- SHA-256/manifest consistency: PASS.
- Reset/bootstrap/test-entry addresses: PASS.
- Address/high-byte matrix coverage: PASS.
- Cold-start/reset first-write, Tone-2 boundary and noise-control batch checks: PENDING final CI.
- Tone/noise/Tone-2 scenario definitions: present; final static validation pending.
- Exact 2048-gap T-state padding: previous Tone-2 range PASS; noise-control batch path pending final CI.

These results validate the generator and ROM structure only. They do not validate ares, MAME or physical hardware.

## 5. Sample generated images

All samples below are 32 KiB and were generated with the same script version. SHA-256 values are reproduced in the local JSON manifests.

| Scenario | SHA-256 |
|---|---|
| cold-start | 0acb844e893b19dbb1fc0c09697fc7625d4d11cb6565891dbb71d6a5d6d485e7 |
| reset-first-data (same ROM bytes) | 0acb844e893b19dbb1fc0c09697fc7625d4d11cb6565891dbb71d6a5d6d485e7 |
| volume-data | 8f96f7c92119acc11af84b04baec3fffca018bac774d0faded27b844860b04b5 |
| address-matrix | 4a2921018121c8aea099a04596983ba132141478acd6914b94517929f5bc6d5d |
| tone-period 0 | 45ef99f4c9337b1fd3e2403b810cb12b81b8df2cdb4e642aab7efa8dc38cc1f4 |
| tone-period 1 | 89a457db90bc826e61f3b630e63c0218d2d3c719fe72510f863dfe3e52a12829 |
| tone-period 2 | 168b1923027f45fc6e274d01fbd854018e0e44da7441115afbf239a67ac3dd37 |
| noise-control E0 | 1c1ee936f53fc49b68ce1e992cbb89930518c9bfcc42106b24c4dae0a34930b2 |
| noise-control E4 | 927aa58f99b4ab88cdb0bd7845e43aa719a414325b0dde8eb15d31868614cad9 |
| tone2-steady E3 | 746c2126912cc2b5eec641337d54fb27eaa10c2a88bb21734d9ccefebd652477 |
| tone2-steady E7 | 7bf93f4c2adf98a6f3ec00e3994c84f12d00223354e557d1b7553ee3c0241d63 |
| tone2-rewrite gap 18 | 0fd8abfe2b8e27c2f40a7db865d32ce7afe622900a7112a5dd6eb51cd498232f |

## 6. Remaining execution gates

| Activity | Status |
|---|---|
| Generator implementation | PASS locally |
| Static generator tests | PENDING final CI on updated 15-test suite |
| Full 2048-gap exact-padding representability | Previous Tone-2 range PASS; final CI pending for reset/Tone-2 boundary/noise-control additions |
| Full 2048-ROM batch materialization | NOT RUN for both Tone-2 and noise-control rewrite batches |
| Sample ROM generation and SHA | PASS locally |
| ares pinned source build | NOT RUN |
| MAME pinned source build | NOT RUN |
| Disposable instrumentation patches | NOT RUN |
| Identical ROM/scenario execution | NOT RUN |
| PSG internal trace comparison | NOT RUN |
| PCM corroboration | NOT RUN |
| Tone-2 full 2048-offset emulator sweep | NOT RUN |

**Production boundary:** no PSG semantics, SMS I/O decoder, CHRONOS, mixer, CPAL or YM2413 code is changed or authorized by this generator. Tone2NoiseClockPolicy::BlockUnresolved remains the default.

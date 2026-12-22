# SMS1 PSG — diagnostic ROM generator 001

**Date:** 2026-12-03 (runtime campaign closeout added 2026-12-13)
**Status:** GENERATOR / STATIC VALIDATION PASS — FOUR-EMULATOR EIGHT-REGISTER CAPTURE PASS (implementation observations only)
**Target:** SMS1 NTSC-U, integrated PSG in VDP 315-5124
**Source plan:** PSG_SMS1_DIFFERENTIAL_EXECUTION_PLAN_001.md
**Local output:** SUN-V2/tests/roms/ (Git-ignored)

## 1. Deliverables

- Generator: SUN-V2/tools/psg-reference/build_sms1_psg_diag.py
- Unit tests: SUN-V2/tools/psg-reference/test_build_sms1_psg_diag.py
- Usage: SUN-V2/tools/psg-reference/README.md
- Generator SHA-256: 2f5bf0c22fbd572f8bbe4bc7eb5f1451b93af725d94bf9c511cd4cad3555c23c
- Test source SHA-256: 28b3246f85fbd48f4d8cf9d820672669863e0c4400409bc3f7763829a6c59651

The generator uses only Python's standard library and emits original SUN-authored Z80 code. It does not copy third-party diagnostic ROM data.

## 2. ROM format and synchronization

- 32 KiB, mapperless image.
- SMS header signature TMR SEGA at $7FF0.
- Header byte at $7FFF is **0x4C**: high nibble 4 selects SMS Export; low nibble C declares a 32 KiB checksum range. The checksum field at $7FFA covers bytes $0000-$7FEF (the first 32 KiB excluding the 16-byte header). This follows the SMS Power ROM Header reference: https://www.smspower.org/Development/ROMHeader.
- Reset vector at $0000 jumps to bootstrap $0100.
- Bootstrap disables interrupts, sets SP=$DFF0, then jumps to scenario entry $0200.
- $0200 is the stable synchronization marker in instrumented traces. The manifest records every OUT (C),A instruction's ROM offset and start/end T-states relative to this entry.
- These T-states describe Z80 instruction boundaries only. They do not claim the physical PSG latch edge or a particular internal commit subphase.
- BIOS must be disabled/absent for the cold-start first-write scenario.

## 3. Scenario isolation and coverage

| Scenario | Parameter | Purpose |
|---|---|---|
| cold-start | none | First data byte before any latch byte; selected-register discriminator |
| reset-first-data | exact reset API/path string | Same ROM bytes as cold-start, distinct manifest; records the external reset/software-init path actually invoked |
| volume-data | none | Minimal data-byte write discriminator for Tone-0 attenuation |
| register-data-sweep | register index 0..7 | All legal data-byte values for each of the eight PSG registers, one isolated ROM per register |
| address-matrix | none | $40-$7F aliases, B high-byte variants, $C0/$C1 negative controls |
| tone-period | 0, 1, 2, 3, 0x3FF | Tone-0 boundary/ordinary period cases |
| tone2-noise-period | 0, 1, 2 | Rewrites Tone-2 period while Tone-2-derived periodic noise is already active |
| noise-control | E0, E1, E2, E4, E5, E6 | Fixed periodic/white noise settings |
| tone2-steady | E3, E7 | Tone-2-derived periodic/white noise steady state |
| tone2-rewrite | gap 18–4096 T-states | Tone-2 rewrite while Tone-2-derived noise is active |
| noise-control-rewrite | gap 18–4096 T-states | Rewrite the noise control at a controlled offset |

The reset-first-data scenario uses the same binary ROM bytes as cold-start. Its JSON manifest is distinct and requires a non-empty reset-procedure value supplied by the reference harness. No equivalence is assumed between ares power/reset or MAME device_start/device_reset.

For the candidate Tone-2 period 64 model, the candidate interval 2 * N * 16 is 2048 T-states. Both Tone-2 and noise-control rewrite batch modes generate one cold-start ROM per gap from 18 through 2065 inclusive. This is a test-space definition for the candidate model, not a physical timing claim.

## 4. Capture policy

- Fixed-noise scenarios require the reference emulator to continue after CPU HALT until at least **65,536 LFSR shifts** are captured, or until a complete repeated state cycle is established.
- Cycle detection must include noise LFSR, noise counter, flip/output state, control value and divider phase. Matching the LFSR value alone is insufficient.
- Tone-2 steady/boundary scenarios request at least 4,096 PSG ticks after the final noise write.
- Tone-2/noise-control rewrite scenarios request at least 1,024 PSG ticks after the target write.
- HALT stops CPU instruction execution, not the machine scheduler or PSG. The emulator harness must continue virtual time according to the manifest capture policy.

The delay loop inside a ROM is not evidence that the required trace duration was captured. For `register-data-sweep`, each data byte is followed by a 0x2000-iteration CPU delay (26*n+32 T-states, approximately 59.6 ms at SMS1 NTSC-U); manifest write timestamps define the observation windows.

**Correction to the earlier interpretation:** the `volume-data` PCM difference is not explained by the 0xFFFF delay loop. The stimulus deliberately latches Tone-0 volume at mute (`0x9F`) and then sends data bytes (`0x00`, `0x0F`) without another latch. SMS Power documents that the selected register remains latched and subsequent data bytes update the selected attenuation register. The pinned ares v148 source observation is that its `write` path only updates volume in the latch-byte branch; therefore the Ares channel remains muted in this discriminator. This is an implementation-level discrepancy, not proof of the physical chip, and no Ares source is changed here. The eight-register sweep expands the same discriminator to all four attenuation registers, all three tone-period registers and the noise-control register.

## 5. Static validation

Local validation on the generated source:

- python -m unittest -v test_build_sms1_psg_diag.py: **17/17 PASS**.
- Emitted Z80 opcode-subset execution versus manifest: cold-start, reset-first-data, volume-data, Tone-2 rewrite and Tone-2 boundary cases PASS.
- Address-matrix bytecode execution: all **162 OUT writes** matched manifest port, data, ROM offset and T-state boundaries.
- Full 2048-gap exact-padding range: PASS.
- Tone-2 rewrite batch: 2,048 ROMs + 2,048 manifests generated and counted locally.
- Noise-control rewrite batch: 2,048 ROMs + 2,048 manifests generated and counted locally.
- ROM size, header signature, 0x4C size/region byte, checksum and SHA-256/manifest consistency: PASS.
- Reset metadata, fixed-noise capture policy, Tone-2 boundary write order and scenario isolation: PASS.

The opcode-subset interpreter is a builder bytecode smoke test, not a full Z80 emulator. These results validate ROM generation and metadata only. They do not validate ares, MAME or physical hardware.

## 6. Sample generated images

All samples below are 32 KiB. SHA-256 values are reproduced in the local JSON manifests.

| Scenario | SHA-256 |
|---|---|
| cold-start | 947e2ee451d9fbd39695cee46c7fcda169c59f8cefcd40f58b8f6e76ab4a9071 |
| volume-data | 18d2c3e7df80bce08f548e0bf7b245c0281531a622459b83095a9b9ef017dfeb |
| address-matrix | f8debe4555f2dfd4f99536dd63753054d157affc738a27d40a49681ef2fb4f99 |
| tone-period 0 | b94ae83c1b62212f967966d85cb7a313086f0aae36a25a110b5282ac85a58b9c |
| tone-period 1 | e2e44b43d96cfaf34b138828bad76dd8d0050fd7d5f93794f145b360941455c5 |
| tone-period 2 | 011102f82b6c4d8dd4cbecb0cebb9d7c71fac9d1730600b07fdddfae833fb9b4 |
| tone2-noise-period 0 | c59b485762d9e05f4a554265639cc3256d2428cb3ee4912bea340e25589ec833 |
| tone2-noise-period 1 | 082c1cc44bdbc9743463b32789fe3d8e6b1a65eb4d4686ea0f40650fa41ebe64 |
| tone2-noise-period 2 | 06f48de00a9cb7631078405aa4cf5525d182fe2ddafdd35417b48a57270bc564 |
| noise-control E0 | f1a0929de2550bdfb29cfd296e0a36f6a94cc05bd85c1d2570fffd414417e037 |
| noise-control E4 | c5a230029f28f8ff450d72ac9c3b0a327698cea2e039de78b79e1b9973b08e68 |
| tone2-steady E3 | 21d77f8f19fa1add98a471c9a98923760719e4e8d0ea5a687dcd152ac694be0a |
| tone2-steady E7 | f2246b106f75e68bda6ad3096c04e903cc6eb76fd8b82bc00361342002125696 |
| tone2-rewrite gap 18 | edf68d7b8812c6df0a7d0df72107ade2616a1cccb24c2f933c6572655fff516a |
| noise-control-rewrite gap 18 | ad5c61372c0a8e597b5fa1f943d4bc59d3c2a212af948e50d24602ec92c258cc |

## 7.1 Eight-register corpus — generated evidence

**PASS — generated by CI run 49050537301.** Artifact 16648704974, ZIP SHA-256 `46a60b507e99eae3b724b994d47e08e289b9b813b20f408ccf92d43dd1a6d93e`. Each ROM is 32 KiB. The JSON manifest SHA is recorded alongside the corresponding ROM SHA.

**Line-ending normalization:** the original Windows artifact contains CRLF JSON manifests, so the table below preserves those original artifact hashes. The current cross-platform runner uses canonical UTF-8/LF manifests; their hashes are pinned in `SUN-V2/tools/psg-reference/sms1_psg_register_sweep_sha256.json`, alongside each original artifact manifest hash.

| Register | Purpose | ROM SHA-256 | Manifest SHA-256 |
|---:|---|---|---|
| 0 | Tone 0 period data | `0e671754f5e8d06671488d947c93f1b48368b4983f10fdfa58afe4839e605d1a` | `8c6e3b250b5e2a66922bb6059abc5b3ac07755f8538ee834c17bf8daf391bce3` |
| 1 | Tone 0 attenuation | `980f22a34e7ae1c0af2b12d8f9c4bd70784f41b83a1d79debd3852fa35c7af0b` | `d2b3bbcc415c9cad733e0be3873906b1c4753ff78f51ede6105c00eb8f9516ae` |
| 2 | Tone 1 period data | `954637ad77c3faeb9139e3f996424a4f5a391c3ce47fe2abba2be2abae0a5276` | `ea1c9f928574cae9d1999f4c5734691fd3f13fd404e828953e88b7308c2030c8` |
| 3 | Tone 1 attenuation | `33a2437698c4a847f922010417652ae4b9143e656baf0955ee70e1de321822e5` | `2828a1cdb68813e6edf61aeaaebccb17661ae275432f5388d7555ce1fa9af36b` |
| 4 | Tone 2 period data | `5959282b4589c7d5f8e9af44740e21ebe8b477127f6f67d96550aa52952a3129` | `c0c76f1e4988381716ec6f11ac6ebdda4ace05e192393e68a12c291e8ebdd0be` |
| 5 | Tone 2 attenuation | `571eaaf4c26e2ce0e8cf1be8a2d75807d0e4a1ba2c2457f509b6cce5d20063cd` | `ba4c4e40b2ab260e9cbb3918858d470307e20455021d85a31b1cb92db29c2eb2` |
| 6 | Noise control | `ec7280320fdbe0fc533523c891b73fcff36f9c9237f75e838f2c1b93a6f7d285` | `36e13a9756082b17758d858454953abb1c326408fd8d567f2cbf1a457ec2d34b` |
| 7 | Noise attenuation | `203bcea42b8526fe9c9088e93803a2f6c4e083dc770503d4086e860f4d2918a2` | `459f527aed702e8d946f88d3230a606f5331631fcb0d5af0da9463a4d1a64b3a` |

## 7.2 Four-emulator runtime capture

Workflow `.github/workflows/psg-register-sweep-capture.yml` runs pinned ares v148, Gearsystem 3.9.27, Mesen2 2.1.1 and Genesis Plus GX in disposable CI worktrees. It runs all eight ROMs independently and uploads raw PCM plus per-run metadata; ares additionally emits a bounded write/post-write digital trace. Final run **49058934185** completed all four emulator jobs and the four-way identity collator with **SUCCESS** on SUN HEAD `b0c3c37a526e2f27f3eb52e4edda1029e513fda2`. Each emulator reported 8/8 captures PASS; the collator confirmed byte-identical ROM and canonical manifest inputs for all eight registers across all four implementations (32/32 capture records PASS). See `PSG_SMS1_REGISTER_SWEEP_PROTOCOL_001.md`, Section 8, for exact artifact IDs, ZIP hashes, source commits, binary hashes, instrumentation hashes, capture boundaries and evidence classification. This result validates emulator execution and artifact capture only; it is not a physical SMS1 hardware verdict.

## 7.3 Final four-emulator runtime result

- Workflow run: [49058934185](https://github.com/leonardo201800478/SUN/actions/runs/49058934185).
- Exact SUN source HEAD: `b0c3c37a526e2f27f3eb52e4edda1029e513fda2`.
- Workflow conclusion: **SUCCESS**; four emulator jobs and the collator all completed successfully.
- Coverage: 8 independent register ROMs × 4 pinned emulator implementations = **32/32 PASS**.
- Identity: for each register, all four emulator artifacts contain the same ROM SHA-256 and canonical manifest SHA-256; 8/8 stimulus pairs verified by the collator.
- The Mesen2 per-run metadata reports PASS for all eight captures; volume-register cases have nonzero RMS and sample transitions. This is a capture-health observation, not a calibrated volume curve.
- The collator explicitly marks cross-pipeline amplitude ranking as **NOT VALID** and direct waveform comparison as **NOT PERFORMED**.
- Exact artifact and build provenance is recorded in `PSG_SMS1_REGISTER_SWEEP_PROTOCOL_001.md`, Section 8.

**Evidence class:** FACT for the exact workflow execution, source revisions, artifact hashes and capture records; OBSERVATION for cross-implementation results. Physical SMS1 behavior remains UNKNOWN. The campaign does not close R4-N02, authorize a production PSG model, or authorize CHRONOS/V2 runtime changes.

## 8. Remaining execution gates

| Activity | Status |
|---|---|
| Generator implementation | PASS |
| Static generator tests | PASS in CI run 49050537301 |
| Both 2048-ROM rewrite batch modes | PASS — prior generator validation |
| Eight-register ROM corpus and manifest SHA | PASS — artifact 16648704974 |
| ares v148 eight-ROM runtime capture | PASS — workflow 49058934185 |
| Gearsystem 3.9.27 eight-ROM runtime capture | PASS — workflow 49058934185 |
| Mesen2 2.1.1 eight-ROM runtime capture | PASS — workflow 49058934185 |
| Genesis Plus GX eight-ROM runtime capture | PASS — workflow 49058934185 |
| Four-emulator identical-ROM/hash collation | PASS — workflow 49058934185 |
| Reset/software-init execution in reference emulators | NOT RUN |
| Fixed-noise 65,536-shift capture | NOT RUN |
| PSG internal trace comparison beyond ares write/post-write states | NOT RUN |

**MAME policy:** MAME remains source-only and is not built by this runtime campaign. **Production boundary:** no PSG semantics, SMS I/O decoder, CHRONOS, mixer, CPAL or YM2413 code is changed or authorized by this generator. Tone2NoiseClockPolicy::BlockUnresolved remains the default.

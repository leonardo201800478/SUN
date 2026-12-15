# SUN V2 — G1 Kenseiden gameplay manifest

**Status:** DRAFT — G1 NOT RUN; not a compatibility or gameplay claim.
**Gate tracker:** [Issue #1712](https://github.com/leonardo201800478/SUN/issues/1712)
**Architecture:** R5 / Model F; first slice serial and deterministic.
**Branch:** production/sms-first-slice-20261215
**Main baseline at preparation:** b70f99139d9afb482537f77b72faca6094d4902a

## 1. Evidence classification and ROM identity

| Field | Current value | Class | Limitation / next action |
|---|---|---|---|
| Gameplay target | Kenseiden (Japan) | FACT — owner decision | Accepted as gameplay-first target in R5 decision record. |
| Local filename | Kenseiden (Japan).sms | OBSERVATION — recorded in R5 decision record | Confirm the same local artifact is present before execution. |
| Size | 262,144 bytes (256 KiB) | OBSERVATION — recorded in R5 decision record | Recheck locally when running the manifest. |
| SHA-256 | 7a9c056edfb1b973482430a41074b0b0a076ee4591d5df8f19007e7058cadc93 | **FACT — local SHA-256 rechecked by owner on 2026-12-15** | Exact match; ROM remains outside Git. |
| Sega header signature | TMR SEGA at offset 0x7FF0 | OBSERVATION — recorded in R5 decision record | Header evidence only; not a hardware model identifier. |
| Region field | Header declares Japan | FACT about the header field | Does not by itself prove video timing, console model, board revision or FM hardware. |
| Header size field | Declares 256 KiB | OBSERVATION | Recorded checksum: stored 0xD863; recalculated non-header sum 0xD863 (MATCH). |
| Dump validity | Confirmed by project owner | FACT — owner confirmation | Commercial revision/provenance not independently catalogued; not a blocker for the selected binary identity. |

### Local identity recheck — 2026-12-15

The owner reran `Get-Item` and `Get-FileHash -Algorithm SHA256` against the local file `Kenseiden (Japan).sms`. Output: 262,144 bytes and SHA-256 `7a9c056edfb1b973482430a41074b0b0a076ee4591d5df8f19007e7058cadc93`; both match the expected identity. **Classification: FACT — local artifact identity verified.** This closes only the ROM-identity checklist item; it does not close G1 or establish gameplay compatibility.

## 2. Effective machine profile — owner-confirmed baseline; details still pending

| Dimension | Current status | Required evidence / limitation |
|---|---|---|
| Market / game region | Japan | FACT about ROM header field and selected title; does not by itself establish hardware behavior. |
| SMS model | SMS1 | FACT — explicit owner confirmation for the intended Kenseiden run. |
| Console region | Japan | FACT — explicit owner confirmation for the intended Kenseiden run. Keep distinct from the ROM header's region field. |
| Video standard | NTSC | FACT — explicit owner confirmation for the intended Kenseiden run. Runtime timing/configuration capture remains pending. |
| FM / YM2413 | Fitted/active in the intended profile | FACT — explicit owner confirmation. FM-specific execution evidence remains PLAN / NOT RUN; require YM2413 register trace correlated with PCM before claiming functional compatibility. |
| Board revision / VDP variant | UNKNOWN | Do not infer from SMS1/Japan; record only with explicit evidence. |
| BIOS / boot path | UNKNOWN | Record whether cold boot is direct cartridge reset or BIOS-assisted; never include BIOS bytes. |
| Mapper / cartridge configuration | UNKNOWN | Identify only from verified ROM/header or explicit hardware evidence; map operations required by the chosen scenario. |

The intended gameplay profile is now fixed at the owner-declared level: **SMS1 / Japan / NTSC / FM active**. The R5 SMS1 NTSC-U/Export diagnostic profile remains a distinct reference profile and must not be conflated with Kenseiden. G1 is still open because the reference execution, exact boot path, inputs, checkpoints and operation map have not been captured.

## 3. Scenario plan — dual audio-mode target; all NOT RUN

The owner explicitly wants Kenseiden validated in both PSG and FM output modes on the declared SMS1 / Japan / NTSC / FM-active profile. The same gameplay scenarios and frame-indexed input script must be replayed in both modes so video/state behavior can be compared independently from audio output. These are plans, not observations from SUN execution.

### Audio execution matrix

| Mode | YM2413 presence / clock | FM output | Purpose | Status |
|---|---|---|---|---|
| PSG reference (primary) | Installed and clocked | Muted at output; chip continues to receive its normal clock and state transitions | Isolate PSG output while retaining the target FM-capable machine profile | PLAN / NOT RUN |
| FM active (primary) | Installed and clocked | Enabled | Validate combined PSG + YM2413 output on the target profile | PLAN / NOT RUN |
| No-YM2413 control (optional diagnostic) | Not installed / not clocked | Absent | Distinguish behavior that depends on chip presence from output muting | PLAN / NOT RUN |

**Important:** muting FM output is not equivalent to removing the YM2413 or stopping its clock. Do not silently substitute one condition for another. The two primary runs must use the same ROM SHA, machine profile, boot path, input sequence, checkpoint frames and deterministic settings. Capture PSG/PCM output, YM2413 register writes, underruns and relevant audio digests separately. Compare gameplay state and framebuffer digests across modes; audio digests are expected to differ by mode and must be assessed against their own reference.

| ID | Scenario | Required evidence | Status |
|---|---|---|---|
| KEN-BOOT-01 | Cold boot to title; no input until stable | Reset/boot procedure, first stable title frame, framebuffer/state digest, audio state | PLAN / NOT RUN |
| KEN-GAME-01 | Round 1 — Higo | Start, movement, sword, jump, direction and interaction inputs; state transitions and actual bus/VDP/PSG/IRQ/WAIT operations | PLAN / NOT RUN |
| KEN-GAME-02 | Round 2 — Chikuzen and boss | Progression, boss encounter, scroll/progression state, scroll and item transition | PLAN / NOT RUN |
| KEN-MAP-01 | Map and route selection | Natural progression to map, destination selection and transition | PLAN / NOT RUN |
| KEN-TRAIN-01 | Training field | Natural progression, dodge input, projectile timing and result | PLAN / NOT RUN |
| KEN-BOSS-01 | Boss cycle | Fixed approach/attack/jump script, damage/knockback and transition | PLAN / NOT RUN |

FM-specific plans (KEN-FM-BOOT-01, KEN-FM-MAP-01, KEN-FM-GAME-01, KEN-FM-TRANS-01) are part of the required FM-active validation track and remain PLAN / NOT RUN. The production implementation remains staged: first establish the PSG/audio pipeline and its tests, then integrate and validate YM2413 without changing the single Scheduler authority or serial causal order. This sequencing is an implementation dependency, not a decision to omit FM from the Kenseiden acceptance target. Any FM claim requires YM2413 register traces correlated with PCM; subjective listening is insufficient.

## 4. Input script and checkpoints — pending capture

- Exact input offsets/frame numbers: UNKNOWN / NOT CAPTURED. Do not invent offsets.
- Input source and controller mapping: NOT RECORDED.
- Reset/boot sequence: NOT CAPTURED.
- First stable title frame: NOT CAPTURED.
- Checkpoint frames and state/framebuffer digests: NOT CAPTURED.
- Reference emulator/version/commit/executable SHA and configuration: NOT PINNED.
- Scenario reproducibility and deterministic replay: NOT RUN.

Capture at least one reference execution with the effective profile fixed before freezing frame-indexed inputs. Separate host reset/boot controls from in-game inputs. Use normal progression for gameplay evidence; cheat/debug stage selection is excluded from the primary gameplay path.

## 5. Operation × device × profile × boundary map — pending execution

Populate this matrix from observed traces for each scenario. An operation not exercised or not characterized remains UNKNOWN and must stay BlockUnresolved.

| Scenario | CPU/Z80 operation | Bus/memory operation | VDP operation | PSG operation | IRQ/WAIT | Evidence / boundary | Disposition |
|---|---|---|---|---|---|---|---|
| KEN-BOOT-01 | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | NOT CAPTURED | BlockUnresolved where applicable |
| KEN-GAME-01 | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | NOT CAPTURED | BlockUnresolved where applicable |
| KEN-GAME-02 | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | NOT CAPTURED | BlockUnresolved where applicable |
| KEN-MAP-01 | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | NOT CAPTURED | BlockUnresolved where applicable |
| KEN-TRAIN-01 | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | NOT CAPTURED | BlockUnresolved where applicable |
| KEN-BOSS-01 | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | NOT CAPTURED | BlockUnresolved where applicable |

Do not promote N02's limited PSG 12T volume-latch/DATA sequence or five VDP readback fixtures into general support. They are diagnostic evidence with narrow scope, not proof of every operation used by Kenseiden.

## 6. G1 exit checklist

- [ ] Confirm local ROM file matches the recorded size and SHA-256.
- [x] Fix owner-declared effective SMS model (SMS1), console region (Japan), video standard (NTSC) and FM-active profile.
- [ ] Capture runtime configuration and resolve board revision / VDP variant / boot path where relevant.
- [ ] Record boot/reset path and exact initial state.
- [ ] Capture reference execution in PSG-muted-FM and FM-active modes; freeze one shared frame-indexed input script without invented offsets.
- [ ] Compare state/framebuffer determinism across both modes and validate each audio stream against its own reference.
- [ ] Capture YM2413 register-write trace correlated with PCM for the FM-active run.
- [ ] Define stable checkpoints and deterministic state/framebuffer/audio digests.
- [ ] Populate the operation × device × profile × boundary map from traces.
- [ ] Classify each claim FACT / OBSERVATION / HYPOTHESIS / UNKNOWN.
- [ ] Keep ROM and BIOS out of Git; publish only metadata, scripts and non-ROM traces allowed by repository policy.

**Current gate result: G1 NOT RUN.** This draft preserves known R5 decisions and makes missing evidence explicit. It does not close G1, authorize G2-dependent operations, or claim that Kenseiden runs in SUN.
# SMS1 PSG — differential execution plan 001

**Date:** 2026-12-03
**Status:** EXECUTION PLAN — NOT RUN
**Target:** SMS1 NTSC-U, integrated PSG in VDP 315-5124
**Prerequisite:** source audit [PSG_SMS1_REFERENCE_IMPLEMENTATION_AUDIT_001.md](PSG_SMS1_REFERENCE_IMPLEMENTATION_AUDIT_001.md) merged in PR #1533
**Issue:** [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

## 1. Objective

Turn the source-level ares/MAME observations into reproducible runtime differential evidence without requiring physical hardware.

The first execution must answer only the bounded questions for which the two pinned implementations can provide observable evidence. It must not claim the physical internal latch edge, reset phase or silicon behavior merely because an emulator exposes an internal state.

No production PSG, I/O or CHRONOS code is authorized by this plan.

## 2. Reference builds

### 2.1 Primary pins

| Reference | Pin | Use |
|---|---|---|
| ares | v148, commit 0aafd85789215e84e1e43415c07d4c88461b7899 | Primary reference A |
| MAME | master, commit 20d278a27f121c8ef0ca561622267775fa9cab9d | Primary reference B |

Keep MAME 0.289, commit f34f02505e32c1993c6a782b6814232cbfc74e36, as an optional separately identified control. It predates MAME commit 0392dc17be9b018065f63bace3c2e473a69fb72a, which changes the output bit after a Sega-style noise-register reset.

### 2.2 Build and run environment

Initial candidate environment: pinned Ubuntu 24.04 GitHub Actions runner, with compiler versions, build dependencies and full build commands recorded in the run manifest.

This host choice is for reproducible software execution only. Host wall-clock time, audio devices, video presentation and scheduler timing must not become emulator virtual time.

Build strategy:

- Build ares from the pinned source using its upstream Linux build instructions.
- Build MAME from the pinned source. First evaluate a driver-scoped build using the SMS source file; confirm that the resulting executable includes all required SMS/VDP/PSG dependencies before accepting it.
- If driver-scoped MAME build is unsupported or incomplete, use the full supported MAME build and record the exact command.
- Do not substitute a moving nightly or unpinned prebuilt binary.
- Build ares and MAME separately. Do not share generated state or traces between runs.

Upstream build/CLI references:
- [ares build and command-line instructions](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/README.md)
- [MAME build documentation](https://docs.mamedev.org/initialsetup/compilingmame.html)
- [MAME command-line options](https://docs.mamedev.org/commandline/commandline-all.html)

ares supports command-line system selection and settings. No WAV recording option was identified in the inspected documented CLI; confirm against the pinned build before relying on that absence. MAME supports WAV output with -wavwrite. Therefore the primary comparison must use instrumented digital-state traces; PCM is supplemental and must not be the only source for phase conclusions.

## 3. Disposable source instrumentation

Instrumentation belongs only in temporary reference worktrees at the exact pinned commits. It must not be copied into SUN production code or upstream emulator repositories.

### 3.1 ares trace points

Candidate files:

- ares/ms/cpu/memory.cpp — record the full Z80 I/O address, data byte and whether the PSG route is selected.
- ares/ms/psg/psg.cpp — maintain a monotonically increasing PSG tick index at the scheduler/clock boundary.
- ares/component/audio/sn76489/sn76489.cpp — record writes and digital generator state.

At each PSG write, record:

- write ordinal;
- full I/O address and data byte, when available from the CPU route;
- PSG tick index and current device counter/flip state;
- selected latch channel/type;
- all tone periods, counters and output bits;
- noise rate, pitch, counter, flip, LFSR and output bit.

At each digital PSG tick, record:

- tick index;
- tone counters, periods and output bits;
- noise counter, selected reload, flip, LFSR before/after and output before/after.

### 3.2 MAME trace points

Candidate files:

- src/mame/sega/sms.cpp — record SMS I/O route and PSG write callback.
- src/devices/video/315_5124.cpp — record the VDP-to-SEGAPSG write forwarding boundary.
- src/devices/sound/sn76496.cpp — record write state and the internal divider/counter update.

At each PSG write, record:

- write ordinal;
- low-byte I/O address and data byte at the SMS route;
- MAME emulated timestamp in its native representation, if available;
- PSG internal tick index and divider remainder;
- selected register, all eight register values;
- tone/noise periods, counts and outputs;
- LFSR before/after and noise output before/after.

At each internal PSG counter update, record the same digital state fields as ares, preserving MAME's native state representation.

### 3.3 Instrumentation constraints

- Use a compile-time reference-only flag.
- Use a fixed-size trace record and buffered output; no per-tick formatted text or heap allocation is needed.
- Trace writes and internal ticks separately. Do not infer a physical bus phase from the logger call site.
- Include a trace schema version and source patch SHA-256 in every artifact.
- Record the exact source commit plus the complete instrumentation patch.
- If a field is unavailable without changing emulator semantics, mark it unavailable; do not invent a proxy.
- Compare relative tick/write ordering and native counters first. Normalize timestamps only with an explicitly documented conversion.
- No trace logger is added to SUN V2 production hot paths.

## 4. Diagnostic ROM strategy

An original SUN-authored SMS diagnostic ROM source and deterministic generator are implemented in SUN-V2/verification/psg_reference/. The generated binaries remain local and are not committed. Do not copy source or binaries from third-party diagnostic ROMs with unclear redistribution rights.

- The generated ROM is a local test artifact, not a production asset.
- Keep generated .sms binaries out of Git, releases and public CI artifacts unless distribution rights and project policy are explicitly reviewed.
- Version the ROM source, generator, scenario manifest and expected write schedule.
- Every generated image must have a SHA-256 recorded before execution.
- Use a cold emulator launch for tests that investigate power-on selected-register or reset phase.
- Keep software reset and cold power-on as separate scenarios.
- Use Z80 instruction timings from the identified Zilog documentation to construct deterministic write spacing. Do not assume the physical PSG accepts a write at T3 or any other unproven subphase.

The ROM must expose a stable synchronization marker and execute one scenario per cold-start run where phase isolation is required. Cold-start and reset/software-init first-data fixtures use identical ROM bytes but distinct manifest reset procedures; the harness must perform and record the exact emulator reset path before running the reset/software-init case. Do not assume MAME device_start() is rerun or that ares power() and reset() are equivalent. For both first-data fixtures, BIOS must be disabled or independently verified to have made no earlier PSG writes; otherwise the initial selected-register observation is contaminated. Record BIOS presence/version and startup path in every run.

## 5. First fixture batch

| ID | Scenario | Primary question |
|---|---|---|
| RST-001 | Cold power-on, first data byte before any latch byte | Initial selected-register behavior |
| RST-002 | Explicit emulator reset/software-init, then first data byte | Whether the selected-register state changes on the later reset path |
| IO-001 | Writes to $40, $41, $5E, $5F, $7E and $7F | Address class and aliases |
| IO-002 | OUT (C),A with B = $00, $40, $80 and $C0 | High-byte sensitivity |
| IO-003 | Negative controls $C0 and $C1 | Confirm no PSG write on plain SMS1 profile |
| WR-001 | Latch each attenuation register, then send data bytes without another latch | Attenuation data-byte behavior |
| TN-001 | Tone periods 0, 1, 2, 3 and $3FF | Boundary and ordinary tone-counter behavior |
| NZ-001 | Fixed periodic noise, one selected rate per cold-start ROM | Seed, reload, shift interval and output sampling |
| NZ-002 | Fixed white noise, one selected rate per cold-start ROM | Feedback taps and output sampling |
| NZ-003 | Rewrite noise control at multiple phases | LFSR reset versus output/divider phase |
| T2-001 | Tone-2-derived periodic and white noise at steady state | Baseline shift cadence |
| T2-002 | Rewrite Tone 2 while noise is active across a controlled offset sweep | Active countdown preservation/reload/phase coupling |
| T2-003 | Tone-2 periods 0, 1 and 2 | Boundary behavior without extrapolation |

For each offset sweep, start from the same cold state and use a separately identified deterministic delay. Do not run all offsets sequentially in one session if earlier cases alter the divider phase.

## 6. Capture and comparison

Primary evidence:

1. Raw ares internal PSG trace.
2. Raw MAME internal PSG trace.
3. Raw I/O write trace from each implementation, where available.
4. ROM source revision, generated ROM SHA-256 and scenario identifier.
5. Emulator commit, instrumentation patch SHA-256, build command, compiler/toolchain, host OS, machine profile, VDP revision, region, BIOS state and reset procedure.

Supplementary evidence:

- For a fixed-noise mode, continue the instrumented run until at least 65,536 LFSR shifts are recorded or a complete repeated state cycle is established. Stop by virtual shift count/state, not host wall-clock duration.
- MAME WAV output using -wavwrite.
- Lossless ares host audio capture if available.
- Preserve original PCM files; any resampling, polarity inversion, gain normalization, filtering or alignment must be performed on derived copies and fully documented.

Do not compare raw PCM checksums across different mixer/resampler paths as if they were digital PSG state. Use the internal trace for exact LFSR/counter phase. Audio is corroboration of observable output only.

## 7. Acceptance and disposition

- **Address decode:** classify as cross-emulator OBSERVATION only after the identical ROM shows repeatable effects through the tested aliases and no effect through negative controls.
- **Volume data bytes:** record the exact state/output difference; do not select a hardware model from source code alone.
- **Period 0/1:** retain the conflict with the SMS Power constant-high description until runtime outputs are compared and the evidence is reviewed. Ares/MAME agreement alone is not chip-level FACT.
- **Fixed noise:** compare sequence, state transitions and shift intervals, preserving each implementation's output sampling convention.
- **Tone-2 phase:** select a compatibility model only if the same candidate explains every tested offset and repeated cold run without per-case phase patches. Otherwise keep BlockUnresolved.
- **Write commit:** choose a bounded observable compatibility commit event only when source traces and output ordering constrain it. The physical silicon latch edge may remain UNKNOWN.
- **Disagreement:** inspect a third independent implementation after auditing its source lineage/profile. Do not decide by majority or invent a compromise.
- **Incomplete instrumentation/build:** mark BLOCKED or NOT RUN, never PASS.

## 8. Execution status

| Activity | Status |
|---|---|
| Reference source audit | PASS — see PSG_SMS1_REFERENCE_IMPLEMENTATION_AUDIT_001.md |
| ares source build | NOT RUN |
| MAME source build | NOT RUN |
| Disposable instrumentation patches | NOT RUN |
| Diagnostic ROM source/generator | PASS — original generator and 11 unit tests; emulator execution not implied |
| Generated ROM SHA-256 | PASS — generator emits SHA-256 manifests; sample Tone-2 fixture hash 64520433bd42538c613a5ff1f04af534764b3d8c64bca33cb5d59784dc0f51cb; runtime NOT RUN |
| Identical runtime differential | NOT RUN |
| Internal trace comparison | NOT RUN |
| PCM corroboration | NOT RUN |

**Production boundary:** this plan does not authorize changes to sms-psg, SMS I/O, CHRONOS, the mixer, CPAL, or YM2413. Keep Tone2NoiseClockPolicy::BlockUnresolved as the default until the required evidence is obtained.

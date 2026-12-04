# SMS1 PSG — differential execution plan 001

**Date:** 2026-12-04
**Status:** ARES PCM + COMPILED SUN DIFFERENTIAL PASS; OUTPUT-LATCH DISCRIMINATOR PARTIAL — EXISTING TRACE LIMITS IDENTIFIED; GEARSYSTEM NON-AUTHORITATIVE
**Target:** SMS1 NTSC-U, integrated PSG in VDP 315-5124
**Prerequisite:** source audit [PSG_SMS1_REFERENCE_IMPLEMENTATION_AUDIT_001.md](PSG_SMS1_REFERENCE_IMPLEMENTATION_AUDIT_001.md) merged in PR #1533
**Issue:** [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

## 1. Objective

Establish a reproducible ares v148 runtime baseline and compare the SUN SMS1 PSG against it without requiring physical hardware.

The first execution must answer only bounded questions that can be observed in the pinned ares implementation and compared deterministically with SUN. It must not claim the physical internal latch edge, reset phase or silicon behavior merely because ares exposes an internal state.

No production PSG, I/O or CHRONOS code is authorized by this plan.

## 2. Reference builds

### 2.1 Primary pins

| Reference | Pin | Use |
|---|---|---|
| ares | v148, commit 0aafd85789215e84e1e43415c07d4c88461b7899 | Primary software compatibility reference |
| MAME | master, commit 20d278a27f121c8ef0ca561622267775fa9cab9d | Source-only secondary audit; not runtime acceptance |

MAME 0.289, commit f34f02505e32c1993c6a782b6814232cbfc74e36, remains historical source context only. It predates MAME commit 0392dc17be9b018065f63bace3c2e473a69fb72a, which changes the output bit after a Sega-style noise-register reset.

### 2.2 Build and run environment

Initial candidate environment: pinned Ubuntu 24.04 GitHub Actions runner, with compiler versions, build dependencies and full build commands recorded in the run manifest.

This host choice is for reproducible software execution only. Host wall-clock time, audio devices, video presentation and scheduler timing must not become emulator virtual time.

Build strategy:

- Build ares from the pinned source using its upstream Linux build instructions.
- Do not build MAME in this campaign; retain it as source-only secondary audit material.
- Do not use Gearsystem to select, arbitrate or validate PSG behavior.
- Do not substitute a moving nightly or unpinned prebuilt ares binary.

Upstream build/CLI references:
- [ares build and command-line instructions](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/README.md)
- [MAME build documentation](https://docs.mamedev.org/initialsetup/compilingmame.html)
- [MAME command-line options](https://docs.mamedev.org/commandline/commandline-all.html)

ares is the primary software compatibility reference. Gearsystem is excluded from the precision-reference set and its historical runs do not satisfy any acceptance criterion. ares supports command-line system selection and settings, but its documented CLI does not provide a WAV recording option. Gearsystem's debug/state interfaces are retained only as historical implementation notes and are not used in this campaign. The primary comparison is ares digital-state traces versus SUN; PCM is supplemental and must not be the only source for phase conclusions.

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


### 3.4 Confirmed source anchors for disposable instrumentation

The following locations were inspected at the exact revisions recorded in reference-pins.json. These are source observations about emulator implementations, not physical hardware FACTs.

- ares SMS I/O route: ares/ms/cpu/memory.cpp, CPU::out(n16 address, n8 data). The implementation receives the full 16-bit address before routing to PSG.
- ares PSG scheduler boundary: ares/ms/psg/psg.cpp. The PSG thread is created from the system colorburst domain divided by 16 and invokes SN76489::clock().
- ares digital state: ares/component/audio/sn76489/sn76489.cpp and sn76489.hpp. Instrument write() and clock(); record native tone/noise counters, outputs, latch state and LFSR.
- MAME SMS1 I/O map: src/mame/sega/sms.cpp. The map uses an 8-bit global mask and routes low-byte ports $40-$7F to the VDP PSG callback. This describes MAME's decode path, not silicon proof.
- MAME VDP forwarding boundary: src/devices/video/315_5124.h, where psg_w() forwards the data byte to the SEGAPSG device.
- MAME digital state: src/devices/sound/sn76496.cpp. Instrument write() and the internal divider/counter/LFSR update in sound_stream_update().
- Optional MAME full-port trace: src/devices/cpu/z80/z80.lst at the OUT (C),A expansion point, before the SMS 8-bit address map. Use this only if the low-byte route trace does not preserve the high-byte discriminator.

The reference build script and workflow are described in PSG_REFERENCE_BUILD_001.md. Manual dispatch is the confirmed first-run path; the configured main push trigger remains unconfirmed. The initial build workflow is manual and does not execute ROMs or instrument PSG state.

## 4. Diagnostic ROM strategy

Create an original SUN-authored SMS diagnostic ROM source and deterministic generator. Do not copy source or binaries from third-party diagnostic ROMs with unclear redistribution rights.

- The generated ROM is a local test artifact, not a production asset.
- Keep generated .sms binaries out of Git, releases and public CI artifacts unless distribution rights and project policy are explicitly reviewed.
- Version the ROM source, generator, scenario manifest and expected write schedule.
- Every generated image must have a SHA-256 recorded before execution.
- Use a cold emulator launch for tests that investigate power-on selected-register or reset phase.
- Keep software reset and cold power-on as separate scenarios.
- Use Z80 instruction timings from the identified Zilog documentation to construct deterministic write spacing. Do not assume the physical PSG accepts a write at T3 or any other unproven subphase.

The ROM must expose a stable synchronization marker and execute one scenario per cold-start run where phase isolation is required. Cold-power-on and reset/software-init first-data tests are separate fixtures: reset-first-data may reuse the cold-start ROM bytes, but its manifest must record the exact external reset API/path actually invoked. Do not assume ares power/reset or MAME device_start/device_reset are equivalent.


### 4.1 Implemented generator and static validation

The original SUN generator is in SUN-V2/tools/psg-reference/build_sms1_psg_diag.py. Usage and test instructions are in SUN-V2/tools/psg-reference/README.md; evidence and sample hashes are in SUN-V2/docs/sms/PSG_SMS1_DIAGNOSTIC_ROM_001.md.

- SMS header byte $7FFF is 0x4C: SMS Export + 32 KiB checksum range. The checksum covers $0000-$7FEF, excluding the 16-byte header. See SMS Power ROM Header documentation.
- Z80 PC=$0200 is the synchronization marker. The manifest records full 16-bit OUT (C),A port, data, ROM offset and instruction-boundary T-states.
- cold-start and reset-first-data are distinct scenario identities. reset-first-data requires an explicit reset-procedure string from the execution harness; the generator does not invent an API name.
- Tone-2 periods 0/1/2 are rewritten after Tone-2-derived periodic noise has been enabled.
- Fixed-noise manifests require capture to continue after CPU HALT until at least 65,536 LFSR shifts or a complete repeated state cycle. Cycle detection includes LFSR, noise counter, flip/output, control and divider phase. CPU HALT is not the end of PSG capture.
- Both Tone-2 rewrite and noise-control rewrite batch modes generate 2,048 independent cold-start ROMs for gaps 18..2065 T-states.
- Local static validation: 17/17 Python tests PASS; address-matrix bytecode smoke interpreter matched all 162 OUT writes to the manifest; both 2,048-ROM batches were generated and counted. This is generator evidence only, not ares/MAME runtime evidence.
- MAME machine shortname is sms1; sms1_ntsc is its machine configuration.



### 4.2 Pinned reference build automation

- Source pins: SUN-V2/tools/psg-reference/reference-pins.json.
- Build script: SUN-V2/tools/psg-reference/build_reference_emulators.sh.
- Workflow: .github/workflows/psg-reference-build.yml (manual dispatch and main-only pin/build changes).
- ares v148 is built with ARES_CORES=ms using CMake/Ninja.
- MAME is built from the pinned commit using the driver-scoped SOURCES=src/mame/sega/sms.cpp mechanism and subtarget smspsg.
- The workflow verifies source commits, records toolchain versions and binary SHA-256 values, and uploads the build artifacts. Manual dispatch is available; a main-branch push trigger is configured but has not yet been observed to execute. It performs only executable/system-registration smoke checks.
- The MAME 0.289 control revision is pinned as optional and is not built by this initial workflow.

Build infrastructure is prepared; both emulator builds remain NOT RUN until the manual workflow completes. A successful compile is not PSG compatibility evidence.

## 5. First fixture batch

| ID | Scenario | Primary question |
|---|---|---|
| RST-001 | Cold start, first data byte before any latch byte | Initial selected-register behavior |
| IO-001 | Writes to $40, $41, $5E, $5F, $7E and $7F | Address class and aliases |
| IO-002 | OUT (C),A with B = $00, $40, $80 and $C0 | High-byte sensitivity |
| IO-003 | Negative controls $C0 and $C1 | Confirm no PSG write on plain SMS1 profile |
| WR-001 | Latch each attenuation register, then send data bytes without another latch | Attenuation data-byte behavior |
| TN-001 | Tone periods 0, 1, 2, 3 and $3FF | Boundary and ordinary tone-counter behavior |
| NZ-001 | Fixed periodic noise | Seed, reload, shift interval and output sampling |
| NZ-002 | Fixed white noise | Feedback taps and output sampling |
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

- MAME WAV output using -wavwrite.
- Lossless ares host audio capture if available.
- Preserve original PCM files; any resampling, polarity inversion, gain normalization, filtering or alignment must be performed on derived copies and fully documented.

Do not compare raw PCM checksums across different mixer/resampler paths as if they were digital PSG state. Use the internal trace for exact LFSR/counter phase. Audio is corroboration of observable output only.

## 7. Acceptance and disposition

- **Address decode:** classify as cross-emulator OBSERVATION only after the identical ROM shows repeatable effects through the tested aliases and no effect through negative controls.
- **Volume data bytes:** record the exact state/output difference; do not select a hardware model from source code alone.
- **Period 0/1:** retain the conflict with the SMS Power constant-high description until runtime outputs are compared and the evidence is reviewed. Ares/MAME agreement alone is not chip-level FACT.
- **Fixed noise:** compare sequence, state transitions and shift intervals, preserving each implementation's output sampling convention. Continue after CPU HALT until at least 65,536 LFSR shifts or a complete repeated state cycle with all phase-relevant fields.
- **Tone-2 phase:** select a compatibility model only if the same candidate explains every tested offset and repeated cold run without per-case phase patches. Otherwise keep BlockUnresolved.
- **Write commit:** choose a bounded observable compatibility commit event only when source traces and output ordering constrain it. The physical silicon latch edge may remain UNKNOWN.
- **Disagreement:** inspect a third independent implementation after auditing its source lineage/profile. Do not decide by majority or invent a compromise.
- **Incomplete instrumentation/build:** mark BLOCKED or NOT RUN, never PASS.

## 8. Execution status

| Activity | Status |
|---|---|
| Reference source audit | PASS — see PSG_SMS1_REFERENCE_IMPLEMENTATION_AUDIT_001.md |
| ares source build | NOT RUN — manual pinned build workflow prepared |
| MAME source build | NOT RUN — driver-scoped build workflow prepared |
| Disposable Gearsystem noise-delay instrumentation | PASS — GEAR-003 full offset sweep, 2048 offsets × 2 fresh-load repeats; no production source changes |
| Diagnostic ROM source/generator | PASS locally — 17/17 static tests; see PSG_SMS1_DIAGNOSTIC_ROM_001.md |
| Sample generated ROM SHA-256 | PASS locally; manifests recorded in diagnostic report |
| Gearsystem 3.9.27 headless MCP startup/tool discovery | PASS — workflow 47245159194 |
| Gearsystem GEAR-001 periodic-noise attenuation probe | PASS — workflow 47246039851; same LFSR at mute entry and before unmute |
| Gearsystem GEAR-002 Tone-2 period/rate-3 coupling probe | PASS — workflow 47246341148; doubling Tone-2 period halves reported noise frequency |
| Gearsystem GEAR-003 instrumented Tone-2 delay-carry probe | PASS — workflow 47262210737; 2048 offsets × 2 repeats = 4096/4096 pairs PASS; 4094 nonzero discriminating and 2 zero non-discriminating remainders; delay range 0..2047 |
| Gearsystem GEAR-004 attenuation data-byte probe | PASS — workflow 47285089190; observed channel-0 attenuation 0 → 15 → 3 without a new latch |
| Gearsystem GEAR-005 fixed periodic/white-noise sequence probe | PASS — workflow 47285445242; 21 LFSR states per mode, 512 T-states per shift, active feedback masks 0x8000/0x9000 and distinct sequences |
| Gearsystem GEAR-006 first post-unmute sequence probe | PASS — workflow 47285881090; LFSR preserved during mute, one shift at unmute boundary, one further shift over the next 512 T-states |
| ares × Gearsystem identical runtime differential | NOT RUN — ares runtime capture still pending |
| Internal tick-level trace comparison | NOT RUN |
| PCM corroboration | NOT RUN |

**Production boundary:** this plan does not authorize changes to sms-psg, SMS I/O, CHRONOS, the mixer, CPAL, or YM2413. Keep Tone2NoiseClockPolicy::BlockUnresolved as the default until the required evidence is obtained.


## 8. Gearsystem-specific differential cases

The Gearsystem source audit adds these discriminating cases to the first runtime campaign:

| ID | Scenario | Primary question |
|---|---|---|
| GEAR-001 | Fixed periodic N/512 noise, channel 3 attenuation 0 versus 15 | **PASS on Gearsystem** — LFSR advances while audible and remains unchanged through the measured attenuation-15 interval |
| GEAR-002 | Tone-2-derived noise (rate 3), rewrite Tone 2 period from 64 to 128 | **PASS on Gearsystem** — reported noise frequency halves; confirms live period coupling only |
| GEAR-003 | Tone-2-derived noise with controlled Tone-2 rewrite offsets | **PASS on Gearsystem 3.9.27** — full sweep offsets 18..2065 (2048 offsets) × 2 fresh-load repeats (4096 pairs); all equality/period checks passed; 4094 nonzero remainders and 2 zero remainders separately classified. ares differential and hardware remain NOT RUN |
| GEAR-004 | Attenuation latch followed by data bytes without a new latch | **PASS on Gearsystem 3.9.27** — workflow 47285089190; channel-0 volume observed 0 → 15 → 3 after latch 0x90 and data bytes 0x0F/0x03 without a new latch; ROM SHA-256 8164ffc2ee96eb561ff21c1df13886d8eeab37d64b0a684c5d2aa98400ab8fda |
| GEAR-005 | Fixed periodic and white-noise sequence | **PASS on Gearsystem 3.9.27** — workflow 47285445242; 21 states/mode (reset + 20 shifts) at 512 T-states/shift; periodic mask 0x8000, white mask 0x9000, distinct LFSR sequences; transition events derived from pinned source, not direct PCM capture. ROM SHA-256 periodic 9346ca0f702ecec56ce5d5834063d083e6d5708582f25f0bbcac482e6561d9be; white 9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3 |
| GEAR-006 | Mute, advance, unmute and inspect the first post-unmute sequence | **PASS on Gearsystem 3.9.27** — workflow 47285881090; LFSR 0x0800 at mute and unchanged through muted interval; first shift occurred at unmute instruction boundary (0x0400), then one further shift over 512 T-states (0x0200). ROM SHA-256 10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a |

**Runtime capture and limitation:** the headless harness reads `Sms_Apu_State` through the pinned Gearsystem MCP server. GEAR-001 and GEAR-002 are runtime observations from Gearsystem 3.9.27 only; they are not an ares differential or silicon verdict. The public `Sms_Apu_State` exposes LFSR and feedback but not private `Sms_Noise::delay`. GEAR-003 therefore uses a disposable, observability-only source instrumentation build. The full controlled offset sweep passed: 2048 exact gaps (18..2065 T-states) × 2 fresh-load repeats, 4096/4096 pairs. The pre-mutation delay, prior period, LFSR and APU timestamp were compared immediately after `run_until(time)` and before the Tone-2 data mutation; effective periods 2048/4096 and post-mutation LFSR/timestamp checks also passed. The pre-mutation delay ranged 0..2047; 4094 pairs had nonzero discriminating remainder and 2 had zero remainder, retained as equal-state but non-discriminating observations. This is full offset coverage for this Gearsystem implementation and fixture, not an ares comparison or physical hardware verdict. Do not infer private divider phase from PCM alone.

**No MAME rebuild:** MAME is excluded from runtime execution for this increment. The ares × Gearsystem comparison is the active two-implementation differential. MAME remains a source-level control only.


## 9. ares v148 × Gearsystem GEAR-004 runtime differential — preliminary evidence

**Pinned profile:** SMS1 NTSC-U. ares v148 commit `0aafd85789215e84e1e43415c07d4c88461b7899`; Gearsystem 3.9.27 commit `7babc530c30b5bfd06f300a899e44074f8cadcbc`.

**Identical fixture:** the ares runner regenerates the shared 32 KiB GEAR-004 ROM and verifies SHA-256 `8164ffc2ee96eb561ff21c1df13886d8eeab37d64b0a684c5d2aa98400ab8fda`, matching the Gearsystem GEAR-004 workflow output. The writes are `0x90`, `0x0F`, `0x03`, all to SMS PSG port alias `0x7F`.

**Runtime OBSERVATION — Gearsystem 3.9.27:** channel-0 attenuation after the three writes was `0 → 15 → 3`. Workflow 47306988939, job 144950362602.

**Runtime OBSERVATION — ares v148:** the captured post-write state retained `latch.type=1`, `latch.channel=0`, and `tone0.volume=0` after each write: `0 → 0 → 0`. The trace contains 3 port-write records, 3 post-write state records and exactly 65,536 PSG clock records (65,542 records total; 37-byte records after the 8-byte header). The ares source at the pinned commit confirms that a data byte with bit 7 clear updates registers only when `!latch.type`; with the volume latch selected (`latch.type=1`), these two data bytes do not update tone0.volume. This source explanation is corroboration of the captured runtime behavior, not a physical hardware verdict.

**Trace evidence:** workflow 47306388695, artifact 15826557266. Raw trace SHA-256 `4de4fae49d6a41dc811349f2d07af22e44ceb063657337131af66c8424398025`. Artifact ZIP SHA-256 `ddf4b1e575443a36d43034f91f6505f12698a7ee18466c781e3c2234b3ebc8c1`. The normal and GDB-captured trace files were byte-identical.

**Harness failure and correction:** the initial instrumentation called `std::exit(0)` at the tick limit from the ares PSG worker thread. The GDB backtrace showed that global process teardown then entered GTK/Hiro window/menu destruction while another thread was processing window geometry. This is consistent with an instrumentation-induced shutdown race, not evidence of a PSG failure. The harness was changed so the instrumentation flushes/closes the trace without terminating the process; the Python parent waits for the exact expected trace size and then terminates the process group externally. The corrected external-stop harness completed successfully in workflows [47306987588](https://github.com/leonardo201800478/SUN/actions/runs/47306987588) and [47307242706](https://github.com/leonardo201800478/SUN/actions/runs/47307242706). Both runs built the pinned ares v148 Master System core, executed the shared ROM, captured the complete trace and uploaded the artifact. The second run was executed against PR head `3f89fd4ce36133ae176ab8e0b97d87a71117cd5`; its trace is byte-identical to the first corrected run and to the structurally complete initial trace. The corrected harness result is **PASS**.

**Differential classification:** this is a repeatable implementation-level disagreement for the identical ROM/write schedule: Gearsystem applies the selected attenuation data bytes; ares v148 ignores them under its current latch-type logic. Neither implementation is selected as the physical SN76489/SMS1 oracle. Hardware behavior remains **UNKNOWN**.

| Activity | Status |
|---|---|
| Same GEAR-004 ROM bytes and SHA-256 | PASS |
| Gearsystem 3.9.27 GEAR-004 runtime | PASS — workflow 47306988939 |
| ares v148 build and 65,536-clock trace capture | PASS — trace structurally complete |
| ares process exit using initial worker-thread stop hook | FAIL — instrumentation-induced shutdown path |
| Corrected external-stop ares harness rerun | PASS — workflows 47306987588 and 47307242706; second run on PR head `3f89fd4ce36133ae176ab8e0b97d87a71117cd5` |
| GEAR-004 implementation differential | OBSERVATION — `[0,15,3]` versus `[0,0,0]` |
| Physical hardware verdict | UNKNOWN |
| PSG production changes | NOT AUTHORIZED |
| CHRONOS/V2 production changes | NOT AUTHORIZED |


## 10. Corrected ares capture — final GEAR-004 runtime evidence

**Corrected harness: PASS.** The external-stop implementation completed on two independent workflow runs:
- [47306987588](https://github.com/leonardo201800478/SUN/actions/runs/47306987588), artifact [15825914278](https://github.com/leonardo201800478/SUN/actions/runs/47306987588).
- [47307242706](https://github.com/leonardo201800478/SUN/actions/runs/47307242706), artifact [15827028663](https://github.com/leonardo201800478/SUN/actions/runs/47307242706), executed against PR head `3f89fd4ce36133ae176ab8e0b97d87a71117cd5`.

Both runs completed all steps: pinned source checkout, disposable instrumentation, ares Master System core build, shared-ROM execution, trace validation and artifact upload. The runner intentionally terminated the GUI process externally after the trace reached the exact byte count; runtime exit code `-15` is the expected SIGTERM after successful capture, not a failed PSG test.

**Independent artifact validation:**
- ROM SHA-256: `8164ffc2ee96eb561ff21c1df13886d8eeab37d64b0a684c5d2aa98400ab8fda`.
- Trace format: 8-byte `SUNPSG1\0` header followed by 65,542 packed records of 37 bytes.
- Record counts: 3 port writes, 3 post-write states, 65,536 PSG clock states.
- Port writes: `0x907F ← 0x90`, `0x0F7F ← 0x0F`, `0x037F ← 0x03`; each address passes the PSG port decode mask used by the probe.
- Post-write states: latch type 1, channel 0, tone0 attenuation `0 → 0 → 0`.
- Raw trace SHA-256: `4de4fae49d6a41dc811349f2d07af22e44ceb063657337131af66c8424398025`.
- First corrected artifact ZIP SHA-256: `f2f1fe443332fdb62d1a0d81bcd44b3d22341d3f027b7729ef56ea8e6d09a235`.
- Second artifact ZIP SHA-256: `3c255e62b554d99a32324635bc26c1800432a8c7608ba172e0c4593536f23102`.
- The two corrected raw trace files are byte-identical.

**Differential classification:** the same ROM and write schedule yield Gearsystem channel-0 attenuation `0 → 15 → 3` and ares v148 tone0 attenuation `0 → 0 → 0`. This is a repeatable **OBSERVATION** of an implementation-level disagreement between the pinned versions. The ares source's `!latch.type` condition explains its result. It does not establish which implementation matches physical SMS1/SN76489 hardware; hardware behavior remains **UNKNOWN**.

| Activity | Final status |
|---|---|
| Shared ROM identity and write schedule | PASS |
| Gearsystem 3.9.27 GEAR-004 | PASS |
| ares v148 source build and runtime capture | PASS |
| Corrected external-stop harness, two runs | PASS |
| Raw trace equality across corrected runs | PASS |
| GEAR-004 implementation differential | OBSERVATION |
| PCM comparison | NOT RUN |
| Physical hardware verdict | UNKNOWN |
| Production PSG/CHRONOS modifications | NOT AUTHORIZED |


## 11. GEAR-005 — ares runtime and cross-implementation state comparison

Gearsystem 3.9.27 GEAR-005 **PASS**: [workflow 47308913129](https://github.com/leonardo201800478/SUN/actions/runs/47308913129). ares v148 corrected runner **PASS**: [workflow 47308913203](https://github.com/leonardo201800478/SUN/actions/runs/47308913203), artifact [15828845625](https://github.com/leonardo201800478/SUN/actions/runs/47308913203).

Shared 32 KiB ROMs:
- Periodic N/512, control `0xE0`, SHA-256 `9346ca0f702ecec56ce5d5834063d083e6d5708582f25f0bbcac482e6561d9be`.
- White N/512, control `0xE4`, SHA-256 `9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3`.

Corrected ares traces each contain 65,540 records: 2 writes, 2 post-write states and 65,536 PSG clock records; 65,535 clock records occur after the noise-control write. Both modes reset the internal LFSR to `0x8000`, rate 0, attenuation 0; periodic `noise_enable=0`, white `noise_enable=1`. The first transition occurs 30 ares PSG clock ticks after configuration; subsequent transitions are 32 ticks apart. These are ares PSG clock invocations, not assumed Z80 T-states.

Raw trace SHA-256:
- Periodic: `15e2db03bca09e4593aac709c7c40102916b175f4ee982c004910b3d0242788d`.
- White: `38c0640a6b8bcdb6f7f95c531257104ff2b7a3ab91c988076a053d281d7ea26d`.
- Corrected artifact ZIP: `35ee3f891df2431a05e4fe05be4252ca0e8db2af4937af61450a477d3542e009`.

**Cross-implementation raw state comparison (OBSERVATION):**
- Periodic: the first 21 exposed LFSR states match exactly between Gearsystem and ares.
- White: states match through sample index 12 (`0x0008)); differ at indices 13–15 (Gearsystem: `0x0004, 0x0002, 0x0001`; ares: `0x8004, 0x4002, 0x2001`); they match again from index 16 (`0x9000`) through the remainder of the 21-state window.
- This is a difference in exposed internal state sequences, not evidence of audible divergence. The LFSR state/output representation and phase relationship have not been normalized or validated across implementations. PCM/output comparison remains **NOT RUN**.

The first ares parser attempt (workflow 47308348455) included a pre-configuration clock and is **not accepted**. The raw trace was preserved; the parser was corrected to filter `tick <= configured.tick`, and the corrected run above passed. The independent decode and corrected runner agree.

| Activity | Status |
|---|---|
| Gearsystem GEAR-005 | PASS |
| ares v148 build, runtime and corrected trace parser | PASS |
| Periodic raw LFSR state comparison (21 samples) | OBSERVATION — exact match |
| White raw LFSR state comparison (21 samples) | OBSERVATION — differences at indices 13–15 |
| Output/PCM equivalence | NOT RUN |
| Physical hardware verdict | UNKNOWN |

No production PSG or CHRONOS modification is authorized by this implementation-level observation.


## 12. GEAR-006 — ares v148 mute/unmute differential

**Runtime capture: PASS** — [ares v148 workflow 47310979634](https://github.com/leonardo201800478/SUN/actions/runs/47310979634), noise trace job [144966919502](https://github.com/leonardo201800478/SUN/actions/runs/47310979634/job/144966919502), artifact [15829261719](https://github.com/leonardo201800478/SUN/actions/runs/47310979634).

**Same fixture on Gearsystem 3.9.27: PASS** — [workflow 47311314451](https://github.com/leonardo201800478/SUN/actions/runs/47311314451), ROM SHA-256 `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a`.

The ROM is 32 KiB and performs periodic N/512 setup, an audible interval, attenuation 15, a muted interval, attenuation 0 and a final 512-T-state audible segment. PSG writes are `0xE0, 0xF0, 0xFF, 0xF0, 0xF0`; post-write noise attenuation is `15, 0, 15, 0, 0`. **Important protocol correction:** `0xFF` and `0xF0` have bit 7 set and are volume latch bytes, not data bytes. The fixture tests mute/unmute attenuation behavior, not data-byte persistence.

**ares trace:**
- 65,546 records: 5 port writes, 5 post-write states and 65,536 PSG clock records.
- Raw trace SHA-256: `004c4dff83d791e888eba2850a9f64817ede28620968efaf77886b5fb659aa23`.
- Artifact ZIP SHA-256: `05d6c25cb28f6ce8fb57001772e4cdd831cb80e3d8ef278b8755605b7ffe409d`.
- Post-write LFSR states: `0x8000, 0x8000, 0x1000, 0x0080, 0x0040`.
- Audible-before-mute window: 97 ares PSG clock records, 3 LFSR transitions.
- Muted window: 161 ares PSG clock records at attenuation 15, **5 LFSR transitions** (`0x1000 → 0x0800 → 0x0400 → 0x0200 → 0x0100 → 0x0080`).
- Audible-after-unmute window: 33 ares PSG clock records, 1 LFSR transition (`0x0080 → 0x0040`).
- The external process stop returned `-15` after the complete trace was flushed; the runner validated the exact record count before reporting PASS.

**Gearsystem observation:** the LFSR was `0x0800` at mute and remained `0x0800` through the muted interval. At the unmute instruction boundary it was `0x0400`, then `0x0200` after the following 512 T-states.

**Cross-implementation classification — OBSERVATION:** Gearsystem's exposed LFSR remained unchanged during the muted window, whereas ares v148 recorded five LFSR transitions while `noise_volume=15`. The ares timestamps are PSG clock invocations; they are not relabeled as Z80 T-states. Absolute states at the write boundaries are not treated as phase-aligned between implementations. This is an implementation-level difference in internal generator advancement under attenuation, not proof of audible divergence or physical SN76489 behavior.

| Activity | Status |
|---|---|
| Gearsystem GEAR-006 runtime | PASS |
| ares v148 GEAR-006 build/runtime/trace | PASS |
| Muted-window LFSR behavior | OBSERVATION — Gearsystem stable; ares 5 transitions |
| PCM/output equivalence | NOT RUN |
| Physical hardware verdict | UNKNOWN |

No production PSG or CHRONOS changes.


## 13. GEAR-005/006 — ares PCM capture and compiled SUN differential (2026-12-04)

**Pinned primary reference:** ares v148, commit `0aafd85789215e84e1e43415c07d4c88461b7899`. Gearsystem 3.9.27 is explicitly excluded as a precision reference; its optional workflow job is skipped by default and its historical observations do not arbitrate this result. MAME remains source-only.

### 13.1 Corrected ares PSG-only PCM capture

Workflow [47336421238](https://github.com/leonardo201800478/SUN/actions/runs/47336421238) **PASS**. The instrumented capture selects only the audio stream whose node name is exactly `PSG`; YM2413 is excluded. This corrects the earlier rejected artifact whose stream read mixed PSG and YM2413 samples.

- Artifact ID: `15842362120`; SHA-256: `8be11509d990f66fca7ea548e7dbae6090da7dd032d2104eb887f48537490b7e`.
- Instrumented ares binary SHA-256: `965a87aa33339b13890a9f3dbbddf56c249b7874a296652c49611af3557c2d47`.
- Output: 48 kHz, mono, float64 little-endian; 1,536 frames per fixture; source frequency 223721.5909090909 Hz; stream not muted.
- GEAR-005 white: PCM SHA-256 `47ac81d7fb514b51e1ea639621d578d18eac3644e2e0fb2eb19cae2bfa0fbd84`; trace SHA-256 `8b6f3f3a61665161d24c5b12d18f8171c5e2a43dfebbe3da7d7d2fe9ebc7088e`; peak 0.2057841; RMS 0.0946467; first nonzero sample 110.
- GEAR-006 mute/unmute: PCM SHA-256 `5b0e30c4b6abf8dd6ccba290f33d3c0ccd618e0768bbd5077d7bfedd5f4a7a0e`; trace SHA-256 `cf664f34576e136fe50d8f2f7c92605c0816617f34560cd1e1c4c4a9fd6bd464`; peak 0.2057711; RMS 0.0420093; first nonzero sample 110.
- Both traces first transition of ares `noise_output` at tick 511. Expected PCM sample is round(511 × 48000 / 223721.5909090909) = 110; measured sample 110; alignment error 0 samples.

The PCM onset is corroboration of ares output timing for these exact fixtures. It is not a physical chip measurement.

### 13.2 Compiled Rust comparison against ares digital traces

The research-only example `sun-sms-psg/examples/ares-trace-compare.rs` was executed in Release on Windows x64 using Rust 1.99.1, against the exact artifact above. Workflow job [145054522770](https://github.com/leonardo201800478/SUN/actions/runs/47336421238/job/145054522770) **PASS** at SUN branch HEAD `49b19a9afc89912a7e070526c44831d643691901`.

| Fixture | Ticks | Internal counter/flip/LFSR mismatches | Output-bit mismatches | First output mismatch |
|---|---:|---:|---:|---:|
| GEAR-005 white | 8,191 | 0 | 3,520 | 479 |
| GEAR-006 mute/unmute | 8,191 | 0 | 994 | 479 |

The comparator seeds the compiled SUN PSG from the captured ares post-write state and advances it by 16 input clocks per ares PSG tick. For both fixtures, every compared internal noise counter, flip and LFSR state matches ares for all 8,191 replayed ticks. The current SUN channel output is derived from the post-shift LFSR bit 0; ares records a separately latched `noise_output`. The first disagreement is tick 479, while the first ares output transition is tick 511. This establishes an implementation-level output-sampling/latched-state discrepancy for the pinned software reference and exact replay fixtures.

**Classification:**
- **OBSERVATION:** compiled SUN internal counter/flip/LFSR replay matches ares exactly for both fixtures; current output-bit comparison differs as quantified above.
- **HYPOTHESIS/INFERENCE:** Ares-compatible output behavior may require representing a separately latched noise output rather than deriving output directly from the current post-shift LFSR bit.
- **UNKNOWN:** physical SMS1/SN76489 output sampling phase. Ares is the primary software compatibility reference, not proof of silicon behavior.
- **NOT AUTHORIZED:** no production PSG semantic change, no alteration of `Tone2NoiseClockPolicy::BlockUnresolved`, no CHRONOS/mixer/CPAL/YM2413 changes, and no gate promotion.

The comparator is a research example only; it does not change the production crate API or hot path. Gearsystem is not used as a third vote or tie-breaker.

### 13.3 Current disposition and next discriminating work

- Ares source build, PSG-only PCM capture, digital trace capture and compiled SUN replay: **PASS**.
- PCM onset alignment to ares digital output transition: **PASS** for GEAR-005/006 (0-sample error).
- SUN internal state replay: **PASS** for the compared counter/flip/LFSR fields.
- SUN versus ares output-bit equivalence: **FAIL / OBSERVATION OF DIVERGENCE**, not a CI failure; the comparator correctly reports the expected mismatch counts.
- Gearsystem precision-reference role: **REJECTED / NON-AUTHORITATIVE**.
- Hardware verdict: **UNKNOWN**.
- R2/R3 and gameplay validation: **NOT PROMOTED / NOT RUN**.

Next, preserve the present production behavior and build a separate research-only discriminating test around the output latch: capture old/new LFSR bit, ares latched output, and SUN output at every shift boundary, including before/after mute and noise-control writes. Test whether the discrepancy is solely sampling convention or whether output latch reset/hold semantics also differ. Do not modify production until the evidence review explicitly resolves the compatibility contract.


## 14. PSG-ARES-OUTPUT-001 — auditoria do discriminador de output latch (2026-12-04)

### 14.1 Estado real da execução e proveniência

A PR #1551 permanece OPEN, base `main`, branch `research/psg-pcm-001-capture`, sem merge. O HEAD efetivamente testado pela execução #47341748807 é `76a9249dab6303a9b460d1c026980c408fa1de50`; não usar o SHA anterior `49b19a9afc89912a7e070526c44831d643691901` como HEAD atual.

- Workflow [#47341748807](https://github.com/leonardo201800478/SUN/actions/runs/47341748807): job Ares PASS; comparação Rust compilada PASS; Gearsystem SKIPPED.
- Artefato Ares ID `15847040577`; ZIP SHA-256 `ccbf59af1276b5b0a58d74f1d6cf1da228191bbf1c5c99b74425193482661b37`; 128.278 bytes; não expirado.
- Ares v148 source commit `0aafd85789215e84e1e43415c07d4c88461b7899`; core `ms`; perfil SMS1 NTSC-U.
- Binário instrumentado SHA-256 `965a87aa33339b13890a9f3dbbddf56c249b7874a296652c49611af3557c2d47`.
- Ambiente observado: Ubuntu 24.04 runner, Linux x86_64/glibc 2.39, GCC/G++ 13.3.0, Python 3.12.3, CMake/Ninja, ALSA null. Versões exatas de CMake/Ninja não foram preservadas no artefato.
- ROM GEAR-005 white SHA-256 `9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3`.
- ROM GEAR-006 mute/unmute SHA-256 `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a`.
- PCM: 48 kHz, mono, float64 little-endian, 1.536 frames por fixture, stream `PSG` isolada; stream `YM2413` excluída.
- O log registra o hash do header de instrumentação PCM (`1b50d4f44ed7223559802528bbe71c20852e1d0a046fb79f81ec89130a852a96`), mas **não registra o SHA-256 do patch completo aplicado ao source Ares nem do header de trace**. Não inventar nem reconstruir esse hash a partir do ZIP. O próximo runner deverá preservar o diff completo e seu SHA-256.

Hashes dos dados no artefato:
| Fixture | Trace SHA-256 | PCM container SHA-256 | Raw F64LE SHA-256 |
|---|---|---|---|
| GEAR-005 white | `8b6f3f3a61665161d24c5b12d18f8171c5e2a43dfebbe3da7d7d2fe9ebc7088e` | `47ac81d7fb514b51e1ea639621d578d18eac3644e2e0fb2eb19cae2bfa0fbd84` | `1664fec0f9e0acc5f542988b7670b47c9fd940e9840e2bef8c7e4f1977578c53` |
| GEAR-006 mute/unmute | `cf664f34576e136fe50d8f2f7c92605c0816617f34560cd1e1c4c4a9fd6bd464` | `5b0e30c4b6abf8dd6ccba290f33d3c0ccd618e0768bbd5077d7bfedd5f4a7a0e` | `f75ead0a0917c2ac888c2b5eb316d0bafae088659a712c69ecbb78b76a75717a` |

### 14.2 Source facts — Ares v148 (implementation only)

Inspected pinned source `ares/component/audio/sn76489/sn76489.cpp`, blob SHA `f023c0979d4932ab77b3a4518207cb9cde98e153`.

- **FACT — Ares implementation:** `Noise::clock()` decrements the noise counter; on terminal count it reloads the divider. Only when `flip ^= 1` evaluates true does it assign `noise.output = noise.lfsr.bit(0)`, then shift the LFSR.
- **FACT — Ares implementation:** the assignment samples bit 0 before the shift. The output field is separate from the LFSR field and is not recomputed from the post-shift LFSR after that assignment.
- **FACT — Ares implementation:** noise-control writes set `rate`, `enable` and `lfsr = 0x8000`; that case does not explicitly assign `noise.output`, `noise.counter` or `noise.flip`.
- **FACT — Ares implementation:** `SN76489::power()` assigns `noise = {}`, which resets the output field along with the other noise state.
- These are facts about the pinned source implementation only. They are not FACT claims about physical SMS1/SN76489 behavior.

### 14.3 Trace-derived observations from #47341748807

The existing `SUNPSG1` trace records state after `SN76489::clock()`; it does not directly emit pre-clock, pre-shift and post-shift event records. The immediately preceding clock record nevertheless allows the old LFSR state to be reconstructed for the captured sequence.

| Fixture / tick | LFSR before shift (previous record) | LFSR after shift | Ares `noise_output` after clock | Meaning |
|---|---:|---:|---:|---|
| GEAR-005 / 479 | `0x4002` | `0x2001` | 0 | old bit 0 = 0; new bit 0 = 1 |
| GEAR-005 / 511 | `0x2001` | `0x9000` | 1 | old bit 0 = 1; new bit 0 = 0 |
| GEAR-006 / 479 | `0x0002` | `0x0001` | 0 | old bit 0 = 0; new bit 0 = 1 |
| GEAR-006 / 511 | `0x0001` | `0x8000` | 1 | old bit 0 = 1; new bit 0 = 0 |

- **OBSERVATION:** at these terminal-count events, Ares output matches the old LFSR bit 0 and not the post-shift bit 0.
- **OBSERVATION:** the first LFSR shift after the initial noise setup occurs at tick 31 in the captured traces. The output remains 0; because the sampled old bit is also 0, this does not by itself expose a value-changing latch update.
- **OBSERVATION:** GEAR-006 mute write is at tick 98 and unmute at tick 259. The LFSR continues changing during the muted interval (five transitions at ticks 127, 159, 191, 223 and 255); the captured output latch remains 0.
- **OBSERVATION:** both PCM streams first become non-zero at sample 110; the first Ares `noise_output` transition is tick 511 and the captured source-rate conversion predicts sample 110 (zero-sample onset error).
- **HYPOTHESIS/INFERENCE:** the observed output sequence is consistent with an independently retained latch updated from pre-shift LFSR bit 0 on the active noise-divider edge.
- The current GEAR-006 mute window occurs before `noise_output` becomes 1. It therefore does **not** discriminate whether a non-zero latch is retained through mute/unmute.
- Existing fixtures do not perform a noise-control rewrite after the latch becomes non-zero. They do not discriminate whether that write preserves or reinitializes the output latch.
- The trace does not include a `power()` event record or a second reset sequence. Cold-power and reset reinitialization are not runtime-verified by this artifact.

### 14.4 Discriminator coverage and disposition

| Required discriminator | Evidence in #47341748807 | Status |
|---|---|---|
| LFSR bit 0 before/after shift | Reconstructed from adjacent post-clock records at selected boundaries | PARTIAL |
| Ares output before/after shift | Post-clock output only; before value inferred from prior record | PARTIAL |
| First shift after noise configuration | Tick 31 observed; output value unchanged | PARTIAL |
| Non-zero latch retained through mute/unmute | Existing mute window precedes first output=1 | NOT COVERED |
| Noise-control rewrite after output=1 | No such write in either fixture | NOT COVERED |
| Cold power / reset latch initialization | Source inspected; runtime power event absent | NOT COVERED |
| PCM relation | Tick 511 ↔ sample 110 for both fixtures | PASS, limited to these captures |
| Patch hash / full source diff provenance | Not emitted by current runner | BLOCKED |

**Disposition: PARTIAL / BLOCKED.** The existing trace establishes the Ares pre-shift sampling relation for the cited events, but it does not close the requested latch-retention, post-latch mute, noise-control rewrite or reset discriminators. No policy change is justified.

### 14.5 Required next research-only increment

1. Add a separate versioned event trace in the disposable Ares source build. Preserve explicit event stages: `noise_clock_entry`, `divider_terminal`, `latch_before_assignment`, `latch_after_assignment`, `lfsr_before_shift`, `lfsr_after_shift`, `noise_clock_exit`, `noise_write_before/after`, and `power_before/after`. Do not alter the existing `SUNPSG1` binary format in place.
2. Record counter, flip, LFSR, old/new bit 0, output latch, rate, enable and attenuation in each relevant event. Include a monotonically increasing event sequence and the fixture-relative PSG tick; do not use host wall-clock time.
3. Add deterministic fixtures with identical ROM bytes and write schedules across reruns:
   - first divider/shift after noise-control setup, with a seed/phase that makes the sampled bit observable;
   - mute only after the output latch has become 1, keep muted across at least one later latch update, then unmute;
   - rewrite noise control after output latch has become 1 and inspect whether the latch holds or resets independently of the LFSR seed reset;
   - capture cold-power `power()` entry/exit. Treat an externally induced power/reset as a separate fixture and record the exact invocation path.
4. Capture PSG-only PCM for the extended fixtures only where the valid sample budget covers the event window. Preserve sample rate, stream filter, tap point, channel count, filters and source-rate metadata. PCM is corroboration, not a replacement for the digital event trace.
5. Emit the exact Ares source commit, ROM SHA-256, instrumenter script SHA-256, generated Ares patch SHA-256, patched-file list, Ares binary SHA-256, compiler/CMake/Ninja versions, OS image, raw event trace SHA-256 and PCM SHA-256 in the artifact manifest.
6. Extend the compiled SUN comparator as a research-only tool to evaluate explicit candidate relations (pre-shift sample, post-shift sample, independent hold latch, reset-on-write/reset-on-power). It must report exact event-level mismatch counts and first mismatch; no tolerance or majority vote.
7. Keep Ares as the sole primary software reference, Gearsystem non-authoritative/optional, and MAME source-only. Keep all SUN production code and `Tone2NoiseClockPolicy::BlockUnresolved` unchanged.

No code in the production PSG, CHRONOS, mixer, CPAL, YM2413 or VDP is authorized by this addendum. No R2/R3 gate or gameplay claim is promoted.


## 15. Preservação do baseline PSG V1 e comparação auditiva (2026-12-04)

### 15.1 Contexto e classificação

O responsável pelo projeto relata que o PSG V1 era funcional em gameplay e que sua sonoridade era próxima à de outros emuladores, mas que não foi realizada uma medição de acurácia com precisão suficiente. Registrar esse relato como **OBSERVATION — avaliação auditiva/funcional histórica do usuário**, não como resultado de benchmark, equivalência PCM ou validação de hardware.

A implementação V1 não deve ser descartada, reescrita ou tratada como autoridade física. Deve ser preservada como baseline comportamental e auditiva para comparação de regressões. A investigação V2 precisa explicar diferenças antes de substituir comportamentos que já produziam áudio funcional.

### 15.2 Baseline V1 fixada

Baseline: PR base `main`, commit `cfbfdd24bb02826d0454e61328966c9885abb644`.

| Arquivo | Blob SHA-1 |
|---|---|
| `native/sn76489/src/psg.rs` | `6e55d83eccf811805a3a7f413fa6c798086e0c68` |
| `native/sn76489/examples/psg_trace.rs` | `177e89657bd9ac94d4f7248cd890ec0f4c84ebae` |

**FACT — código V1 fixado:** o perfil SMS usa seed `0x8000`, máscara de 16 bits e taps 0/3 para white noise. `shift_noise_register()` copia `lfsr & 1` para `noise_output` antes de deslocar o LFSR. O teste `noise_mixer_outputs_the_bit_shifted_out_of_the_lfsr` verifica essa convenção no mixer.

**FACT — caminho de áudio V1:** `mix()` soma os quatro canais com a tabela de atenuação e normaliza por 0,25; o resultado passa por FIR próprio e por acumulação de fase para 48 kHz. O exemplo `psg_trace` usa `CLOCK_HZ = 3_579_545`, `SAMPLE_RATE = 48_000` e perfil SMS selecionável.

**OBSERVATION:** a convenção de saída de ruído V1 (bit antigo antes do shift) coincide com a convenção observada no código Ares v148. Isso não demonstra que todo o comportamento V1 coincide com Ares: reset, contador inicial, fase, escrita, filtro e mapeamento de amplitude precisam de comparação independente.

**UNKNOWN:** erro absoluto de frequência/fase, latência, resposta transitória, espectro, nível relativo, ruído de quantização e diferença PCM do V1 contra o hardware SMS1. A proximidade auditiva relatada não quantifica esses erros.

### 15.3 Plano de comparação sem apagar o baseline

A comparação deve ter três camadas separadas:

1. **Digital/event-level:** mesmas escritas e timestamps de entrada; comparar estado de registradores, contador, flip, LFSR e output latch. Aqui o V1 pode ser executado como terceira implementação histórica, sem autoridade para desempatar Ares e hardware.
2. **Amplitude/mix:** comparar transições de nível lógico e amplitude antes dos filtros. Registrar a tabela de atenuação, polaridade, escala e soma dos canais; não confundir amplitude normalizada com tensão analógica do SMS.
3. **PCM/renderização:** comparar saída V1 e Ares somente após registrar sample rate, formato, filtros, resampler, latência de grupo, ganho e DC offset. Primeiro usar timestamps absolutos derivados da sequência de escritas; não alinhar por correlação para ocultar erro de fase. Métricas mínimas: contagem de amostras, atraso de onset, cross-correlation apenas como diagnóstico secundário, erro RMS, erro máximo, correlação, espectro por banda e diferenças por janela.

A primeira fixture deve ser uma sequência curta e determinística de white noise com volume conhecido e escrita de mute/unmute após output não-zero, idêntica no V1 e no Ares. Depois repetir para periodic noise, tons isolados (incluindo períodos 0/1) e mistura multicanal. Preservar o WAV bruto de cada lado e o manifesto de proveniência.

A pipeline V1 não deve ser alterada para “combinar” com Ares. Se o V1 produzir som subjetivamente melhor, isso será registrado separadamente de precisão temporal/digital. Se o V2 divergir do V1, a divergência será quantificada e explicada; não será automaticamente corrigida em favor do V1.

### 15.4 Limites

- V1 é baseline histórica, não referência primária de precisão da investigação atual.
- Ares v148 continua a referência primária de compatibilidade de software; não prova isolada de silício.
- Gearsystem continua não-autoritativo; MAME source-only.
- Não modificar código de produção V1 ou V2 nesta comparação.
- Não alterar `Tone2NoiseClockPolicy::BlockUnresolved`.
- Não promover gates R2/R3 nem declarar gameplay SMS concluído.


## 16. Captura diferencial por eventos — Ares v148 × SmsPsg V2 (2026-12-04)

### 16.1 Proveniência e execução

- Branch: `research/psg-pcm-001-capture`.
- HEAD efetivamente testado pelos dois jobs: `d0c536b2a649fae58581f979f5722c6e52c6c164`.
- Workflow [#47363669845](https://github.com/leonardo201800478/SUN/actions/runs/47363669845): **SUCCESS**. O job Ares e o job Windows x64 do comparador compilado terminaram com sucesso.
- Ares v148: commit `0aafd85789215e84e1e43415c07d4c88461b7899`, core Master System (`ms`), perfil SMS1 NTSC-U.
- Ares instrumentado: binário SHA-256 `ed25c3e7329755d6d6af4e754443805312dcea4e4c74dfee069f798471147b59`.
- Patch descartável completo Ares: SHA-256 `e8ca60714c4a10aaa2d1cf145b0b644b19459fdd743f3ab2046cb21543052168`; header de eventos SHA-256 `2b005aefa0b4b7ca347f6225c2a035ebe2d91bf9c832487433ea821eaec3d348`.
- Instrumenters: `instrument_ares_psg_trace.py` SHA-256 `3ed42d08ed980978dfd9dc7ba1f8d7af28af20f1541d9b26a65a865aa86a209d`; `instrument_ares_psg_pcm.py` SHA-256 `652a754401dc6eb27c5c99af7a60e43167479afb9bd23b368846a7bca025024f`; `instrument_ares_output_events.py` SHA-256 `8ef7f23a91986edef3e675fa3423bdf5a841c42698b94f571caa2fa3b1fb4031`.
- ROM fixture: 32 KiB, SHA-256 `84a4bcde585d45406b42223b495fab3583144f7073f176a54975cee0979a11d2`. O arquivo `sun_psg_output_latch.sms` está presente no ZIP e seu hash foi recalculado.
- Artefato [15854564168](https://github.com/leonardo201800478/SUN/actions/runs/47363669845/artifacts/15854564168): ZIP SHA-256 `1a877408308eb2c0dc64c5f2d035ca11ce782b70f2d7118e9ec2f0c78a402103`; 135.052 bytes. O digest calculado após download coincide com o digest publicado pelo Actions.
- Trace `ares_output_latch_events.bin`: 17.932 registros, SHA-256 `c17107420753c7c444f8ae40b8f667656459d7e48258f21c6eb8fbb3ca674314`.
- PCM pós-resampler, stream `PSG` isolada (YM2413 excluído): 48.000 Hz, mono, IEEE-754 float64 LE, 1.536 frames. Primeiro sample não nulo: 110; RMS 0,08601686862161635; pico absoluto 0,20593747864190456. Container SHA-256 `83e4e3fd570c5bf981c209829f8fb9634f5db85ba64a39b20b9b17fb166cd521`; payload F64LE SHA-256 `a7ca4068eb5445451b9fd19ed5f734b700025150bd7da06be76efeeff275da99`.
- Os hashes do ZIP, trace, ROM, patch e PCM foram recalculados no artefato baixado e coincidem com o manifesto/log. O processo Ares terminou com código `-15` após a parada externa do trace; isso é o encerramento controlado do processo após atingir o orçamento, não falha de build/captura.

### 16.2 OBSERVATION — comportamento da implementação Ares v148

- Foram analisadas 256 atribuições de latch.
- Candidato pré-shift: 256/256 correspondências.
- Candidato pós-shift: 152/256 correspondências; 104 divergências.
- Retenção independente do latch: zero alterações inexplicadas em 17.931 fronteiras de eventos.
- Primeira transição do latch para nível não zero: tick 513.
- Reescrita do controle de ruído no tick 516: saída `1 -> 1`; LFSR reinicializado para `0x8000`. A saída não foi igualada ao bit 0 da nova seed.
- Escrita de mute no tick 517: saída `1 -> 1`. Foram observadas 33 saídas de clock durante mute; houve atualização do latch no tick 545 para saída 0.
- Unmute no tick 550: saída permaneceu 0.
- Uma chamada de `power()` foi registrada no startup, com saída posterior igual a zero. Não houve chamada de power/reset com latch previamente não zero.
- Conversão temporal da primeira transição: (513 \times 48000 / 223721.590909 \approx 110,065) amostras; o primeiro sample PCM não nulo observado foi o índice 110. É alinhamento compatível com a resolução desta captura, não evidência de fase física do chip.

Essas observações descrevem exclusivamente a implementação instrumentada Ares v148.

### 16.3 OBSERVATION — comparador compilado SmsPsg V2 × trace Ares

Comando executado no Windows x64, Rust 1.99.1:

```text
cargo fmt --manifest-path SUN-V2/Cargo.toml --all -- --check
cargo clippy --manifest-path SUN-V2/Cargo.toml --release --locked -p sun-sms-psg --examples -- -D warnings
cargo run --manifest-path SUN-V2/Cargo.toml --release --locked -p sun-sms-psg --example ares-output-events-compare -- artifacts/ares_output_latch_events.bin
cargo test --manifest-path SUN-V2/Cargo.toml --release --locked -p sun-sms-psg
```

Saída integral do comparador:

```text
PASS,artifacts/ares_output_latch_events.bin,ticks=8192,initial_noise_pitch=0,internal_mismatches=0,sun_output_mismatches=3328,first_sun_output_mismatch=Some((481, 1, 0, 8193)),ares_pre_shift_matches=256,ares_post_shift_matches=152
```

- **OBSERVATION:** 8.192 clocks/ticks foram reproduzidos; contador, flip e LFSR tiveram zero divergências.
- **OBSERVATION:** a saída lógica comparada divergiu em 3.328/8.192 ticks (40,625%). O primeiro mismatch é tick 481: SUN=1, Ares=0, LFSR pós-shift `0x2001`.
- **Causalidade local observada:** no tick 481, o bit 0 pré-shift era 0 e o bit 0 pós-shift tornou-se 1; o latch Ares permaneceu 0. No tick 513, o LFSR passou de `0x2001` para `0x9000`, enquanto o latch Ares mudou para 1 usando o bit anterior ao shift.
- O `PASS` do executável significa que o trace foi decodificado e reproduzido sem divergência nos campos internos comparados. Não significa equivalência da saída: o contador de 3.328 diferenças é um achado diferencial deliberado, não uma falha escondida pelo status.
- O comparador reconstrói o snapshot inicial a partir do primeiro `power_after`, aplica as escritas registradas e avança 16 clocks de entrada por evento de clock PSG. Ele compara contador, flip e LFSR, e compara `channel_logic_levels()[3]` com o latch Ares; não existe latch independente no estado V2 atual que possa ser comparado como campo interno.
- Testes do crate `sun-sms-psg`: 19/19 PASS. Formatação e Clippy dos exemplos: PASS.

### 16.4 Diferenças, limites e classificação

| Conclusão | Classificação | Limite |
|---|---|---|
| Ares v148 atualiza seu latch com o bit 0 pré-shift nas 256 atribuições capturadas | OBSERVATION | Implementação Ares fixada; não prova física |
| Ares mantém o latch em escrita de controle de ruído e mute/unmute nos eventos capturados | OBSERVATION | Somente a sequência desta fixture |
| Ares continua clockando e atualizando o latch durante mute | OBSERVATION | Implementação Ares e janela capturada |
| SmsPsg V2 reproduz contador, flip e LFSR Ares em 8.192 ticks | OBSERVATION | Estado inicial reconstruído do trace; fixture e perfil específicos |
| A saída lógica atual do V2 diverge do latch Ares em 3.328 ticks | OBSERVATION | Diferença de saída, não divergência do LFSR |
| Um latch independente é necessário para equivalência de saída com Ares nesta sequência | HYPOTHESIS/INFERENCE | Compatibilidade Ares não determina o hardware |
| A semântica física de amostragem, latch, mute e reset do SMS1 | UNKNOWN | Exige evidência independente de hardware/documentação primária |
| `power()` com latch previamente não zero | UNKNOWN / NOT COVERED | A única chamada capturada foi startup com saída zero |
| PSG V1 executado contra este mesmo trace/event schedule | NOT RUN | Baseline de código preservada, mas sem comparação diferencial executada |

A divergência de inicialização entre V1 e Ares permanece uma diferença de implementação: V1 inicializa contador/fase conforme o baseline documentado; Ares `power()` começa com contador/flip zero e executa o caminho de primeiro clock observado no trace. Não há base para escolher uma das fases como verdade física.

### 16.5 Experimento descartável seguinte — reset/power com latch não zero

**Estado:** PLANEJADO; ainda não executado.

Objetivo: separar três operações que não podem ser presumidas equivalentes: `SN76489::power()`, reset do sistema/dispositivo acionado externamente e escrita do registrador de controle de ruído.

1. Fazer auditoria do call graph no commit Ares fixado para localizar quem chama `SN76489::power()`, qual caminho representa cold power e qual caminho é usado por reset do sistema. Registrar nome da API, chamador e sequência real; não inventar uma API de reset.
2. Preparar três execuções independentes, cada uma partindo da mesma fixture e do mesmo estado determinístico:
   - **Cold power:** controle negativo, latch ainda zero; capturar `power_before/after`.
   - **Power/reset com latch ativo:** produzir latch=1 (após o evento observado no tick 513), congelar a sequência no limite determinístico e acionar a operação exata identificada no passo 1. Capturar estado antes/depois.
   - **Noise-control write com latch ativo:** controle separado, reproduzindo a escrita já observada no tick 516, sem chamar power/reset.
3. Se o caminho externo de reset do sistema não chamar `SN76489::power()`, instrumentar e testar esse caminho separadamente. Não o substituir por chamada direta ao método do dispositivo.
4. Em cada cenário, registrar separadamente LFSR, latch de saída, contador, flip, divisor/fase, rate, enable, mute e o primeiro evento de clock após a operação. Registrar entrada/saída da operação e identidade do chamador.
5. Manter traces versionados, sequência de eventos monotônica e timestamps em ticks PSG. Se o esquema atual não comportar os eventos sem ambiguidade, criar nova versão; não reinterpretar silenciosamente IDs existentes.
6. Capturar PCM PSG-only antes/depois quando a janela de amostras cobrir o evento; PCM é corroborativo e não substitui o trace digital.
7. Critérios discriminantes: latch preservado, latch zerado, latch atualizado no primeiro clock ou estado inconclusivo. Cada conclusão precisa ser derivada de eventos observados; se a API não puder ser acionada deterministicamente, marcar BLOCKED.
8. Depois desse experimento, executar a comparação digital V1 × mesmo schedule × Ares, sem alterar o baseline V1. Manter SmsPsg V2 apenas como comparador de pesquisa.

Nenhuma correção de produção é autorizada por esse plano. Não alterar PSG V1/V2, mixer, CPAL, YM2413, VDP, CHRONOS ou `Tone2NoiseClockPolicy::BlockUnresolved`. Não promover gates.

### 16.6 CI e estado de validação

- Workflow #47363669845 no SHA `d0c536b2a649fae58581f979f5722c6e52c6c164`: **PASS** nos jobs Ares e comparador compilado.
- `cargo fmt` no workspace SUN-V2: **PASS**.
- Clippy Release dos exemplos do crate `sun-sms-psg`, com `-D warnings`: **PASS**.
- Testes Release do crate `sun-sms-psg`: **PASS**, 19/19.
- SUN V2 CI #47363680522 no mesmo SHA: **PASS** nas validações aplicáveis; CHRONOS R2/R3 **SKIPPED**, não PASS.
- PSG microbenchmarks #47363680494 no mesmo SHA: **PASS**. O resultado não é evidência de fidelidade ou frame pacing.
- Nenhum código de produção foi alterado; nenhum gate foi promovido; PR #1551 permanece aberto e sem merge.


## 17. Auditoria do call graph de reset/power — Ares v148 (2026-12-04)

### 17.1 Proveniência

Auditoria feita nos arquivos do repositório `ares-emulator/ares`, todos lidos no commit fixado `0aafd85789215e84e1e43415c07d4c88461b7899` (v148). Os valores abaixo são Git blob SHA-1, não SHA-256:

| Arquivo | Blob SHA-1 |
|---|---|
| `ares/ms/system/system.cpp` | `ad53ffbb7d04287623d33b50e75cde2096536398` |
| `ares/ms/system/system.hpp` | `3a8435950ca872832ce7f4b382c00744df6c91af` |
| `ares/ms/system/controls.cpp` | `0a58b7ec7d11049ba9ae7560f4defc09e3dd7b70` |
| `ares/ms/system/serialization.cpp` | `4468a61dcdb356117b89fbbb299d93a022314fc2` |
| `ares/ms/psg/psg.cpp` | `2557b94164cf835f30333e34e6bcd79764c67466` |
| `ares/ms/psg/psg.hpp` | `4896835dc4b338f59356a6f21c1e537d7aac5a11` |
| `ares/component/audio/sn76489/sn76489.cpp` | `f023c0979d4932ab77b3a4518207cb9cde98e153` |
| `ares/component/audio/sn76489/sn76489.hpp` | `625ca5accf900323c618cf94e3e137939d45471f` |
| `ares/ares/node/system.hpp` | `31c96348cead7bd8e75bad7bbfc1eb31d2fe1c8c` |
| `desktop-ui/input/hotkeys.cpp` | `772f69b23c945a44f605e2798b783872b613713e` |
| `desktop-ui/presentation/presentation.cpp` | `72f3bfcd1c4af964f117d6b224e3b833381b6112` |
| `desktop-ui/emulator/emulator.cpp` | `8e0e1d32b4638c518d0f1a0b6ea1bac79d41eb7a` |

### 17.2 FACT — caminho de reset do host

1. O carregamento de um jogo no desktop chama `root->power()` depois de `Emulator::load()`; esse é o caminho de cold power.
2. O atalho de host `Reset System` e o item `System → Reset` chamam `emulator->root->power(true)`.
3. `Node::System::power(bool reset = false)` encaminha o argumento para o callback registrado em `System::load()`, que é `std::bind_front(&System::power, this)`.
4. `MasterSystem::System::power(bool reset)` executa `psg.power()` sem ramificação em `reset`. Portanto, para o PSG, o caminho observado de cold power e o reset de host chegam ao mesmo método `PSG::power()`.
5. `PSG::power()` chama `SN76489::power()` e recria a thread PSG com `Thread::create(system.colorburst() / 16.0, ...)`.
6. `SN76489::power()` zera `tone0`, `tone1`, `tone2`, `noise` e `latch`. Como `noise.output` faz parte de `noise`, essa atribuição também zera o latch digital de saída da implementação.

**Consequência de compatibilidade de software:** no código Ares v148 fixado, um reset de host executado com latch previamente não-zero deve zerar o latch ao passar por `SN76489::power()`. Isso é uma dedução direta do caminho-fonte; ainda não é uma captura runtime do estado anterior/depois.

### 17.3 Distinções que não podem ser colapsadas

- **Cold power:** `Emulator::load()` chama `root->power()` com o argumento default `false`.
- **Reset do host:** hotkey/menu chamam `root->power(true)`; o callback Master System recebe `reset=true`, mas o corpo de `System::power(bool reset)` não diferencia esse valor no caminho PSG.
- **Escrita do controle de ruído:** `SN76489::write()` atualiza `noise.rate`, `noise.enable` e `noise.lfsr = 0x8000`; não atribui `noise.output`. Isso explica a retenção observada na fixture de escrita sem tornar a escrita equivalente a power.
- **Reset do controle SMS no perfil NTSC-U:** `Controls::poll()` apenas encaminha o estado do botão `Reset` para `platform->input(reset)`; não chama `System::power(true)`. O botão `Pause` provoca NMI na CPU. Não usar o botão de pausa como reset do PSG.
- **Restore de save state:** `System::unserialize()`, quando `synchronize` é verdadeiro, chama `power()` e em seguida restaura os componentes por `serialize(s, synchronize)`. O estado final do PSG é sobrescrito pelo estado serializado; esse fluxo não deve ser confundido com um reset de host.

### 17.4 Disposição e lacunas

| Questão | Resultado | Status |
|---|---|---|
| Cold power chama o caminho PSG → SN76489 power | Confirmado no código | FACT |
| Reset do host chama `Node::System::power(true)` | Confirmado em hotkey e menu | FACT |
| Reset do host chega a `SN76489::power()` | Confirmado pelo callback e call graph | FACT |
| Reset de host limpa `noise.output` em Ares | Consequência do `noise = {}` | FACT — fonte |
| Latch não-zero antes/depois de reset real | Ainda não capturado em runtime | NOT RUN |
| Primeiro clock PSG depois do reset e fase/divisor | Ainda não capturado | NOT RUN |
| Botão Reset SMS NTSC-U executa power no core Ares | Não; o caminho lido apenas encaminha input | FACT — código v148 |
| Comportamento físico do reset no SMS1 | Sem evidência física | UNKNOWN |

### 17.5 Próxima execução discriminante — RESET-LATCH-002

O experimento precisa acionar a API pública `Node::System::power(true)`, não chamar diretamente `SN76489::power()` como substituto do reset.

- Produzir latch Ares=1 com a mesma fixture determinística, verificar o estado imediatamente antes do reset e preservar o evento/tick que o produziu.
- Acionar `Node::System::power(true)` por um adaptador de teste de host que invoque o mesmo callback público usado pelo menu/atalho. Registrar o ponto de invocação, argumento `true`, identidade do callback e a cadeia `System::power → PSG::power → SN76489::power`. Não chamar o método de dispositivo diretamente.
- Manter cold power como controle separado e manter noise-control write como terceiro cenário independente.
- Evoluir o trace para schema versionado (proposta `SUNPSGE2`): o schema atual `SUNPSGE1` não representa sem ambiguidade a entrada/saída de `System::power(reset)`, o valor de `reset`, o chamador, o mute externo do PSG e os limites de `PSG::power()`. Não reutilizar IDs/campos antigos com semântica nova.
- Capturar estado antes/depois em fronteiras distintas: `System::power`, `PSG::power`, `SN76489::power`; incluir LFSR, output latch, counter, flip, rate, enable, volume, mute e tick monotônico. Registrar a primeira entrada de clock PSG após o retorno da API.
- A fase do scheduler/Thread deve ser registrada apenas se o estado interno real estiver acessível sem alterar a semântica. Se não estiver disponível, marcar o campo UNKNOWN; não inferir fase apenas pelo primeiro evento.
- Se o adaptador não puder chamar deterministicamente a API pública fora do método do dispositivo, marcar BLOCKED e não substituir por uma chamada direta.
- PCM PSG-only continua suplementar; não usar PCM para inferir o latch quando o trace digital estiver disponível.

**Estado deste closeout:** auditoria do call graph concluída; RESET-LATCH-002 ainda NOT RUN. Nenhum código de produção SUN foi alterado. Ares permanece referência de compatibilidade de software, não autoridade física. Nenhum gate R2/R3 promovido; PR #1551 permanece aberta e sem merge.


### 17.6 RESET-LATCH-002 — execução runtime concluída

**Status: PASS para o caminho de software Ares v148; UNKNOWN para hardware físico SMS1.**

- Workflow de captura: [#47391370980](https://github.com/leonardo201800478/SUN/actions/runs/47391370980). Jobs `Pinned ares v148 event trace and PSG-only PCM` e `Compiled SUN PSG versus event-level Ares trace`: **SUCCESS**.
- Artefato: [15872075200](https://github.com/leonardo201800478/SUN/actions/runs/47391370980/artifacts/15872075200), ZIP SHA-256 `fa8d2e0c41e317fd25fb17fb5c548482fe20d32755b44f4d1021cc703ad0383d`.
- Ares v148 commit `0aafd85789215e84e1e43415c07d4c88461b7899`; binário SHA-256 `c6912cdcfd888158f20fc6368a24419201fcc416db1c813a69ab53195b41c9c7`.
- Perfil SMS1 NTSC-U. Fixture ROM de reset: SHA-256 `f0c227adbb1f7bbf02c2d3c0a6b7fc19f9e3a5bdb763698947161bd2f29a4830`.
- O adaptador de teste no host invocou exatamente `emulator->root->power(true)`, a mesma expressão usada pelo hotkey/menu Reset System, sob `Program::Guard`. Não chamou `SN76489::power()` diretamente.
- `reset_api_matches_host_hotkey_and_menu_expression=true`; ordem observada: host request → System power entry → PSG power entry → PSG power exit → System power exit → host return.
- Antes de `PSG::power()`: counter=15, flip=0, LFSR=`0x6D34`, mute=0, output latch=1. Depois: counter=0, flip=0, LFSR=`0x8000`, mute=0, output latch=0. O limite de `SN76489::power()` confirmou output 1 → 0.
- Primeiro clock de ruído após o retorno da API: tick PSG 7155; counter 0 → 16; flip 0 → 1; LFSR `0x8000` → `0x4000`; output permaneceu 0. O pedido de reset foi registrado no tick 7154.
- Trace de eventos de reset: 10 registros; SHA-256 `cdf721dd9c23abef8a30ab6c070c41a241c43e43fea4cd1436b9382b903b7ddd`. Trace digital combinado: 17.937 registros; SHA-256 `e9fc1bf3abf7eeab9630a58a71d3054f7ca6c6895600b94e7faf7937591a67f2`.
- PCM corroborativo da fixture de reset: stream PSG isolado, YM2413 excluído, post-resampler, 48 kHz mono float64 LE, 1.536 frames; primeiro sample não zero 110; container SHA-256 `6cf31638f1ec70a262a32680b3b64cd28f46a664a31a693f143f8008a5392bd1`; raw SHA-256 `39721a913e421e694e081b8636e5840dd52ced5dd8c7f75c34a1a2c966b2cc1c`. PCM não substitui o trace digital.

**Classificação:**
- **FACT — call graph Ares v148:** o reset de host passa por `Node::System::power(true)` → `System::power` → `PSG::power` → `SN76489::power`.
- **OBSERVATION — runtime Ares:** nesta fixture, o latch não zero foi limpo e o primeiro clock pós-reset produziu a transição de contador/flip/LFSR acima.
- **UNKNOWN:** se o hardware SMS1 real possui a mesma semântica de reset, a mesma fase de divisor ou a mesma sequência de primeiro clock. O experimento não acionou botão físico nem mediu silício; o adaptador chamou a API de host diretamente.

### 17.7 Comparador de saída e regressão no mesmo SHA

- Workflow PCM PSG-only: [#47391371023](https://github.com/leonardo201800478/SUN/actions/runs/47391371023), **SUCCESS**; artefato [15870851333](https://github.com/leonardo201800478/SUN/actions/runs/47391371023/artifacts/15870851333), ZIP SHA-256 `e74d4590f37aec2cf46c4df4a6fe5c1dc79c74044319ea3707c721c5c17172eb`.
- GEAR-005 white e GEAR-006 mute/unmute: captura do stream PSG apenas, depois do resampler/high-pass do core Ares, sem YM2413; 48 kHz mono float64 LE, 1.536 frames por fixture; primeiro sample não zero 110 em ambas.
- O comparador SUN Release executou 8.191 ticks por fixture com zero divergências de contador/flip/LFSR. A saída lógica SUN divergiu do latch de saída Ares em 3.520/8.191 ticks no GEAR-005 white e 994/8.191 no GEAR-006; primeiro mismatch no tick 479. Isso é resultado diferencial, não equivalência aprovada.
- O comparador de eventos do output latch executou 8.192 ticks: zero divergências internas, 3.328 divergências de saída SUN, primeiro mismatch tick 481; candidato pré-shift Ares 256/256, candidato pós-shift 152/256. O status PASS significa que a captura e o comparador executaram e verificaram os resultados esperados, não que as saídas sejam iguais.
- SUN V2 CI [#47391378818](https://github.com/leonardo201800478/SUN/actions/runs/47391378818): **PASS** nos jobs aplicáveis. CHRONOS R2/R3 **SKIPPED**, não PASS. Crate `sun-sms-psg`: fmt/Clippy dos exemplos PASS e testes Release 19/19 PASS.
- Microbenchmark PSG device-local [#47391378790](https://github.com/leonardo201800478/SUN/actions/runs/47391378790): **SUCCESS**, artefato [15870203447](https://github.com/leonardo201800478/SUN/actions/runs/47391378790/artifacts/15870203447). Runner Windows Server 2025, Intel Xeon Platinum 8573C, Rust 1.99.1; 3 processos × 40 amostras por cenário. Medianas agregadas das 36 observações por granularidade: bulk p50 55,3 µs / p95 69,4 µs / p99 82,95 µs (1.721,6× realtime); chunks 256 p50 68,2 µs / p95 85,85 µs / p99 98,25 µs (1.400,5×); chunks 16 p50 179,3 µs / p95 276,2 µs / p99 314,95 µs (524,3×). São custos do núcleo digital isolado, não custo por frame SMS, nem medição no PC do responsável.

### 17.8 Baseline V1 — limite de consulta e comparação

- O baseline V1 permanece congelado e é **somente consulta/evidência**. Conforme `SUN-V2/PROJECT_INSTRUCTIONS.md`, não deve ser compilado, executado, testado, incluído em CI nem referenciado por dependência de path no V2.
- A inspeção estática de `native/sn76489/src/psg.rs` (blob congelado `6e55d83eccf811805a3a7f413fa6c798086e0c68`) mostra que `reset_inner()` limpa `noise_output`, zera a fase do divisor, inicializa o LFSR pelo perfil e define o contador de ruído para `0x10` após atualizar `noise_period`.
- Isso difere da observação de Ares v148: `SN76489::power()` zera o estado de ruído (`counter=0`, LFSR=`0x8000`, output=0), e o primeiro clock capturado recarrega o contador para 16 e alterna o flip. É uma diferença entre implementações de software; **não** decide qual é o comportamento físico do SMS1.
- Não criar um harness executável V1 nem copiar fontes V1 para SUN-V2. A comparação V1 fica restrita a revisão de código já preservado e documentação de diferenças.

### 17.9 Evidência documental e questão física ainda aberta

- [SMS Power — SN76489](https://www.smspower.org/Development/SN76489): descreve reloads de contador `0x10`, `0x20`, `0x40` ou Tone 2; shift do LFSR na borda de subida do contador de ruído; e a saída associada ao bit deslocado para fora. A mesma página apresenta pseudocódigo que faz o shift e depois atribui `Output = ShiftRegister & 1`. A relação entre o bit deslocado para fora e o bit pós-shift precisa ser tratada com cuidado; o pseudocódigo e a descrição textual não devem ser simplificados em uma única afirmação sem rastrear a convenção de índice.
- [SMS Power — SMS Official Docs](https://www.smspower.org/Development/SMSOfficialDocs): descreve o controle do PSG pela porta `$7F`, o clock de ruído e as seleções documentadas Clock/2, Clock/4, Clock/8 e Tone Generator #3. Não especifica a fase do divisor após reset de host nem a retenção/limpeza de um output latch interno durante warm reset.
- [SMS Power — GG Official Docs, PSG Manual](https://www.smspower.org/Development/GGOfficialDocs): afirma que os dados são imediatamente latched e que a saída fica OFF no power-on reset; recomenda ao software desligar a saída no início. Isso é evidência documental para power-on, não uma especificação completa do reset de host do SMS1.
- **OBSERVATION Ares:** latch de saída combina 256/256 com o candidato pré-shift e 152/256 com o candidato pós-shift na amostra capturada; a V2 atual compara o bit pós-shift do LFSR e diverge do latch Ares nos cenários testados. Ares continua referência de compatibilidade de software, não prova de silício.
- **UNKNOWN físico:** instante exato de amostragem do bit de ruído pelo mixer SN76489 SMS1; semântica de latch em reset de host; fase do divisor e do primeiro clock após reset; possível diferença entre power-on, reset externo e reset do host/emulador.

### 17.10 Próxima etapa autorizada — fechar a evidência digital sem alterar produção

1. Manter `Tone2NoiseClockPolicy::BlockUnresolved` como default e não alterar a semântica de output da V2 com base apenas no Ares.
2. Preparar uma matriz de vetores discriminantes para saída pré-shift/pós-shift, write de noise-control com latch ativo, mute/unmute e reset de host, com estados iniciais, eventos e checksums explícitos.
3. Revisar a convenção de bit/índice na fonte SMS Power e confrontá-la com os traces Ares já capturados; registrar o que é FACT documental, OBSERVATION de software, INFERENCE ou UNKNOWN físico.
4. Se houver acesso a hardware SMS1 real, definir ROM de diagnóstico e método de captura externo antes de promover qualquer hipótese. Sem medição física, manter as lacunas UNKNOWN.
5. Depois de fechar a matriz digital, reavaliar a necessidade de um modelo de saída separado do LFSR na V2, sempre em branch isolada, com testes diferenciais e sem alterar o comportamento padrão até haver evidência suficiente.

**Limites preservados:** V1 apenas leitura estática; nenhum build/test/CI V1; nenhum código de produção V1/V2 alterado; nenhum código Ares versionado; nenhum gate R2/R3 promovido; PR #1551 permanece aberta e sem merge.


## 17.11 Reconciliação documental da fase do bit de saída (2026-12-04)

- Novo documento: [PSG_SMS1_BIT_PHASE_RECONCILIATION_001.md](PSG_SMS1_BIT_PHASE_RECONCILIATION_001.md).
- A documentação SMS Power diz que o bit deslocado para fora vai ao mixer, mas o pseudocódigo apresentado executa shift à direita antes de `Output = ShiftRegister & 1`. Com índices 0=LSB..15=MSB, o primeiro é o bit 0 pré-shift; o segundo é o antigo bit 1. Registrar como ambiguidade documental de fase/ordem, sem declarar erro da fonte nem verdade física.
- Fonte Ares v148 fixada: `ares/component/audio/sn76489/sn76489.cpp`, blob `f023c0979d4932ab77b3a4518207cb9cde98e153`. No evento flip 0→1, atribui `output = lfsr.bit(0)` antes de deslocar o LFSR à direita. Noise-control write redefine rate/enable/LFSR, sem atribuir output/counter/flip; `power()` zera a estrutura noise.
- Vetores discriminantes do trace: GEAR-005 tick 479 `0x4002 → 0x2001`, bits pré/pós 0/1, output Ares 0; tick 511 `0x2001 → 0x9000`, bits 1/0, output 1. GEAR-006 tick 479 `0x0002 → 0x0001`, bits 0/1, output 0; tick 511 `0x0001 → 0x8000`, bits 1/0, output 1. Nos quatro eventos, Ares coincide com bit pré-shift.
- **Disposição:** reconciliação de software/documentação concluída; fase física SMS1 continua UNKNOWN. Nenhuma mudança de PSG de produção; `Tone2NoiseClockPolicy::BlockUnresolved` preservado.


## 17.12 Auditoria secundária MAME source-only — fase de saída (2026-12-04)

- MAME está fixado em `20d278a27f121c8ef0ca561622267775fa9cab9d`; fonte `src/devices/sound/sn76496.cpp`, blob `85bae2ff3d26af11460232af3b2472ebe30ec4cd`.
- O VDP 315-5124 instancia `SEGAPSG` (`src/devices/video/315_5124.cpp`, blob `e343586abfd580461975e66253ecd194e86d02f4)); o driver SMS encaminha ports `0x40–0x7f` ao PSG do VDP (`src/mame/sega/sms.cpp`, blob `b494978702c4368f2f18798d883ec21b12bda74b`).
- No caminho Sega-style, MAME desloca `m_RNG` à direita e depois define `m_output[3] = m_RNG & 1`; o write de noise também reinicializa RNG e output. **OBSERVATION de fonte:** a saída é derivada pós-shift e o write atualiza a saída, diferentemente do latch independente Ares v148.
- Esta é auditoria source-only: MAME não foi compilado nem executado. Não arbitra Ares/MAME nem demonstra o chip físico.
- Disposição: existem duas famílias de implementação de software nas fontes fixadas (Ares pré-shift/latch independente; MAME pós-shift/saída derivada). SMS Power tem prosa/pseudocódigo com diferença de fase. Hardware SMS1 permanece UNKNOWN; nenhuma mudança de produção autorizada.


## 17.13 Reexecução completa — latch, reset, PCM e microbenchmark (2026-12-04)

### CI do HEAD documental corrigido

- HEAD validado: `fd8e204ac90f2224657782693e1caf43213716d0`.
- SUN V2 CI [#47399029754](https://github.com/leonardo201800478/SUN/actions/runs/47399029754): **SUCCESS**. Windows Rust workspace (fmt, Clippy, tests, Release), PowerShell tooling, V1 isolation, PSG diagnostic ROM generator, documentation patch hygiene, workflow validation e quality/unit regression: **PASS**.
- CHRONOS R2 e R3: **SKIPPED**, não contabilizados como PASS e sem promoção de gate.
- PSG device-local microbench [#47399029774](https://github.com/leonardo201800478/SUN/actions/runs/47399029774): **SUCCESS**. Artefato `15874053126`, ZIP SHA-256 `8f6e5cd54a003442128539753cabf30e5c9f417bf6014d2334a8b8a494e5d9e7`.

### OUTPUT-LATCH-001 reexecutado

- Workflow [#47398921951](https://github.com/leonardo201800478/SUN/actions/runs/47398921951): Ares v148 instrumentado, captura e comparador compilado: **SUCCESS**. Artefato [15873369026](https://github.com/leonardo201800478/SUN/actions/runs/47398921951/artifacts/15873369026), ZIP SHA-256 `76497d47158e150b6338991f1bbca756fcaa90da87cc027798cd2b767f37a05b`.
- Ares commit `0aafd85789215e84e1e43415c07d4c88461b7899`; binário SHA-256 `c6912cdcfd888158f20fc6368a24419201fcc416db1c813a69ab53195b41c9c7`; ROM SHA-256 `84a4bcde585d45406b42223b495fab3583144f7073f176a54975cee0979a11d2`.
- 17.932 eventos capturados, 256 atribuições do latch: candidato pré-shift **256/256**, pós-shift **152/256** (104 divergências). Retenção do latch: 0 divergências em 17.931 fronteiras de eventos.
- Noise-control rewrite no tick 516: output `1 → 1`, LFSR reinicializado para `0x8000`; candidato de preservar latch coincide, candidato de copiar o bit do seed não coincide.
- Mute write no tick 517 preserva output=1; 33 saídas de clock ocorrem durante mute, incluindo atualização do latch no tick 545 para output=0. Unmute no tick 550 preserva output=0. Portanto, nessa implementação, mute não congela a evolução interna do ruído e os writes mute/unmute não reescrevem diretamente o latch.
- PCM PSG-only pós-resampler: 48 kHz, mono, float64 LE, 1.536 amostras; primeira amostra não-zero=110. Container SHA-256 `83e4e3fd570c5bf981c209829f8fb9634f5db85ba64a39b20b9b17fb166cd521`; payload SHA-256 `a7ca4068eb5445451b9fd19ed5f734b700025150bd7da06be76efeeff275da99`.
- Trace de eventos SHA-256 `c17107420753c7c444f8ae40b8f667656459d7e48258f21c6eb8fbb3ca674314`. A captura e o comparador demonstram propriedades do build Ares fixado; não demonstram o chip físico.

### RESET-LATCH-002 reexecutado com latch ativo

- No mesmo workflow #47398921951, o adaptador chamou `emulator->root->power(true)` no tick 3420, mesma expressão pública usada pelo hotkey/menu Reset System do Ares.
- Antes de `SN76489::power()`: counter=5, flip=0, LFSR=`0xB269`, mute=0, output=1. Depois: counter=0, flip=0, LFSR=`0x8000`, mute=0, output=0.
- Ordem observada: host request → System power entry → PSG power entry → PSG power exit → System power exit → host return.
- Primeiro clock pós-reset no tick 3421: counter 0→16, flip 0→1, LFSR `0x8000 → 0x4000`, output 0→0.
- Reset trace SHA-256 `856a54f2d940c93cdd6bf0bb357feaaf1f56904f918823136a2fce22403e2d27`; trace principal associado ao reset SHA-256 `3e42d08b3085f9f03f7f8c0f80ba8953a846651df0abbe714a2c75db0612105e`; ROM SHA-256 `f0c227adbb1f7bbf02c2d3c0a6b7fc19f9e3a5bdb763698947161bd2f29a4830`.
- **OBSERVATION:** a chamada pública de reset do host Ares limpa latch não-zero e reinicializa o estado interno conforme acima. Continua sendo observação do caminho de software Ares, não reset de hardware SMS1.

### PCM-001 e comparador digital reexecutados

- Workflow [#47398921853](https://github.com/leonardo201800478/SUN/actions/runs/47398921853): Ares v148 PSG-only PCM + traces e comparador SUN compilado: **SUCCESS**. Artefato [15877077378](https://github.com/leonardo201800478/SUN/actions/runs/47398921853/artifacts/15877077378), ZIP SHA-256 `d3017bf7d77bd44fe2416f3a3ccbf6b8110e809d14399f60af2ec616351157c1`.
- GEAR-005 ROM SHA-256 `9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3`; trace SHA-256 `8b6f3f3a61665161d24c5b12d18f8171c5e2a43dfebbe3da7d7d2fe9ebc7088e`.
- GEAR-006 ROM SHA-256 `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a`; trace SHA-256 `cf664f34576e136fe50d8f2f7c92605c0816617f34560cd1e1c4c4a9fd6bd464`.
- Nos dois casos, captura PSG-only pós-resampler a 48 kHz encontrou a primeira amostra não-zero em 110, com erro 0 em relação ao valor esperado do fixture. YM2413 excluído. Gearsystem opcional: **SKIPPED**.
- Comparador SUN Release: 8.191 ticks por fixture; zero divergências internas em counter/flip/LFSR; saída diverge em 3.520 ticks GEAR-005 e 994 ticks GEAR-006, primeiro mismatch no tick 479 em ambos. O job PASS significa que os resultados esperados do comparador foram reproduzidos; não é equivalência do output.

### Microbenchmark device-local reexecutado

- Ambiente de workflow Windows x64; três processos independentes, 40 amostras por cenário, 100 ms de tempo virtual por amostra; clock de entrada 3.579.545 Hz e 22.372 internal ticks por amostra.
- Escopo estrito: núcleo digital do PSG isolado, sem CHRONOS, bus, PCM, DSP, mixer, CPAL ou GUI. Modos Tone2 são comparações experimentais, não aprovação de perfil.
- No cenário fixo periódico div16, mediana das três estatísticas por processo (não percentil agregado das 120 amostras):
  - bulk: p50 50,3 µs; p95 52,8 µs; p99 81,3 µs;
  - chunk 256: p50 56,9 µs; p95 58,7 µs; p99 77,1 µs;
  - chunk 16: p50 159,8 µs; p95 314,5 µs; p99 324,0 µs.
- No cenário fixo white div16, mesma agregação:
  - bulk: p50 55,5 µs; p95 67,6 µs; p99 71,5 µs;
  - chunk 256: p50 62,1 µs; p95 73,2 µs; p99 76,3 µs;
  - chunk 16: p50 184,3 µs; p95 331,4 µs; p99 342,5 µs.
- Esses números são medianas das métricas p50/p95/p99 reportadas por cada um dos três processos. Não são p95/p99 globais de todas as amostras, nem custo de frame SMS ou medição no PC do responsável.
- O benchmark não autoriza otimização sem perfil integrado, nem prova cumprimento do orçamento de 8 ms/frame.

**Disposição atual:** evidência digital Ares para rewrite, mute/unmute e reset host está reproduzida; divergência do output SUN/Ares persiste. SMS1 físico permanece UNKNOWN. Nenhuma mudança de produção; V1 source-only; `Tone2NoiseClockPolicy::BlockUnresolved` permanece default; CHRONOS R2/R3 SKIPPED; PR #1551 aberta e sem merge.


## 17.14 Fontes primárias e empíricas adicionais — limite de transferência para SMS1

### TI SN76489AN datasheet (discrete IC)

- Fonte: [Texas Instruments — SN76489AN datasheet, Engineering Staff of TI](https://ftp.whtech.com/datasheets%20and%20manuals/Datasheets%20-%20TI/SN76489.pdf), especialmente a seção “Noise Generator”.
- **FACT documental para SN76489AN:** a fonte de ruído é um shift register com feedback XOR e proteção contra lock-up em zero; quando o noise control register muda, o shift register é cleared; a saída da fonte de ruído segue para um atenuador.
- **Não especificado no datasheet:** qual bit do registrador alimenta o mixer em relação ao instante do shift, se existe latch de saída separado, qual valor de saída após clear e o comportamento em reset de host.
- **Limite de aplicabilidade:** é o SN76489AN discreto TI. Não é documentação do PSG integrado ao VDP Sega 315-5124/315-5246; não transferir automaticamente seu estado de reset, largura ou fase para SMS1.

### SMS Power — evidência empírica de sequência SMS1

- A página [SMS Power — SN76489](https://www.smspower.org/Development/SN76489) registra no histórico de 21/04/2003 que Charles MacDonald amostrou o ruído do SMS1 e encontrou o mesmo padrão de bits que SMS2, Game Gear e Genesis.
- **OBSERVATION documental de medição histórica:** existe uma alegação explícita de amostragem do padrão de ruído do SMS1. Ela sustenta comparação da sequência de bits, mas não publica, nesse registro, trace digital com bordas, latch-before/after, reset ou alinhamento de fase do mixer.
- Portanto, não usar essa nota como prova de que o SMS1 amostra pré-shift ou pós-shift, nem como prova de retenção de latch em noise-control write ou reset.

### John Kortink — SN76489 discreto/BBC, não SMS1

- Fonte: [John Kortink — SN76489 sound chip details](https://www.zeridajh.org/articles/me_sn76489_sound_chip_details/index.html), pesquisa com SN76489 em Acorn BBC.
- O autor relata uma sequência empírica de comprimento 32767 (2^15−1), compatível com registrador de 15 bits, e apresenta uma fórmula em que a saída é o inverso de new_value[0] depois do shift.
- **Limite:** o alvo da medição é o SN76489 discreto usado no BBC; a própria análise descreve uma construção de 15 bits. Não é evidência direta do PSG Sega de 16 bits do SMS1. Serve para demonstrar que variantes da família não devem compartilhar convenções sem evidência.

### Disposição consolidada

### Correção de escopo — SMS Power histórico (2026-12-04)

A nota histórica de 21/04/2003 sobre amostragem do padrão SMS1, isoladamente, não publica fase. Entretanto, a discussão SMS Power de 22–25/03/2002 [SN76489 noise thread](https://www.smspower.org/forums/1764-SN76489NoiseThread) publica um algoritmo derivado de dados amostrados que lê bit 0 antes do shift e relata correspondência com o sample bit data. Ver `PSG_SMS1_HISTORICAL_NOISE_SEQUENCE_001.md`. Portanto, não é mais correto dizer que nenhuma evidência histórica trata da fase: há suporte documental forte para pré-shift na sequência observável. O que permanece UNKNOWN é a topologia física do latch, o alinhamento absoluto com reset e a reação física imediata a writes/reset.

### Disposição consolidada

- TI AN confirma o clear do shift register após alteração do noise control no discrete IC, mas não especifica o latch de saída.
- SMS Power registra amostragem empírica do padrão SMS1, mas não o alinhamento temporal nem o reset/latch.
- Ares v148 e MAME fixados divergem na representação da saída; o comparador candidato de latch pré-shift está em validação research-only.
- **UNKNOWN físico mantido:** fase exata de amostragem do output SMS1, latch independente versus saída combinacional, retenção após noise-control write e estado após reset de host.
- Nenhuma promoção de política ou alteração de produção baseada nessas fontes isoladamente.


### PSG — histórico de sequência SMS e comparador de output-state (2026-12-04)

- Novo documento: `docs/sms/PSG_SMS1_HISTORICAL_NOISE_SEQUENCE_001.md`. SMS Power forum (22–25/03/2002) relata modelo derivado de ruído SMS amostrado: seed de sequência 0x4000, taps 0/3, período 57.337; o código posterior lê bit 0 antes do shift e afirma correspondência com os dados amostrados.
- SUPER PSG User Manual 1.0 (2013–2014), fonte secundária VST, registra Sega integrated 16-bit, taps B0/B3, período 57.337 e seed/reset 0x8000. A recorrência dá 0x8000→0x4000 em um shift; é uma explicação plausível para o seed de sequência 0x4000 do fórum, sem sincronização de reset publicada.
- SMS Power forum (2004) contém estimativa tentativamente descrita de 53.537 estados. A enumeração da recorrência exata do modelo 2002 e o manual 2013 dão 57.337; preservar 53.537 como estimativa histórica conflitante, não adotada.
- Output-latch comparator Rust research-only validado: workflow #47402061795 **SUCCESS**. OUTPUT-LATCH trace: 8.192 clock exits, 256/256 assignments pré-shift, 152/256 pós-shift, 0 mismatch no modelo de saída pré-shift (reset low, amostra bit0 pré-shift, retenção entre shifts). SUN output ainda diverge em 3.328 ticks, primeiro tick481. RESET-LATCH trace: 8.192 exits, 257/257 pré-shift, 172/257 pós-shift, 0 mismatch no modelo; SUN output diverge em 2.720 ticks, primeiro tick481.
- PCM workflow #47402061766 **SUCCESS**: GEAR-005/006 first nonzero sample=110, 48 kHz PSG-only, erro=0; comparador SUN Release 8.191 ticks por fixture, zero mismatch counter/flip/LFSR, output mismatch 3.520/994. Gearsystem opcional **SKIPPED**.
- SUN V2 CI #47402070882 **SUCCESS**: Windows Rust fmt/Clippy/tests/Release, PowerShell, V1 isolation, ROM generator, docs hygiene, workflow validation e quality/unit regression **PASS**. CHRONOS R2/R3 **SKIPPED**.
- PSG microbenchmark #47402070946 **SUCCESS**: artifact 15877346221. Três processos ×40 amostras. Fixed periodic div16 (medianas das métricas por processo p50/p95/p99): bulk 50,3/72,5/80,5 µs; chunk256 56,9/111,3/131,7 µs; chunk16 159,8/293,7/319,0 µs. Fixed white div16: bulk 50,2/73,1/100,9 µs; chunk256 56,4/69,7/73,8 µs; chunk16 160,2/261,7/337,0 µs. Device-local only, não custo de frame.
- Conclusão: evidência histórica fortalece a sequência pre-shift, e o modelo de output-state reproduz Ares em ambos os traces. Arquitetura física do latch e comportamento físico em write/reset continuam UNKNOWN. Nenhuma mudança de produção; V1 source-only; `Tone2NoiseClockPolicy::BlockUnresolved` default; sem promoção R2/R3.

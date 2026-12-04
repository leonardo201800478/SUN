# SMS1 PSG — differential execution plan 001

**Date:** 2026-12-04
**Status:** ARES PCM + DIGITAL TRACE CAPTURE PASS; COMPILED SUN DIFFERENTIAL PASS WITH OUTPUT-PHASE DIVERGENCE; GEARSYSTEM NON-AUTHORITATIVE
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

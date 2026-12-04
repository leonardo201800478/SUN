# SMS1 PSG — independent emulator source audit 001

**Date:** 2026-12-03
**Status:** SOURCE-LEVEL AUDIT COMPLETE — RUNTIME DIFFERENTIAL NOT RUN
**Target:** SMS1 NTSC-U, integrated PSG in VDP 315-5124
**Related:** [issue #1509](https://github.com/leonardo201800478/SUN/issues/1509), [PSG_SMS1_001.md](PSG_SMS1_001.md), [PSG_SMS1_WRITE_ACCEPTANCE_001.md](PSG_SMS1_WRITE_ACCEPTANCE_001.md), [PSG_SMS1_NOISE_PHASE_PROTOCOL_001.md](PSG_SMS1_NOISE_PHASE_PROTOCOL_001.md)

## 1. Purpose and evidence rules

This audit checks implementation lineage, SMS profile selection, clock configuration, I/O routing and digital PSG behavior in ares and MAME before preparing runtime differential fixtures.

Classifications:
- **FACT:** primary hardware/software documentation fact, not a claim inferred from emulator code.
- **OBSERVATION:** behavior visible in a pinned emulator source implementation. This identifies what that emulator implements, not what the physical VDP necessarily does.
- **HYPOTHESIS/INFERENCE:** a derived interpretation, such as equivalence of two counter representations.
- **UNKNOWN:** physical SMS1 behavior not established by the available primary sources or the source-only comparison.

No physical console, capture device, measurement or new hardware recording is required. Existing trustworthy recordings remain optional corroboration.

This is a source audit only. No emulator binary was built or executed, no test ROM was run, and no PCM or bus trace was collected in this increment.



**Reference hierarchy correction (owner decision, 2026-12-04):** ares v148 (`0aafd85789215e84e1e43415c07d4c88461b7899`) is the primary software compatibility reference for SUN SMS1 PSG behavior. MAME remains source-only secondary audit material in the current campaign. Gearsystem 3.9.27 findings are historical implementation observations only; Gearsystem is not considered a precision emulator and must not select behavior, arbitrate differences, or satisfy acceptance criteria. This hierarchy does not turn ares into physical-hardware FACT; source and hardware evidence retain their own classifications.

## 2. Pinned references and provenance

### 2.1 ares

- Repository: https://github.com/ares-emulator/ares
- Latest inspected release: **v148**
- Release commit: **0aafd85789215e84e1e43415c07d4c88461b7899**
- Inspected current master HEAD: **99a40a48677075c4b6b120ef69c656fe48fbed98**
- Relevant release and current-master blobs are identical:
  - ares/ms/psg/psg.cpp: **2557b94164cf835f30333e34e6bcd79764c67466**
  - ares/component/audio/sn76489/sn76489.cpp: **f023c0979d4932ab77b3a4518207cb9cde98e153**
- CPU memory/I/O source was refactored after v148. At current master HEAD `99a40a48677075c4b6b120ef69c656fe48fbed98`, `ares/ms/cpu/memory.cpp` has blob **3b5a746110e23821bec4e2d80c3eb837fa458b5e**; `CPU::out()` still tests `(address & 0xc0) == 0x40` before calling `psg.write(data)`. This pins the current-master decode claim separately from the v148 release source.

Relevant source:
- [Master System system configuration](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/system/system.cpp)
- [Master System CPU I/O](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/cpu/memory.cpp)
- [PSG scheduling](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/psg/psg.cpp)
- [SN76489 implementation](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/component/audio/sn76489/sn76489.cpp)

### 2.2 MAME

- Repository: https://github.com/mamedev/mame
- Latest inspected release: **0.289**, tag commit **f34f02505e32c1993c6a782b6814232cbfc74e36**
- Inspected current master HEAD: **20d278a27f121c8ef0ca561622267775fa9cab9d**
- Primary source audit uses the pinned master HEAD, not 0.289, because master contains a relevant post-release change to noise-output state on register-6 writes.
- Relevant current-master blobs:
  - src/mame/sega/sms.cpp: **b494978702c4368f2f18798d883ec21b12bda74b**
  - src/devices/video/315_5124.cpp: **e343586abfd580461975e66253ecd194e86d02f4**
  - src/devices/sound/sn76496.cpp: **85bae2ff3d26af11460232af3b2472ebe30ec4cd**

Relevant source:
- [SMS driver and machine configurations](https://github.com/mamedev/mame/blob/20d278a27f121c8ef0ca561622267775fa9cab9d/src/mame/sega/sms.cpp)
- [315-5124 VDP and integrated PSG configuration](https://github.com/mamedev/mame/blob/20d278a27f121c8ef0ca561622267775fa9cab9d/src/devices/video/315_5124.cpp)
- [SN76496/SEGAPSG implementation](https://github.com/mamedev/mame/blob/20d278a27f121c8ef0ca561622267775fa9cab9d/src/devices/sound/sn76496.cpp)

### 2.3 MAME post-release change

Commit [0392dc17be9b018065f63bace3c2e473a69fb72a](https://github.com/mamedev/mame/commit/0392dc17be9b018065f63bace3c2e473a69fb72a), dated 2026-11-23, changes sn76496_base_device::write() so that after the Sega-style noise register resets the LFSR, it also sets m_output[3] to the new LFSR bit 0.

The commit message describes a correction for TI-99 Car Wars. The change is in a shared device implementation and also affects the SEGAPSG path. It is therefore an **OBSERVATION about current MAME source**, not SMS-specific hardware evidence.

MAME 0.289 predates this change. The differential baseline must pin the exact master commit above or deliberately run 0.289 as a separately identified control. Do not mix their results under one MAME version label.

## 3. Implementation independence

**OBSERVATION:** ares and MAME use separate repositories, source structures and implementation histories:

- ares has a standalone SN76489 component called by its Master System PSG scheduler.
- MAME uses SEGAPSG, a Sega-specific configuration of sn76496_base_device, instantiated as a child of the 315-5124 VDP.

No direct code-copy relationship between these two implementations was identified in the inspected files.

**Limitation:** both implementations may encode the same published SMS Power and community reverse-engineering assumptions. They are independent software implementations, not independent physical measurements or independent primary evidence sources. Their agreement is cross-emulator **OBSERVATION** only.

## 4. SMS1 NTSC profile and clock mapping

### 4.1 ares profile

Select [Sega] Master System (NTSC-U):

- Model::MasterSystemI
- Region::NTSCU
- VDP Revision setting defaults to 2 for this configuration; record the effective value explicitly in every run.
- The VDP source identifies the modeled families as 315-5124 (SMS1) and 315-5246 (SMS2/GG).
- The PSG uses the shared SN76489 component; the source does not instantiate a separate PSG class for each VDP part number.

The exact BIOS state and reset path for the future test ROM have not yet been selected.

### 4.2 MAME profile

Use machine short name sms1 and machine configuration sms1_ntsc:

- Z80 clock: XTAL(10'738'635) / 3.
- VDP: SEGA315_5124 at XTAL(10'738'635).
- The 315-5124 device creates SEGAPSG at DERIVED_CLOCK(1, 3).
- The PSG input clock is therefore 10.738635 MHz / 3 = 3.579545 MHz.

### 4.3 Effective digital tick

**OBSERVATION — ares:** the Master System PSG thread and stream are scheduled at system.colorburst() / 16.

**OBSERVATION — MAME:** SEGAPSG uses clock divider 8. Its stream rate is clock() / 2; the internal tone/noise counter logic advances once per eight stream samples. That is one digital counter update per sixteen PSG input-clock cycles.

**HYPOTHESIS/INFERENCE:** with the NTSC input clock at 3.579545 MHz, both implementations represent the same nominal internal counter-update rate:

3,579,545 / 16 = 223,721.5625 updates/second

This arithmetic equivalence does not establish reset phase, absolute first-tick alignment or physical divider phase. ares and MAME also expose different host audio sample rates and output paths; do not compare raw PCM without documenting resampling, polarity and gain.

## 5. I/O write-select comparison

### 5.1 ares

The Master System CPU out() path sends data to psg.write(data) when the address mask expression (address & 0xC0) equals 0x40. This selects low-byte addresses $40-$7F and ignores the other address bits in that expression.

### 5.2 MAME

The SMS I/O map routes writes from $40 through $7F to sega315_5124_device::psg_w. The map uses an 8-bit global mask and unmaps the high address byte.

### 5.3 Assessment

**OBSERVATION:** both source implementations route writes in $40-$7F to the PSG and include $7F. Both source paths are consistent with high-byte-insensitive decode for the SMS1 NTSC-U model.

This is source-level corroboration of the provisional address class, not a runtime test and not proof of the physical gate-array equation. Neither source alone establishes the internal PSG latch edge or a Z80 T-state/M-cycle phase.

## 6. Source-level behavioral divergences

All items below are **OBSERVATION of the named implementation** unless explicitly marked as inference or unknown. They are test targets, not production decisions.

### 6.1 Initial selected register

- ares SN76489::power() assigns latch = {}, which initializes the selected channel/type fields to zero.
- MAME `device_start()` assigns `m_last_register = 3` for Sega-style PSG. Its inline comment calls this the “selected period reg for 2nd channel”; however, the write switch maps numeric index `3` to `case 3` (tone 1 volume). Preserve this source-comment/dispatch discrepancy rather than silently translating index `3` into a register function.

**Assessment:** the cold-initialization paths expose different selected-register state: ares `power()` clears its latch, while MAME assigns `m_last_register` in `device_start()`. This does not establish how either emulator handles a later console reset or software initialization. The physical SMS1 initial selected register remains **UNKNOWN**. Compare cold-start and reset/software-init as separate scenarios with a controlled first data byte. Do not silently choose one implementation's initial latch as a hardware fact.

### 6.2 Data bytes while an attenuation register is selected

- ares handles volume writes in the latch-byte branch. When the following byte has bit 7 clear and the latched type is volume, the data-byte path does not update the volume.
- MAME's cases 1, 3, 5 and 7 update m_volume[c] from the low nibble regardless of bit 7.

SMS Power's software/reverse-engineering documentation states that data bytes update the currently selected attenuation register. The ares source path therefore differs from that documented model; MAME's source path implements the update.

**Assessment:** do not assume either emulator's output is the physical answer. A deterministic fixture must select each attenuation register, issue one or more data bytes without a new latch byte, and compare the observable channel output. Record this as a reference discrepancy until runtime differential and, if available, a third independent implementation clarify it.

### 6.3 LFSR output sampling convention

- ares assigns noise.output = lfsr.bit(0) before shifting the LFSR.
- MAME shifts m_RNG and then assigns m_output[3] = m_RNG & 1.

The current PSG_SMS1_REFERENCE_VECTORS.md uses post-transition bit 0, matching the documented SMS Power pseudocode and MAME's source convention, but not ares's output-sampling point.

**Assessment:** the existing vectors remain valid as vectors of the published algorithm. They are not a shared golden output trace for both implementations. Preserve old/new LFSR state and output-before/output-after fields in future internal traces.

### 6.4 Noise-control write and output state

- ares resets noise.lfsr to 0x8000 on a noise-control write but does not explicitly reset noise.output, noise.counter or noise.flip.
- Current MAME master resets the LFSR and also assigns the output bit from the new LFSR state. It does not reset m_count[3] in that write path.
- MAME 0.289 predates the output-bit assignment added by commit 0392dc17....

**Assessment:** the source implementations differ in immediate output state after a noise-control write. MAME's recent change was motivated by a different system's regression and must not be promoted to SMS1 hardware truth. Noise output, LFSR state and divider phase must remain separate observations in the differential fixture.

### 6.5 Tone-2-derived noise representation

- ares stores Tone 2's period in noise.pitch; its noise counter reloads from that period and shifts the LFSR on every second counter expiry using flip.
- MAME sets m_period[3] = m_period[2] << 1 in Tone-2 noise mode and shifts the LFSR on every channel-3 counter expiry.
- Both implementations update the period source when Tone 2 is written and do not explicitly reset the active noise countdown in that code path.

**HYPOTHESIS/INFERENCE:** the two representations can yield the same steady-state LFSR-shift interval of 2*N internal PSG ticks when their counter/flip states are mapped consistently.

**UNKNOWN:** the absolute phase mapping, the next-shift timing after every possible Tone-2 write offset, and the interaction with noise-control writes have not been demonstrated by runtime traces. Keep Tone2NoiseClockPolicy::BlockUnresolved as the V2 default.

### 6.6 Tone periods 0 and 1

The inspected ares and MAME tone-counter code toggles the channel output on each internal counter update for both programmed periods 0 and 1.

This conflicts with the SMS Power reverse-engineering description currently recorded in PSG_SMS1_001.md, which describes periods 0 and 1 as constant logic-high.

**Assessment:** this is a material source discrepancy. It is not resolved by counting two emulator implementations. Keep period 0 and period 1 as separate runtime fixtures and retain the physical behavior as **UNKNOWN** until the differential evidence is assessed. Do not change the production model in this source-audit increment.

### 6.7 Fixed-noise counter representation

- ares reloads the noise counter with 0x10, 0x20 or 0x40 and shifts the LFSR on every second expiry.
- MAME uses periods 0x20, 0x40 or 0x80 and shifts on each expiry.

**HYPOTHESIS/INFERENCE:** both source models encode the same steady-state LFSR-shift intervals for fixed-noise selections. This does not establish the first shift after reset/write or the physical divider phase.

### 6.8 Digital output polarity and host audio

MAME configures SEGAPSG with output negation enabled; ares exposes positive channel contributions and applies a 20 Hz high-pass filter to its PSG stream. Their sample rates and host mixing/resampling paths also differ.

Do not compare raw PCM checksums or signed amplitudes as if they were direct digital logic states. Prefer instrumented channel/LFSR traces. If PCM is used, preserve raw captures and document polarity normalization, gain normalization, sample-rate conversion, channel layout and alignment method.

## 7. Differential fixture matrix

The same deterministic ROM and write schedule must be used for both pinned implementations. Each run must record emulator commit, build options, machine profile, VDP revision where applicable, region, BIOS/reset path, ROM source revision and SHA-256, and exact write sequence/virtual-cycle spacing.

| Fixture | Discriminating question | Required observation |
|---|---|---|
| Cold-start + first data byte | Which register remains selected after device initialization? | First data-byte effect and channel state; preserve the numeric selected index and actual dispatch case |
| Reset/software-init + first data byte | Does the selected-register state change after the emulator's explicit reset/software-init path? | Record the exact reset path and first data-byte effect; do not assume `device_start()` is rerun |
| Volume data byte | Does a data byte update the selected attenuation register? | Channel output/attenuation before and after |
| Address aliases | Which $40-$7F aliases write PSG? | Same pattern through $40, $5E, $7E, $7F |
| High address byte | Is high byte ignored for OUT (C),A? | Repeat with B = $00, $40, $80, $C0 |
| Negative controls | Do $C0/$C1 avoid PSG writes in the plain SMS1 profile? | No PSG state/output change |
| Tone periods 0 and 1 | Constant-high or per-tick toggle? | Separate channel logic trace for each value |
| Fixed periodic noise | Seed, shift interval and output sampling point | LFSR old/new state and output |
| Fixed white noise | Feedback taps and output sampling point | LFSR old/new state and output |
| Noise-control rewrite | Does the LFSR reset? Does output reset? Does divider phase continue? | LFSR, output, counter and phase separately |
| Tone-2 steady state | What is the shift cadence for period N? | LFSR shift timestamps |
| Tone-2 rewrite sweep | Does the active noise countdown preserve its phase? | Next shift for every discriminating offset |
| Tone-2 periods 0, 1 and 2 | What happens at boundary periods? | Separate traces; no extrapolation from N>2 |

Use emulator-side internal traces where available. If source instrumentation is needed, keep it in a disposable, pinned reference build and record the exact patch. Do not mistake a host PCM capture for a bus trace or internal latch trace.

## 8. Runtime execution status

| Activity | Status |
|---|---|
| Pin source commits/releases | **PASS** |
| Inspect source implementation and SMS profile wiring | **PASS** |
| Confirm separate code repositories/implementation structures | **PASS WITH LIMITATIONS** |
| Build ares v148 | **PASS — pinned v148 source; disposable instrumented SMS core build** |
| Build MAME master 20d278a... | **NOT RUN** |
| Select test ROM and calculate SHA-256 | **PASS — shared GEAR-004 ROM SHA-256 recorded** |
| Execute identical ROM in both emulators | **PASS — GEAR-004 executed in both; ares trace complete despite initial harness shutdown failure** |
| Collect internal PSG/LFSR traces | **PARTIAL — ares 65,536-clock binary trace; Gearsystem GEAR-004 state observations** |
| Collect and normalize PCM | **NOT RUN** |
| Differential result for $40-$7F and high byte | **NOT RUN** |
| Differential result for volume data bytes | **OBSERVATION — Gearsystem [0,15,3], ares [0,0,0]; physical behavior UNKNOWN** |
| Differential result for period 0/1 | **NOT RUN** |
| Differential result for fixed noise and Tone-2 phase | **NOT RUN** |

No item marked NOT RUN is a PASS.

## 9. Decisions and next actions

1. Use ares v148 commit 0aafd857... and MAME master commit 20d278a... as the initial pinned source/build targets. Keep MAME 0.289 separately identified if used as a control for the post-release noise-output change.
2. Build both references with recorded compiler/build options. Do not use an unpinned auto-updating binary.
3. Create one deterministic SMS1 NTSC-U diagnostic ROM and hash it before either run.
4. Execute the fixture matrix and preserve raw emulator traces/PCM and exact run metadata.
5. If the two implementations disagree, inspect a third independent implementation only after auditing its lineage and exact SMS1 profile. Do not decide by majority.
6. If references cannot discriminate a behavior, keep that behavior UNKNOWN/BLOCKED and preserve BlockUnresolved.
7. Only after the observable compatibility contract is sufficiently constrained, define a PSG I/O compatibility commit event. The physical internal latch edge may remain UNKNOWN; no T3 or other phase is inferred here.
8. Update the evidence ledger from runtime results, not from this source audit alone.

**Production boundary:** this audit authorizes no PSG semantic change, no I/O decoder, no CHRONOS integration and no YM2413 implementation. The existing digital core and benchmark evidence remain unchanged.


## 8. Gearsystem 3.9.27 source audit

**Pin:** Gearsystem 3.9.27, commit `7babc530c30b5bfd06f300a899e44074f8cadcbc`. Relevant source blobs are recorded in `tools/psg-reference/reference-pins.json`.

This is an additional source-level implementation audit. It does not replace ares v148 as the primary reference and does not elevate Gearsystem behavior to physical hardware FACT.

### 8.1 Clocking while the noise channel is attenuated

**OBSERVATION — Gearsystem:** `Sms_Apu::run_until()` invokes each oscillator's `run()` when its output is connected and it is not debugger-muted. Inside `Sms_Noise::run()`, however, `if (!volume) time = end_time;` bypasses the LFSR stepping loop when the channel's amplitude is zero. The volume table maps attenuation register 15 to amplitude zero.

**OBSERVATION — ares v148:** `SN76489::clock()` invokes `noise.clock()` unconditionally before constructing the output sample. Output volume gates the emitted channel value, not the noise generator's state advancement.

**Runtime OBSERVATION — Gearsystem 3.9.27:** the pinned headless MCP probe configured periodic N/512 noise. It captured LFSR `0x4000` before an audible interval, `0x8000` after the interval and attenuation-15 write, and `0x8000` after the muted interval, sampled before the unmute write. The result confirms that the exposed LFSR did not advance during this measured muted interval in Gearsystem 3.9.27. Workflow: 47246039851.

**Runtime OBSERVATION — Gearsystem 3.9.27, GEAR-006:** after an audible periodic N/512 interval, the LFSR was `0x0800` at the mute write and remained `0x0800` through the muted interval. At the breakpoint immediately after the unmute OUT instruction, it was `0x0400` (the first shift occurred at that instruction/scheduler boundary). After the following 512-T-state audible segment, it was `0x0200` (one further shift). Workflow 47285881090; ROM SHA-256 `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a`. This confirms the observed first post-unmute sequence in this Gearsystem fixture; it does not establish hardware behavior or cross-emulator equivalence.

**ares status:** source audit only; equivalent runtime fixture NOT RUN. **Hardware status:** UNKNOWN. This result is implementation-specific and does not establish physical SMS1 behavior or the full divider phase.

**Fixture coverage and remaining work:** GEAR-001 exercises periodic N/512 noise with channel 3 attenuation 0 and 15, using a deterministic Z80 loop and breakpoints. It does not yet cover white-noise mode, exact tick-count calibration, post-unmute sequence, or an equivalent ares runtime capture. The channel's debugger mute flag remains disabled; the test concerns the PSG attenuation register.

### 8.2 Noise timing state and Tone-2 source

**OBSERVATION — Gearsystem:** `Sms_Noise::run()` carries time overshoot in `delay`. Its next transition interval is `*period * 2`, with the Tone-2 mode pointing `noise.period` at `squares[2].period`. A Tone-2 period write changes the referenced period but does not explicitly reset `noise.delay` in `write_data()`.

**Runtime OBSERVATION — Gearsystem 3.9.27:** GEAR-002 configured rate-3 noise with Tone 2 period 64, then rewrote Tone 2 period to 128 without rewriting the noise-control register. MCP status reported the noise frequency changing from 1747.8247 Hz to 873.9124 Hz (ratio 0.5), while noise rate remained 3. Workflow: 47246341148.

**Runtime OBSERVATION — Gearsystem 3.9.27, GEAR-003:** a disposable observability-only build exposed private `Sms_Noise::delay`, effective period ticks and APU time through the MCP status. A same-period control rewrite and a period-doubled rewrite produced identical state at the final write boundary: `noise_delay=2001`, `noise_shifter=0x4000`, `apu_last_time=0`; effective period changed from 2048 to 4096 ticks. This confirms delay carry for this exact sequence in the pinned Gearsystem implementation. Workflow: 47247366350.

**HYPOTHESIS/INFERENCE:** the source and this one runtime offset support a phase-carrying countdown whose reload interval is sourced from Tone 2. The result is not a full offset sweep and does not establish equivalence to ares's `counter/flip` representation or MAME's `m_count[3]` representation. Keep those models separate until a tick-level differential trace is obtained.

### 8.3 LFSR and output observations

**OBSERVATION — Gearsystem:** the LFSR starts at `0x8000`; SMS feedback is converted to the internal Galois representation in `reset()`. The noise loop shifts the LFSR at each noise-period interval and emits an amplitude transition when the low two LFSR bits differ. The debugger state exposes `noise_shifter`, `noise_feedback`, noise mode and rate, but `Sms_Apu_State` does not expose the private `delay`/counter phase.

**Runtime OBSERVATION — Gearsystem 3.9.27, GEAR-005:** fixed N/512 periodic mode (`0xE0`) and white-noise mode (`0xE4)) were each sampled at reset and after 20 consecutive 512-T-state intervals. Both began at LFSR `0x8000`; periodic mode exposed active feedback mask `0x8000`, `noise_white=false`, while white mode exposed `0x9000`, `noise_white=true`. The 20-step LFSR sequences diverged when feedback was applied, and every exposed state matched the recurrence in the pinned `Sms_Noise::run()`. Workflow 47285445242. The script also derives candidate amplitude-transition events from the source condition (pre-shift low bits 0 and 1 differ); it does **not** directly capture PCM or the internal `last_amp` variable.

**Limitation:** the public status/trace surface cannot by itself establish every internal shift timestamp or the active divider remainder. The GEAR-005 transition-event list is source-derived from sampled LFSR states, not an independent audio-output measurement. Tick-level phase tests require disposable instrumentation of the pinned source or a harness that can observe private state without changing its behavior.

### 8.4 Attenuation data-byte writes

**OBSERVATION — Gearsystem:** `write_data()` updates the selected attenuation register whenever the latched register has its volume bit set, including subsequent data bytes without a new latch byte.

**Runtime OBSERVATION — Gearsystem 3.9.27:** GEAR-004 selected channel-0 attenuation with latch `0x90`, then sent data bytes `0x0F` and `0x03` without another latch. The exposed channel-0 `volume_reg` was observed as 0 after the latch, 15 after the first data byte, and 3 after the second. Workflow 47285089190; diagnostic ROM SHA-256 `8164ffc2ee96eb561ff21c1df13886d8eeab37d64b0a684c5d2aa98400ab8fda`.

This confirms the source behavior for this Gearsystem runtime fixture. It remains an implementation-specific observation to compare with ares runtime and the documented reference observations; it is not a physical hardware verdict.

### 8.5 Audio-path interpretation

Gearsystem's PSG uses the `Sms_Snd_Emu` oscillator implementation and Blip_Buffer synthesis, with separate square/noise synthesis paths and treble EQ controls. Its pleasant perceived timbre is a valid listening observation, but gain, EQ, resampling and analog-output modeling must be separated from digital state fidelity. Do not use subjective preference as a substitute for state or PCM measurements.


### 8.6 ares v148 × Gearsystem GEAR-004 runtime observation

The same generated 32 KiB ROM was executed against Gearsystem 3.9.27 and instrumented ares v148. Both runs used ROM SHA-256 `8164ffc2ee96eb561ff21c1df13886d8eeab37d64b0a684c5d2aa98400ab8fda` and the write sequence `0x90, 0x0F, 0x03` to PSG port alias `0x7F`.

- **Runtime OBSERVATION — Gearsystem 3.9.27:** channel-0 attenuation was `0 → 15 → 3`; workflow 47306988939.
- **Runtime OBSERVATION — ares v148:** the internal trace recorded `tone0.volume=0` after all three writes, with `latch.type=1` and `latch.channel=0`; workflow 47306388695.
- The ares trace contains 65,536 PSG clock records plus three port-write and three post-write records. Raw trace SHA-256: `4de4fae49d6a41dc811349f2d07af22e44ceb063657337131af66c8424398025`.
- The pinned ares source explains this result: data bytes with bit 7 clear update a register only when `!latch.type`; the volume latch leaves `latch.type=1`, so the following bytes are ignored by this implementation.
- The first harness attempted to call `std::exit(0)` from the PSG worker thread at the capture limit. GDB showed process teardown entering GTK/Hiro window destruction concurrently with GUI geometry processing. This was an instrumentation-induced shutdown path. The corrected harness closes the trace on the PSG worker and lets the parent process terminate the GUI process group only after the exact expected byte count. Corrected executions completed successfully in workflows 47306987588 and 47307242706; the latter ran against PR head `3f89fd4ce36133ae176ab8e0b97d87a71117cd5`.

**Assessment:** implementation-level differential OBSERVATION for this exact fixture. Neither implementation is treated as a physical hardware oracle. Hardware behavior remains UNKNOWN; no production PSG changes are authorized.


### 8.7 Corrected ares GEAR-004 capture — verification closeout

**PASS — corrected external-stop harness executed twice.** Workflows [47306987588](https://github.com/leonardo201800478/SUN/actions/runs/47306987588) and [47307242706](https://github.com/leonardo201800478/SUN/actions/runs/47307242706) completed the pinned ares v148 build, shared-ROM runtime, trace validation and artifact upload. Workflow 47307242706 ran on PR head `3f89fd4ce36133ae176ab8e0b97d87a71117cd5`.

Both traces contain 65,542 records: 3 PSG port writes, 3 post-write state records and 65,536 clock records. The ROM SHA-256 is `8164ffc2ee96eb561ff21c1df13886d8eeab37d64b0a684c5d2aa98400ab8fda`. The port sequence is `0x90`, `0x0F`, `0x03` at aliases `0x7F`; the post-write states retain latch type 1/channel 0 and tone0 attenuation `0 → 0 → 0`. Raw trace SHA-256 is `4de4fae49d6a41dc811349f2d07af22e44ceb063657337131af66c8424398025`. The two corrected raw trace files are byte-identical.

The external process stop returns `-15` (SIGTERM) after the complete trace has been flushed. This is expected harness control flow and the workflow validates the trace before reporting PASS.

**Differential OBSERVATION:** Gearsystem 3.9.27 reports channel-0 attenuation `0 → 15 → 3`; ares v148 reports tone0 attenuation `0 → 0 → 0` for the same ROM and write schedule. This is an implementation-level disagreement between pinned revisions, not a physical hardware verdict. The source-level `!latch.type` condition is consistent with the ares trace. Physical SMS1/SN76489 behavior remains **UNKNOWN**. PCM corroboration remains **NOT RUN**; no production PSG or CHRONOS change is authorized.


### 8.8 GEAR-005 — corrected ares capture and internal-state comparison

Gearsystem 3.9.27: [workflow 47308913129](https://github.com/leonardo201800478/SUN/actions/runs/47308913129), **PASS**. ares v148 corrected run: [workflow 47308913203](https://github.com/leonardo201800478/SUN/actions/runs/47308913203), **PASS**, artifact [15828845625](https://github.com/leonardo201800478/SUN/actions/runs/47308913203).

Both shared ROMs are 32 KiB: periodic `0xE0`, SHA-256 `9346ca0f702ecec56ce5d5834063d083e6d5708582f25f0bbcac482e6561d9be`; white `0xE4`, SHA-256 `9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3`. Each corrected ares trace has 65,540 records (2 writes, 2 post-write states, 65,536 clocks); 65,535 clocks are after noise configuration. Reset seed `0x8000`, rate 0 and attenuation 0 in both modes; `noise_enable=0` periodic and `1` white. Ares PSG tick intervals: first transition 30 ticks after configuration, then 32 ticks per transition; these are not assumed Z80 T-states.

Trace hashes: periodic `15e2db03bca09e4593aac709c7c40102916b175f4ee982c004910b3d0242788d`; white `38c0640a6b8bcdb6f7f95c531257104ff2b7a3ab91c988076a053d281d7ea26d`; corrected ZIP `35ee3f891df2431a05e4fe05be4252ca0e8db2af4937af61450a477d3542e009`.

**OBSERVATION:** the first 21 periodic LFSR states match exactly. In white mode, the raw state sequences match through index 12 (`0x0008)), differ at indices 13–15 (Gearsystem `0x0004, 0x0002, 0x0001`; ares `0x8004, 0x4002, 0x2001`), then match again from index 16 (`0x9000)) through index 20. This is only a difference in exposed internal states. No output/PCM normalization or phase comparison was performed; audible equivalence and physical hardware behavior remain UNKNOWN.

The initial ares parser attempt (workflow 47308348455) included a pre-configuration clock and is not accepted. The raw trace was retained; the parser was corrected to exclude clocks at or before the noise-control post-write tick. Corrected workflow 47308913203 passed and the corrected artifact was independently decoded.

**Status:** Gearsystem and ares runtime capture PASS; periodic state comparison OBSERVATION (exact match); white state comparison OBSERVATION (three intermediate differences); output/PCM equivalence NOT RUN; hardware verdict UNKNOWN. No production PSG or CHRONOS changes.


### 8.9 GEAR-006 — ares v148 mute/unmute differential

ares v148 runtime capture **PASS**: [workflow 47310979634](https://github.com/leonardo201800478/SUN/actions/runs/47310979634), job [144966919502](https://github.com/leonardo201800478/SUN/actions/runs/47310979634/job/144966919502), artifact [15829261719](https://github.com/leonardo201800478/SUN/actions/runs/47310979634). Gearsystem 3.9.27 same-fixture rerun **PASS**: [workflow 47311314451](https://github.com/leonardo201800478/SUN/actions/runs/47311314451).

Shared 32 KiB ROM SHA-256: `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a`. Writes: `0xE0, 0xF0, 0xFF, 0xF0, 0xF0`; post-write attenuation: `15, 0, 15, 0, 0`. The `0xFF` and `0xF0` bytes are volume latch bytes (bit 7 set), not data bytes. The fixture's intent is mute/unmute generator advancement, not testing data-byte persistence.

ares raw trace SHA-256: `004c4dff83d791e888eba2850a9f64817ede28620968efaf77886b5fb659aa23`; artifact ZIP SHA-256: `05d6c25cb28f6ce8fb57001772e4cdd831cb80e3d8ef278b8755605b7ffe409d`. The trace contains 65,546 records (5 writes, 5 post-write states, 65,536 PSG clocks). Post-write LFSR states: `0x8000, 0x8000, 0x1000, 0x0080, 0x0040`. Within the muted volume-15 interval, 161 ares PSG clock records contained **5 LFSR transitions**. The first audible interval contained 3 transitions in 97 clocks; the post-unmute 512-T-state segment contained 1 transition in 33 clocks. The clocks are ares PSG clock invocations, not assumed Z80 T-states.

Gearsystem's exposed LFSR was `0x0800` at mute and remained unchanged through the muted interval; it was `0x0400` immediately after the unmute OUT boundary and `0x0200` after the next 512 T-states.

**Cross-implementation OBSERVATION:** Gearsystem held its exposed LFSR during attenuation 15, while ares advanced it five times in the corresponding muted fixture window. This is a difference in implementation-level internal state progression. Absolute LFSR phase at write boundaries is not normalized between implementations; no audible PCM/output divergence is claimed. PCM comparison **NOT RUN**; physical hardware behavior **UNKNOWN**. No production PSG or CHRONOS changes.


## 6.8 Historical SMS output-sequence evidence

The SMS Power forum thread [SN76489 noise thread](https://www.smspower.org/forums/1764-SN76489NoiseThread) (22–25 March 2002) records Maxim's SMS sampled-output reconstruction: seed 0x4000, taps 0/3 and a 57,337-shift white-noise period. Heliophobe's follow-up algorithm emits current bit 0 before shifting the register and reports matching the supplied sample bit data.

The white recurrence is:

`next = (state >> 1) | (((bit0 XOR bit3) & 1) << 15)`

and the output sample in that algorithm is `bit0(state)` before the update. This is mathematically equivalent to the white-noise recurrence and output sampling order in the pinned ares v148 source.

The 2013–2014 SUPER PSG manual (secondary VST documentation) reports the Sega integrated 16-bit configuration, taps B0/B3, 57,337 period and reset state 0x8000. The 2002 forum's 0x4000 start is exactly one recurrence step after 0x8000; a capture beginning after the first shift is a plausible explanation, but the original forum capture lacks an exact reset marker.

A 2004 SMS Power forum post gives a tentative 53,537-state estimate. Direct enumeration of the exact published recurrence yields 57,337; the later estimate remains a conflicting, uncertain historical statement.

**Assessment:** there is now independent historical reverse-engineering support for pre-shift bit-0 output on SMS. This supports the Ares software model over a literal post-shift interpretation, but does not prove a separate physical latch or the output response to a noise-control write/reset. Keep the physical internal latch and reset semantics **UNKNOWN**.

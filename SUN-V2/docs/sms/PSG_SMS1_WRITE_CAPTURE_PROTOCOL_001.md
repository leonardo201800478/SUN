# SMS1 PSG — write-select and acceptance differential protocol 001

**Status:** PARTIAL RUNTIME OBSERVATION — candidate-specific software differential PASS; physical acceptance edge UNKNOWN
**Target:** SMS1 board using VDP 315-5124 and I/O gate array 315-5216/315-5204
**Related:** `PSG_SMS1_WRITE_ACCEPTANCE_001.md`, `SMS_IO_DECODE_EVIDENCE.md`, issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

## 1. Purpose

Separate two questions that must not be conflated:

1. **Address selection:** which low-byte I/O address classes route write data to the integrated PSG?
2. **Acceptance timing:** at what internal event does the 315-5124 PSG register latch accept the byte?

Current reverse-engineering evidence strongly supports the `$40-$7F` write address class. The internal acceptance edge, pulse width and setup/hold remain UNKNOWN.

This protocol is designed to collect board-specific evidence without importing the discrete TI SN76489AN `CE/WE/READY` handshake or assuming a Z80 T-state such as T3.

## 2. FACT — service-manual audio test point

The Sega Master System service manual identifies IC5 as the 315-5124 VDP and instructs service technicians to check the audio signal at **IC5 pin 10**. The manual gives a service limit of **maximum 300 mVp-p** over **20 Hz–20 kHz** for that check.

This is a service-level output check, not a digital PSG amplitude specification or an analog transfer function.

Sources:
- Sega Master System Service Manual, troubleshooting sections: IC5 pin 10 audio output; IC5 pin 30 and pin 34 oscillator checks. https://www.smspower.org/Development/SegaMasterSystemServiceManual
- SMS Power, *Tectoy sms1 NTSC conversion* (2016): owner reports XTAL marking 10.746168; another participant suggests 10.726834 MHz nominal PAL-M. Community observation, not calibrated measurement. https://www.smspower.org/forums/15865-TectoySms1NTSCConversion
- MAME `sms.cpp`: PAL-M model uses 10.726833 MHz master and CPU/PSG `MASTER_CLOCK_PALM/3`. Comparison model, not physical proof. https://github.com/mamedev/mame/blob/master/src/mame/sega/sms.cpp
- Neto Games: 3.575611 MHz is discussed as PAL-M color burst in the MC1377P video-encoder path. That frequency alone does not establish CPU/PSG clock. https://www.neto-games.com.br/hardware/sms_tt_cxa1645.php

## 3. Required reference environment (no physical hardware required)

The primary validation path is software-based and uses independent emulator implementations. Do not block this work waiting for a physical console, oscilloscope, logic analyzer or capture probes.

For every reference run, record:

- emulator name, exact release/commit and build options;
- SMS1 hardware profile, region, video standard and clock configuration;
- BIOS presence/version and startup path;
- test ROM source revision and SHA-256;
- exact register/I/O write sequence, cycle spacing and input trace;
- emulator-side bus/I/O trace where exposed;
- raw digital audio/PCM output where exposed, otherwise a lossless host capture with sample rate and channel format;
- frame/virtual-time origin, save-state or reset procedure, and repeated-run result.

Prefer at least two independently developed, sufficiently accurate emulators (for example ares and MAME; other references such as Gearsystem or jgenesis may be added after version and SMS1 profile are pinned). Do not count multiple builds or forks of the same implementation as independent corroboration.

A recording of real SMS1 hardware, if already available from a trustworthy source, may be added as an external golden reference. Preserve its original file and document provenance, console model/revision if known, region, recording chain, sample rate/frame rate, edits/compression and uncertainty. Obtaining such a recording is optional, not a prerequisite.

### 3.1 Integrated PSG busy/WAIT distinction and fastest OUT burst

The discrete TI SN76489AN's 32-clock READY handshake is not to be imported into the SMS1 integrated Sega PSG. SMS Power's 2016 discussion states that the discrete SN76489 busy output is wired to Z80 `/WAIT` on SC-3000/SG-1000, while Sega VDP PSG versions do not expose that busy output. The 2018 discussion records a schematic observation that SMS `/WAIT` appears connected only to the cartridge port, and Charles MacDonald explicitly labels the asynchronous integrated-PSG explanation as a hypothesis. These are community observations/inference, not a primary Sega interface specification.

Add a separate fastest-CPU-stimulus ROM scenario using preloaded registers and consecutive `OUT (C),r` instructions: 12 T-states between OUT starts, no explicit instruction between writes. Keep the existing 19T `LD A,n; OUT (C),A` fixture unchanged. Use low-byte ports 7E and 7F in separate runs, record full BC, register source, data, OUT start/end T-states, and post-write state/PCM. Do not interpret this as a physical acceptance-edge measurement.

## 4. Diagnostic signal pattern

**Indexing note:** “channel 1” here means the first tone generator (one-based protocol naming); its software/debug register index is zero (`Tone0` / channel 0). Therefore the `0x90`/`0x9F` volume-latch bytes below are consistent with the protocol's channel-1 marker.

Use only PSG channel 1 for the observable amplitude marker:

1. Disable interrupts.
2. For the current candidate address, write channel 1 tone period `N = 254` using latch byte `0x8E` and data byte `0x0F`.
3. Set channel 1 to maximum level with `0x90`; mute the other attenuators with `0xBF`, `0xDF` and `0xFF`.
4. Alternate channel 1 attenuation between:
   - `0x90`: channel 1, attenuation 0 (maximum documented digital level).
   - `0x9F`: channel 1, attenuation 15 (off).
5. Leave a deterministic, fixed instruction-cycle gap between pairs for the slow-response address scan.
6. In a second pass, issue alternating volume writes with no software delay beyond the required I/O instruction sequence, to test back-to-back acceptance/loss.
7. Repeat each address case enough times to distinguish a valid PSG response from incidental output noise.

The tone period is chosen only to provide a stable audible carrier for observing amplitude changes. It does not calibrate absolute gain or analog frequency response.

For `OUT (C),A`, register `BC` supplies the full 16-bit Z80 I/O address. Keep the written data byte in `A`; vary `B` independently to test whether the high address byte is ignored.

## 5. Address matrix

Run the same volume-toggle pattern for the following low-byte addresses:

| Low byte | A7:A6:A0 | Expected current model | Purpose |
|---|---|---|---|
| `$40` | `010` | PSG write | First even address in the reported range |
| `$41` | `011` | PSG write | First odd address in the reported range |
| `$5E` | `010` | PSG write | A1-A5 mirror |
| `$5F` | `011` | PSG write | A1-A5 mirror |
| `$7E` | `010` | PSG write | Documented counter read / reported PSG write |
| `$7F` | `011` | PSG write | Canonical software-visible PSG port |
| `$C0` | `110` | Not PSG | Negative control; documented no-effect write region |
| `$C1` | `111` | Not PSG | Negative control; documented no-effect write region |

For each PSG candidate address, send the complete setup and toggle sequence through that same address, then repeat with high-byte values `B = $00, $40, $80, $C0` (and additional values if practical). This tests the reported high-byte-insensitive decode. Use `$C0` and `$C1` as negative controls only on a plain SMS1 test setup without an external peripheral decoding that range; the documented common map reports no write effect there. Do not use `$00-$3F` as negative controls because those addresses write memory/I/O control registers. Do not use `$BE/$BF` because those addresses access the VDP and can change VDP state.

Record any board-specific exception rather than forcing it into the common model.

## 6. Differential timing and output analysis

For each emulator:

1. Execute the same test ROM and exact write/input sequence from a deterministic reset point.
2. Collect its bus/I/O trace if available. Normalize timestamps to that emulator's documented virtual clock; do not assume equal trace units between emulators.
3. Capture the PSG output as lossless PCM where available. If only a rendered recording is available, document the output device, sample rate, resampling and possible host latency.
4. Align traces by the first controlled PSG write or another explicit synchronization marker, not by host wall-clock start.
5. Compare address selection, observable register effects, write ordering, output onset and subsequent audio sequence.
6. Repeat with address mirrors and high-byte variants. Preserve every raw trace and generated comparison artifact.

An emulator's internal write-commit point is evidence of that emulator's implementation, not proof of the physical 315-5124 latch edge. If independent implementations disagree, keep the behavior unresolved and investigate their source/revision history. If they agree, classify the result as cross-emulator OBSERVATION; do not silently promote it to chip-level FACT.

A pre-existing real-hardware audio/video recording may corroborate externally observable output timing and sequence only to the resolution allowed by its capture quality. Audio correlation cannot expose the internal latch edge, setup/hold or exact bus pulse unless the recording also contains synchronized digital bus signals.
## 7. Required metadata and acceptance

A reference result is admissible only when accompanied by:

- emulator name, version/commit and build configuration;
- SMS1 profile, region/video mode, clock selection and BIOS state;
- test ROM source revision and SHA-256;
- exact address/data sequence and virtual-cycle spacing;
- raw bus/I/O trace and raw PCM/audio artifact, where available;
- timestamp origin, sample format/rate and any resampling;
- repeated runs, observed exceptions and known emulator limitations;
- for an optional real-hardware recording: source URL/owner, original artifact hash, console/revision if known, region, capture chain and edits/compression.

### Acceptance levels

- **Address-class corroboration:** independent emulators show repeatable PSG response for `$40-$7F` and no response for the documented negative controls. Low-byte/register-state agreement is cross-emulator OBSERVATION. High-byte evidence is asymmetric: ares receives the full address; Gearsystem discards B before its SMS I/O handler.
- **Observable write-response ordering:** the same sequence produces consistent externally visible register/audio effects and ordering across references.
- **Implementation commit-point comparison:** compare emulator source/trace commit points and document each implementation. This does not close the physical chip latch edge.
- **Internal silicon acceptance-edge closure:** remains UNKNOWN unless an authoritative primary chip-level source or a synchronized real-hardware digital bus/internal-signal recording actually defines it. It is not required to proceed with a compatibility model if the observable contract is sufficiently constrained, but no physical edge may be invented.
## 7.1 Runtime address-matrix harness and reference policy

The address-matrix runtime harness is documented in [PSG_SMS1_ADDRESS_MATRIX_RUNTIME_001.md](PSG_SMS1_ADDRESS_MATRIX_RUNTIME_001.md). It uses pinned ares v148 and Gearsystem 3.9.27 runtime observations. MAME remains pinned for source inspection only and must not be built or executed by the SUN V2 PSG workflow, as specified by `SUN-V2/tools/psg-reference/README.md`.

The harness samples PSG channel-0 volume state after each diagnostic OUT instruction. This is an emulator-visible post-instruction observation, not a capture of the internal 315-5124 latch. ares is launched with `--system Master System` and `--setting Boot/Prefer=NTSC-U`; the pinned desktop implementation resolves this to `[Sega] Master System (NTSC-U)`. Gearsystem receives a version-10 portable configuration forcing SMS / Export SMS / NTSC with its SMS boot ROM disabled, and the probe asserts the loaded cartridge system, zone and region through `get_media_info`. Gearsystem does not distinguish SMS1 from SMS2 ASIC identity; the ares run supplies no external BIOS and isolates HOME, but does not query BIOS state from the running core.

## 7.2 Address-matrix runtime subtest result — 2026-12-12

The bounded address-matrix runtime subtest completed with matching observations:

- ares v148: 154 PSG-dispatched writes matched the manifest; 152 channel-0 volume-state assertions PASS, zero FAIL.
- Gearsystem 3.9.27: 104/104 post-instruction state samples PASS, including eight negative controls.
- Both runs used the same generated ROM SHA-256 `f8debe4555f2dfd4f99536dd63753054d157affc738a27d40a49681ef2fb4f99`.
- Cross-comparison: all 96 common positive toggle stages matched on low-byte port value, data byte and post-write channel-0 volume state; zero mismatches. ares records the full 16-bit address; Gearsystem's I/O API receives only BC low byte.

This is **OBSERVATION** of pinned emulator behavior only. It does not establish the internal 315-5124 latch edge. The fixture initializes tone state through canonical `$7F` and then tests candidate-address volume toggles; it does not send the complete setup sequence through each candidate address, perform the separate back-to-back pass, or capture PCM. The full acceptance protocol remains incomplete. MAME remains source-only.

See [PSG_SMS1_ADDRESS_MATRIX_RUNTIME_001.md](PSG_SMS1_ADDRESS_MATRIX_RUNTIME_001.md) and the addendum in [R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md](../temporal-core/R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md). PSG physical acceptance/irreversibility remains UNKNOWN.


## 7.3 Candidate-specific setup and immediate-write runtime increment — 2026-12-12

A second generated scenario, `address-protocol`, now complements (and does not replace) the bounded `address-matrix` subtest.

- It covers the 24 positive combinations: low bytes `$40/$41/$5E/$5F/$7E/$7F` crossed with high bytes `$00/$40/$80/$C0`.
- For each candidate address, it sends the complete Tone-0 setup through that same 16-bit address: period latch `$8E`, period data `$0F`, channel-0 mute `$9F`, channel-0 unmute `$90`, and mute writes `$BF/$DF/$FF` for the other attenuators.
- It then sends four alternating channel-0 volume writes `$9F/$90/$9F/$90` through the same address.
- The builder loads `BC` once per candidate. Each following write is `LD A,n; OUT (C),A`; the next OUT begins 7 Z80 T-states after the previous OUT instruction ends. No explicit delay loop or padding is inserted between writes.
- The fixture therefore contains 11 writes per candidate and 264 PSG-selected writes total. The first two tone-period writes are sequence-checked but excluded from the channel-0 volume-register assertion; subsequent writes are checked.

Both pinned runtime probes executed this scenario as a separate run and emitted artifacts distinct from the legacy address-matrix run. Exact results and independent artifact comparison are recorded below. The result is **PASS for this bounded software-observation subtest only**; it is not physical PSG acceptance.

The 7T value is derived from the generated instruction sequence (the 7T `LD A,n` followed by the 12T `OUT (C),A`); it is not a measured device acceptance interval, minimum hardware spacing, or internal latch edge. The scenario adds no negative controls; those remain in the legacy matrix. The fixture uses §4's channel-1 (zero-based Tone0/channel-0) volume-marker sequence. This subtest asserts only the internal volume-register state; it does not capture PCM/analog output.

## 8. Current status

- Address class `$40-$7F`: **OBSERVATION — corroborated by sources and the bounded address-matrix runtime differential**.
- PAL-M PSG clock: **UNKNOWN**. MAME's 10.726833 MHz / 3 model and community XTAL values are candidate references; compare pinned emulator profiles and existing recordings if available. No physical measurement is required by this project.
- High-byte behavior across `$00/$40/$80/$C0`: **not independently cross-validated**. ares runtime receives the full 16-bit address and its source decode masks only bits 6–7; Gearsystem truncates B in its CPU adapter before the SMS handler. Gearsystem's repeated low-byte results cannot prove device-level high-byte decode.
- Observable write-response ordering for the tested candidate-specific setup and four immediate volume writes: **PASS / OBSERVATION** in both pinned runtimes.
- Emulator implementation commit points: **NOT COMPARED**.
- Physical internal PSG latch acceptance edge: **UNKNOWN**; cannot be inferred from software-visible behavior alone.
- No production Z80 bus commit plan is selected by this protocol. The next implementation decision must be based on a bounded observable compatibility contract, not an invented silicon edge.


### 9. Candidate-specific runtime result — 2026-12-12

**Exact tested PR HEAD:** `39151544adab52e52c3fac4a78ea2c7eefd77605`; Actions merge commit `128306912ced5ed87f3a2689ec2ebcb1f35ad9fe`; base main `e5642d974e989d44ca19da3abefcb23f09d2c569`.

- Generated ROM SHA-256: `387bfb57868d81d49b916e3cd5ecb74d4d2e90cb372062616576838b5997f528`.
- ares v148, commit `0aafd85789215e84e1e43415c07d4c88461b7899`: workflow [#49028828720](https://github.com/leonardo201800478/SUN/actions/runs/49028828720) SUCCESS; artifact #16640113049, ZIP SHA-256 `3cf11b4d831cda575fa3bef4b76d0a2159031279928183296ad1c2abe03da2ab`; 264/264 PSG-dispatched writes matched the manifest and 216 state assertions PASS, zero FAIL.
- Gearsystem 3.9.27, commit `7babc530c30b5bfd06f300a899e44074f8cadcbc`: headless runtime job in workflow [#49028828623](https://github.com/leonardo201800478/SUN/actions/runs/49028828623) SUCCESS; artifact #16640495285, ZIP SHA-256 `ee898be97e6814e82ec972d205407072c45fe55b2ce05b0ae338ca94eb334e05`; 264 write boundaries captured and 216 state assertions PASS, zero FAIL.
- Both artifacts used the same ROM. Independent comparison found 264/264 fixture stages and low-byte/data sequence aligned; 216/216 comparable post-instruction channel-0 volume states matched; zero state mismatches. Only ares directly records the full 16-bit address; Gearsystem's high-byte variants are manifest metadata because its CPU I/O API discards B.
- The generated 7T gap is the CPU instruction schedule only. It is not a physical minimum or device acceptance interval.

**Classification:** OBSERVATION of pinned emulator software behavior. No PCM/analog output, physical bus waveform, internal 315-5124 latch edge, setup/hold interval, or silicon SAMPLE/COMMIT/irreversibility boundary was measured. Gearsystem does not expose SMS1-vs-SMS2 ASIC identity; MAME remains source-only.

The legacy address-matrix result and its negative controls remain documented in §7.2. The candidate-specific fixture has no negative controls and does not replace other required write/data classes or full acceptance coverage. It executes §4's channel-1 (zero-based Tone0/channel-0) audio-marker stimulus but samples only software register state; audible response/onset and PCM equivalence remain untested.


## 10. Source-level dispatch and temporal placement comparison — 2026-12-12

**Scope:** pinned implementation source only. This crosswalk records emulator call placement; it does not establish a physical SMS1 bus or 315-5124 acceptance edge.

### Gearsystem 3.9.27 — commit `7babc530c30b5bfd06f300a899e44074f8cadcbc`

- Z80 `OUT (C),A`: `Processor::OPCodes_OUT_C` calls `DoOutput(BC.GetLow(), A)`; only the low byte reaches the I/O API. The API signature is `DoOutput(u8 port, u8 value)`. The high byte B is discarded before SMS decode. Sources: [Processor_inline.h](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/Processor_inline.h#L496-L500), [SmsIOPorts.h](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/SmsIOPorts.h#L184-L222).
- For `$40 <= port < $80`, `SmsIOPorts::DoOutput` calls `Audio::WriteAudioRegister`. That passes the current `m_ElapsedCycles` to `Sms_Apu::write_data`; the APU first calls `run_until(time)`, then mutates the latch/register state. Sources: [Audio.h](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/Audio.h#L100-L118), [Sms_Apu.cpp](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/audio/Sms_Apu.cpp#L274-L292), [write_data](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/audio/Sms_Apu.cpp#L382-L405).
- `OPCodeED0x79` calls the output handler during `ExecuteOPCode`; `m_iTStates += kOPCodeEDTStates[opcode]` is applied after the handler returns. The ED79 table entry is 12 T-states. `GearsystemCore::RunCycle` calls `Processor::RunInstruction` first and advances `Audio::Tick(clock_cycles)` after it returns; `Audio::Tick` increments `m_ElapsedCycles`. Sources: [opcodes_ed.cpp](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/opcodes_ed.cpp#L420-L424), [Processor.cpp](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/Processor.cpp#L388-L458), [opcode_timing.h](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/opcode_timing.h#L86-L102), [GearsystemCore.h](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/GearsystemCore.h#L206-L229).
- **Implementation observation:** the PSG write is applied inside the opcode handler before the instruction's 12 T-states are added and before the subsequent `Audio::Tick`; the APU receives the previously accumulated audio-cycle timestamp. This is instruction-level emulator scheduling, not a documented intra-instruction physical edge.

### ares v148 — commit `0aafd85789215e84e1e43415c07d4c88461b7899`

- `instructionOUT_ic_r` calls `out(BC, x)`. `Z80::out(n16,n8)` performs `step(4)` before `bus->out(address,data)`. The Master System CPU's `step` calls `Thread::step` and `Thread::synchronize`; the CPU I/O handler then selects PSG when `(address & 0xc0) == 0x40` and calls `psg.write(data)`. Sources: [instructions.cpp](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/component/processor/z80/instructions.cpp#L560-L564), [Z80 memory.cpp](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/component/processor/z80/memory.cpp#L53-L56), [Master System CPU](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/cpu/cpu.cpp#L43-L46), [Master System I/O dispatch](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/cpu/memory.cpp#L249-L261), [SN76489 write](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/component/audio/sn76489/sn76489.cpp#L39-L72).
- **Implementation observation:** the ares Z80 path advances the final four T-states and synchronizes the CPU thread before the Master System PSG write dispatch. Its decoder receives the full 16-bit address but masks only bits 6–7, so the high byte does not participate in this software decode.

### Differential interpretation

The two implementations agree on the tested post-instruction channel-0 register states for the tested low-byte/data sequence. They do **not** expose equivalent internal commit placement: Gearsystem applies the write inside the opcode handler at the pre-instruction accumulated audio timestamp, while ares dispatches after its final four-T-state step/synchronization. The high-byte result is also asymmetric: ares directly decodes a 16-bit address; Gearsystem truncates B before the device handler. Therefore:

- cross-emulator low-byte/register-state agreement remains **OBSERVATION**;
- high-byte-insensitive decode is **not independently corroborated by Gearsystem** (ares source/runtime only plus Gearsystem's pre-decoder truncation);
- emulator source commit-point comparison is **PARTIAL / implementation paths differ**;
- physical SAMPLE/COMMIT/irreversibility and the 315-5124 latch edge remain **UNKNOWN**.

No compatibility event is selected and no production CHRONOS/V2 integration is authorized by this source crosswalk.

# SMS1 PSG — hardware write-select and acceptance capture protocol 001

**Status:** TEST PLAN PREPARED — NOT RUN; requires identified SMS1 hardware and signal capture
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

## 3. Required hardware and capture

- SMS1 board with visible/recordable PCB revision and IC markings.
- VDP marking confirmed as 315-5124; I/O gate-array marking recorded as 315-5216 or 315-5204.
- Test cartridge or equivalent ROM execution path.
- Logic analyzer or oscilloscope with probes appropriate for the board's logic voltage and sufficient input impedance.
- Capture Z80 signals available at the cartridge interface: `/IORQ`, `/WR`, `A0-A7`, `D0-D7`, and system clock. Record which signals are not accessible.
- Capture IC5 pin 10 audio output on a separate analog channel.
- Measure IC5 pin 30 (VDP master clock) and IC5 pin 34 (CPU clock output, connected to Z80 clock input) with a frequency counter or calibrated scope. Record the crystal marking and measured frequencies. This is mandatory for a TecToy PAL-M target.
- Do not probe adjacent IC pins with a grounded or low-impedance probe. Confirm ground reference and probe voltage rating before attaching equipment.

The internal PSG write-select signal may not be exposed at an accessible test point. If it cannot be observed directly, analog-output correlation can bound the externally visible response but **cannot by itself prove the exact internal latch edge**.

## 4. Diagnostic signal pattern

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

## 6. Timing capture

For every write burst, capture:

- `/IORQ` assertion/deassertion;
- `/WR` assertion/deassertion;
- `A7`, `A6`, `A0`;
- data bus `D7-D0`;
- system clock;
- IC5 pin 10 audio output.

Use a common time base. Preserve raw waveform files and annotate the exact byte/address sequence.

For back-to-back writes, determine:
- whether every byte produces the expected attenuation transition;
- whether any write is lost or merged;
- whether the first observable audio change is consistently aligned to a bus edge or a later system-clock phase;
- whether the apparent latency differs by address alias.

The output pin is downstream of the PSG's internal output path. Its transition time includes internal synthesis/DAC behavior and possibly board/output loading. Do not label the observed audio transition as the latch edge without a direct internal write-select/latch measurement or stronger chip-level evidence.

## 7. Required metadata and acceptance

A result is admissible only when accompanied by:

- console model and PCB revision;
- VDP and I/O chip markings;
- region/video profile, crystal marking, measured IC5 pin-30 master clock and pin-34 CPU clock;
- test ROM source revision and SHA-256;
- exact address/data sequence and inter-write delay;
- capture equipment, sample rate, probe type and channel mapping;
- raw capture artifact;
- repeated runs and observed exceptions;
- limitations, including any internal signal that could not be probed.

### Acceptance levels

- **Address-class corroboration:** repeatable PSG response for `$40-$7F`, no response for the negative controls, and documented high-byte behavior. This can validate the compatibility address model for the tested board.
- **Write-throughput observation:** back-to-back sequence shows whether consecutive writes are externally accepted without a visible lost-write condition.
- **Internal acceptance-edge closure:** requires a directly observed internal write-select/latch event or a primary chip-level source that defines the edge and setup/hold. Audio-output correlation alone is insufficient.

## 8. Current status

- Address class `$40-$7F`: **OBSERVATION — strongly corroborated by multiple SMS Power sources; physical board capture pending**.
- PAL-M PSG clock: **UNKNOWN**. MAME's 10.726833 MHz / 3 model and community XTAL values are candidates; IC5 pin-34 measurement is pending.
- High-byte ignored: **OBSERVATION — reported in reverse-engineering notes; board-specific capture pending**.
- Internal PSG latch acceptance edge: **UNKNOWN / BLOCKED**.
- Pulse width and setup/hold: **UNKNOWN / BLOCKED**.
- Consecutive write acceptance: **UNKNOWN / NOT RUN**.
- No production Z80 bus commit plan is selected by this test plan.

# SMS1 PSG — write-select and acceptance differential protocol 001

**Status:** N02 volume-latch/DATA differential complete; full mirror/other operation scans pending; silicon edge UNKNOWN
**Target:** SMS1 board using VDP 315-5124 and I/O gate array 315-5216/315-5204
**Related:** `PSG_SMS1_WRITE_ACCEPTANCE_001.md`, `SMS_IO_DECODE_EVIDENCE.md`, issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

## Current disposition — 2026-12-16

**Machine test status:** PR #1788 implements ED OUT (C),r; PR #1789 replays the six-write N02 sequence under `cfg(test)` for both selected low-byte aliases. Production I/O remains `BlockUnresolved`.

The R4/N02 volume-latch/DATA sequence has already been run against pinned references: Gearsystem 3.9.27 and Mesen2 2.1.1 each produced 12/12 expected Tone-0 volume transitions; ares v148 produced 6/12 because its generic SN76489 writer does not apply DATA continuation after a volume latch. R4 accepted the bounded software-visible behavior for this exact sequence. The selected event is completion of the I/O write operation; `CpuBridgeCompletion` is an internal rendezvous, not a physical latch edge.

Do not repeat this differential without a new discriminating question. This protocol remains applicable to the broader mirror/high-byte matrix, other PSG register classes and future profiles. The test-only N02 machine integration is now implemented by PR #1789; no additional physical hardware capture is required for that bounded software-visible test. This does not resolve the silicon edge, clock ratio or divider phase, which remain UNKNOWN.

Detailed evidence: [PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md](PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md) and [R4 N02 disposition](../temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md).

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

- **Address-class corroboration:** independent emulators show repeatable PSG response for `$40-$7F`, no response for the documented negative controls, and consistent high-byte behavior. Classify as cross-emulator OBSERVATION; preserve implementation differences.
- **Observable write-response ordering:** the same sequence produces consistent externally visible register/audio effects and ordering across references.
- **Implementation commit-point comparison:** compare emulator source/trace commit points and document each implementation. This does not close the physical chip latch edge.
- **Internal silicon acceptance-edge closure:** remains UNKNOWN unless an authoritative primary chip-level source or a synchronized real-hardware digital bus/internal-signal recording actually defines it. It is not required to proceed with a compatibility model if the observable contract is sufficiently constrained, but no physical edge may be invented.
## 8. Current status

- Address class `$40-$7F`: **OBSERVATION — strongly corroborated by multiple SMS Power sources; independent emulator differential pending**.
- PAL-M PSG clock: **UNKNOWN**. MAME's 10.726833 MHz / 3 model and community XTAL values are candidate references; compare pinned emulator profiles and existing recordings if available. No physical measurement is required by this project.
- High-byte ignored: **OBSERVATION — reported in reverse-engineering notes; cross-emulator differential pending**.
- Observable write-response ordering: **NOT RUN** in the new controlled differential harness.
- Emulator implementation commit points: **NOT COMPARED**.
- Physical internal PSG latch acceptance edge: **UNKNOWN**; cannot be inferred from software-visible behavior alone.
- No production Z80 bus commit plan is selected by this protocol. The next implementation decision must be based on a bounded observable compatibility contract, not an invented silicon edge.


## Atualização — fonte pinada e sincronização (16/12/2026)

R5 foi aprovado pelo responsável e publicado pela PR #1711; qualquer anotação abaixo que diga “R5 IN PROGRESS / NOT APPROVED” é snapshot histórico, não estado vigente.

A auditoria de Gearsystem 3.9.27 (7babc530c30b5bfd06f300a899e44074f8cadcbc), ares v148 (0aafd85789215e84e1e43415c07d4c88461b7899) e Mesen2 2.1.1 (137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1) está em [SMS_IO_PINNED_SOURCE_AUDIT_20261216.md](SMS_IO_PINNED_SOURCE_AUDIT_20261216.md).

O source audit pinado está em [SMS_IO_PINNED_SOURCE_AUDIT_20261216.md](SMS_IO_PINNED_SOURCE_AUDIT_20261216.md). O diferencial de runtime N02 já foi concluído: Gearsystem 12/12, Mesen2 12/12 e ares 6/12 para a sequência Tone-0 volume-latch/DATA de 12T nas variantes low-byte 7E/7F. O source explica a divergência do ares: o writer genérico ignora DATA continuation após volume latch; Gearsystem/Mesen2 aplicam o low nibble. Isso é divergência de parser/software, não edge física.

Gearsystem e Mesen2 fazem catch-up do PSG antes da mutação; o método de escrita do ares não explicita catch-up timestamped, embora a thread de áudio sincronize com CPU. Essa diferença não estabelece clock ratio, fase interna ou edge física. R4 aceitou somente o evento software-visible de conclusão da operação para o cenário N02. Não repetir o diferencial sem nova pergunta discriminante; não ampliar a autorização para outros registradores/aliases. A integração de produção continua bloqueada até resolver o token BUS-A07 no contexto ativo e implementar o efeito específico com testes exactly-once.

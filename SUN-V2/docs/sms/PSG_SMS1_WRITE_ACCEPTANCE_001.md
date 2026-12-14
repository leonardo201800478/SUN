# SMS1 PSG — I/O write acceptance evidence 001

**Date:** 2026-12-03
**Status:** SILICON EDGE UNKNOWN — emulator differential required before compatibility I/O integration
**Profile:** SMS1 integrated PSG / 315-5124
**Related:** [SMS_IO_DECODE_EVIDENCE.md](SMS_IO_DECODE_EVIDENCE.md), [PSG_SMS1_CORE_001.md](PSG_SMS1_CORE_001.md), [reference differential protocol](PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md), [Z80 bus adapter contract](../z80/Z80_BUS_ADAPTER_CONTRACT.md), issues [#1506](https://github.com/leonardo201800478/SUN/issues/1506) and [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

## 1. Question

When an SMS1 Z80 executes an `OUT` to the PSG port, what exact hardware event makes the integrated PSG accept the byte?

This document distinguishes:

1. software-visible port selection;
2. external Z80 bus signal envelope;
3. console-side I/O decode/write-select generation;
4. the internal PSG register-latch acceptance edge.

The first two have useful documentation. The third has a reverse-engineering equation with an address discrepancy. The fourth remains UNKNOWN.

## 2. FACT — software-visible port

The Sega Mark III software reference manual and SMS software documentation identify output port `$7F` for PSG writes. The Game Gear official documentation also describes PSG writes through `$7F`, but GG is a separate profile and is not used as SMS1 proof.

Sources:

- Sega Mark III Software Reference Manual Rev. 1, PSG/I/O port sections: https://segaretro.org/images/d/d6/SoftwareReferenceManualForSegaMarkIIIEU.pdf
- SMS Power, SMS Official Docs: https://www.smspower.org/Development/SMSOfficialDocs

## 3. OBSERVATION — write address mirrors

SMS Power's SN76489 software documentation states that the PSG can be written through I/O ports in the range `$40-$7F`, with `$7F` recommended by the official documentation and some games using `$7E`.

This is an OBSERVATION from reverse-engineering documentation. It supports the software-visible alias range but does not locate the internal latch edge.

Source: https://www.smspower.org/Development/SN76489

## 4. OBSERVATION — console-side PSG write equation conflicts with the port description

SMS Power's Bus Signals page defines active-low notation (`#` means active-low), `!` as logical NOT and `+` as logical OR. It lists the internal signal equation:

`#(psg write) = #IOREQ + !A7 + A6 + A0 + #WR`

Under the page's stated conventions, and assuming `A7/A6/A0` are the raw Z80 address bits, the output is asserted low when:

- `#IOREQ = 0` (I/O request active);
- `A7 = 1`;
- `A6 = 0`;
- `A0 = 0`;
- `#WR = 0` (write active).

The address class is therefore `A7:A6:A0 = 1:0:0`, i.e. `$BE` (VDP data-port class), **not** `$7E`. This is an even stronger conflict with the documented PSG port `$7F` and the reported `$40-$7F` PSG write aliases. The source does not clarify whether its A7/A6/A0 variables are inverted signals despite the stated logical-NOT convention, or whether the equation contains a transcription/polarity error.

**Correction note:** an earlier draft of this evidence record described the equation as selecting `$7E` by considering only A0. That interpretation omitted the A7/A6 terms and was incorrect. This corrected revision supersedes it.

This remains a source discrepancy. The equation is not silently corrected, and it is not used as a production decoder.

Source: https://www.smspower.org/Development/BusSignals

## 4.1 OBSERVATION — independent address-class corroboration

The equation above is not the only available reverse-engineering description of the console-side decode. Two SMS Power discussions by Charles MacDonald provide a more direct address-class table:

- In the 2002 discussion of the 315-5216, the board schematic is described as connecting only Z80 address lines A7, A6 and A0 to the I/O chip. The initial table maps A7:A6:A0 = `0:1:1` to PSG / scanline, while A0=0 was left unresolved in that post.
- In the 2012 discussion *Minimum circuit necessary to drive the VDP*, Charles MacDonald explicitly gives both `0:1:0` and `0:1:1` as “read scanline/pixel counter / write PSG”. The same table assigns `1:0:0` to VDP data and `1:0:1` to VDP control.

Taken literally as raw Z80 address bits, this supports the following write-select class:

`A7=0, A6=1, A0=don't-care` → low-byte I/O region `$40-$7F` → PSG write.

This agrees with the SMS Power SN76489 page, the SMS I/O port map and the 2016 *I/O complete mapping* forum post, which state that writes to any address in `$40-$7F` reach the PSG. It also agrees with the software-visible `$7F` port and `$7E` counter/PSG asymmetry.

**Assessment:** the `$40-$7F` PSG write address class is now a well-corroborated **OBSERVATION** and is the preferred SMS1 compatibility decode model. It is not a Sega-published internal logic specification and is not a physical capture of the 315-5124 latch.

The Bus Signals equation in section 4 selects the opposite A7/A6 class under its own stated notation. The available sources do not establish whether that row contains a transcription/polarity error or whether the author intended a different internal signal convention. Do not silently rewrite the published equation as if its correction were confirmed. Prefer the cross-corroborated address table for the provisional software decoder, and retain the equation discrepancy in the evidence ledger.

Sources:
- SMS Power, [315-5216 I/O Chip information needed](https://www.smspower.org/forums/1913-3155216IOChipInformationNeeded), 2002, Charles MacDonald / board-address observation.
- SMS Power, [Minimum circuit necessary to drive the VDP](https://www.smspower.org/forums/13947-MinimumCircuitNecessaryToDriveTheVDP), 2012, Charles MacDonald / explicit A7,A6,A0 table.
- SMS Power, [I/O complete mapping](https://www.smspower.org/forums/16468-IOCompleteMapping), 2016, quoted `$40-$7F` write range.
- SMS Power, [I/O Port Map](https://www.smspower.org/Development/IOPortMap).
- Charles MacDonald, [Sega Master System VDP documentation](https://github.com/franckverrot/EmulationResources/blob/master/consoles/sms-gg/Sega%20Master%20System%20VDP%20documentation.txt).
## 5. FACT — Z80 bus-level write envelope

The Z80 bus documentation describes `/IORQ` and `/WR` as active-low signals. During an I/O write, `/IORQ` identifies an I/O operation and `/WR` indicates that the data bus carries valid data to be stored by the addressed device.

This establishes the external bus envelope and the availability of data during the write cycle. It does **not** specify which internal edge of the Sega 315-5124 PSG register latch accepts the byte.

SMS Power's cartridge documentation reproduces these Z80 signal descriptions and identifies the SMS cartridge-slot signals:

- https://www.smspower.org/Development/SMSCartridge
- Zilog Z80 CPU User Manual: https://www.zilog.com/docs/z80/um0080.pdf

## 6. Comparator only — discrete SN76489AN timing is not the SMS1 integrated edge

The Texas Instruments SN76489AN datasheet describes a discrete device with separate active-low `CE` and `WE` inputs plus a `READY` handshake. It states that the SN76489AN needs approximately 32 input-clock cycles to load data and uses `READY` to synchronize the host.

The SMS1 PSG is integrated into Sega's VDP/I/O hardware; the discrete SN76489AN's external `CE/WE/READY` interface is not exposed as the SMS1 Z80 port interface. Its 32-clock transfer interval must not be inserted into SMS1 emulation without evidence that the integrated implementation preserves that handshake.

The Game Gear official documentation says its PSG data is immediately latched and requires no wait. This is useful related-profile evidence, but it is not promoted to SMS1 FACT because the Game Gear VDP/PSG integration is a distinct hardware profile.

Sources:

- TI SN76489AN datasheet, interface and data-transfer timing: https://lekstutis.com/Artie/CHROMAtrs/SN76489AN_Specs.pdf
- SMS Power, GG Official Docs, PSG Manual: https://www.smspower.org/Development/GGOfficialDocs


## 6.1 OBSERVATION — the integrated Sega PSG does not expose the discrete SN76489AN busy handshake

The discrete TI SN76489AN datasheet describes a READY output and an approximately 32-input-clock data-transfer interval. That behavior belongs to the discrete chip/interface described by TI; it is not evidence that SMS1's integrated Sega VDP PSG stalls the Z80 for 32 clocks.

Two SMS Power discussions distinguish the discrete and integrated cases:

- In the 2016 *SN76489 & YM2413 Questions* discussion, a contributor states that the discrete SN76489 busy output is wired to Z80 `/WAIT` on SC-3000/SG-1000, while Sega VDP versions do not expose that busy output and can accept data as fast as the CPU sends it. This is a community reverse-engineering statement, classified **OBSERVATION**, not a Sega-published pin-level specification.
- In the 2018 *SN76489/Sega PSG and CPU waits* discussion, Tom Harte notes that the available SMS schematic does not show a VDP-to-`/WAIT` connection and appears to connect `/WAIT` only to the cartridge port. Charles MacDonald confirms the discrete SC-3000 SN76489A stalls the CPU through `/WAIT`; his explanation that Sega's integrated PSG likely changed to an asynchronous/faster interface is explicitly a **HYPOTHESIS**, not a measured SMS1 result.

**Compatibility consequence:** do not import the discrete SN76489AN's 32-clock READY/WAIT handshake into the SMS1 integrated PSG model, and do not invent automatic Z80 TW or external WAIT for ordinary SMS1 PSG writes. This narrows the R1 bus contract for the SMS1 profile but does not identify the internal PSG register-latch acceptance edge or prove zero-latency state mutation.

### Required fastest-CPU-stimulus discriminant

The existing candidate-specific protocol fixture spaces alternating writes by 19 T-states from OUT start to OUT start (7T `LD A,n` plus 12T `OUT (C),A`). Add a separate no-gap burst using preloaded Z80 registers and consecutive `OUT (C),r` instructions, each 12 T-states, with C fixed to the PSG port and B/D/E/H/L/A carrying alternating channel-0 volume latch/data bytes 0x9F/0x00, 0x9F/0x05 and 0x9F/0x0A, with expected volume states 15,0,15,5,15,10. Preserve the existing 19T ROM/hash unchanged. Run both 7E and 7F low-byte variants, and capture emulator-side write dispatch plus post-write register state/PCM where available.

A 12T CPU burst can show whether a software reference drops or delays writes under the fastest ordinary OUT sequence. It remains a CPU stimulus and emulator observation, not a physical 315-5124 latch measurement.

Sources:
- TI SN76489AN datasheet, data transfer and READY: https://lekstutis.com/Artie/CHROMAtrs/SN76489AN_Specs.pdf
- SMS Power, [SN76489 & YM2413 Questions](https://www.smspower.org/forums/15919-SN76489YM2413Questions), 2016.
- SMS Power, [SN76489/Sega PSG and CPU waits](https://www.smspower.org/forums/17233-SN76489SegaPSGAndCPUWaits), 2018.

## 7. UNKNOWN — internal acceptance edge

The available evidence does not establish whether the SMS1 integrated PSG register latch accepts data on:

- the falling edge of an internal write-select pulse;
- the rising edge of that pulse;
- a gated phase of `/WR`;
- a clock-qualified internal edge;
- or another device-specific event.

The cross-corroborated `$40-$7F` address class identifies the software-visible write-select region, while the contradictory Bus Signals equation remains a source discrepancy. Neither source describes the PSG's internal latch edge, pulse width, setup/hold requirements, or exact acceptance behavior across consecutive writes.

No T-state number, M-cycle phase, T3 grant, `/WR` edge or 32-clock wait is asserted here.

## 8. SUN V2 integration rule

The PSG core's `write_data(byte)` method is a device-state operation. It must be invoked only after the bus/device owner reports the selected **emulation compatibility commit event**.

- Do not call `write_data` merely because an `OUT` instruction reached T3 unless the pinned reference comparison specifically supports that boundary.
- Do not infer a commit edge from the discrete SN76489AN datasheet.
- Do not use the Bus Signals equation as a production decoder. The `$40-$7F` address class is the preferred OBSERVATION-backed compatibility model.
- The physical silicon latch edge may remain UNKNOWN. It is not a prerequisite to implement a bounded compatibility model when independent emulator traces/source and observable output agree sufficiently.
- Select and document the compatibility commit boundary from pinned independent emulator implementations/traces. If they disagree, preserve the alternatives and keep I/O integration blocked; do not invent a compromise edge.
- Preserve exactly-once semantics across WAIT, suspension, snapshot and restore.

The Z80-IO-001 adapter and CHRONOS temporal owner remain responsible for the transaction lifecycle. The PSG must not create its own timing or host callbacks.

## 9. Discriminating validation still required (reference-based)

1. Run the same deterministic test ROM against at least two independently developed SMS1-capable emulators with pinned release/commit and exact SMS1 profile.
2. Compare writes to `$7E`, `$7F` and representative mirrors across the 16-bit Z80 I/O address space; vary high byte and data class.
3. Collect emulator bus/I/O traces and source-level write dispatch/commit points where available. Record each emulator's native clock domain and transaction boundary.
4. Compare externally visible register/audio effects for latch bytes, tone data, volume and noise-control writes, including consecutive writes.
5. Preserve test ROM SHA-256, emulator build/configuration, reset/BIOS path, write sequence, virtual-cycle spacing, raw traces and PCM/audio artifacts.
6. Optionally compare pre-existing real-hardware recordings with provenance. Such recordings are not required and audio-only material cannot reveal hidden bus/latch edges.
7. If independent implementations agree on the observable write behavior, define a compatibility event with an explicit evidence classification and tests. Keep the exact physical silicon edge UNKNOWN unless direct primary evidence exists.

The procedure is documented in [PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md](PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md).

## 10. Conclusion

The software-visible PSG port and the `$40-$7F` PSG write address class are documented/strongly corroborated. The Bus Signals equation conflicts with the address tables from Charles MacDonald and other SMS Power documentation; it remains a source discrepancy and is not used as the decode model. The discrete SN76489AN timing is not sufficient to resolve the Sega integrated PSG's acceptance edge.

**The physical SMS1 PSG silicon latch edge remains UNKNOWN.** The address class is a provisional SMS1 compatibility observation. The bounded emulator differential now corroborates post-instruction register effects for the tested address-matrix and candidate-specific setup/back-to-back stimuli (§§11–12). Production `$7F` integration still requires review of the pinned implementations' dispatch/commit points and completion of the remaining write/data classes; this software observation does not identify the physical latch edge.

## 11. Address-matrix runtime subtest — partial result (2026-12-12)

**Result:** PASS for the bounded software-visible address/register-state subtest. The document's overall status remains **SILICON EDGE UNKNOWN**; this is not acceptance of the physical PSG write boundary.

- ares v148 and Gearsystem 3.9.27 used the same generated ROM, SHA-256 `f8debe4555f2dfd4f99536dd63753054d157affc738a27d40a49681ef2fb4f99`.
- 96 positive candidate-address toggle sequences matched across the two implementations on low-byte port value, data and post-write channel-0 volume state. ares directly records the full 16-bit address; Gearsystem discards B before the SMS I/O handler.
- Gearsystem's eight negative-control cases remained unchanged.
- ares: 154 PSG-dispatched writes, 152 state assertions PASS, zero FAIL.
- Gearsystem: 104/104 debugger state samples PASS.

The evidence is classified **OBSERVATION**, not FACT about silicon. The test observes post-instruction emulator state. It does not identify the internal 315-5124 latch edge or prove a physical COMMIT/irreversibility boundary.

The candidate-specific complete-setup/back-to-back subtest is now PASS as an emulator software observation (§10). PCM comparison and other required write/data classes remain outstanding. No physical bus or analog capture was made. MAME was not built or executed; it remains source-only under the SUN V2 research policy.

**Disposition:** software-visible address selection is corroborated for this bounded stimulus. Physical PSG write acceptance remains UNKNOWN. No VDP/PSG production integration or CHRONOS boundary selection is authorized by this result.


## 12. Candidate-specific complete setup and back-to-back runtime result — 2026-12-12

**Result:** PASS for the bounded emulator-visible subtest; overall document status remains **SILICON EDGE UNKNOWN**.

- Tested PR HEAD: `39151544adab52e52c3fac4a78ea2c7eefd77605`; Actions merge commit: `128306912ced5ed87f3a2689ec2ebcb1f35ad9fe`; base main: `e5642d974e989d44ca19da3abefcb23f09d2c569`.
- Same 32 KiB ROM in both runtimes, SHA-256 `387bfb57868d81d49b916e3cd5ecb74d4d2e90cb372062616576838b5997f528`.
- ares v148 workflow [#49028828720](https://github.com/leonardo201800478/SUN/actions/runs/49028828720), SUCCESS; artifact #16640113049, ZIP SHA-256 `3cf11b4d831cda575fa3bef4b76d0a2159031279928183296ad1c2abe03da2ab`. 264/264 writes matched the manifest; 216 state assertions PASS, zero FAIL.
- Gearsystem 3.9.27 headless job in workflow [#49028828623](https://github.com/leonardo201800478/SUN/actions/runs/49028828623), SUCCESS; artifact #16640495285, ZIP SHA-256 `ee898be97e6814e82ec972d205407072c45fe55b2ce05b0ae338ca94eb334e05`. 264 write boundaries captured; 216 state assertions PASS, zero FAIL.
- Artifact comparison: 264/264 fixture stages and low-byte/data sequence aligned; 216/216 comparable channel-0 volume states matched; zero state mismatches. ares records the full 16-bit address; Gearsystem's high-byte variants are manifest metadata only.
- The 7T inter-write gap is generated CPU stimulus, not a hardware timing limit or silicon acceptance edge. The fixture drives §4's channel-1 marker (the first tone generator, zero-based channel index 0) but samples only its software volume-register state; it does not capture PCM/analog output. No PCM/analog, bus waveform, physical latch, or internal commit/irreversibility boundary was measured.

**Classification:** OBSERVATION only. The physical 315-5124 SAMPLE/COMMIT/acceptance boundary remains UNKNOWN. No production integration or gate promotion follows from this result.


## 6.2 Volume-register continuation data byte — hardware observation versus emulator source

Maxim's SMS Power SN76489 experimentation note (2002) reports a test performed on an SMS and states that a DATA byte (bit 7 clear) updates bits 9..4 of the currently latched register regardless of register type; for a 4-bit volume register, the high bits are discarded and the low four bits are updated. The page explicitly gives volume-register examples where a latch byte sets attenuation 15 and a following data byte changes it to 0. This is a **hardware OBSERVATION** from an SMS of unspecified board/ASIC revision, not a primary Sega specification. [SMS Power — SN76489 experimentation results/doc](https://www.smspower.org/forums/1867-SN76489ExperimentationResultsDoc).

The TI SN76489AN datasheet describes attenuator updates as a single-byte transfer. That is the documented minimum transaction for the discrete part; it does not settle whether the Sega integrated PSG accepts an additional DATA byte after a volume latch. Do not use the discrete TI datasheet as sole authority for the integrated SMS1 device.

Pinned software implementations diverge:

- **Mesen2** `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`, `Core/SMS/SmsPsg.cpp`: after selecting a volume register, `SmsPsg::Write` assigns `value & 0x0F` regardless of bit 7. DATA bytes therefore update the volume register.
- **ares v148** `0aafd85789215e84e1e43415c07d4c88461b7899`, `ares/component/audio/sn76489/sn76489.cpp`: non-latch writes are applied only under `else if(!latch.type)`; when the latched type is volume, a DATA byte does not update volume.
- **Gearsystem 3.9.27** runtime fast-burst capture accepted the corrected six-write 12T sequence on both low-byte ports 7E/7F: 12/12 state checks, exact ROM SHA-256 `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`, workflow #49196280138. Its MCP profile is Export SMS/NTSC; ASIC identity is not exposed.
- **ares v148** runtime fast-burst captured all 12 PSG dispatches but matched only 6/12 channel-0 volume states: all six latch bytes matched; all six continuation DATA bytes (0x00, 0x05, 0x0A on ports 7E/7F) left the prior volume at 15. Exact run #49196280195, pinned ares source `0aafd85789215e84e1e43415c07d4c88461b7899`, resolved profile `[Sega] Master System (NTSC-U)` with `Model::MasterSystemI` preference. The job's FAIL is the expected differential result, not a build or capture failure. The trace records software dispatch/state only, not a physical latch edge.
- The corrected ROM was generated and statically executed by exact-SHA root CI #49196280200; generator tests and out-of-worktree ROM generation passed.

This is a material **software-reference divergence**. The physical SMS observation favors Mesen2/Gearsystem behavior for the tested semantics, but its exact board revision is unknown. Do not treat ares's behavior as the SMS1 oracle. Keep the distinct continuation values 0x00, 0x05 and 0x0A so every data byte changes the expected volume and cannot pass accidentally by preserving the previous value.

The fast-burst test still does not identify the internal PSG latch/acceptance edge: emulator hooks record software state transitions only. It is a discriminant for data-byte semantics under a 12T CPU write cadence.

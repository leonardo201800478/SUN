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

## 2. FACT — software-visible por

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

**The physical SMS1 PSG silicon latch edge remains UNKNOWN.** The address class is a provisional SMS1 compatibility observation. Production `$7F` integration is pending the emulator differential needed to select a reproducible compatibility commit event; it does not require new physical hardware or equipment.



## 10. Candidate-specific setup and immediate-write increment — 2026-12-12

A new `address-protocol` fixture extends the reference experiment beyond the earlier canonical-`$7F` setup. It sends the full Tone-0 setup through each of the 24 positive address/high-byte candidates, followed by four alternating volume writes. Within each candidate group, the builder loads `BC` once and uses consecutive `LD A,n; OUT (C),A` pairs; the generated inter-OUT instruction spacing is 7 T-states with no explicit delay.

The generated scenario contains 264 writes. Both ares and Gearsystem runtime probes and workflow artifact paths have been extended to run it separately from the legacy address-matrix scenario. This is a test-plan/harness increment only; runtime result remains **NOT RUN** pending exact-head workflow completion and artifact comparison.

The first two tone-period setup writes are retained in sequence/provenance checks but are not treated as channel-0 volume assertions. All remaining post-instruction channel-0 volume observations are checked. This does not claim PCM equivalence, an internal silicon latch edge, or a physical minimum write spacing.

## 9. Address-matrix runtime subtest — partial result (2026-12-12)

**Result:** PASS for the bounded software-visible address/register-state subtest. The document's overall status remains **SILICON EDGE UNKNOWN**; this is not acceptance of the physical PSG write boundary.

- ares v148 and Gearsystem 3.9.27 used the same generated ROM, SHA-256 `f8debe4555f2dfd4f99536dd63753054d157affc738a27d40a49681ef2fb4f99`.
- 96 positive candidate-address toggle sequences matched exactly across the two implementations on 16-bit address, data and post-write channel-0 volume state.
- Gearsystem's eight negative-control cases remained unchanged.
- ares: 154 PSG-dispatched writes, 152 state assertions PASS, zero FAIL.
- Gearsystem: 104/104 debugger state samples PASS.

The evidence is classified **OBSERVATION**, not FACT about silicon. The test observes post-instruction emulator state. It does not identify the internal 315-5124 latch edge or prove a physical COMMIT/irreversibility boundary.

The full acceptance protocol remains incomplete: candidate-specific complete setup through each address, a separate back-to-back pass, PCM comparison, and other required write/data classes remain outstanding. No physical bus or analog capture was made. MAME was not built or executed; it remains source-only under the SUN V2 research policy.

**Disposition:** software-visible address selection is corroborated for this bounded stimulus. Physical PSG write acceptance remains UNKNOWN. No VDP/PSG production integration or CHRONOS boundary selection is authorized by this result.


## 10. Candidate-specific complete setup and back-to-back runtime result — 2026-12-12

**Result:** PASS for the bounded emulator-visible subtest; overall document status remains **SILICON EDGE UNKNOWN**.

- Tested PR HEAD: `39151544adab52e52c3fac4a78ea2c7eefd77605`; Actions merge commit: `128306912ced5ed87f3a2689ec2ebcb1f35ad9fe`; base main: `e5642d974e989d44ca19da3abefcb23f09d2c569`.
- Same 32 KiB ROM in both runtimes, SHA-256 `387bfb57868d81d49b916e3cd5ecb74d4d2e90cb372062616576838b5997f528`.
- ares v148 workflow [#49003985447](https://github.com/leonardo201800478/SUN/actions/runs/49003985447), SUCCESS; artifact #16629631971, ZIP SHA-256 `bb36ab34c666c4291b24e2fab2b9d796ca0ae6ed2db3a8df219553880f48c3b0`. 264/264 writes matched the manifest; 216 state assertions PASS, zero FAIL.
- Gearsystem 3.9.27 headless job in workflow [#49003985445](https://github.com/leonardo201800478/SUN/actions/runs/49003985445), SUCCESS; artifact #16629103738, ZIP SHA-256 `1ca19746157adacaa963f015c41b7fdc25bc88d5726c81f0af71470dc8b331e3`. 264 write boundaries captured; 216 state assertions PASS, zero FAIL.
- Artifact comparison: 264/264 write stages, full 16-bit addresses and data aligned; 216/216 comparable channel-0 volume states matched; zero mismatches.
- The 7T inter-write gap is generated CPU stimulus, not a hardware timing limit or silicon acceptance edge. No PCM/analog, bus waveform, physical latch, or internal commit/irreversibility boundary was measured.

**Classification:** OBSERVATION only. The physical 315-5124 SAMPLE/COMMIT/acceptance boundary remains UNKNOWN. No production integration or gate promotion follows from this result.

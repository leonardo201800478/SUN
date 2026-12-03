# SMS1 PSG — I/O write acceptance evidence 001

**Date:** 2026-12-03
**Status:** WRITE-ACCEPTANCE EDGE UNKNOWN — no production I/O connection authorized
**Profile:** SMS1 integrated PSG / 315-5124
**Related:** [SMS_IO_DECODE_EVIDENCE.md](SMS_IO_DECODE_EVIDENCE.md), [PSG_SMS1_CORE_001.md](PSG_SMS1_CORE_001.md), [Z80 bus adapter contract](../z80/Z80_BUS_ADAPTER_CONTRACT.md), issues [#1506](https://github.com/leonardo201800478/SUN/issues/1506) and [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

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

The Bus Signals equation identifies a candidate console-side active-low signal but does not describe the PSG's internal latch edge, pulse width, setup/hold requirements, or behavior across mirrored addresses.

No T-state number, M-cycle phase, T3 grant, `/WR` edge or 32-clock wait is asserted here.

## 8. SUN V2 integration rule

The PSG core's `write_data(byte)` method is a device-state operation. It must be invoked only after the bus/device owner reports the write-acceptance event.

- Do not call `write_data` merely because an `OUT` instruction reached T3.
- Do not infer a commit edge from the discrete SN76489AN datasheet.
- Do not use the Bus Signals equation as a complete production decoder while its address condition conflicts with the documented port aliases.
- Keep the `DeviceSpecific` bus commit plan unresolved until the SMS1 evidence is sufficient.
- Preserve exactly-once semantics across WAIT, suspension, snapshot and restore.

The Z80-IO-001 adapter and CHRONOS temporal owner remain responsible for the transaction lifecycle. The PSG must not create its own timing or host callbacks.

## 9. Discriminating validation still required

1. Compare writes to `$7E`, `$7F` and representative mirrors across the full 16-bit Z80 I/O address space on SMS1 hardware or a trace with independently established provenance.
2. Capture `/IORQ`, `/WR`, address, data and the console-side PSG write-select signal on the same time base.
3. Determine whether the integrated PSG's register state changes at the assertion edge, deassertion edge, or a later internal clock.
4. Repeat for latch bytes, tone data bytes, volume bytes and noise-control bytes.
5. Verify whether writes can be accepted on consecutive Z80 I/O cycles without an externally visible wait.
6. Identify board revision and VDP/IO chip markings; do not generalize one revision without corroboration.
7. Preserve the exact trace, ROM/test program hash, equipment, sampling method and limitations.

## 10. Conclusion

The software-visible PSG port is documented. The Z80 bus-level write envelope is documented. Reverse-engineering documentation gives a console-side write equation, but its address condition conflicts with the software-visible `$7F` port and the reported `$40-$7F` mirror range. The discrete SN76489AN timing is not sufficient to resolve the Sega integrated PSG's acceptance edge.

**The SMS1 PSG write-acceptance edge remains UNKNOWN.** No production `$7F` I/O integration is authorized by this evidence package.

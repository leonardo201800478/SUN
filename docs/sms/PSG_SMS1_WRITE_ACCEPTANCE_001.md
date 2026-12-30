> **Atualização de estado — 30/12/2026:** o perfil de software `SMS1_NTSC_JAPAN` agora admite writes PSG na janela low-byte `$40-$7F` por registry separado de software-compatibility e commit no boundary de operação I/O concluída. A antiga frase “production I/O remains blocked” descreve o baseline N02/test-only anterior e não o caminho de compatibilidade atual. Isso não identifica o edge físico interno do SN76489, não preenche o registry de hardware físico e não generaliza a outros perfis. A fase/edge elétrica permanece UNKNOWN.

---

# SMS1 PSG — I/O write acceptance evidence 001

**Date:** 2026-12-03
**Status:** R4/N02 fixture contract retained; later SMS1 software-compatibility PSG write window `$40-$7F` integrated separately; physical silicon edge UNKNOWN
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

## 7. UNKNOWN — internal acceptance edge

The available evidence does not establish whether the SMS1 integrated PSG register latch accepts data on:

- the falling edge of an internal write-select pulse;
- the rising edge of that pulse;
- a gated phase of `/WR`;
- a clock-qualified internal edge;
- or another device-specific event.

The cross-corroborated `$40-$7F` address class identifies the software-visible write-select region, while the contradictory Bus Signals equation remains a source discrepancy. Neither source describes the PSG's internal latch edge, pulse width, setup/hold requirements, or exact acceptance behavior across consecutive writes.

No T-state number, M-cycle phase, T3 grant, `/WR` edge or 32-clock wait is asserted here.

## 8. R4/N02 bounded compatibility acceptance — 2026-12-16

R4/N02 accepted one narrow software-visible operation: the SMS1 volume-latch/DATA sequence. The diagnostic sequence writes `0x9F, 0x00, 0x9F, 0x05, 0x9F, 0x0A` through the selected PSG port, with 12 Z80 T-states between successive OUT starts. Expected Tone-0 attenuation values are 15, 0, 15, 5, 15, 10.

Pinned runtime differential:
- Gearsystem 3.9.27: 12/12 expected transitions.
- Mesen2 2.1.1: 12/12 expected transitions.
- ares v148: 6/12; latch bytes pass, but DATA continuation bytes after a volume latch do not update the selected volume in its generic SN76489 writer.

The ares result is an implementation divergence, not evidence of a different SMS1 silicon edge. The R4 owner decision accepts the bounded behavior based on the documented latch/data protocol and the pinned Gearsystem/Mesen2 behavior. This is not majority voting and does not generalize to other PSG registers or profiles. Full source/runtime evidence is in [PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md](PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md) and [R4 N02 disposition](../temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md).

**Accepted software-visible event:** completion of the I/O write operation. The adapter compatibility boundary is `CompletedIoWriteOperation`; `CpuBridgeCompletion` is the internal CPU/bridge rendezvous used to deliver the commit receipt. It is not a physical PSG latch edge and must not be renamed T3 or WR deassertion.

## 9. SUN V2 integration rule

- Invoke `SmsPsg::write_data(byte)` exactly once at the accepted completed-I/O-write operation boundary, after a matching opaque `IoCommitAuthorization` has been validated.
- The first implementation increment is test-only and may use the non-default `test-fixtures` feature. Missing, mismatched profile/device/owner/port/operation tokens must return `BlockUnresolved` before T1, without advancing MachineTime or mutating PSG state.
- Limit the fixture path to the N02 Tone-0 volume-latch/DATA sequence and the selected ports 7E/7F. Do not enable general tone, noise, controller, VDP or FM writes.
- Keep the production BUS-A07 registry empty. Resolving/issuing a production token from the active machine context is a separate reviewed increment.
- Preserve exactly-once commit and the operation-local receipt to Z80. Effect reversibility remains UNKNOWN; do not add cancel, snapshot, rewind or rollback support.
- Do not advance PSG clocks or infer input-clock ratio, divider phase, epoch or silicon latch edge in this increment. PSG clock-domain integration is separate.

## 10. Remaining UNKNOWNs and exclusions

- The physical 315-5124 PSG latch edge, pulse width, setup/hold and relation to Z80 `/WR` remain UNKNOWN.
- The complete 16-bit I/O mirror matrix and high-byte behavior are not closed by the N02 volume sequence.
- Other tone-period, noise-control, Tone-2/noise phase and non-N02 writes remain outside this acceptance.
- The SMS Power Bus Signals equation still conflicts with the cross-corroborated `$40-$7F` write address class; it is not used as a production decoder.
- No production PSG I/O write is enabled by R4/N02 or this document.

## 11. Next validation

1. Add the test-only PSG operation path with fixture token, exact profile/device/owner/port binding and the accepted completed-operation boundary.
2. Test token absence, owner/profile/device/port/operation mismatch, stale generation, WAIT continuation, exactly-once commit and no pre-commit mutation.
3. Assert the PSG register state after each N02 byte and preserve the 12T inter-write spacing.
4. Keep production token issuance, PSG clock mapping, other registers and physical latch timing as separate gates.


## 12. Test-only machine replay — 2026-12-16

PR #1788 implements the Z80 ED-prefixed `OUT (C),r` register-source path. PR #1789 replays the exact N02 fast-burst instruction subsequence in `sun-sms-machine` tests: register preloads for `BC=$9F7E/$9F7F`, `DE=$009F`, `HL=$059F`, `A=$0A`, then `OUT (C),B/D/E/H/L/A`.

The test covers both selected low-byte aliases, payload `9F,00,9F,05,9F,0A`, expected attenuation `15,0,15,5,15,10`, 12 synthetic CPU T-states between OUT starts, one-use profile/device/owner/operation/port fixture tokens, no mutation before completed-I/O-write, exactly-once commit and receipt handoff. The synthetic 1:1 clock is only a T-state counting harness; this is not full diagnostic-ROM execution, hardware capture or gameplay.

The integration is compiled only under `cfg(test)`. The physical-hardware BUS-A07 registry remains empty. A separate software-compatibility registry now admits the documented PSG write window only for `SMS1_NTSC_JAPAN`; other physical profiles/operations remain fail-closed. Physical PSG latch edge, `/WR`, setup/hold, clock ratio/phase, effect reversibility and other register classes remain UNKNOWN. This N02 test-only increment does not advance a production PSG clock. The later CHRONOS-owned SMS runtime path advances PSG clocks and captures timestamped samples under the admitted software profile; it does not resolve the physical latch edge or board phase.

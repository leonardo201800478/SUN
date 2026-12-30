> **Risco de isolamento de perfil — 30/12/2026:** este contrato é definido para SMS1_NTSC_JAPAN, mas o runtime atual hardcodeia ProfileIdentity e DeviceModelIdentity SMS1 para todos os SmsSoftwareProfile. A admissão está implementada para o contexto SMS1 pretendido; o bloqueio efetivo de SMS2/Export/Brazil/PAL contra este registry não está provado. Não generalizar a autorização nem declarar isolamento até corrigir e testar o contexto. Ver [auditoria de identidade/clock](../architecture/SMS_SOFTWARE_PROFILE_CONTEXT_AND_CLOCK_AUDIT_20261230.md).

---

# SMS1 NTSC Japan — PSG output I/O compatibility admission

- **Status:** owner-authorized software-compatibility contract under ADR-0012.
- **Profile:** `SMS1_NTSC_JAPAN` (`sms1-ntsc-japan`, profile revision 1, profile contract revision 1). **PSG I/O evidence-record revision:** r2 (`SMS1-PSG-IO-20261227-r2`); this is not the `ProfileIdentity` contract version.
- **Scope:** Z80 writes to the SMS PSG output decode window, routed to the existing SN76489 model.
- **Classification:** `OBSERVATION` / software-compatibility contract; not physical silicon admission.

## Source basis

- ADR-0012 authorizes implementation and execution of the SMS1 NTSC Japan PSG/audio compatibility path while keeping the nine-field physical identity separate.
- SMS Power, *SMS Official Docs*, I/O ports: https://www.smspower.org/Development/SMSOfficialDocs
- SMS Power, *Peripheral Ports*: https://www.smspower.org/Development/PeripheralPorts
- EmulationResources, *Sega Master System VDP documentation*: https://github.com/franckverrot/EmulationResources/blob/master/consoles/sms-gg/Sega%20Master%20System%20VDP%20documentation.txt

The references describe PSG output at `$7F`, the `$7E` write mirror, and the SMS I/O decode window `$40-$7F`. The code adopts this as an explicit software model, not as a claim about an identified physical unit.

## Admitted operation

- Operation ID: `sms1.psg.data-write`.
- Direction: Z80 I/O write only.
- Decode: `(port_low_byte & 0xC0) == 0x40`, represented by `PortMatch(value=0x0040, mask=0x00C0)`.
- The complete low-byte window `$40-$7F` is admitted for writes, including `$7E` and `$7F`; upper address bits are ignored as an explicit software-compatibility choice.
- Every 8-bit data value is passed to `SmsPsg::write_data`; the SN76489 latch/data protocol, not the I/O decoder, interprets the payload.
- The operation commits once at `CompletedIoWriteOperation` through the existing Z80 bridge/CHRONOS transaction. The integrated SMS path advances the PSG only for CHRONOS-confirmed Z80 T-states; the write is applied to the staged PSG candidate and published only after the bus commit succeeds.
- The exact N02 full-address physical-hardware fixture (`$9F7E/$9F7F`) remains a separate operation and retains its existing physical authorization requirements.

## Explicit exclusions

- Reads from `$40-$7F` (VCounter/HCounter or gun-related reads) are not admitted by this record.
- No port mirrors outside the low-byte `$40-$7F` write window are admitted.
- This record does not admit controller reads (`$DC/$DD`), I/O control writes (`$3F`), VDP status reads (`$BF`), H/V counter reads, FM/YM2413, or any other peripheral.
- Noise-control rate 3 (Tone 2 as the noise clock) remains `BlockUnresolved` under the existing PSG clock contract until its phase relation is admitted for this software profile; this does not block other PSG writes or noise rates 0-2.
- Physical board, I/O ASIC, PSG part/revision, clock phase and electrical write timing remain `UNKNOWN`.
- Other software profiles and physical-hardware authorization paths are unchanged.

## Required discriminating evidence

Tests must establish exact decode boundaries, software-profile-only authorization, rejection of neighboring port windows, arbitrary byte forwarding to the PSG protocol, one commit per I/O transaction, CHRONOS/PSG clock alignment, WAIT retry behavior, chunk invariance, and preservation of the existing N02 physical fixture.

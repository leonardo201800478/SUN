# SMS — I/O read window `$00-$3F` (open bus on SMS1, `$FF` on SMS2)

- **Status:** bounded software-compatibility record for the seven admitted SMS
  software profiles (`sms1-ntsc-japan`, `sms1-ntsc-export`, `sms1-pal-europe`,
  `sms1-pal-m-brazil`, `sms2-ntsc-export`, `sms2-pal-europe`,
  `sms2-pal-m-brazil`) under ADR-0012 and the owner-authorized
  software-compatibility contract.
- **Scope:** Z80 I/O reads whose low byte is in `$00-$3F` (the memory-control /
  I/O-port-control window), in any high-byte mirror, for the SMS2 software
  profiles, and the same window for the SMS1 software profiles under the
  open-bus model below.
- **Classification:** `OBSERVATION` / software-compatibility behavior; not
  physical silicon admission. No physical identity field is filled or inferred.

## Evidence basis

The SMS Power I/O Port Map (Development wiki) lists, for both SMS1 and SMS2,
the write side of `$00-$3F` as memory control (even ports) and I/O port
control (odd ports), and the read side as:

- **SMS1: `open bus`** — no device drives the data bus for reads in this
  window;
- **SMS2: `0xff`** — reads in this window return `$FF`.

The table repeats the same entry for every port in the window (`$00` through
`$3F`, even and odd alike). The upstream source text is Charles MacDonald's
`smstech-20021112.txt`, linked from the SMS Power forum discussion of the
SMS1/SMS2 port map differences.

The observed runtime failure that motivates this record is the Brazilian
commercial ROM `Aventuras da TV Colosso (Brazil).sms` blocking with
`BlockUnresolved::IoReadDecodeUnresolved` at `IN $00` (PC `$2A3D`, frame 654)
in the SUN GUI. The instruction bytes in that ROM at `$2A3B` are
`DB 00 0F E6 40 EE 40 B0` (`IN A,($00)`; `RRCA`; `AND $40`; `XOR $40`;
`RET NZ`): the game rotates the read byte so bit 7 lands in bit 6 and tests
it against `$40` to distinguish the console model — i.e. it relies on the
read value differing between SMS1 (open bus) and SMS2 (`$FF`), exactly as the
port map describes. This ROM inspection is an `OBSERVATION` of the specific
user-provided image (SHA-1
`1b4f7eca8a3f04ead404e6f439a6c49a0d0500df`); the ROM is not versioned in this
repository.

References:
- https://www.smspower.org/Development/IOPortMap
- Charles MacDonald, `smstech-20021112.txt` (SMS Power forum topic 16468)

## Admitted operations

Two profile-scoped read operations are admitted. Both use
`PortMatch(value=0x0000, mask=0x00C0)` (low byte in `$00-$3F`, high byte
ignored), `IoReadSampleBoundary::T3Inference`,
`IoReadEffectDisposition::NoStateMutation` and
`IoReadDriveDisposition::FullByteDriven`. The read has no device effect; the
drive disposition records that the software-compatibility layer supplies a
complete byte to the CPU sample, not a physical bus-drive claim.

- Operation ID `sms1.io.low-port-read-open-bus`: admitted for the four SMS1
  software profiles (`sms1-ntsc-japan`, `sms1-ntsc-export`,
  `sms1-pal-europe`, `sms1-pal-m-brazil`). The sampled byte is the
  **open-bus byte**: the most recent byte sampled by the CPU from the memory
  bus (opcode or operand fetch), which is the last byte driven on the data
  bus before the I/O read cycle. If no memory byte has been sampled yet, the
  byte is `$FF`.
- Operation ID `sms1.io.low-port-read-ff`: admitted for the three SMS2
  software profiles (`sms2-ntsc-export`, `sms2-pal-europe`,
  `sms2-pal-m-brazil`). The sampled byte is always `$FF`.

For `IN A,($00)` on an SMS1 profile, the operand byte `$00` is the most
recently sampled memory byte, so the read returns `$00`; the game's
`RRCA`/`AND $40` sequence then observes bit 7 = 0. On an SMS2 profile the
read returns `$FF` and the same sequence observes bit 7 = 1. This matches
the model-detection idiom observed in the ROM above.

## Boundaries

- Reads outside `$00-$3F` keep their existing decodes and authorizations
  (VDP data/status, V/H counters, controllers, FM audio control).
- The SMS2 operation is not admitted for SMS1 profiles and vice versa; each
  profile resolves only its own operation.
- Unknown profiles, profile/model mismatches and non-compatibility contexts
  remain fail-closed (`IoReadDecodeUnresolved` /
  `IoReadAuthorizationMissing`).
- The open-bus tracker is deterministic machine state: it is updated only by
  completed memory samples (opcode and operand), is included in
  snapshot/restore, and is cleared by CPU reset.

# SMS — SDSC Debug Console ports `$FC`/`$FD` (software compatibility)

- **Status:** bounded software-compatibility record for the seven admitted SMS
  software profiles (`sms1-ntsc-japan`, `sms1-ntsc-export`, `sms1-pal-europe`,
  `sms1-pal-m-brazil`, `sms2-ntsc-export`, `sms2-pal-europe`,
  `sms2-pal-m-brazil`) under ADR-0012 and the owner-authorized
  software-compatibility contract.
- **Scope:** Z80 I/O writes whose low byte is `$FC` (SDSC control port) or
  `$FD` (SDSC data port), in any high-byte mirror.
- **Classification:** `OBSERVATION` / software-compatibility behavior; not
  physical silicon admission. No physical identity field is filled or inferred.

## Evidence basis

The SDSC Debug Console Specification (SMS Power Development wiki) reserves
two unused I/O ports for emulator debug output: `$FC` is the control port and
`$FD` is the data port; both are write-only. Control commands include `1`
(suspend emulation), `2` (clear the debug console), `3` (set attribute) and
`4` (move cursor, followed by row and column bytes); all other codes are
reserved for future use. Data-port bytes are inserted as ASCII characters at
the current cursor position.

The ZEXDOC/ZEXALL SMS test ROMs (ZEXALL-SMS v0.21, maxim-zhao/zexall-sms)
report their results through this console: text bytes go to `$FD` and
commands go to `$FC`, with `0x01` ending the run in the CPU-only E8 harness
(`crates/z80-core/tests/workload_fixture.rs`). The observed runtime failure
that motivates this record is `OUT $FC <- $02` (clear console) blocking with
`BlockUnresolved::IoWriteDecodeUnresolved` after ~348 frames in the SUN GUI.

References:
- https://www.smspower.org/Development/SDSCDebugConsoleSpecification
- `docs/testing/EXTERNAL_SMS_DIAGNOSTICS.md` (E8 provenance and hashes)

## Admitted operations

- Operation ID `sms1.sdsc.control-write`: Z80 I/O write to low byte `$FC`
  (`PortMatch(value=0x00FC, mask=0x00FF)`; high byte ignored). The byte is
  recorded as the latest SDSC control byte. Command `0x01` (suspend/finish)
  additionally latches a finished flag; command `0x02` (clear console)
  clears the captured text and resets the control state. Other command
  values are recorded verbatim and complete without further effect.
- Operation ID `sms1.sdsc.data-write`: Z80 I/O write to low byte `$FD`
  (`PortMatch(value=0x00FD, mask=0x00FF)`; high byte ignored). The byte is
  appended to the captured diagnostic text.

Both operations complete as one authorized I/O transaction at
`IoWriteOperationCompletion`, producing the normal bus commit receipt exactly
once, and are admitted only for the seven explicitly selected SMS
software-compatibility profiles. The captured bytes are diagnostic sink
state owned by the machine: they are included in snapshots for deterministic
replay and are reset by `reset_cpu`. No VDP, PSG, FM, memory, or controller
state is mutated by these writes.

## Exclusions

- No SDSC read operation is admitted: the SDSC ports are write-only. Reads
  of `$FC`/`$FD` keep their pre-existing controller-window decode
  (controller A/B via the `$C0/$C1` mask), unchanged by this record.
- All other unadmitted high ports (`$E0-$EF`, `$F3-$FB`, `$FE-$FF`) remain
  unresolved; no broad high-port no-op rule is inferred.
- This record does not implement the full SDSC text window (attributes,
  cursor, format specifiers). It captures the raw byte stream faithfully so
  test-ROM output is observable and replay-deterministic.
- This record does not declare the formal Z80 E8/ZEXDOC/ZEXALL gate passed;
  that gate remains governed by its own harness and prerequisites. It only
  stops the SMS runtime from blocking on well-defined SDSC writes.
- Physical-hardware authorization remains unchanged.

## Required discriminating behavior

Tests must establish: `$FC`/`$FD` admitted for all seven profiles in any
high-byte mirror (e.g. `$02FC`); neighboring ports (`$FB`, `$FE`) not
admitted and no SDSC read operation authorized; control `0x02` clears captured text and
`0x01` latches finished; captured text survives snapshot/restore and is
cleared by reset; and a synthetic ROM exercising `$FD` text plus `$FC`
commands completes a full frame deterministically in every profile.

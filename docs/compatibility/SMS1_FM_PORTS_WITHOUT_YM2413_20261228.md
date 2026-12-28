# SMS1 NTSC Japan — FM I/O writes when no YM2413 device is selected

- **Status:** bounded software-compatibility record for `SMS1_NTSC_JAPAN`.
- **Scope:** writes to low-byte ports `$F0`, `$F1`, and `$F2` when the active software machine has no YM2413/FM device attached.
- **Classification:** `OBSERVATION` of the frozen V1 software implementation; not physical silicon admission.

## Evidence basis

The frozen V1 baseline is commit `207ccc4cebbc4f8c0aed45c68262eae963491689`. In `native/sms_core/src/temporal_bus.rs`, `SmsTemporalBus::write_port` first routes `$F0-$F2` only when `self.ym2413.is_some()`. When no YM2413 instance is installed, the write falls through to the ordinary SMS port decoder; the unconnected high-port case produces no peripheral write effect. The baseline's Japanese FM path is optional, not implicitly installed in every Japanese SMS1 session.

This record transfers only that software behavior to the V2 SMS1 PSG-only profile, which does not attach an YM2413 device. It does not assert that a physical Japanese console lacks the FM expansion, nor authorize these writes when a YM2413 model is active.

## Admitted operation

- Operation ID: `sms1.fm.port-write-no-effect-without-ym2413`.
- Direction: Z80 I/O write only.
- Decode: exact low-byte ports `$F0`, `$F1`, `$F2`; the high address byte is ignored as a V2 software-compatibility choice.
- The write completes as a normal CHRONOS-authorized I/O transaction at `IoWriteOperationCompletion`, with no peripheral state mutation and exactly one bus commit receipt.
- Admission is limited to `SMS1_NTSC_JAPAN` software compatibility while the V2 runtime has no YM2413 device selected.
- Physical hardware identity remains UNKNOWN.

## Exclusions

- If/when an YM2413 device is selected, `$F0-$F2` must be routed to its explicit register/control contract; this no-effect authorization must not be used.
- `$E0-$EF` and `$F3-$FF` remain unresolved unless separately evidenced.
- Reads remain outside this record.
- Other profiles and physical-hardware authorization remain unchanged.

## Required discriminating behavior

Tests must show that `$F0`, `$F1`, and `$F2` each complete once with no VDP, PSG, mapper, or memory-control mutation; `$EF` and `$F3` remain fail-closed; high-byte mirrors preserve the low-byte decode; and the authorization is restricted to the selected software profile.

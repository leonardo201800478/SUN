# SMS1 NTSC Japan — high I/O port writes with no device effect

- **Status:** bounded software-compatibility record for `SMS1_NTSC_JAPAN` under ADR-0012.
- **Scope:** Z80 I/O writes whose low byte is in `$C0-$EF`.
- **Classification:** `OBSERVATION` / software-compatibility behavior; not physical silicon admission.

## Evidence basis

The SMS Power I/O mapping describes `$C0-$FF` writes as having no effect, while reads from even/odd addresses in that range select controller A/B and miscellaneous registers. The SMS Power I/O mapping discussion separately identifies `$F0-$F2` as the YM2413/FM ports and notes that FM access depends on I/O gating. This record deliberately admits only `$C0-$EF`; `$F0-$F2` and `$F3-$FF` remain unresolved until their device ownership and gating are separately modeled.

References:
- https://www.smspower.org/forums/16468-IOCompleteMapping
- https://www.smspower.org/Development/PeripheralPorts
- https://www.smspower.org/Development/SMSOfficialDocs

## Admitted operation

- Operation ID: `sms1.io.high-port-write-no-effect`.
- Direction: Z80 I/O write only.
- Decode: low-byte range `$C0-$EF`, represented by `PortMatch(value=0x00C0, mask=0x00F0)`; the high address byte is ignored as an explicit software-compatibility choice.
- The operation has no peripheral state mutation. It still completes as one authorized I/O transaction at `IoWriteOperationCompletion`, producing the normal bus commit receipt exactly once.
- The operation is admitted only for the explicitly selected `SMS1_NTSC_JAPAN` software-compatibility profile. It does not fill or infer any physical identity field.

## Exclusions

- `$F0-$F2` remain unresolved because they are associated with the YM2413/FM interface and require their own device/gating contract.
- `$F3-$FF` remain unresolved in this slice; no broad high-port no-op rule is inferred.
- Reads from `$C0-$EF` continue to use the separately authorized controller/miscellaneous read paths.
- Other software profiles and physical-hardware authorization remain unchanged.
- This record does not admit port `$3F`, additional memory-control effects, H/V counters, VDP status reads, or any other peripheral operation.

## Required discriminating behavior

Tests must establish low-byte decode boundaries (`$C0`, `$DF`, `$EF` admitted; `$BF`, `$F0`, `$F2`, `$F3`, `$FF` not admitted), upper-byte independence within the selected range, software-profile-only authorization, one completion receipt per I/O transaction, no device mutation, no CHRONOS advance when authorization is absent, and deterministic chunk-invariant execution.

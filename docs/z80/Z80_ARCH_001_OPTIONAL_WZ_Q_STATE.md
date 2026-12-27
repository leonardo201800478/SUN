# Z80-ARCH-001 — Optional WZ/Q state preservation

**Status:** E7 IMPLEMENTATION CLOSED for SMS1_NTSC_JAPAN through PR #2145; F-023 transitions remain V1 OBSERVATIONS, unspecified physical WZ/Q behavior remains UNKNOWN
**Scope:** SUN V2 Rust Z80 core and SMS composition DTO
**Snapshot:** version 48; versions 1–47 rejected; no migration.

## Contract

The V2 architectural DTO preserves three optional internal-state values:

- `wz: Option<u16>` — WZ/MEMPTR latch.
- `q: Option<u8>` — Q flag-update latch.
- `q_previous: Option<u8>` — previous-Q context used by some implementation models.

`None` means **UNKNOWN**, not zero, reset value, or absence in physical silicon. `Some(value)` is accepted only as explicit state supplied by a caller, fixture, or a specifically admitted instruction transition. E7 admits WZ transitions by named instruction family. At normal instruction admission, Q shifts to previous-Q and Q clears; supported flag writers set Q to the resulting F byte. INTACK bypasses normal instruction admission. These are bounded V1 OBSERVATIONS, not universal silicon facts.

`Z80ArchitecturalState::synthetic_zeroed()` keeps all three fields as `None`. This is deliberate: a deterministic software fixture must not fabricate undocumented physical reset values.

## Snapshot policy

- `Z80_SNAPSHOT_VERSION` is now 48.
- Versions 1 through 47 and unknown future versions are rejected.
- No cross-version migration is defined.
- Explicit `Some` values round-trip in Ready, active-M1 and mid-WAIT snapshots. `None` unknowns round-trip in the synthetic-zeroed Ready snapshot and remain unknown through SMS composition.
- SMS composition receives and preserves the same DTO; it does not infer or update WZ/Q.

## Evidence classification

- **FACT:** before this change, V2 `Z80ArchitecturalState` stored documented register/interrupt state but had no WZ, Q or previous-Q fields. The DTO and snapshot now preserve optional values.
- **OBSERVATION:** Gearsystem, ares and Genesis Plus GX maintain WZ/MEMPTR and Q-like state in their Z80 implementations. The repository's V1 core also contains WZ, Q and previous-Q. These are comparative implementation observations, not proof of the exact physical behavior of the SMS CPU.
- **OBSERVATION:** V1 begins an instruction by copying Q to previous-Q and clearing Q; its flag setter stores the resulting F byte in Q. V2 applies this at normal instruction admission and to supported flag writers across BASE/CB/ED; SCF/CCF consume Q-previous when known. CB RES/SET do not write F and do not update Q.
- **OBSERVATION:** the existing Z80 audit records WZ/MEMPTR, Q/previous-Q, IFF, IM, HALT and EI-delay as distinct state concerns; DTO presence does not imply interrupt/HALT service implementation.
- **UNKNOWN:** physical reset values for WZ/Q and unspecified registers, residual per-opcode behavior outside the admitted software profile, and NMOS/CMOS/clone differences remain unresolved.

## Explicit non-goals

This change does not:

- copy V1 instruction handlers or execution architecture;
- generalize the RRD/RLD WZ/Q observations to other instruction families;
- change opcode coverage, flags, T-states, bus transactions, WAIT or CHRONOS scheduling;
- implement HALT, EI/DI, INT/NMI acceptance or acknowledge;
- claim gameplay, ROM, BIOS or hardware compatibility.

## Required follow-up evidence

Before implementing any additional WZ/Q transition, add a per-instruction-family evidence matrix with source provenance and discriminating tests. RRD/RLD are covered by Z80_ARCH_002_RRD_RLD_WZ_EVIDENCE.md; other transitions remain UNKNOWN unless admitted by the bounded E7 addenda below. Comparative agreement alone is not a FACT. Do not promote E7/E8 gates based on state storage.


## E7 implementation addenda — 2026-12-26

The original optional-state contract remains in force: `None` means UNKNOWN, not zero or a fabricated reset value. The following later lots add only the named, bounded software-compatibility transitions:

- **E7.1 / Q latch — MERGED PR #2140** (`9d081c7ec4268bb74a03cbec25705586967d6293`): initial ED-family implementation. Its M1-preservation statement was superseded by E7.6: normal instruction admission shifts Q to Q-previous and clears Q; INTACK bypasses that admission and preserves the latches. DD/FD applies the recorded V1 OBSERVATION.
- **E7.2 / control flow and interrupt service — MERGED PR #2141** (`4b171d1ea25f5767633b87a1fc2c36ff7beed3af`): WZ transitions for the named JP/CALL/JR/DJNZ/RET/RETN/RETI/RST/NMI/IM2 cases follow bounded F-023/V1 OBSERVATIONS. Untaken JR/DJNZ/RET cc and IM1 preserve WZ.
- **E7.3 / indirect and absolute transfers — MERGED PR #2142** (`ec3a59221a3e41db2182116a2b885a0e42cea5e1`): the named BC/DE and absolute byte/word transfers update WZ according to F-023, including the distinct A-high/low-byte increment formula for byte stores.
- **E7.4 / 16-bit arithmetic — MERGED PR #2143** (`7735a27fb5df9328e92e4a1331ab3f2e79bc4934`): ADD HL/IX/IY and ED ADC/SBC HL set WZ to the pre-operation destination pair + 1, committing with the final result/flags T-state.
- **E7.5 / I/O — MERGED PR #2144** (`e573f3acaed62819c13b03584c4515260df41d23`; post-merge CI `52023953241` SUCCESS): IN A,(n) uses original full port + 1; OUT (n),A increments only the low port byte; ED IN r,(C) and OUT (C),r use original BC + 1. ED 70/71 existing paths are preserved. The source classification is OBSERVATION from V1/F-023, not a ZiLOG specification or universal silicon fact.
- **E7.6 / Q and flags — MERGED PR #2145** (`a25ac9e99ba2dbd016648072c7f5c75dac4b4921`; CI pré-merge `52026064836` and pós-merge `52026439316` SUCCESS): normal instruction admission captures/clears Q; supported F writers update Q; RES/SET are not F writers; SCF/CCF use known Q-previous for F3/F5 and preserve UNKNOWN when Q-previous is absent.

E7 transitions commit only at their existing instruction/device completion boundaries. CPU RESET is specified separately in `Z80_RESET_V2_CONTRACT_20261226.md`; its snapshot change advances the CPU schema to v48. No physical reset value or clone behavior is inferred.


- **E7.6 / Q sequencing and BASE/CB flag writers — IMPLEMENTED CANDIDATE, validation pending:** normal instruction admission shifts incoming Q into Q-previous and clears Q; the INTACK early-return path preserves both latches. DD/FD prefix admission overrides Q-previous and Q to zero. Supported flag-writing paths update Q to the resulting F; instructions without a flag write leave Q zero, including CB RES/SET. SCF/CCF derive F3/F5 from `(A | (Q_previous ^ F)) & 0x28` only when Q-previous is known; if it is UNKNOWN, F3/F5 remain preserved. All are bounded V1 OBSERVATIONS. No new physical timing or silicon claim is made.

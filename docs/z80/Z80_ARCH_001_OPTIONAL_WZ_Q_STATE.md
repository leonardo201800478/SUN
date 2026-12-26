# Z80-ARCH-001 — Optional WZ/Q state preservation

**Status:** IMPLEMENTED IN PR #1956; RRD/RLD WZ/Q TRANSITIONS ADMITTED AS V1 OBSERVATIONS; OTHER WZ/Q TRANSITIONS UNKNOWN
**Scope:** SUN V2 Rust Z80 core and SMS composition DTO
**Snapshot:** version 28; versions 1–27 rejected; no migration.

## Contract

The V2 architectural DTO preserves three optional internal-state values:

- `wz: Option<u16>` — WZ/MEMPTR latch.
- `q: Option<u8>` — Q flag-update latch.
- `q_previous: Option<u8>` — previous-Q context used by some implementation models.

`None` means **UNKNOWN**, not zero, reset value, or absence in physical silicon. `Some(value)` is accepted only as explicit state supplied by a caller, fixture, or a specifically admitted instruction transition. RRD/RLD set WZ to HL+1; at ED-opcode admission they copy incoming Q to previous-Q and clear Q, then set Q to the resulting F byte. These are bounded V1 OBSERVATIONS. Additional instruction-family transitions are admitted only by the explicit E7 addenda below; no general WZ/Q semantics are inferred for other families.

`Z80ArchitecturalState::synthetic_zeroed()` keeps all three fields as `None`. This is deliberate: a deterministic software fixture must not fabricate undocumented physical reset values.

## Snapshot policy

- `Z80_SNAPSHOT_VERSION` is now 28.
- Versions 1 through 27 and unknown future versions are rejected.
- No cross-version migration is defined.
- Explicit `Some` values round-trip in Ready, active-M1 and mid-WAIT snapshots. `None` unknowns round-trip in the synthetic-zeroed Ready snapshot and remain unknown through SMS composition.
- SMS composition receives and preserves the same DTO; it does not infer or update WZ/Q.

## Evidence classification

- **FACT:** before this change, V2 `Z80ArchitecturalState` stored documented register/interrupt state but had no WZ, Q or previous-Q fields. The DTO and snapshot now preserve optional values.
- **OBSERVATION:** Gearsystem, ares and Genesis Plus GX maintain WZ/MEMPTR and Q-like state in their Z80 implementations. The repository's V1 core also contains WZ, Q and previous-Q. These are comparative implementation observations, not proof of the exact physical behavior of the SMS CPU.
- **OBSERVATION:** V1 begins an instruction by copying Q to previous-Q and clearing Q; its flag setter stores the resulting F byte in Q. RRD/RLD therefore leave Q=F and previous-Q equal to incoming Q. V2 implements this only for RRD/RLD at the admitted ED decode/completion boundaries.
- **OBSERVATION:** the existing Z80 audit records WZ/MEMPTR, Q/previous-Q, IFF, IM, HALT and EI-delay as distinct state concerns; DTO presence does not imply interrupt/HALT service implementation.
- **UNKNOWN:** physical reset values, per-opcode WZ update rules for the target silicon, Q/previous-Q transitions for every instruction family, and NMOS/CMOS/clone differences remain unresolved.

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

- **E7.1 / Q latch — MERGED PR #2140** (`9d081c7ec4268bb74a03cbec25705586967d6293`): ED-family admission captures Q into Q-previous and clears Q for the four modeled families; flag-producing completion updates Q. Ordinary M1 fetch and INT acknowledge preserve the latches; DD/FD prefix handling follows the recorded V1 OBSERVATION. F3/F5 in SCF/CCF with unknown incoming Q-previous remains UNKNOWN.
- **E7.2 / control flow and interrupt service — MERGED PR #2141** (`4b171d1ea25f5767633b87a1fc2c36ff7beed3af`): WZ transitions for the named JP/CALL/JR/DJNZ/RET/RETN/RETI/RST/NMI/IM2 cases follow bounded F-023/V1 OBSERVATIONS. Untaken JR/DJNZ/RET cc and IM1 preserve WZ.
- **E7.3 / indirect and absolute transfers — MERGED PR #2142** (`ec3a59221a3e41db2182116a2b885a0e42cea5e1`): the named BC/DE and absolute byte/word transfers update WZ according to F-023, including the distinct A-high/low-byte increment formula for byte stores.
- **E7.4 / 16-bit arithmetic — MERGED PR #2143** (`7735a27fb5df9328e92e4a1331ab3f2e79bc4934`): ADD HL/IX/IY and ED ADC/SBC HL set WZ to the pre-operation destination pair + 1, committing with the final result/flags T-state.
- **E7.5 / I/O — MERGED PR #2144** (`e573f3acaed62819c13b03584c4515260df41d23`; post-merge CI `52023953241` SUCCESS): IN A,(n) uses original full port + 1; OUT (n),A increments only the low port byte; ED IN r,(C) and OUT (C),r use original BC + 1. ED 70/71 existing paths are preserved. The source classification is OBSERVATION from V1/F-023, not a ZiLOG specification or universal silicon fact.

No addendum changes the snapshot policy or authorizes unsupported hardware/device operations. Each transition commits only at its existing instruction/device completion boundary. No physical reset value or clone behavior is inferred; Q behavior is limited to the explicitly named E7.1 and E7.6 instruction families.


- **E7.6 / Q sequencing and BASE/CB flag writers — IMPLEMENTED CANDIDATE, validation pending:** normal instruction admission shifts incoming Q into Q-previous and clears Q; the INTACK early-return path preserves both latches. DD/FD prefix admission overrides Q-previous and Q to zero. Supported flag-writing paths update Q to the resulting F; instructions without a flag write leave Q zero, including CB RES/SET. SCF/CCF derive F3/F5 from `(A | (Q_previous ^ F)) & 0x28` only when Q-previous is known; if it is UNKNOWN, F3/F5 remain preserved. All are bounded V1 OBSERVATIONS. No new physical timing or silicon claim is made.

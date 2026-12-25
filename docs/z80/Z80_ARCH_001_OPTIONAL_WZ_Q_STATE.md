# Z80-ARCH-001 — Optional WZ/Q state preservation

**Status:** IMPLEMENTED IN PR #1956; RRD/RLD WZ TRANSITION ADMITTED AS V1 OBSERVATION; OTHER WZ/Q TRANSITIONS UNKNOWN
**Scope:** SUN V2 Rust Z80 core and SMS composition DTO
**Snapshot:** version 27; versions 1–26 rejected; no migration.

## Contract

The V2 architectural DTO preserves three optional internal-state values:

- `wz: Option<u16>` — WZ/MEMPTR latch.
- `q: Option<u8>` — Q flag-update latch.
- `q_previous: Option<u8>` — previous-Q context used by some implementation models.

`None` means **UNKNOWN**, not zero, reset value, or absence in physical silicon. `Some(value)` is accepted only as explicit state supplied by a caller, fixture, or a specifically admitted instruction transition. RRD/RLD now set WZ to HL+1 as a bounded V1 OBSERVATION; no general WZ/Q semantics are inferred. Q and previous-Q remain unchanged by this slice.

`Z80ArchitecturalState::synthetic_zeroed()` keeps all three fields as `None`. This is deliberate: a deterministic software fixture must not fabricate undocumented physical reset values.

## Snapshot policy

- `Z80_SNAPSHOT_VERSION` is now 27.
- Versions 1 through 26 and unknown future versions are rejected.
- No cross-version migration is defined.
- Explicit `Some` values round-trip in Ready, active-M1 and mid-WAIT snapshots. `None` unknowns round-trip in the synthetic-zeroed Ready snapshot and remain unknown through SMS composition.
- SMS composition receives and preserves the same DTO; it does not infer or update WZ/Q.

## Evidence classification

- **FACT:** before this change, V2 `Z80ArchitecturalState` stored documented register/interrupt state but had no WZ, Q or previous-Q fields. The DTO and snapshot now preserve optional values.
- **OBSERVATION:** Gearsystem, ares and Genesis Plus GX maintain WZ/MEMPTR and Q-like state in their Z80 implementations. The repository's V1 core also contains WZ, Q and previous-Q. These are comparative implementation observations, not proof of the exact physical behavior of the SMS CPU.
- **OBSERVATION:** the existing Z80 audit records WZ/MEMPTR, Q/previous-Q, IFF, IM, HALT and EI-delay as distinct state concerns; it also records that DTO presence does not imply interrupt/HALT service implementation.
- **UNKNOWN:** physical reset values, per-opcode WZ update rules for the target silicon, Q/previous-Q transitions for every instruction family, and NMOS/CMOS/clone differences remain unresolved.

## Explicit non-goals

This change does not:

- copy V1 instruction handlers or execution architecture;
- generalize the RRD/RLD WZ observation to other instruction families or implement Q/previous-Q transitions;
- change opcode coverage, flags, T-states, bus transactions, WAIT or CHRONOS scheduling;
- implement HALT, EI/DI, INT/NMI acceptance or acknowledge;
- claim gameplay, ROM, BIOS or hardware compatibility.

## Required follow-up evidence

Before implementing any additional WZ/Q transition, add a per-instruction-family evidence matrix with source provenance and discriminating tests. RRD/RLD are covered by Z80_ARCH_002_RRD_RLD_WZ_EVIDENCE.md; all other transitions remain UNKNOWN. Comparative agreement alone is not a FACT. Do not promote E7/E8 gates based on state storage.

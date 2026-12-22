# Z80-EXEC-BASE — INC/DEC (HL) read-modify-write

**Status:** implementation candidate in PR #1832.

## Scope

| Opcode | Instruction | Operation |
|---|---|---|
| `34` | `INC (HL)` | `(HL) ← (HL) + 1` |
| `35` | `DEC (HL)` | `(HL) ← (HL) - 1` |

The operand address is captured from HL after M1. The read result is transformed by the existing ALU-8 `increment`/`decrement` primitives and written back through the existing memory-write transaction and receipt path. This slice adds no mapper, cartridge, or I/O write behavior.

## Evidence classification

### FACT — documented instruction contract

Source: ZiLOG, *Z80 CPU User's Manual*, UM008001-1000:
https://www.zilog.com/docs/z80/z80cpu_um.pdf

- Both instructions use 3 M-cycles and 11 T-states: `(4, 4, 3)`.
- `INC (HL)` derives S/Z from the result, sets H on low-nibble carry (`xF → (x+1)0`), sets P/V when the original byte is `7F`, resets N, and preserves C.
- `DEC (HL)` derives S/Z from the result, sets H on low-nibble borrow (`x0 → (x-1)F`), sets P/V when the original byte is `80`, sets N, and preserves C.

### OBSERVATION — SUN V2 implementation

- M1 is followed by a 4-T memory-read M-cycle and a 3-T memory-write M-cycle.
- The existing read sample remains at software boundary `MemoryReadT3`. For this instruction, the read transaction remains open through a post-sample internal T4 and closes before the write transaction begins. `Z80ChronosBridge` uses the explicit `MemoryReadPins.transaction_complete` signal rather than assuming every read completes at T3; the bus-adapter integration driver follows the same boundary.
- The CPU updates F at the end of that modeled internal T4, then emits a distinct memory-write transaction with the computed byte.
- Read and write WAIT observations use the existing typed WAIT contract. External Tw states extend the corresponding bus M-cycle; no new WAIT source or sample boundary is introduced.
- The write effect is consumed only through the existing `MemoryWriteWrDeassert` receipt boundary.
- Snapshot version 4 preserves the read sample, pending internal T4, original operand, prior flags, computed result, pending write, and transaction identity. Restore validates the HL address, arithmetic result/flags, and current flag state. Versions 1–3 are rejected; no cross-version migration is claimed.
- `MemoryReadPhase::T4` is a software microsequence representation of the extra T-state in the documented 4-T read M-cycle. Its inactive software pin values do not claim a newly measured physical edge or electrical timing.

### UNKNOWN — deliberately not inferred

- `MemoryReadT3` remains INFERENCE; this slice does not promote it to a physical sampling FACT.
- The internal T4 representation does not establish a physical sub-edge or a silicon-specific flag-update edge.
- F3/F5 are preserved verbatim by the existing ALU helper; no undocumented silicon behavior is claimed.
- IX/IY storage is already represented in `Z80ArchitecturalState` by merged Z80-ARCH-001 (PR #1825); DD/FD instruction semantics remain unimplemented. The follow-up Z80-ARCH-001 state-carrier change represents WZ/MEMPTR, Q and previous-Q as optional snapshot fields: `None` remains UNKNOWN, no instruction semantics update them, and no reset value is inferred. Per-opcode behavior still requires explicit evidence/provenance and discriminating tests. This slice does not claim undocumented silicon behavior.
- The existing `MemoryWriteWrDeassert` receipt remains a software commit boundary, not a claim about a newly measured electrical WR edge.
- No mapper, cartridge, I/O, VDP, or PSG operation is enabled by this instruction implementation.

## Validation

- Directed INC/DEC vectors cover overflow, half-carry/borrow, zero, sign, carry preservation, and preserved F3/F5.
- The core test counts exactly 11 T-states and checks M1 + read (including internal T4) + write sequencing.
- WAIT tests cover read and write extension with multiple Tw states and snapshot/restore continuation equivalence.
- Invalid snapshots with mismatched HL or computed result are rejected.
- The existing SMS machine system-RAM window and `BlockUnresolved` behavior remain the only production write path.
- Exact-HEAD CI, workspace fmt, Clippy, tests, Release, documentation hygiene, change-impact classification, and applicable R4 probes are required before merge.

No ROM/BIOS artifacts are required or permitted in the repository.

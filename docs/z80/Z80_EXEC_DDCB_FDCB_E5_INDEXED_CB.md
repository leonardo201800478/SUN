# Z80 E5 — DDCB/FDCB indexed-CB executor

**Status:** IMPLEMENTED in candidate branch `feat/z80-indexed-cb-e5-20261226`; VALIDATED=PENDING workflow; MERGED=PENDING.
**Snapshot schema:** candidate v40 (no migration; older schemas remain rejected).
**Scope:** all 256 DDCB and all 256 FDCB subopcodes (512 encodings), using one shared IX/IY execution path.

## Decode and execution contract

- The terminal DD/FD M1 prefix selects IX or IY. Repeated and alternating DD/FD prefixes retain the last index selection; each additional prefix contributes 4 T-states.
- The CB byte is fetched as the terminal DD/FD-prefixed M1. The following displacement and CB subopcode are separate memory-read transactions.
- Effective address is `IX/IY + sign_extend(d)`, wrapping modulo 16 bits.
- Two CPU-local internal T-states follow the subopcode read. The effective memory read is a four-T-state read (T1/T2/T3/T4); its T3 sample computes the operation, and T4 commits flags / allocates the write transaction.
- Group 0 (RLC/RRC/RL/RR/SLA/SRA/SLL/SRL) and groups 2/3 (RES/SET) write the transformed byte to memory. When the low subopcode field is not 6, those groups also copy the result to the corresponding ordinary B/C/D/E/H/L/A register. H/L destinations are the ordinary H/L registers, not IXH/IXL or IYH/IYL.
- Group 1 (BIT) is read-only and never copies to a register, regardless of the low subopcode field.
- Flags and register copies are committed at explicit sequencer boundaries; memory writes remain separate exactly-once bus transactions.

## Timing

| Family | T-states | M-cycles | Sequence |
|---|---:|---:|---|
| BIT b,(IX/IY+d) | 20 | 5 | M1(4), M1(4), displacement read(3), subopcode read(3), internal(2), effective read(4) |
| Rotate/shift, RES, SET | 23 | 6 | BIT sequence + memory write(3) |

The two internal T-states are represented as CPU-local obligations in V2 rather than being hidden in a bus-cycle timing shortcut. The effective read's T4 is explicit. This preserves the documented nominal totals without letting the GUI or bus adapter advance CPU time.

## WAIT, snapshot and replay

- DD/FD M1s, CB M1, displacement read, subopcode read, effective read and write all use the existing typed WAIT/suspend/resume contracts.
- Snapshot schema v40 records each bus phase through the existing M1/MemoryRead/MemoryWrite snapshots and the indexed-CB internal continuation through the existing InternalTState snapshot.
- Restore validates index-prefix identity, displacement and effective-address relationship, PC/R/flags/WZ, subopcode family, transaction-id ordering, read/write intent, and optional register-copy semantics.
- Tests exercise all 512 encodings, signed displacement wrap, repeated/alternating DD/FD, WAIT accumulation and restore at every T-state boundary.

## Evidence classification and compatibility boundaries

- **FACT:** documented nominal timing and indexed bit-manipulation instruction families from ZiLOG UM008011-0816 §7.
- **OBSERVATION:** V1 indexed-CB tests report WZ/MEMPTR equal to the effective address; retained as bounded software compatibility behavior, not a silicon claim.
- **OBSERVATION:** V1 tests derive BIT S/PV/X/Y from the operand/effective-address high byte and rotate/shift X/Y from the result.
- **UNKNOWN / V2 policy:** the current V2 CB helper preserves undefined S/PV/X/Y bits. E5 deliberately reuses that helper and does not copy the historical V1 flag observations into the V2 contract. The tests independently assert this V2 policy.
- **UNKNOWN:** physical silicon behavior for undefined flag bits and undocumented latch details remains unclaimed.

## V1 behavioral references

- `legacy/v1/source/native/z80_cpu/tests/indexed_cb_e5.rs`
- `legacy/v1/source/native/z80_cpu/tests/indexed_cb_flag_source_f028.rs`

V1 is used only for behavioral vectors and trace comparison. No V1 architecture, runtime, crate or source implementation is imported or compiled by the V2 workspace.

## Validation record

- PR CI: PENDING.
- R4 adversarial probes: PENDING.
- Post-merge CI: PENDING.
- `fmt`, Clippy and release build are workflow observations, not independent prerequisites for intermediate production-lot merge under the active Z80 batching policy. Record every skipped job as SKIPPED, never PASS.

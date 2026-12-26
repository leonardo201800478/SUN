# Z80-05 — DD/FD E4A indexed-memory load/store

**Status:** MERGED in PR #2127; merge SHA `359fae3a3bc2b27450939dba970ef3dc47b40d66`. PR HEAD `6dbf62b558d5921bb8bab1eac3eefd680106db73` passed the applicable automated tests.
**Snapshot schema:** v37.
**Scope:** E4A only; E4B, E4C and DDCB/FDCB remain outside this change.

## Encodings

For each prefix DD/FD (IX/IY), the 15 terminal opcodes are:

- LD r,(IX/IY+d): 46, 4E, 56, 5E, 66, 6E, 7E.
- LD (IX/IY+d),r: 70, 71, 72, 73, 74, 75, 77.
- LD (IX/IY+d),n: 36.

Total: 30 encodings across DD and FD. The memory-form H/L exception is preserved: 66/6E load conventional H/L, and 74/75 store conventional H/L; none substitutes IXH/IXL or IYH/IYL.

## Timing and bus sequence

**FACT — ZiLOG UM008011-0816:** each E4A family is 19 T-states and 5 M-cycles, with nominal sequence 4,4,3,5,3. Register forms use prefix M1, opcode M1, displacement read, five internal T-states, and effective-address data access. The immediate form reads displacement, reads the immediate byte, performs two internal T-states within the five-T-state operand M-cycle, then writes the effective address. WAIT adds elapsed T-states without changing the nominal sequence or transaction order.

The displacement is signed 8-bit. Effective address calculation wraps modulo 16 bits. PC advances only as each operand byte is sampled. All memory accesses remain independent, resumable V2 bus transactions; CHRONOS remains the sole time authority.

## State, snapshot and evidence

The V2 continuation reuses the existing internal-T-state continuation representation and adds explicit indexed displacement/immediate/load/store purposes to memory transaction state. Snapshot schema advanced from v36 to v37 because the legal resumable continuation state space now includes E4A transactions. E4A is integrated in `main`; E4B advances the candidate schema to v38 in its separate indexed-ALU continuation. Restore validation checks prefix, IX/IY identity, PC, transaction sequence, flags, refresh, effective address, payload and WAIT-safe boundaries.

- WZ = effective address: **OBSERVATION** from V1 compatibility behavior; not asserted as a universal physical-clone fact.
- Conventional H/L memory-form exception: documented by ZiLOG; V1 tests provide additional behavioral corroboration.
- V1 is used only as a behavioral/test reference. No V1 architecture, runtime or dependency is imported into V2.

## Discriminating tests

Test: dd_fd_indexed_memory_e4a_covers_all_30_encodings_waits_wrap_and_replay. It covers both prefixes and all 15 terminal opcodes, signed displacement boundaries, 16-bit wrap, ordinary H/L behavior, register/immediate data paths, WAIT extension, snapshot/restore at every granted T-state and partition-equivalent final state.

## Validation state

- IMPLEMENTED: source and tests committed to the prepared feature branch.
- VALIDATED: PENDING GitHub workflow.
- MERGED: PENDING.
- E4B: separate candidate batch documented in `Z80_EXEC_DD_FD_E4B_INDEXED_ALU.md`.
- E4C: PENDING, next indexed-memory batch after E4B integration.

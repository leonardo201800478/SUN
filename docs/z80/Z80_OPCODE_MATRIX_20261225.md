# Z80 opcode matrix — Z80-01

**Baseline:** `main` at `4eb409e7270e154d952a13b17c53a740d1d4cc6d` (PR #2118 documentation reconciliation merged; CPU-local snapshot schema v31). The ED 70/71 rows below describe the current production-PR candidate, not main until merged.
**Scope:** 7 opcode spaces × 256 encodings = 1,792 rows, plus explicit prefix-chain cases.
**Purpose:** executable traceability inventory for Z80-02 through Z80-09. This is not evidence of physical silicon behavior.

## Files

- `Z80_OPCODE_MATRIX_20261225.tsv`: one row per encoding in BASE, CB, ED, DD, FD, DDCB and FDCB.
- `Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv`: repeated prefixes, ignored-prefix fallbacks, indexed-CB dispatch and H/L memory-form exceptions.
- `crates/z80-core/tests/opcode_matrix_inventory.rs`: validates row counts, uniqueness, non-empty evidence and current V2 coverage counts.

## Columns

`space`, `opcode`, `mnemonic`, `semantics`, `registers_affected`, `flags_affected`, `t_states`, `m_cycles`, `bus_operations`, `encoding_class`, `evidence`, `v2_status`, `v1_reference`, `zilog_reference`, `v2_test`, `workload_probe_status`.

- `FACT`: documented by ZiLOG UM008011-0816.
- `OBSERVATION`: behavior corroborated by the isolated V1 implementation/tests; not a claim about physical silicon.
- `UNKNOWN`: the manual does not establish the behavior or the encoding is undefined/reserved. Do not promote it to FACT.
- Aliases and undocumented encodings remain explicit rows. They are not silently merged with canonical documented encodings.
- `M1+RFSH` is one M1 machine cycle with refresh pins; it is not a second memory transaction.
- Conditional and repeating timings are expressed as not-taken/taken or first-iteration/repeat values.
- DD/FD fallback timing is a V1 observation pending V2 discriminating tests. DD/FD memory-form H/L exceptions are separately listed.

## Current V2 baseline (main SHA above)

| Space | Encodings | Current V2 implementation |
|---|---:|---:|
| BASE | 256 | 252 implemented; CB/ED prefixes are partial and DD/FD prefixes remain missing |
| CB | 256 | 256 implemented, including all 24 `(HL)` read-modify-write forms |
| ED | 256 | 78 implemented in the ED 70/71 candidate; 178 undefined encodings remain |
| DD | 256 | 0 implemented |
| FD | 256 | 0 implemented |
| DDCB | 256 | 0 implemented |
| FDCB | 256 | 0 implemented |
| **Total** | **1,792** | Coverage inventory only; not instruction-set closure |

## Ordered implementation slices

1. Z80-01 — this inventory and traceability gate.
2. Z80-02 — close BASE, including E3 and HALT base/M1-refresh (PR #2098 and PR #2102 merged).
3. Z80-03 — complete CB, including (HL) read/modify/write; all 256 encodings are implemented on this baseline.
4. Z80-04 — ED special-register, aliases, RRD/RLD, ED absolute pairs, block transfer, block compare and block I/O are present. ED 70/71 are implemented as bounded V1-observed compatibility aliases in the candidate; after merge, resume DD/FD and indexed-CB work.
5. Z80-05 — DD/FD, IX/IY, repeated-prefix precedence, ignored-prefix fallbacks and H/L exceptions.
6. Z80-06 — DDCB/FDCB displacement, memory operations and optional register copies.
7. Z80-07 — HALT/INT/NMI, IFF1/IFF2, EI delay and IM0/1/2.
8. Z80-08 — CHRONOS/bus adapter integration, WAIT, I/O, interrupt acknowledge, snapshots and replay.
9. Z80-09 — E7 closure. ZEXDOC/ZEXALL remain blocked until E7 is closed.

## Evidence boundaries

- ZiLOG manual is the architectural authority for documented behavior and timings.
- V1 is a behavioral oracle only. Its code architecture is not imported, compiled into the V2 workspace, or copied.
- Existing V2 tests establish only the rows explicitly linked in `v2_test`. RRD/RLD use a four-T internal continuation between the (HL) read and write; their F3/F5, WZ and Q/previous-Q transitions are V1 OBSERVATIONS recorded in Z80_ARCH_002_RRD_RLD_WZ_EVIDENCE.md.
- ED block transfer (F-022), block compare (F-022) and block I/O (F-021) are separate implementation/evidence families. Their undocumented flags and MEMPTR behavior remain bounded V1 OBSERVATIONS; PR #2117 does not close E7.7.
- ED 70 (`IN (C)`) and ED 71 (`OUT (C),0`) are undocumented compatibility aliases in the candidate. Their 12T I/O cycles, ED70 flags, WZ=BC+1 and Q/previous-Q transitions are OBSERVATIONS from V1, not canonical ZiLOG instructions or physical-silicon claims. ED70 discards the sampled byte; ED71 writes constant zero. Both preserve the V2 I/O transaction/WAIT/snapshot contracts.
- The adapter currently fails closed for `Refresh` and `InterruptAcknowledge`; their transaction/effect contracts must be resolved in Z80-08 without inventing sample boundaries.
- No ROM/BIOS is included or committed. No commercial-ROM test is part of Z80-01.

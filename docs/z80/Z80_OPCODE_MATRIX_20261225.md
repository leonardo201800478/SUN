# Z80 opcode matrix — Z80-01

**Baseline:** `main` at `c3f0e3461c9a9c3de6724d8fa4d128571efe6432` (PR #2103 merged).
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
| BASE | 256 | 253 workload probes pass; E3 and HALT base/M1-refresh are implemented, while DD/ED/FD remain classified separately |
| CB | 256 | 217 register encodings implemented on baseline; baseline has 224 register encodings (SLL included); candidate adds 8 BIT (HL) read-only encodings (232 total), leaving 24 `(HL)` read-modify-write forms |
| ED | 256 | 21 encodings implemented; remaining documented, alias and undefined encodings classified per row |
| DD | 256 | 0 implemented |
| FD | 256 | 0 implemented |
| DDCB | 256 | 0 implemented |
| FDCB | 256 | 0 implemented |
| **Total** | **1,792** | Coverage inventory only; not instruction-set closure |

## Ordered implementation slices

1. Z80-01 — this inventory and traceability gate.
2. Z80-02 — close BASE, including E3 and HALT base/M1-refresh (PR #2098 and PR #2102 merged).
3. Z80-03 — complete CB, including (HL) read/modify/write; SLL register forms are implemented on baseline; BIT (HL) read-only forms are in the current candidate; 24 `(HL)` read-modify-write forms, including SLL (HL), remain pending.
4. Z80-04 — complete documented ED; keep aliases/undefined encodings explicitly classified.
5. Z80-05 — DD/FD, IX/IY, repeated-prefix precedence, ignored-prefix fallbacks and H/L exceptions.
6. Z80-06 — DDCB/FDCB displacement, memory operations and optional register copies.
7. Z80-07 — HALT/INT/NMI, IFF1/IFF2, EI delay and IM0/1/2.
8. Z80-08 — CHRONOS/bus adapter integration, WAIT, I/O, interrupt acknowledge, snapshots and replay.
9. Z80-09 — E7 closure. ZEXDOC/ZEXALL remain blocked until E7 is closed.

## Evidence boundaries

- ZiLOG manual is the architectural authority for documented behavior and timings.
- V1 is a behavioral oracle only. Its code architecture is not imported, compiled into the V2 workspace, or copied.
- Existing V2 tests establish only the rows explicitly linked in `v2_test`.
- The adapter currently fails closed for `Refresh` and `InterruptAcknowledge`; their transaction/effect contracts must be resolved in Z80-08 without inventing sample boundaries.
- No ROM/BIOS is included or committed. No commercial-ROM test is part of Z80-01.

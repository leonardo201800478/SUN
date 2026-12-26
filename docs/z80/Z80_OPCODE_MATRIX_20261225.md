# Z80 opcode matrix — Z80-01

**Baseline:** `main` at `3baf43ebe5bf9865f35c7b49e53f61f5f7a6eba4` (E5 DDCB/FDCB #2130, E4D #2131, E4E #2132 and F-028 #2133 merged; CPU-local snapshot schema v41).
**Scope:** 7 opcode spaces × 256 encodings = 1,792 rows, plus explicit prefix-chain cases.
**Purpose:** executable traceability inventory for Z80-02 through Z80-09. This is not evidence of physical silicon behavior.

## Files

- `Z80_OPCODE_MATRIX_20261225.tsv`: one row per encoding in BASE, CB, ED, DD, FD, DDCB and FDCB.
- `Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv`: repeated prefixes, ignored-prefix fallbacks, indexed-CB dispatch and H/L memory-form exceptions.
- `crates/z80-core/tests/opcode_matrix_inventory.rs`: validates row counts, uniqueness, evidence labels, implementation counts and selected prefix-sequence states.

## DD/FD coverage checkpoint

- Main baseline `3baf43ebe5bf9865f35c7b49e53f61f5f7a6eba4`: E3A2, E4A, E4B, E4C, E4D, E4E and F-028 are merged; DD/FD each contain 252 implemented encodings = 167 BASE fallbacks + 85 IX/IY operations, 3 partial-prefix encodings and 1 row still classified as missing. E5 is merged: DDCB and FDCB each contain 256 implemented subopcodes.
- E4A contributes 15 indexed-memory load/store encodings to each space: `0x36`, `0x46`, `0x4E`, `0x56`, `0x5E`, `0x66`, `0x6E`, `0x70`, `0x71`, `0x72`, `0x73`, `0x74`, `0x75`, `0x77`, `0x7E`.
- E4B contributes 8 indexed ALU encodings to each space: `0x86`, `0x8E`, `0x96`, `0x9E`, `0xA6`, `0xAE`, `0xB6`, `0xBE`. Combined E4A/E4B/E4C main count is 206 implemented = 167 BASE fallbacks + 39 IX/IY operations, 3 partial-prefix encodings and 47 missing.
- Snapshot schema v39 is integrated for E4C indexed INC/DEC read-modify-write continuations.
- Discriminating tests: `dd_fd_absolute_index_pair_load_store_covers_waits_wrap_and_replay`, `dd_fd_push_pop_ix_iy_are_resumable_and_wrap_stack`, `dd_fd_ex_sp_ix_iy_swaps_word_with_waits_and_restores_every_boundary`.
- E4C contributes `0x34`/`0x35` (INC/DEC `(IX/IY+d)`) to each space: 4 encodings total. Main counts are 206 implemented = 167 BASE fallbacks + 39 IX/IY operations, 3 partial-prefix encodings and 47 missing. Nominal timing is 23T/6 M-cycles (4,4,3,5,4,3); snapshot schema v39. PR #2129 merged at `7817692142f86214b01bc5918501fa3de8033f87`; PR CI `51895274004`, R4 `51895274357` and post-merge CI `51895616526` PASS.
- E4C discriminating tests: `dd_fd_indexed_inc_dec_e4c_covers_all_4_encodings_waits_flags_and_replay` and `dd_fd_indexed_inc_dec_e4c_handles_signed_wrap_and_repeated_prefixes`.
- E5 merged by PR #2130 at `9c398417777b87b5b8d9910f8d018fbbf7dea6f6`: DDCB and FDCB each implement all 256 subopcodes through one shared executor. Snapshot schema v40. Timing: BIT 20T/5 M-cycles; rotate/shift/RES/SET 23T/6 M-cycles; repeated DD/FD prefixes add 4T each. PR CI and R4 probes passed on exact HEAD `c042a7c3d04d26c12f91e88d0df39bfe40d8f378`.

- E4D merged in PR #2131: 24 register-only LD forms per DD/FD, 48 encodings total. E4E merged in PR #2132: 16 ALU forms per DD/FD, 32 encodings total. Main now contains 246 implemented encodings per space.
- F-028 merged by PR #2133 at `3baf43ebe5bf9865f35c7b49e53f61f5f7a6eba4`: 6 forms per DD/FD (INC/DEC IXH/IXL/IYH/IYL and LD IXH/IXL/IYH/IYL,n), 12 encodings total. Main counts: 252 implemented, 3 partial-prefix and 1 row still classified as missing per space. The resumable immediate-load state advances CPU-local snapshot schema to v41. CI pré-merge #16921 and R4 #678 PASS on exact HEAD `adf014c2f4be8b855bab366d3ffbbdc8b716d5da`; CI pós-merge #16925 / run `51958990568` SUCCESS on merge SHA.
- Full index-half inventory remains 92 encodings: E4D 48 + E4E 32 + F-028 12. Memory H/L exceptions 66/6E/74/75 remain E4A.

## Columns

`space`, `opcode`, `mnemonic`, `semantics`, `registers_affected`, `flags_affected`, `t_states`, `m_cycles`, `bus_operations`, `encoding_class`, `evidence`, `v2_status`, `v1_reference`, `zilog_reference`, `v2_test`, `workload_probe_status`.

- `FACT`: documented by ZiLOG UM008011-0816.
- `OBSERVATION`: behavior corroborated by the isolated V1 implementation/tests; not a claim about physical silicon.
- `UNKNOWN`: the manual does not establish the behavior or the encoding is undefined/reserved. Do not promote it to FACT.
- Aliases and undocumented encodings remain explicit rows. They are not silently merged with canonical documented encodings.
- `M1+RFSH` is one M1 machine cycle with refresh pins; it is not a second memory transaction.
- Conditional and repeating timings are expressed as not-taken/taken or first-iteration/repeat values.
- DD/FD fallback is executable where the existing BASE decoder supports the terminal opcode. This code-path inventory does not replace dedicated discriminating tests for every prefix/opcode combination. The full audit `Z80_FULL_AUDIT_20261226.md` records stale prefix-status/probe classifications that still need reconciliation.
- E3A2, E4A, E4B, E4C, E4D, E4E and F-028 are integrated in main; E5 DDCB/FDCB is also merged by PR #2130. All 92 IXH/IXL/IYH/IYL encodings are integrated.

## Current V2 baseline (main SHA above; F-028 candidate shown in parentheses)

| Space | Encodings | Current V2 implementation |
|---|---:|---|
| BASE | 256 | 252 implemented; CB/ED prefixes are partial and two prefix states remain missing |
| CB | 256 | 256 implemented, including all 24 `(HL)` read-modify-write forms |
| ED | 256 | 78 implemented; 178 undefined/reserved encodings remain |
| DD | 256 | 252 implemented, 3 partial-prefix states, 1 row classified as missing |
| FD | 256 | 252 implemented, 3 partial-prefix states, 1 row classified as missing |
| DDCB | 256 | 256 implemented in main by E5 |
| FDCB | 256 | 256 implemented in main by E5 |
| **Total** | **1,792** | Coverage inventory only; DD/FD fallback rows reuse BASE semantics and are not 196 new semantic operations per space |

## Ordered implementation slices

1. Z80-01 — this inventory and traceability gate.
2. Z80-02 — close BASE, including E3 and HALT base/M1-refresh (PR #2098 and PR #2102 merged).
3. Z80-03 — complete CB, including (HL) read/modify/write; all 256 encodings are implemented on this baseline.
4. Z80-04 — ED special-register, aliases, RRD/RLD, ED absolute pairs, block transfer, block compare, block I/O and ED70/71 aliases are present on main. ED70/71 remain bounded V1 OBSERVATIONS, not documented ZiLOG instructions or silicon FACTs.
5. Z80-05 — DD/FD prefix FSM and IX/IY executor. Integrated: repeated/alternating prefixes, ignored-prefix fallback, DD/FD→ED dispatch, HALT/EI-delay handling, arithmetic, JP (IX/IY), LD SP,IX/IY, LD IX/IY,nn, E3A2, E4A–E4E and F-028 (#2133). E5 DDCB/FDCB is merged in #2130.
6. Z80-06 — DDCB/FDCB as one shared indexed-CB subsystem: displacement, memory operations and optional register copies.
7. Z80-07 — interrupt subsystem: HALT/INT/NMI, IFF1/IFF2, EI delay, IM0/1/2 and acknowledge.
8. Z80-08 — close CHRONOS/bus adapter integration, WAIT, snapshots, replay and deterministic partitioning across all implemented families.
9. Z80-09 — E7 closure. ZEXDOC/ZEXALL remain blocked until E7 is closed.
10. After Z80 closure and once the SMS PSG vertical slice is functional: complete YM2413/OPLL V1-to-V2 port under CHRONOS, then optimize with measured profiling.

## Evidence boundaries

- ZiLOG manual is the architectural authority for documented behavior and timings.
- V1's historical indexed-CP tests observe undocumented X/Y flag bits derived from the compared operand. This is **OBSERVATION**, not a ZiLOG FACT. V2 deliberately retains its existing ALU policy that leaves X/Y as UNKNOWN/preserved bits; E4B does not change the shared ALU contract.
- V1 indexed-CB tests observe BIT S/PV/X/Y derived from the tested value and effective-address high byte, and rotate/shift X/Y derived from the result. V2 preserves its existing CB policy for undefined S/PV/X/Y bits rather than importing those V1 observations. WZ=effective address is recorded as a bounded V1 OBSERVATION. None of these details is promoted to a physical-silicon FACT.
- V1 is a behavioral oracle only. Its code architecture is not imported, compiled into the V2 workspace, or copied. The V1 suites `indexed_absolute_transfer_e3a2a.rs`, `indexed_stack_e3a2b.rs`, `indexed_exchange_stack_e3a2c.rs`, `indexed_memory_e4a.rs`, `indexed_alu_e4b.rs`, `indexed_incdec_e4c.rs` and `indexed_cb_e5.rs` provide migration vectors and expected traces.
- Existing V2 tests establish only the rows explicitly linked in `v2_test`. RRD/RLD use a four-T internal continuation between the (HL) read and write; their F3/F5, WZ and Q/previous-Q transitions are V1 OBSERVATIONS recorded in Z80_ARCH_002_RRD_RLD_WZ_EVIDENCE.md.
- ED block transfer (F-022), block compare (F-022) and block I/O (F-021) are separate implementation/evidence families. Their undocumented flags and MEMPTR behavior remain bounded V1 OBSERVATIONS; E7.7 is not closed.
- ED 70 (`IN (C)`) and ED 71 (`OUT (C),0`) are undocumented compatibility aliases in the candidate. Their 12T I/O cycles, ED70 flags, WZ=BC+1 and Q/previous-Q transitions are OBSERVATIONS from V1, not canonical ZiLOG instructions or physical-silicon claims. ED70 discards the sampled byte; ED71 writes constant zero. Both preserve the V2 I/O transaction/WAIT/snapshot contracts.
- The adapter currently fails closed for `Refresh` and `InterruptAcknowledge`; their transaction/effect contracts must be resolved in the interrupt/CHRONOS integration slice without inventing sample boundaries.
- No ROM/BIOS is included or committed. No commercial-ROM test is part of Z80-01.


## IM0 — impacto na matriz de opcodes (PR #2139)

A PR #2139 não adiciona nem altera a semântica de um opcode entre os 1.792 encodings inventariados. Ela amplia a validação do mecanismo de entrada IM0 e da continuação do decoder já existente: o byte FD fornecido no INTACK inicia a cadeia e os bytes CB/displacement/subopcode são buscados em PC para executar FDCB. Por isso:
- contagens BASE/CB/ED/DD/FD/DDCB/FDCB permanecem inalteradas;
- a evidência específica da cadeia foi adicionada à `Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv`;
- a matriz de opcodes não deve marcar um opcode adicional como implementado por causa deste teste de caminho de interrupção.

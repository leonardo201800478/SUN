# Z80 DD/FD E4C — indexed-memory INC/DEC

**Status:** IMPLEMENTED, VALIDATED and MERGED. PR #2129; validated HEAD `477491962184bd3e6af267021188d03625eb0f73`; squash merge / main SHA `7817692142f86214b01bc5918501fa3de8033f87`. PR CI run `51895274004` PASS; R4 probes run `51895274357` PASS; post-merge CI run `51895616526` PASS.

## Scope

E4C implements the documented indexed-memory read-modify-write opcodes:

| Prefix | Opcode | Instruction | Encodings |
|---|---:|---|---:|
| DD | 34 | INC (IX+d) | 1 |
| DD | 35 | DEC (IX+d) | 1 |
| FD | 34 | INC (IY+d) | 1 |
| FD | 35 | DEC (IY+d) | 1 |

Total: 2 operations × DD/FD = **4 encodings**.

## Execution contract

- Reuses the E4A `IndexedMemoryContext`, the existing `increment()` / `decrement()` ALU functions, and the existing memory read-modify-write contract used by `INC (HL)` / `DEC (HL)`.
- No duplicate flag arithmetic is introduced. Carry is preserved; A is unchanged.
- The displacement read is followed by five resumable internal T-states. The effective-address read has its normal three bus T-states followed by one internal T-state (T4); flags commit at that T4 boundary. The result is then written through a distinct memory-write transaction; the instruction boundary is published only after the write sample/commit.
- The indexed context carries the final DD/FD selector, signed displacement, effective address, prior flags, M1 refresh state and displacement transaction identity.
- `WAIT` is supported on prefix/opcode M1 fetches, displacement read, effective read and write. The internal T-states and read T4 are CPU-local obligations, not external WAIT opportunities.
- Nominal timing with one prefix is **23 T-states / 6 M-cycles (4,4,3,5,4,3)**. Every additional DD/FD prefix adds 4 T-states.
- Signed displacement is wrapping 16-bit addition; effective addresses at `0x0000`/`0xFFFF` are covered.
- Snapshot schema advances from v38 to **v39** to represent the indexed INC/DEC read, pending T4 result, and write continuation.

## Snapshot and replay

New resumable purposes:

- `MemoryReadPurpose::IndexedIncDec`
- `MemoryReadPurpose::IndexedIncDecPendingWrite`
- `MemoryWritePurpose::IndexedIncDec`

Snapshot validation checks the indexed context, last-prefix selection, effective address, displacement/read/write transaction sequence, PC/R/WZ, previous flags, computed result and flags, and the pending read-T4/write phases. Valid snapshots are restored after every T-state in the directed tests. Invalid contexts fail closed.

## Tests

- `dd_fd_indexed_inc_dec_e4c_covers_all_4_encodings_waits_flags_and_replay`
  - DD and FD × INC and DEC.
  - Arithmetic flag vectors use the V2 shared `increment()` / `decrement()` policy; carry preservation and A preservation.
  - **OBSERVATION / policy divergence:** V1 tests derive X/Y from the result for indexed INC/DEC. V2 preserves the prior F bits 3/5 as undefined, per `alu8.rs`; tests deliberately start with X/Y clear and expect them to remain clear. This does not establish physical silicon behavior.
  - WAIT at all five external bus transactions.
  - Snapshot/restore after every T-state and continuous/partitioned final-state equivalence.
- `dd_fd_indexed_inc_dec_e4c_handles_signed_wrap_and_repeated_prefixes`
  - displacement 0, negative, positive, and 16-bit wrap boundaries.
  - DD/DD, FD/FD, DD/FD, FD/DD, DD/FD/DD and FD/DD/FD.
  - Last prefix selects IX/IY; 23T nominal and +4T per additional prefix.

## V1 → V2 traceability and evidence

- V1 behavioral reference: `legacy/v1/source/native/z80_cpu/tests/indexed_incdec_e4c.rs`.
- V1 audit: `legacy/v1/docs/historical-root/audits/z80-indexed-incdec-e4c-2026-11-03.md`.
- ZiLOG authority: UM008011-0816 §7, DD/FD indexed INC/DEC encoding and timing tables.
- **FACT:** opcode assignments, index substitution, 23T nominal timing and the 6-M-cycle timing sequence are documented by ZiLOG.
- **OBSERVATION:** V1 tests assert X/Y bits from the incremented/decremented result. V2 deliberately preserves prior F bits 3/5 as undefined through the shared `increment()` / `decrement()` functions; this is a software-contract divergence, not a new physical-silicon claim. The E4C tests enforce the V2 policy and do not import the V1 X/Y expectation.
- **UNKNOWN:** undocumented silicon/revision-specific effects not established by the manual or direct evidence remain UNKNOWN. No hardware microtiming is inferred from V1 implementation details.

## Matrix and inventory

The four DD/FD rows are added to `Z80_OPCODE_MATRIX_20261225.tsv`; eight single/repeated/alternating prefix sequences are added to `Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv`. The opcode inventory checks 23 T-states, six M-cycles, all four encodings, and both test IDs.

**Validation evidence:** PR CI run `51895274004` and post-merge CI run `51895616526` PASS on their exact SHAs. R4 adversarial probes `51895274357` PASS. The targeted Z80 package, workspace tests, A08-5, R3 source package and documentation hygiene all passed. Conditional jobs marked SKIPPED were not counted as PASS.

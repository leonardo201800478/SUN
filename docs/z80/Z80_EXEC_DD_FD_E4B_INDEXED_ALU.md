# Z80-05 — DD/FD E4B indexed-memory ALU

**Status:** IMPLEMENTED; VALIDATED=PASS on final PR HEAD `adfb492b700da4655ba785c23d7ed09d53f98d6d` (workflow #51878150507); MERGED=PASS at `fe126f0f689b3f04e34086ba94b652130013e0ef`.
**Base:** `main` at `359fae3a3bc2b27450939dba970ef3dc47b40d66` (E4A merged).
**Candidate branch:** `feat/z80-indexed-alu-e4b-20261226`.
**Snapshot schema:** v38 (E4A v37 + resumable indexed-ALU effective-read continuation).

## Encodings

For each prefix DD/FD, the eight terminal opcodes are:

| Opcode | DD form | FD form | Operation |
|---|---|---|---|
| 86 | ADD A,(IX+d) | ADD A,(IY+d) | ADD |
| 8E | ADC A,(IX+d) | ADC A,(IY+d) | ADC |
| 96 | SUB (IX+d) | SUB (IY+d) | SUB |
| 9E | SBC A,(IX+d) | SBC A,(IY+d) | SBC |
| A6 | AND (IX+d) | AND (IY+d) | AND |
| AE | XOR (IX+d) | XOR (IY+d) | XOR |
| B6 | OR (IX+d) | OR (IY+d) | OR |
| BE | CP (IX+d) | CP (IY+d) | CP |

Total: 16 encodings. The shared `alu8_indirect_hl_operation()` mapping selects the existing `Alu8Operation`; `apply_accumulator()` remains the only implementation of arithmetic/logical result and flags. ADC/SBC consume carry-in from F. CP leaves A unchanged.

## Timing and bus sequence

**FACT — ZiLOG UM008011-0816:** one DD/FD prefix has 19 T-states and 5 M-cycles, nominal sequence `4,4,3,5,3`:
1. index-prefix M1;
2. terminal-opcode M1;
3. signed displacement memory read;
4. five CPU-local internal T-states;
5. effective-address operand read.

Each additional DD/FD prefix adds one four-T M1 cycle. Repeated and alternating prefixes use the last DD/FD selector (DD/DD, FD/FD, DD/FD, FD/DD). WAIT extends elapsed T-states while preserving transaction order and nominal non-WAIT timing.

The effective address is `IX/IY + sign_extend(d)`, wrapping modulo 16 bits. PC advances when the displacement sample completes. The ALU operation is not applied until the effective-address read sample completes.

## Execution, WAIT and snapshots

E4B reuses the E4A `IndexedMemoryContext` and the existing internal T-state continuation. A dedicated `MemoryReadPurpose::IndexedAlu` carries the indexed context and captured accumulator across suspended read phases. The continuation validates the selected index register/base, prefix and opcode class, PC, R, prior F, WZ/effective address, accumulator, transaction sequence and read purpose before accepting the sample.

The effective read is a normal resumable memory transaction with WAIT sampling. No partial A/F update occurs before the sample. The ALU commits once at the read boundary; replay/restore at every granted T-state must converge to the same final snapshot and architectural result.

Snapshot schema advances from v37 to v38 because the resumable memory-read purpose now includes the captured accumulator needed to validate the in-flight ALU operation. No CHRONOS timing ownership moves into the CPU or GUI.

## Flag evidence boundary — CP X/Y

- **FACT:** CP performs subtraction flag computation without modifying A.
- **FACT:** the V2 shared ALU contract retains its existing X/Y handling; E4B must not fork or duplicate flag calculation.
- **OBSERVATION:** historical V1 indexed-CP vectors derive undocumented X/Y bits from the compared operand.
- **UNKNOWN:** the historical V1 observation is not promoted to a physical-silicon rule. E4B preserves the V2 ALU policy and does not change X/Y semantics.

## Discriminating tests

- `dd_fd_indexed_alu_e4b_covers_all_16_encodings_waits_wrap_and_replay`: all 8 opcodes under DD and FD; ADD/ADC/SUB/SBC/AND/XOR/OR/CP; signed displacement wrap at 0000→FFFF and FFFF→0000; WAIT extension; snapshot/restore at each T-state; equal final snapshots for continuous and partitioned execution.
- `dd_fd_indexed_alu_e4b_repeated_and_alternating_prefixes_select_last_index`: DD/DD, FD/FD, DD/FD and FD/DD; verifies last-prefix-wins selection and 23T for two prefixes.
- The opcode matrix marks all 16 E4B rows IMPLEMENTED with workload status PASS, based on the exact PR HEAD `1b27d80067479dfd63b8a85d287e0cdc29b16bf6`.

## Validation evidence — exact PR HEAD

- HEAD: `adfb492b700da4655ba785c23d7ed09d53f98d6d`.
- Workflow #51878150507: Windows Rust workspace regression PASS (fmt, Clippy, workspace tests); Windows SMS component regression PASS (Z80 package fmt, Clippy, 173 library tests, 3 opcode-matrix inventory tests, 8 additional tests); Linux CHRONOS A08-5 PASS; R3 exact-SHA source package PASS; documentation patch hygiene PASS.
- R4 bus adversarial probes: workflow #51878150475 PASS on the same HEAD. Post-merge workflow #51878475609 confirmed workspace/component tests, A08-5, R3 and documentation PASS.
- Windows release build was running but is deliberately not a prerequisite for this intermediate Z80 batch; it is not counted as PASS.

## Traceability and scope

- V1 behavioral reference: `legacy/v1/source/native/z80_cpu/tests/indexed_alu_e4b.rs`.
- ZiLOG reference: UM008011-0816 §7, DD/FD indexed instruction encodings and timings.
- Main DD/FD inventory before E4B: 196 implemented, 3 partial-prefix, 57 missing per space.
- E4B candidate inventory: 204 implemented, 3 partial-prefix, 49 missing per space.
- E4C (indexed INC/DEC) remains the next batch; DDCB/FDCB remains a separate later executor.

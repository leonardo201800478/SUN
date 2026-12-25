# Z80-ARCH-002 — RRD/RLD WZ, Q and flag evidence

**Status:** OWNER-AUTHORIZED SOFTWARE PORT; implemented in SUN V2 Z80-04 RRD/RLD slice.
**Scope:** ED 67 (RRD) and ED 6F (RLD) only.
**Classification:** documented instruction behavior is FACT; undocumented flag/latch behavior is OBSERVATION; physical silicon generalization remains UNKNOWN.

## 1. Architectural behavior

ZiLOG UM008011-0816 documents RRD and RLD as 18-T instructions that exchange nibbles between A and the byte at (HL):

- RRD (ED 67): A' = (A & F0) | (M & 0F); M' = ((A & 0F) << 4) | (M >> 4).
- RLD (ED 6F): A' = (A & F0) | (M >> 4); M' = (M << 4) | (A & 0F).
- Documented flags: S/Z/PV are derived from A'; H and N are reset; C is preserved.
- Nominal timing: two M1 fetches (8T), one memory read (3T), four internal T-states (4T), and one memory write (3T), total 18T. WAIT extends the corresponding bus cycle without changing the instruction's nominal timing.

The V2 implementation keeps CHRONOS as the sole time authority. It does not add clocks, a scheduler, JIT, frame skipping, or a timing shortcut.

## 2. V1 observations retained without promoting them to FACT

- **OBSERVATION — F3/F5:** the V1 sequencer derives undocumented F3/F5 from the resulting accumulator byte. V2 preserves this compatibility behavior and labels it as an observation.
- **OBSERVATION — WZ/MEMPTR:** V1 sets WZ to HL+1 for both RRD and RLD. V2 performs this transition at the end of the four internal T-states, before the memory write cycle. This is an instruction-family-specific software compatibility choice, not a physical latch-edge claim.
- **OBSERVATION — Q/previous-Q:** V1 copies incoming Q to previous-Q and clears Q at instruction admission; its flag setter then stores the resulting F byte in Q. V2 applies this bounded transition when ED 67/6F is admitted and sets Q=F at the end of the four internal T-states. The final state is Q=F and previous-Q=the incoming Q. This is V1 software behavior, not a physical latch claim.
- **UNKNOWN — physical revisions:** no claim is made about silicon-specific differences or physical /RD and /WR edges.

The V1 source is used only as a behavioral oracle. No V1 code is imported, compiled, or copied into the V2 workspace.

## 3. V2 temporal and snapshot contract

- RRD/RLD use the existing M1, memory-read, internal-T-state, memory-write, WAIT, and CommitReceipt contracts.
- The sampled memory byte is retained in a resumable CPU continuation. A and F update after the fourth internal T-state; the memory byte is written in the following memory-write cycle and the instruction boundary is reached only after its commit receipt.
- The four internal obligations are exposed as T12, T13, T14 and T15. Nominal total is 18T: 8 + 3 + 4 + 3.
- Snapshot schema v28 serializes the pending read, internal tail, and pending write states, including the incoming Q value. Restore validates opcode, address, source/result bytes, flags, WZ, Q/previous-Q, refresh register, phase and transaction-ID sequence.
- WAIT is tested on both memory read and memory write. Snapshot/restore is exercised at every local T-state; continuous and per-T-state restored CPU execution must yield identical final snapshots. CHRONOS partitioning remains a separate machine-level validation.

## 4. Discriminating tests

- ed_rrd_rld_nibble_transform_and_flags_cover_all_byte_pairs: exhaustive A × memory-byte × carry matrix for both opcodes, including documented flags and the V1 F3/F5 observation.
- ed_rrd_rld_are_eighteen_tstates_and_resume_wait_snapshot_restore: RRD/RLD vectors across address wrap, WAIT on read/write, internal phases, and snapshot/restore after every T-state.
- ed_rrd_rld_internal_and_write_snapshots_reject_mutated_results: corrupted internal-result and pending-write snapshots are rejected, including the Q transition state.

## 5. References and evidence boundaries

- ZiLOG, Z80 CPU User Manual, UM008011-0816, RRD/RLD instruction descriptions and timing/flag tables: https://www.zilog.com/docs/z80/um0080.pdf
- V2 implementation: crates/z80-core/src/lib.rs.
- V1 behavioral oracle: legacy/v1/source/native/z80_cpu/src/sequencer.rs (RRD/RLD call set_flags), legacy/v1/source/native/z80_cpu/src/cpu.rs (instruction-entry Q capture and flag setter), and the RRD/RLD MEMPTR observable test in legacy/v1/source/native/z80_cpu/tests/.
- The test matrix is software-model evidence only. No ROM, BIOS, physical console acquisition, or commercial-ROM test is included.

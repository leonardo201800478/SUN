> **Atualização de estado — 30/12/2026:** o runtime SMS V2 executável e harnesses sintéticos estão presentes; a antiga ausência de runtime não é mais o status atual. Os workloads sintéticos e métricas deste documento continuam válidos somente para os SHAs/configurações indicados e não provam gameplay nem desempenho de jogos comerciais. F1 Z80 está fechada em escopo limitado pela PR #2223; cobertura ampla/F2 permanece separada.

---

> **Estado:** artefato histórico de workload sintético (19/12/2026). Para cobertura atual e status de implementação, use `Z80_OPCODE_MATRIX_20261225.tsv`; as referências de progresso por fatia foram consolidadas em `Z80_COMPLETION_TRACKING_PLAN_20261226.md`.

# SUN V2 — SMS Z80 deterministic synthetic workload and coverage matrix

**Status:** CURRENT COVERAGE MATRIX — RRD/RLD are merged; this active candidate closes their V1-observed Q/previous-Q transition. No ROM/BIOS or production I/O authorization.
**Code baseline:** `main` after PR #2113 (merge SHA `69f19f7d512eac39feed47886d39026ab0e3b13c4`); RRD/RLD are integrated and this candidate aligns their Q/previous-Q state with the V1 oracle using snapshot schema v28.
**Purpose:** define deterministic, ROM-free regression workloads. On 2026-12-25 the owner explicitly authorized direct V1-to-V2 Z80 porting, with ZiLOG as the architectural authority and V1 as behavioral oracle; this candidate is a bounded RRD/RLD Q/previous-Q correction; the next opcode slice is LDI/LDD after this correction is validated.

## 1. Scope and non-goals

The workload is a set of synthetic in-memory instruction fixtures, executed by the existing Z80 core and, where an integration fixture already exists, by `SmsMachine` through CHRONOS. It is intended to:

- make the already implemented instruction families traceable to deterministic inputs and expected architectural outcomes;
- identify where coverage is core-only versus integrated through SMS machine/CHRONOS;
- exercise instruction continuation, WAIT, snapshot/restore, and the two CPU execution drivers without introducing new timing assumptions;
- provide a repeatable baseline against which a later, separately authorized instruction slice can be selected.

It is **not** a game workload, a BIOS boot, a ROM compatibility test, a physical hardware trace, a clock-profile measurement, or evidence of gameplay. Synthetic opcode counts must never be presented as real-game instruction frequencies.

No ROM or BIOS bytes are stored or required. Fixtures are constructed in test memory. Production SMS I/O remains fail-closed: `IoRead` and `IoWrite` stay `BlockUnresolved`; no decoder, mapper, IRQ runtime, VDP/PSG clock advancement, frame, or PCM path is enabled.

## 2. Evidence vocabulary

Each statement in this matrix uses the project vocabulary:

- **FACT** — directly stated by an authoritative instruction contract or confirmed repository state.
- **OBSERVATION** — behavior asserted by an existing test or visible in the implementation at the baseline SHA.
- **HYPOTHESIS** — a proposal to be tested; never treated as implemented behavior.
- **UNKNOWN** — evidence is insufficient; preserve it as unresolved.

A software boundary such as a sample/commit point is not automatically a physical pin edge. Nominal instruction T-states do not include externally asserted WAIT extension unless explicitly stated.

## 3. Existing implementation inventory at the current baseline

The following inventory is grounded in the current `z80-core` tests, `sms-machine` integration tests, and the current operational state. “Core” means CPU-level tests; “SMS integration” means a test explicitly drives the machine/CHRONOS path. It does not imply a complete Z80 or executable SMS runtime.

| Family / operation | Current coverage | Evidence / existing test anchor | Known boundary |
|---|---|---|---|
| LD r,r | Core | `ld_register_to_register_covers_all_49_pairs_and_snapshot_boundaries` | HALT encoding is explicitly excluded. |
| LD r,n; LD rr,nn | Core | `ld_register_immediate_samples_operand_and_restores_pending_read`; `ld_register_pair_immediate_reads_little_endian_bytes_and_restores` | Operand reads use the existing memory-read/WAIT contract. |
| LD A,(BC/DE); LD (BC/DE),A | Core | `ld_a_indirect_bc_reads_at_bc_in_seven_tstates_and_restores_pending_read`; `ld_indirect_bc_and_de_a_write_selected_pair_and_validate_snapshot` | Not a general memory-map or mapper claim. |
| LD r,(HL); LD (HL),r; LD (HL),n | Core | `ld_register_from_hl_indirect_samples_memory_and_restores`; `ld_indirect_hl_register_writes_selected_byte_and_restores`; `ld_hl_immediate_reads_operand_then_commits_distinct_memory_write` | Destination acceptance remains governed by SMS memory policy. |
| JP nn; JP cc,nn; JP (HL) | Core | `jp_nn_reads_little_endian_target_in_ten_tstates_and_restores`; `jp_cc_nn_covers_all_conditions_taken_and_not_taken_without_changing_flags`; `jp_hl_loads_pc_from_hl_in_one_m1_without_changing_flags` | Does not imply CALL/RST or interrupt vectors. |
| JR e; JR cc; DJNZ e | Core + SMS integration | Core: `jr_e_signed_displacement_uses_five_internal_tstates_and_wraps_pc`, `jr_cc_uses_z_and_c_flags_with_taken_and_not_taken_timing_and_restore`, `djnz_decrements_b_preserves_flags_and_uses_documented_m_cycle_timing`. SMS: `jr_e_runs_three_m_cycles_and_twelve_tstates_through_chronos`, `jr_cc_all_conditions_run_taken_and_not_taken_through_chronos`, `djnz_taken_and_not_taken_paths_run_through_chronos` | DJNZ commit boundary is a deterministic model convention; it is not promoted to a universal physical latch edge. |
| ALU-8 register, immediate, (HL) | Core | `register_alu_families_update_accumulator_and_documented_flags`; `immediate_alu_families_execute_with_documented_flags_and_seven_tstates`; `indirect_hl_alu_families_execute_with_documented_flags_and_seven_tstates` | F3/F5 remain preserved/UNKNOWN where documented by the current contract; no undocumented flag behavior inferred. |
| Absolute data transfers: LD (nn),HL; LD HL,(nn); LD A,(nn); LD (nn),A | Core + SMS integration | Core: `absolute_data_transfer_requests_round_trip_snapshots`. SMS: `swl_10_absolute_data_path_runs_through_chronos`; `swl_10_absolute_word_store_wait_resumes_same_write_once`. | Explicit enabled system RAM only; word accesses are low/high separate requests and writes have distinct commit receipts. CPU-local snapshots are not a composite machine snapshot. |
| INC/DEC 8-bit and 16-bit; ADD HL,rr | Core | `inc_dec_register_families_preserve_carry_and_unused_flag_bits`; `add_hl_register_pairs_take_eleven_tstates_update_flags_and_resume_snapshots`; `inc_dec_register_pairs_take_six_tstates_preserve_flags_and_resume_snapshots` | Do not infer ADC/SBC HL,rr support; the explicitly restricted prior slice remains unauthorized. |
| INC/DEC (HL) | Core | `inc_dec_hl_use_three_mcycles_and_eleven_tstates`; `inc_dec_hl_multi_tw_wait_and_snapshot_restore_preserve_read_modify_write_continuation` | Memory read-modify-write contract only; not a general write authorization. |
| PUSH/POP BC/DE/HL/AF | Core + SMS integration | Core: `push_register_pairs_store_high_then_low_and_use_eleven_tstates`, `pop_register_pairs_read_low_then_high_and_use_ten_tstates`. SMS: `push_pop_register_pairs_round_trip_through_sms_system_ram_and_chronos` | SMS integration is limited to enabled system RAM; stack wrap is covered at core level. |
| CALL nn / RET | Core + SMS integration | Core: `call_nn_pushes_return_pc_high_then_low_and_uses_seventeen_tstates`, `ret_pops_stack_low_then_high_and_uses_ten_tstates`. SMS: `call_ret_round_trip_uses_sms_system_ram_stack_through_chronos` | Partial stack effects can remain committed if a later write is unresolved; no two-byte atomicity or rollback claim. |
| M1 / unsupported opcode | Core | `unsupported_opcode_faults_explicitly_after_m1` | Unsupported instructions remain explicit faults; do not silently map them to NOP. |
| WAIT / snapshot / restore | Core + SMS integration | Core: `snapshot_restore_preserves_mid_wait_continuation`, plus family-specific WAIT tests. SMS: `missing_wait_observation_blocks_before_the_tstate_advances`, `cpu_run_loop_preserves_wait_sample_when_horizon_stops_at_m1_t2` | WAIT sample is consumed only after the corresponding T-state completes. |
| Bounded execution drivers | SMS integration | `synthetic_program_executes_multiple_instructions_through_machine_driver`; `instruction_driver_resumes_after_temporal_horizon_without_restarting`; `instruction_and_cpu_run_drivers_share_resumable_machine_state` | CPU + CHRONOS + currently authorized memory only; no VDP/PSG clocking or gameplay. |
| Optional WZ/Q architectural carriers | Core + SMS composition | PR #1956; RRD/RLD in PR #2113; Q correction in this candidate | Snapshot v28 preserves optional values. RRD/RLD set WZ=HL+1, Q=F and previous-Q=incoming-Q as V1 OBSERVATIONS; other WZ/Q transitions remain UNKNOWN. |

The candidate's versioned Z80 snapshot is **v28**. Optional `wz`, `q` and `q_previous` carriers preserve UNKNOWN values; RRD/RLD update WZ=HL+1, Q=F and previous-Q=incoming-Q as operation-specific V1 OBSERVATIONS. Other WZ/Q transitions remain unresolved. This is a CPU-local snapshot contract; it is not a composite machine snapshot or G5 closure.

## 4. Deterministic workload specification

### 4.1 Fixture construction

Each fixture MUST define all inputs explicitly:

1. Initial `Z80Registers` and `Z80ArchitecturalState`; do not rely on physical reset defaults.
2. Initial PC, SP, flags, general registers, alternate registers, IX/IY, I/R, interrupt state and every extension field used by the fixture.
3. A byte array representing the synthetic program and a separate explicit memory image for operands/stack.
4. A fixed owner and generation for the machine context.
5. A deterministic WAIT observation provider. “No WAIT” must be an explicit fixture choice, not a missing observation.
6. A finite T-state budget and explicit CHRONOS constraints.
7. Expected final architectural state, memory writes, instruction boundaries, completed T-states, stop reason, and unresolved result (if any).

Fixture initialization is test-only. It does not define a production SMS reset profile or claim physical power-on values.

### 4.2 Workload cases

| ID | Workload | Synthetic operation sequence | Required assertions | Status |
|---|---|---|---|---|
| SWL-00 | Baseline / deterministic replay | Explicit initial state; execute a bounded sequence of supported instructions twice from identical inputs. | Equal CPU architectural/execution snapshots and adapter/ledger snapshots, with matching report and relevant memory/device state. | Implemented: `swl_00_identical_inputs_produce_identical_execution_state` in `sms-machine`; runs the same bounded CALL/RET/JR + enabled-RAM fixture twice with explicit `Z80Registers`, `Z80ArchitecturalState::synthetic_zeroed()`, fixed synthetic context owner/generation, 1:1 test clock, finite CHRONOS horizon, and explicit non-asserted fixture WAIT; compares CPU snapshots, adapter/effect snapshot, report, time, selected RAM bytes, and unchanged VDP/PSG snapshots. |
| SWL-01 | Register and immediate data path | LD r,r; LD r,n; LD rr,nn; ALU register/immediate; INC/DEC register; ADD HL,rr. | Exact registers/flags/PC/R, documented nominal T-states, no unintended memory or I/O effects. | Implemented: `swl_01_register_and_immediate_data_path_runs_through_chronos` in `sms-machine`; 11 supported instructions, 72 nominal T-states, explicit F=`0x28` preserving the model's unused F3/F5 bits, final A=`0x17`, BC=`0x0402`, DE=`0x0001`, HL=`0xC101`, PC=`0x0012`, R=`11`; verifies no writes to C100/C101 and unchanged VDP/PSG snapshots. |
| SWL-02 | Indirect memory path | LD r,(HL); LD (HL),r; LD (HL),n; ALU (HL); INC/DEC (HL), using explicit addresses. | Correct address and data; each write commits once; WAIT extension and snapshot continuation; memory side effects confined to fixture memory / authorized SMS RAM. | SMS integration fixture `swl_02_indirect_memory_path_runs_through_chronos` covers `LD (HL),A`, `LD (HL),n`, `LD B,(HL)`, `ADD A,(HL)`, `INC (HL)` and `DEC (HL)` through `SmsMachine`/CHRONOS with C000 enabled RAM; checks final A/B/HL/PC/R, final RAM byte and unchanged VDP/PSG snapshots. Existing core tests retain dedicated multi-TW WAIT and snapshot/restore coverage. The aggregate fixture deliberately makes no total T-state assertion because the documented `LD r,(HL)` timing remains UNKNOWN.
| SWL-03 | Relative control flow | JR e positive/negative; JR cc taken/not-taken for each condition; DJNZ with B=0, 1, 2 and 0xFF. | Signed displacement, 16-bit PC wrap, condition/flags preservation, B wrapping/decrement, branch and fall-through paths, nominal totals. | Core and SMS integration tests exist for JR/JR cc/DJNZ. |
| SWL-04 | Absolute control flow | JP nn; JP cc taken/not-taken for each condition; JP (HL). | Little-endian target, operand fetch order, branch/fall-through PC, unchanged flags, WAIT and snapshot at both operand reads. | SMS/CHRONOS: `jp_cc_nn_all_conditions_run_taken_and_not_taken_through_chronos` covers all 8 conditions × taken/not-taken (16 cases), 10 nominal T-states each, unchanged flags, target/fall-through PC and no pending adapter transaction. `swl_04_absolute_control_flow_sequence_runs_through_chronos` additionally composes JP nn (10T), JP NZ taken (10T), JP (HL) (4T) and NOP (4T), totaling 28T; final PC=0011, HL=0010, R=84, F unchanged, adapter terminal-through=8, VDP/PSG snapshots unchanged. PR #1892 adds `swl_04_jp_cc_waits_at_both_operand_reads_through_chronos`, which asserts and releases WAIT against each distinct immediate-operand transaction and verifies the taken target, preserved flags, R, 12 completed synthetic T-states, and unchanged VDP/PSG snapshots. Core `jp_cc_nn_waits_and_snapshot_restore_preserve_both_operand_reads` covers WAIT/snapshot restoration at both operand reads; equivalent SMS/CHRONOS integrated WAIT+snapshot-restore coverage remains absent. |
| SWL-05 | Stack and subroutine | PUSH/POP pairs; CALL nn followed by RET; valid stack entirely within enabled system RAM for SMS integration. | High-byte/low-byte order, SP update/wrap, return address, PC, partial-commit behavior on an unresolved second write, no false atomicity claim. | Core and SMS integration tests exist for current PUSH/POP and CALL/RET subset. |
| SWL-06 | WAIT and resumability | Repeat selected SWL-02..05 cases with WAIT at opcode fetch, operand read, stack read/write, and multi-TW paths where supported. | Same transaction identity; no duplicated architectural commit; exact retained sample; resumed result equals uninterrupted execution. | `swl_06_stack_wait_resumes_without_repeating_transaction_or_sp_commit` adds SMS/CHRONOS coverage for WAIT on PUSH BC's high-byte stack write and POP DE's high-byte stack read. It checks stable transaction identity, SP=CFFF across assertion/release, final CPU/RAM and terminal transaction state equal to uninterrupted execution, and one additional synthetic T-state per WAIT. WAIT assertion and release are asserted separately from the terminal transaction snapshot; the snapshot comparison uses only its public accessors. Core multi-TW and snapshot cases remain covered by their family tests; full cross-family Cartesian matrix remains proposed. CI for PR #1896 passed all applicable checks on HEAD `2a702e73e68b642d6c5d9adef04dc19865cb8011`; skipped jobs are not counted as passes. |
| SWL-07 | Snapshot equivalence | Snapshot/restore at every exposed phase of selected instruction cases, including active M1, operand cycle, WAIT, internal T-state and instruction boundary. | Restored continuation and final state equal uninterrupted execution; malformed or incompatible snapshots rejected before mutation. | Family-specific coverage exists; exhaustive aggregate phase enumeration remains proposed. |
| SWL-08 | Driver equivalence | Execute the same synthetic program with `step_instruction` and `run_cpu_until`, including budget and temporal-horizon stops. | Same final state, instruction count, completed T-states and ordered effects when both runs reach the same boundary; pause/resume must not restart an instruction or consume WAIT early. | Implemented by `swl_08_execution_drivers_and_bounded_partitions_are_equivalent` in `sms-machine`: compares the instruction driver, one-shot CPU driver (31 completed synthetic T-states) and CPU driver split at virtual horizons 1 and 17 before completing at 31, retaining the M1 T2 WAIT sample across the first stop. Asserts equal CPU/adapter snapshots, time, authorized RAM byte, VDP/PSG snapshots, active-instruction state and pending WAIT sample. Synthetic 1:1 clock only; no hardware timing claim. |
| SWL-09 | Fail-closed boundary | Synthetic program reaches an unsupported opcode or an unresolved memory/I/O target. | Explicit unsupported/error or `BlockUnresolved`; no time, grant, or side effect beyond the documented stopping boundary; no fallback decode. | Existing unsupported-opcode and unresolved-memory tests cover selected cases; no I/O is authorized. |
| SWL-10 | Absolute memory data path | `LD (nn),HL` (0x22), `LD HL,(nn)` (0x2A), `LD A,(nn)` (0x3A), and `LD (nn),A` (0x32), with all absolute targets inside enabled SMS system RAM. | Little-endian address/data order; low/high byte sequencing; final HL/A and PC/R; distinct write commits; WAIT retains the same write transaction and does not commit before release; CPU snapshot/restore preserves each pending absolute request. | Implemented: `swl_10_absolute_data_path_runs_through_chronos` executes the four absolute forms plus `LD HL,nn` through `SmsMachine`/CHRONOS, totals 68 synthetic T-states, verifies C000–C002, CPU state, adapter terminal state, and unchanged VDP/PSG snapshots. `swl_10_absolute_word_store_wait_resumes_same_write_once` injects one WAIT on the low-byte write of `LD (nn),HL`, verifies stable transaction identity, no pre-release write, one commit boundary, and final state equal to uninterrupted execution (17T vs 16T). Core `absolute_data_transfer_requests_round_trip_snapshots` round-trips CPU-local snapshots at each pending address/data request for all four opcodes. No composite SmsMachine snapshot/replay, physical timing, mapper, or I/O claim. |
| SWL-11 | ED nibble rotate | RRD (ED 67) and RLD (ED 6F), with explicit A, F, HL, memory byte, WZ, Q and WAIT inputs. | Nibble transfer, documented S/Z/PV/H/N/C behavior, V1-observed F3/F5, WZ=HL+1, Q=F and previous-Q=incoming-Q, nominal 18T, WAIT on read/write, snapshot/restore at every phase, and equality between continuous and per-T-state restored CPU execution. | Implemented in PR #2113; this candidate adds V1 Q/previous-Q parity and schema v28. The existing exhaustive transform, 18T/WAIT, per-T-state restore and malformed-snapshot tests now assert Q behavior. Core-only; no SMS I/O or gameplay claim. |

### 4.3 Deterministic program shape

The aggregate fixture should be assembled from the currently supported instruction bytes, not from a new decoder or a handwritten approximation of instruction semantics. A recommended logical layout is:

- **Entry/setup:** explicit loads establish registers, flags, stack pointer and scratch values.
- **Data path:** register ALU and memory-indirect cases operate on fixed scratch addresses.
- **Control path:** separate branch fixtures cover taken and not-taken outcomes; do not make one path depend on an unverified flag side effect from a previous case.
- **Subroutine path:** CALL targets a fixed in-memory routine that returns with RET; stack bytes are checked before and after.
- **Resume path:** rerun selected cases with a bounded T-state budget/horizon that stops mid-instruction, then resume the same machine instance.
- **Negative path:** separate fixture ends at an intentionally unsupported opcode or unresolved target. Do not combine a negative terminal case with a fixture expected to complete.

The exact byte sequence and expected state vector must be checked into the test source only when the aggregate harness is implemented in a separately authorized code PR. This document does not claim that such an aggregate program already exists.

## 5. Required trace record

A future harness should emit a deterministic, machine-readable trace with at least:

- fixture ID and fixture schema version;
- baseline source SHA and test binary/build profile;
- initial-state digest and synthetic program digest;
- instruction address, opcode bytes, decoded operation family;
- per-instruction nominal T-state count and actual completed T-state count;
- M-cycle/phase identifiers already exposed by the model (without inventing pin-level edges);
- memory transaction identity, address, direction, sample/commit outcome;
- WAIT source, observation identity, asserted/released state, and Tw count;
- snapshot phase/version and restore result;
- instruction-boundary state digest;
- final registers, architectural extension, relevant memory bytes and terminal/stop reason.

Canonical trace encoding, hash publication, or a new ledger are not part of this documentary task. Do not claim BUS-A08 A08-6 or G5 support from this trace proposal.

## 6. Selection rule for the next Z80 production slice

This workload is a **regression and coverage instrument**, not a representative game profile. It cannot rank opcode frequency in actual SMS software. The owner has explicitly authorized direct V1-to-V2 porting; the authorization does not promote V1 observations to physical FACTs or authorize multiple production PRs at once.

A later candidate must pass all of the following:

1. **Owner authorization:** the active RRD/RLD slice is explicitly authorized by the owner on 2026-12-25. Synthetic tests are regression evidence, not claims of real-game opcode frequency.
2. **Contract completeness:** primary instruction semantics, flags, M-cycles/T-states, operand order, memory/bus actions, WAIT applicability, snapshot continuation, and unsupported variants are specified.
3. **Boundary discipline:** every modeled commit boundary is classified FACT/OBSERVATION/INFERENCE/UNKNOWN; no undocumented physical latch edge or microtiming is invented.
4. **Integration feasibility:** the operation fits the currently authorized SMS memory path and CHRONOS execution contract without requiring production I/O, mapper, IRQ, or device-clock assumptions.
5. **Isolation:** the proposed change is one instruction family or one explicitly bounded operation, with dedicated unit and SMS integration tests, including taken/not-taken or success/failure paths where applicable.
6. **Governance:** one active production PR; review and every applicable check PASS on the exact PR HEAD; merge only after that; then post-merge CI SUCCESS on the exact merge SHA before opening another PR.

If any criterion is missing, the decision is **NOT SELECTED / BLOCKED**, not a reason to guess.

### Current decision

**RRD/RLD are integrated; the current bounded correction aligns their Q/previous-Q state with V1.** After this correction, the next ED slice is LDI/LDD block transfer, followed by repeating transfer and the compare/I/O families in separate PRs. ADC/SBC HL,ss remains explicitly unauthorized for resumption. E8/ZEXDOC/ZEXALL remain blocked until E7 closure.

## 7. Evidence classification and unresolved items

| Statement | Classification | Reason / treatment |
|---|---|---|
| ZiLOG documents the instruction semantics and nominal cycle totals for the implemented slices. | FACT | Use the specific manual edition and instruction section cited by each slice document. |
| Existing named tests exercise the operations listed in §3. | OBSERVATION | Test names and source at baseline SHA; not a claim that all instruction families are implemented. |
| The SMS integration tests demonstrate the listed CPU operations through the current machine/CHRONOS path. | OBSERVATION | Limited to the named fixtures and enabled memory path. |
| A synthetic aggregate workload will identify real-game instruction frequency. | HYPOTHESIS — REJECTED | Synthetic frequencies are fixture design choices, not software demand evidence. |
| A particular physical Z80 revision shares every observed model commit boundary. | UNKNOWN | No universal physical-edge claim. |
| Exact physical clock ratio/phase, silicon-specific behavior, reset state and device timing are established by this workload. | UNKNOWN | This workload has no physical hardware acquisition or clock-profile evidence. |
| Production I/O, mapper writes, VDP/PSG clocks, interrupts, frame/PCM and gameplay are enabled. | FALSE / OUT OF SCOPE | They remain blocked, deferred, or unimplemented at this baseline. |

## 8. References

### Repository sources at baseline

- `SUN-V2/WORK_STATE.md` — current coverage, G0–G7 state, hardware evidence boundary, and serial production constraints.
- `SUN-V2/ROADMAP.md` — current Z80 coverage and prohibition on selecting another family without workload/contract.
- `SUN-V2/crates/z80-core/src/lib.rs` — CPU implementation and unit tests.
- `SUN-V2/crates/sms-machine/src/lib.rs` — SMS integration tests and bounded CPU drivers.
- `SUN-V2/docs/z80/Z80_COMPLETION_TRACKING_PLAN_20261226.md`
- `SUN-V2/docs/z80/Z80_OPCODE_MATRIX_20261225.tsv`
- `SUN-V2/docs/z80/Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv`
- `SUN-V2/docs/z80/Z80_OPCODE_MATRIX_20261225.md`

### Primary instruction reference

- ZiLOG, *Z80 CPU User Manual*, UM008001-1000: https://www.zilog.com/docs/z80/z80cpu_um.pdf
- ZiLOG, *Z80 CPU User Manual*, UM008011-0816: https://www.zilog.com/docs/z80/um0080.pdf

Use the edition and page/section cited in the specific implementation slice. A manual citation establishes the documented contract, not a physical measurement of the user's SMS unit.

---

**Closeout:** documentary workload and coverage baseline only. No source code, Cargo manifest, ROM, BIOS, hardware identity, timing profile, registry, authorization, or gate was changed or promoted.

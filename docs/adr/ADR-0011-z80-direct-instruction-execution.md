## Checkpoint operacional — 29/12/2026 (F1 Z80 direct execution — FECHADA)

- Main após squash merge da PR #2223: `fba4e0168314bc166c3906cbb8aa64c28692a502`.
- PR #2223 validada no HEAD exato `e4abd6fe3f2dc0069b8bf693178b798b36042941`; workflow #52603240359 = SUCCESS. Change-impact, Windows SMS targeted, Windows workspace (fmt/Clippy/testes), Windows Release e Linux A08-5 = PASS. R3, R4, ROM, PowerShell e documentação condicionais SKIPPED permanecem SKIPPED, nunca PASS.
- F1 fecha o primeiro subconjunto real: lote CPU-local de T-states internos sob preview/commit e safe horizon (PR #2199); dispatch BASE de registradores/branches relativos (PR #2219); I/O SMS real com execução particionada e snapshot/receipt (PR #2220); INC B + LD (HL),A + LD A,(HL) através de SmsMachine/CHRONOS/Bus, com RAM real, receipts, round-trip de snapshots durante MemoryRead/MemoryWrite e equivalência contínua/particionada (PR #2223).
- **F1 = COMPLETE no escopo bounded first real instruction slice do ADR-0011.** Isso não significa cobertura completa das sete spaces (F2), fechamento de E7, gameplay, frame apresentado, áudio físico ou ganho de desempenho.
- CHRONOS continua autoridade temporal única; CPU não acessa diretamente memória/dispositivos; WAIT, SAMPLE/COMMIT, owner/generation/transaction identity, receipts, snapshots e replay preservam os contratos existentes.
- Próxima etapa: continuar F2 e a integração funcional SMS, mantendo profiling do runtime real. E8/ZEXDOC/ZEXALL continuam bloqueados até E7 e os pré-requisitos locais; PR #2050 continua HOLD.

---

## Checkpoint operacional — 29/12/2026 (PR #2218 integrada; BASE direct executor em implementação)

- `main` confirmado após PR #2218: `dbc73d9d94cbdc762a8aa2037ff090617740d133`; PR #2218 MERGED por squash a partir do HEAD validado `4df59886caa77227675d6760962f47c11c7a482a`.
- CI da PR #2218: SUCCESS no HEAD exato. Rustfmt, Clippy workspace/Z80, testes workspace/Z80, SMS targeted, Release, A08-5, R3 exact-source, R4 adversarial, change-impact e higiene documental = PASS. A primeira execução teve Rustfmt e unused-import FAIL; ambas corrigidas no mesmo branch e revalidadas. Jobs condicionais SKIPPED não são PASS.
- CI pós-merge #2218: workflow #52517671740 foi iniciado no SHA `dbc73d9d94cbdc762a8aa2037ff090617740d133`; conclusão ainda PENDING nesta atualização.
- PR #2218 transferiu ED `IN r,(C)`/`OUT (C),r` e aliases 0x70/0x71 para `execute/ed.rs`, preparando estados tipados reais `IoRead`/`IoWrite`; WAIT, SAMPLE/COMMIT, receipts, snapshots e bus adapter permanecem no caminho existente.
- Próxima unidade em `feat/z80-base-register-direct-dispatch-01`: introduzir `execute::base::dispatch_m1_t4` com propriedade de despacho para JR/JR cc, LD r,r', INC/DEC r e ALU A,r. O módulo executa efeitos CPU-local e prepara o displacement read tipado para branches; operações com memória continuam no sequenciador/bus existente.
- Testes novos cobrem LD B,C, INC B, ADD A,C, preparação de JR NZ, rejeição de operandos memory e rejeição atômica de contexto M1 inválido. O fluxo normal chama o executor BASE; os blocos inline correspondentes foram removidos.
- F1 permanece IN PROGRESS: a fatia agora inclui BASE, CB, ED aritmético/NEG e ED register I/O. Ainda falta consolidar cursor/horizonte, demonstrar composição causal real com CHRONOS/Bus e fechar os critérios de aceite da Fase 1. Sem alegação de gameplay ou ganho de desempenho.
- E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

## Checkpoint operacional — 29/12/2026 (PR #2217 integrada; ED register I/O em implementação)

- `main` confirmado após PR #2217: `2525e3554a8669d9142e6827d0051c1788ea771c`; PR #2217 MERGED por squash a partir do HEAD validado `f78b01b82c9714192ae0e422e641bafe8b8a24e0`.
- CI da PR #2217: SUCCESS no HEAD exato. Rustfmt, Clippy workspace, testes workspace, Z80 direcionado, SMS, Release, A08-5, R3 exact-source, change-impact e documentação = PASS; R4 bus adversarial probes = SUCCESS. Jobs condicionais SKIPPED não são PASS. CI pós-merge ainda não foi publicado na última consulta.
- PR #2217 transferiu os oito aliases ED NEG para `execute/ed.rs`; a ALU existente calcula A/F e o executor publica o estado na fronteira já existente após M1. Sem T-state, transação ou clock adicional.
- Próxima unidade em `feat/z80-ed-io-register-direct-dispatch-01`: transferir ED `IN r,(C)` e `OUT (C),r`, incluindo aliases `IN (C)`/`OUT (C),0`, para o dispatcher ED especializado.
- O novo dispatcher valida o subopcode amostrado, contexto M1, PC e transaction IDs; captura o endereço BC e o dado de saída; prepara os estados tipados reais `IoRead`/`IoWrite`. A execução física/temporal da operação permanece nos ciclos I/O existentes, com WAIT, SAMPLE/COMMIT, receipt, snapshot e replay inalterados.
- Testes novos verificam as sete codificações de IN, sete de OUT, aliases 0x70/0x71, contexto Q/WZ/flags, endereço/dados e rejeição atômica de opcode/contexto inválidos. Testes integrados preexistentes cobrem doze T-states, WAIT automático/externo, SAMPLE/COMMIT, snapshots e retomada.
- HEAD candidato desta branch: validação pendente; F1 permanece IN PROGRESS. A fatia direta já inclui BASE, CB, ED aritmético/NEG e agora a preparação tipada de I/O; ainda falta fechar a cobertura mínima de cursor/horizonte e provar a composição com o caminho real CHRONOS/Bus no aceite F1.
- Sem alegação de gameplay ou ganho de desempenho. E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

## Checkpoint operacional — 29/12/2026 (PR #2216 integrada; ED NEG em implementação)

- `main` confirmado: `9b3e152216456a7c0066a700d765703252ca00f3`; PR #2216 MERGED por squash a partir do HEAD validado `5c31a771e3daeb0517eaf3892a769211cdcea806`.
- CI pós-merge #52513069993: SUCCESS no SHA `9b3e152216456a7c0066a700d765703252ca00f3`. Windows workspace regression, Windows Release build, Rust quality/unit regression, SMS targeted regression, A08-5, R3 exact-source, documentation hygiene e change-impact = PASS. Jobs condicionais SKIPPED permanecem distintos de PASS.
- PR #2216 transferiu ED `ADC HL,rr`/`SBC HL,rr` para `execute/ed.rs`: dispatcher validado após M1 SAMPLE, cursor `InternalTState` retomável, commit HL/flags/WZ no T11; sete T-states e transações existentes preservados.
- Próxima unidade em `feat/z80-ed-neg-direct-dispatch-01`: transferir os oito aliases ED NEG (`44,4C,54,5C,64,6C,74,7C`) do bloco inline de `complete_m1_t4` para o executor ED. A operação permanece CPU-local, sem introduzir novo T-state nem alterar os dois M1s já existentes.
- O executor ED valida prefixo/fase/opcode/PC/identidade transacional, aplica a operação ALU e publica A/flags/PC/R na fronteira já existente. Testes novos cobrem todos os oito aliases × 256 valores de A, flags independentes, IFF preservados, fronteira, opcode fora da família e rejeição atômica de contexto inválido. Testes integrados existentes cobrem WAIT M1, R, snapshots e execução particionada.
- HEAD candidato desta branch: `489f6dda0862f8e197cf237bdfc5cea01bde19ea`; CI ainda PENDING. F1 permanece IN PROGRESS: cursor geral e integração de famílias/fluxo normal ainda não concluídos.
- Sem alegação de gameplay ou ganho de desempenho. E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

# ADR-0011 — Z80 Direct Instruction Execution and Temporal Boundary Contract

- **Status:** ACCEPTED FOR IMPLEMENTATION
- **Date:** 2026-12-28
- **Scope:** `crates/z80-core`, `crates/z80-bus-adapter`, `crates/z80-chronos-bridge`, SMS runtime integration
- **Supersedes:** no existing ADR; this decision refines the execution strategy without changing R5/CHRONOS authority.
- **Related:** SUN-Z80-DIRECT-01, R5 Model F, `sun-chronos-time`, `sun-chronos-coordinator`, `sun-bus-core`, `sun-device-contracts`.

## 1. Context and verified baseline

The production Z80 core is currently a resumable T-state sequencer. The following APIs and contracts were inspected on main `b2302debdb121a9b7368a514b983ef5e7bf79cbd`:

- `Z80::begin_instruction()` reserves transaction identities and initializes the current execution continuation.
- `Z80::next_action()` exposes a typed action for the current CPU obligation.
- `Z80::complete_m1_tstate()`, `complete_memory_read_tstate()`, `complete_memory_write_tstate()`, `complete_io_read_tstate()`, `complete_io_write_tstate()`, `complete_internal_tstate()` and `complete_interrupt_acknowledge_tstate()` consume one granted local T-state.
- `Z80::acknowledge_instruction_boundary()` acknowledges a completed instruction boundary.
- `Z80::snapshot()` / `Z80::restore()` preserve the CPU continuation.
- `Z80ChronosBridge::grant_next_tstate_with_constraints()` selects a constrained common-time endpoint and currently grants one T-state at a time; `complete_grant()` completes that grant exactly once.
- `Z80BusAdapter` owns one in-flight transaction, its owner/generation identity, WAIT observations, SAMPLE/COMMIT markers and terminal receipt.
- `ClockDomain` provides exact rational edge conversion and checked preview/commit operations. CHRONOS coordinator constraints carry the safe horizon, autonomous deadline, external boundary and causal limit without inventing precedence for ties.

The current core already has typed continuations and static opcode/family matching, but its public integration path is T-state-granular. The benchmark-only batch prototype from PR #2197 is not a production executor: it uses a synthetic ROM, deterministic port fixtures and omits production bus, WAIT, IRQ/NMI, devices, snapshots, renderer and PCM.

## 2. Decision

### 2.1 One production Z80 core

1. The migration remains inside the existing `crates/z80-core` crate. No second production Z80 crate is permitted.
2. The public `Z80` ownership boundary remains the architectural CPU. New instruction-execution machinery is introduced incrementally inside this crate and is integrated through the existing typed bus/CHRONOS boundaries.
3. The target hot path uses static `match opcode` dispatch and specialized instruction-family code. It must not use function-pointer dispatch tables, trait objects, heap-allocated micro-op lists, per-instruction `Vec`, or dynamic dispatch.
4. The instruction cursor is a compact, fixed-size, snapshot-safe value. It records the active instruction, prefix/decode state, execution phase, consumed/remaining CPU-local timing, current bus operation identity, pending sample/commit state, WAIT state and any already-applied effects needed for exactly-once continuation.
5. Do not create empty modules or duplicate the current implementation in a second production crate. During migration, differential reference logic may exist only in tests/fixtures; the runtime selects one production executor.

### 2.2 Instruction boundary and dispatch

An instruction boundary is the point at which the previous instruction's completion has been acknowledged and the CPU is eligible to begin the next opcode fetch, interrupt-acknowledge sequence or HALT refresh sequence.

- Opcode fetch remains a typed M1 bus transaction. The opcode is not available to the dispatcher before its authorized SAMPLE.
- Dispatch occurs only after the opcode/prefix bytes required by the existing decode contract have been sampled. No early decode from an unsampled bus value is allowed.
- Prefix sequences, repeated prefixes, aliases, index substitution, DDCB/FDCB displacement and subopcode fetches remain explicit. The dispatcher must preserve the existing PC, R, WZ/MEMPTR, alternate-register, Q and flag behavior.
- An instruction is complete only when the core reports its instruction-boundary action and the caller acknowledges that boundary. A host frame boundary is not an instruction boundary.

### 2.3 Cursor and timing units

- CHRONOS remains the only authority for common machine time. The CPU does not own a clock, timestamp accumulator, event queue or independent scheduler.
- Preserve the existing integer/rational `MachineTime` and `ClockDomain` contracts. No floating-point timing or lossy conversion is permitted.
- Preserve the existing Z80 T-state and M-cycle sequencing, including documented automatic TW states and externally sampled WAIT as separate concepts.
- A local T-state is consumed only after the matching CHRONOS grant is completed. A bus transaction is not completed merely because the instruction cursor advances.
- The cursor may represent a partially executed instruction across any scheduler call, frame boundary, safe horizon or snapshot. It must be sufficient to resume without refetching an already sampled byte, repeating a completed effect or losing a pending receipt.

### 2.4 Safe-horizon crossing and batching

An instruction is allowed to extend beyond the current CHRONOS safe horizon; the instruction itself is not rejected or rounded to fit.

- The engine consumes only complete T-states actually granted by CHRONOS.
- When the next required T-state edge is beyond the selected limit, execution stops with the cursor and all pending causal state intact. No CPU time or device effect beyond the limit is consumed.
- The next call resumes from that exact continuation after the coordinator publishes a new valid grant.
- The engine may batch CPU-local internal T-states only when the coordinator has established a single exact interval covering the entire batch and no autonomous deadline, external boundary, causal limit, bus SAMPLE/COMMIT, WAIT sample, interrupt sampling point or other observable event lies inside it.
- The first implementation is conservative: if the absence of an intermediate observable boundary cannot be proved from the active constraints and the current instruction's documented sequence, process the T-state through the existing grant path.
- Never batch across M1, memory/I/O transaction edges, WAIT observations, interrupt acknowledge, instruction-boundary acknowledgement or device commit.
- No instruction may overrun the selected horizon. The unconsumed suffix remains in the cursor; it is not advanced as "excess" time and is not shifted to a later timestamp.

This decision authorizes optimization of CPU-local spans only. It does not establish any new physical sub-T-state phase or timing fact.

### 2.5 Bus transaction and device causality

The CPU emits typed operations; it does not directly read/write SMS memory, ports, VDP or PSG.

- Use `sun-bus-core`, `sun-device-contracts` and the concrete `Z80BusAdapter`/SMS adapters.
- Preserve owner, generation, transaction ID, descriptor identity, marker order, WAIT source, sample boundary, commit boundary, receipts and terminal retry behavior.
- SAMPLE and COMMIT remain distinct whenever the transaction contract declares them distinct.
- Read side effects occur only through the authorized sample path; writes occur only through the authorized commit path.
- A repeated action for the same in-flight transaction must reuse the same transaction identity and must not reconstruct or reapply already completed effects.
- A blocked or unauthorized operation does not advance CHRONOS and does not mutate the device.
- No synthetic benchmark port, memory mirror or fake bus is permitted in production execution.

### 2.6 WAIT, interrupts and HALT

- Automatic Z80 TW states and externally sampled WAIT are represented separately. WAIT samples are owned by the bus transaction and preserved in the cursor/snapshot.
- WAIT assertion suspends the affected bus cycle. Resume must continue the same transaction and sample sequence; it must not restart the instruction or duplicate SAMPLE/COMMIT.
- INT/NMI input levels are published at their causal boundaries. Preserve edge-latched NMI, interrupt modes, acknowledge transactions, vector sampling, EI delay, HALT refresh and the existing SMS1 profile restrictions.
- Do not infer a new interrupt sample phase or service timing. Where service remains unsupported, preserve the current explicit blocked/fault state.

### 2.7 Snapshot, restore and replay

A compatible CPU snapshot must preserve:
- architectural registers and extension state (including alternate registers, IX/IY, I/R, WZ, flags/Q, IFFs, IM and HALT);
- the instruction cursor and prefix/decode progress;
- consumed and remaining local timing;
- pending bus transaction identity and operation phase;
- WAIT samples and automatic TW progress;
- sampled values, commit receipts and already-applied effect markers;
- interrupt input/latch state and EI delay;
- owner/generation and monotonic transaction identity.

Restore must validate compatibility before mutation and reject invalid state atomically. Replaying the same inputs and grants in one interval or in equivalent partitions must produce identical architectural state, bus trace, device effects and digest.

## 3. Migration strategy

### F0 — Contract and baseline
- This ADR defines the boundary above.
- Record the exact main SHA and CI evidence; do not reuse the #2197 benchmark numbers as production baseline.
- Inventory the current public API and tests before changing the executor.

### F1 — First real instruction slice
- Implement the new direct-dispatch/cursor path inside `z80-core`.
- The first production increment may batch only consecutive `Z80Action::InternalTState` phases. Its staged CPU token must be paired with an exact `ClockDomainAdvance` preview and a CHRONOS plan with no tied endpoint obligation. The bridge must reject stale tokens before clock mutation.
- The SMS composition may advance the PSG through the same exact number of input clocks; captured digital samples must retain each individual /16 edge timestamp. If capture storage is insufficient, fall back to the existing single-T-state path without mutating CPU, clock, PSG or caller output.
- This first increment does not batch `NmiInternalTState`, M1, memory/I/O actions, WAIT observations, adapter-pending transactions, instruction-boundary acknowledgement or any interval containing an autonomous/external/causal boundary.
- Begin with a bounded subset that exercises real opcode fetch, at least one register-only operation, a memory read/write path and one authorized I/O path.
- Integrate the actual bus adapter and CHRONOS bridge; no synthetic ports.
- Add differential tests against the pre-migration observable traces, including state, T-states, bus identities, samples/receipts and snapshot continuation.
- Keep unsupported opcodes explicit and fail-closed.

### F2 — Complete supported Z80 spaces
- Cover BASE, CB, ED, DD, FD, DDCB and FDCB.
- Preserve prefix repetition, aliases, flags, WZ/MEMPTR, alternate registers and R.
- Run per-opcode and sequence differential tests. E7 must close before E8/ZEXDOC/ZEXALL are released; ROMs remain local and external.

### F3–F6 — SMS integration and product acceptance
- Integrate actual memory/mapper, VDP and PSG on the same CHRONOS timeline.
- Validate atomic frame production and actual presenter delivery, not readiness counters.
- Validate rendered PCM and physical audio output, not enqueue counters.
- Validate keyboard/gamepad, pause/NMI, lifecycle, diagnostics and sustained gameplay.
- Measure full runtime P50/P95/P99 on the Ryzen 7 5700X Release build, separating CPU, bus, CHRONOS, VDP, PSG, audio and host costs. P99 ≤ 2 ms/frame is the initial runtime target; ≤ 1 ms/frame is an optimization objective. 60 FPS is only the minimum presentation floor.

### F7 — Retire the previous path
- Switch every production consumer only after behavioral and temporal equivalence is demonstrated for the supported surface.
- Remove the previous production path and experimental flags after migration is complete.
- Retain only useful independent differential tests and fixtures. The final runtime has exactly one production Z80 executor.

## 4. Validation gates

Every implementation PR must validate the exact head SHA and report each applicable gate separately:

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --all-targets --locked`
- `cargo build --release --workspace --locked`
- `git diff --check`

Behavioral gates must include:
1. action/bus trace equivalence for the migrated instruction subset;
2. instruction state/flags/PC/R/WZ equivalence;
3. exact T-state/M-cycle and WAIT accounting;
4. sample/commit exactly-once and no mutation on blocked operations;
5. horizon cut/resume and partition invariance;
6. snapshot/restore at each supported cursor phase;
7. IRQ/NMI/EI/HALT regression where relevant;
8. fail-closed tests for unsupported operations/profile combinations.

Statuses are `PASS`, `FAIL`, `BLOCKED` or `NOT RUN`; `SKIPPED` is never `PASS`.

## 5. Explicit non-decisions and UNKNOWNs

This ADR does not decide or infer:
- new physical Z80 sub-T-state phases or undocumented microtiming;
- a universal M-cycle-to-common-clock ratio beyond the admitted software profile contract;
- physical silicon/board/ASIC identity;
- drive masks or electrical bus resolution for unresolved SMS I/O bits;
- HCounter latch phase or external TH/lightgun edge behavior;
- behavior of unsupported mappers, cartridge RAM or unadmitted I/O;
- that the #2197 benchmark represents production performance.

Any such question remains `UNKNOWN` until supported by a source/contract and discriminating test. Existing fail-closed behavior remains for genuinely unsupported or unauthorized operations; admitted operations in the authorized SMS1 software profile must be implemented rather than artificially blocked.

## 6. Consequences

**Positive:** one architecture boundary, bounded resumable instruction execution, exact causal bus operations, and a measurable path to reduce per-T-state coordination overhead without sacrificing determinism.

**Costs:** migration is incremental; a direct engine must preserve a large existing instruction surface and snapshot invariants. The first slice may not produce a measurable full-runtime speedup. No performance claim is accepted until measured on the real integrated runtime.

**Decision:** proceed with F1 immediately after this contract is integrated. Do not stop at this ADR.

## 7. Implementation evidence — 28/12/2026

This section records implementation evidence without changing the architectural decision above.

- **F1 first increment:** PR #2199 merged as `ed8beb0e0900265663c3ddf2c7a06b402217dce6`; PR CI #52371119220 and post-merge `SUN V2 CI` #52372057433 = SUCCESS. It integrates the bounded internal-T-state batch token/preview/commit path with CHRONOS and SMS/PSG. It does not complete the direct instruction cursor or replace the T-state sequencer.
- **Indexed-CB workload evidence:** PR #2200 merged as `2b718d1291eda38d10a45f7ddcce94108a75cc7b`; PR CI #52375570342 and post-merge CI #52376311951 = SUCCESS. All 256 DDCB and 256 FDCB subopcodes have workload probes covering state, flags, WZ, R, PC, memory effects, timing, WAIT, snapshot/restore and prefix replacement. This validates the current resumable executor only.
- **Next migration slice:** branch `feat/z80-cb-dispatch-module-02` extracts the sampled CB family dispatch into `crates/z80-core/src/execute/cb.rs`, preserving the existing typed memory continuation and fail-closed fallback. It is an incremental structural step, not acceptance of the direct executor.
- **Not validated:** direct execution across all seven spaces, full instruction cursor, integrated SMS gameplay, rendered PCM, physical audio, VDP frame presentation and GUI runtime remain open. No ROM/BIOS was used or versioned.


## 8. Implementation evidence — 29/12/2026

- PR #2215 merged on `main` as `7eda7b39dfa6124de3d0d9ac33325f0b30508eb3`; its PR-head CI and post-merge CI both completed SUCCESS. Conditional jobs reported SKIPPED remain non-PASS.
- Candidate branch `feat/z80-ed-adc-sbc-direct-dispatch-01` transfers ED `ADC HL,rr` / `SBC HL,rr` (eight encodings) from the inline `complete_m1_t4` branch to `execute/ed.rs`.
- The ED family module validates the sampled ED M1 T4 context and transaction sequence, computes the arithmetic result, advances its ED-specific internal-T-state continuation, and commits HL/flags/WZ at T11. The public `complete_internal_tstate` interface remains the granted-T-state boundary and delegates this family to the specialized executor; CHRONOS and bus ownership are unchanged.
- New module tests cover all eight encodings/pairs, resumable cursor snapshot/restore, non-family rejection without mutation and transaction-identity mismatch atomicity. The existing integrated test continues to compare independent arithmetic vectors, seven internal T-states, deferred architectural publication and snapshot/restore at every phase.
- Candidate validation is pending until CI completes on the exact PR HEAD. No performance, gameplay or complete-F1 claim is made.


## 9. F1 first-slice acceptance closeout — 29/12/2026

The bounded F1 acceptance slice is COMPLETE after PR #2223. The production path has evidence for:
- exact CHRONOS preview/commit of consecutive CPU-local internal T-states, horizon cut/resume and stale-token rejection (#2199);
- real BASE register-only dispatch and relative-branch preparation (#2219);
- authorized SMS ED I/O through SmsMachine, Z80ChronosBridge and Z80BusAdapter, including one-T-state horizon partitioning, snapshot continuation and terminal receipts (#2220);
- real SMS System RAM write/read through the same production composition, plus BASE INC B, continuous-versus-partitioned equivalence, and bridge snapshot round-trips during pending memory transactions (#2223).

PR #2223 HEAD `e4abd6fe3f2dc0069b8bf693178b798b36042941` passed change-impact classification, Windows SMS targeted regression, Windows workspace formatting/Clippy/tests, Windows Release build and Linux A08-5 in workflow #52603240359. Conditional jobs reported SKIPPED are not PASS. The squash merge is `fba4e0168314bc166c3906cbb8aa64c28692a502`.

F1 completion is limited to the bounded first real instruction slice defined in §3. It does not assert complete BASE/CB/ED/DD/FD/DDCB/FDCB coverage, full Z80 conformance, E7 closure, gameplay, presented video, physical audio, or measured throughput. Those remain separate F2/E7 and SMS product-acceptance work. CHRONOS remains the sole temporal authority and the existing bus causality contracts remain unchanged.

> **Atualização de estado — 30/12/2026 (escopo da ADR preservado):** esta ADR define a estrutura de autorização de IoRead, não o estado completo de integração posterior. O registry físico permanece vazio; um registry separado de software-compatibility admite reads delimitadas de VDP data/status, VCounter e controllers para SMS1_NTSC_JAPAN. HCounter read e operações/perfis sem contrato continuam bloqueados. Semântica de byte de software não é prova de drive elétrico por bit.

---

# ADR — SMS I/O read authorization and disposition

**Status:** ACCEPTED FOR IMPLEMENTATION — no production read is authorized
**Date:** 2026-12-17
**Baseline inspected:** `main` = `3119520f5a31c0fe47e6e2a498af004e8ed0e3bd`
**Related work:** SUN-04; BUS-A07; `SMS_IO_DECODE_EVIDENCE.md`; `SMS_IO_PINNED_SOURCE_AUDIT_20261216.md`; `SMS_MACHINE_IO_CONTEXT_AND_DECODE_BOUNDARY_20261216.md`
**Scope:** structural authorization and disposition of Z80 `IoRead` transactions only. This ADR does not implement a decoder, authorize a device operation, or establish electrical/timing behavior.

---

## 1. Problem statement

The current SMS composition blocks `Z80Action::IoRead` with `BlockUnresolved(IoReadDecodeUnresolved)`. That is necessary but insufficient: lower-level APIs still permit a different composition to admit and sample an I/O read without an operation-specific capability.

**FACT — current code at the inspected baseline:**

1. `sun-bus-core::TransactionDescriptor::io_read(key, port)` constructs an `IoRead` descriptor with one marker at `BusBoundary::IoReadT3Inference`, evidence `Inference`, and no authorization parameter. See `SUN-V2/crates/bus-core/src/lib.rs`, around lines 418–427.
2. `TransactionDescriptor::plans_valid` validates the generic sample plan for `IoRead`, but does not require an opaque read authorization. See the `BusOperation::IoRead` arm around lines 550–560.
3. `Z80BusAdapter::admit_action` delegates to the generic admission path; that path constructs `TransactionDescriptor::io_read` without a capability. See `SUN-V2/crates/z80-bus-adapter/src/lib.rs`, around lines 96–105, 127–130, 160–175 and 220–235.
4. `sample_read`, `sample_read_with` and `sample_read_staged` accept `IoRead` as a readable operation. `sample_read_with` invokes a caller-supplied closure after ledger preconditions, but there is no operation-specific read token to validate. See `SUN-V2/crates/z80-bus-adapter/src/lib.rs`, around lines 318–370.
5. `sun-sms-machine` blocks `IoRead` before proceeding. See `SUN-V2/crates/sms-machine/src/lib.rs`, around lines 463–466.

Therefore the current guard is composition-local, not structural across every route into the bus ledger.

## 2. Evidence and limits

### FACT

- `sun-device-contracts` is the authority for reviewed I/O authorization. Its current `IoCommitAuthorization` is opaque, its production registry is private and empty, and its selector carries profile, software-model, device, hardware requirements, operation, port scope, evidence and runtime owner/generation. See `SUN-V2/crates/device-contracts/src/lib.rs`, around lines 1–30, 300–390 and 570–720.
- `IoCommitAuthorization` is specifically a write authorization: `IoDirection` currently contains only `Write`, and its compatibility boundary is `CompletedIoWriteOperation`. It must not be reused as a read capability.
- `sun-bus-core` owns transaction lifecycle and marker ledger, not clocks, address maps or device behavior. CHRONOS owns temporal progression.
- `SmsVdp::read_data_port` returns the old read buffer, prefetches the next byte, increments the address and clears a pending control byte. `SmsVdp::read_status_port` returns status bits and clears frame/line interrupt and sprite status flags plus the pending control byte. See `SUN-V2/crates/sms-vdp/src/lib.rs`, around lines 330–390.
- `SmsVdp::STATUS_KNOWN_MASK = 0xE0` is explicitly a logical semantic-known mask, not an electrical data-bus drive mask. See `SUN-V2/crates/sms-vdp/src/lib.rs`, lines 12–15 and the `VdpStatusRead` definition.

### OBSERVATION

- The pinned Gearsystem 3.9.27, ares v148 and Mesen2 2.1.1 source audit reports compatible software-visible routing for the selected N02 ports, but does not close all mirrors, bus-drive masks, bit ownership or profile overrides. See `SUN-V2/docs/sms/SMS_IO_PINNED_SOURCE_AUDIT_20261216.md`, sections 1–2.
- The same audit observes that VDP data reads update the read buffer/address and status reads clear/acknowledge status/IRQ state. It also records that lower status bits are represented differently by the emulators. These are observations about implementations, not proof of electrical bus behavior. See that audit, section 4.
- The Mark III software reference identifies status bits 7/6/5 and marks bits 4–0 as X. X does not establish high impedance, pull-up, keeper or any resolved value. The evidence ledger records this distinction in `SUN-V2/docs/sms/SMS_IO_DECODE_EVIDENCE.md`, sections 2 and 6.

### UNKNOWN

- Electrical drive ownership and drive mask for each read operation and each bit.
- Value resolution for undriven bits, including keeper, pull-up, open-bus or overlapping device behavior.
- Complete per-profile/per-board read decode and mirror matrix.
- Full status-read behavior across active flag combinations and the resulting read-ahead/control-pair state on every supported hardware profile.
- Controller, counter, memory-control and FM read behavior outside the exact documented/observed scope.
- Any physical T-state, edge, WAIT extension, phase, clock ratio or device acceptance point beyond the existing software-model boundary classification.

No UNKNOWN above may be converted to a constant, wildcard, default value or production authorization.

## 3. Decision proposed

### 3.1 Separate read capability; preserve BUS-A07 authority

Add a distinct opaque `IoReadAuthorization` and untrusted `IoReadAuthorizationSelector` in `sun-device-contracts`. Do not overload `IoCommitAuthorization` or make a write token usable for reads.

The read selector/capability must bind, at minimum:

- exact `ProfileIdentity`;
- exact `SoftwareDeviceModelIdentity`;
- exact `DeviceIdentity` and any required structured SMS hardware identity fields;
- operation identifier and exact `PortMatch`;
- accepted evidence class, review disposition, digest, source locator/revision and observation scenario;
- active runtime owner and generation;
- operation-local read sample boundary classification;
- explicit read-effect disposition;
- explicit electrical bus-drive disposition.

The public selector remains an untrusted request. Only the private, reviewed, crate-owned read registry may produce the opaque capability. Keep the production read registry empty. A test fixture constructor may exist only under unit-test or non-default `test-fixtures` configuration and must not be present in a production dependency graph.

Reuse neutral identity/evidence primitives where appropriate, but keep read claims and validation separate from write claims. Do not introduce a dependency from `sun-device-contracts` to CHRONOS, bus-core, the adapter or sms-machine.

### 3.2 Read sample boundary is not a physical edge

The first compatible read contract may refer to the existing `BusBoundary::IoReadT3Inference` only as the current software-model sampling classification. It remains an INFERENCE boundary.

The capability must identify this boundary explicitly; it must not rename it to a physical T3 edge or claim a physical sample instant. The adapter/bridge must continue to obtain all time advancement from CHRONOS. This ADR does not change WAIT/TW handling or add T-states.

### 3.3 Separate semantic value, electrical drive and bus resolution

The read path must carry three distinct concepts:

1. **Semantic value/known bits:** which returned bits have documented software meaning.
2. **Electrical drive mask/value:** which bits the device is evidenced to drive and the values it drives on those bits.
3. **Bus resolution:** how undriven bits become a CPU-visible byte, if and only if an independently specified bus-level policy exists.

Do not pass `VdpStatusRead::known_mask` to the electrical resolver. Do not fill unknown bits with `0x00`, `0xFF`, a prior byte or an emulator-specific value.

For the first implementation, a CPU-visible read may proceed only when all eight bits are explicitly driven by the authorized operation, or when a separate, reviewed bus-resolution contract covers every undriven bit. No such general SMS resolver is currently established. A partial drive mask without a complete resolver must block before sampling/CPU delivery.

### 3.4 Read effects are operation-specific

The capability must state whether the exact operation is:

- `NoStateMutation`: the sample is proven not to mutate device state; or
- `StatefulSample`: a specific, named device-side sample effect occurs atomically with the read value.

Unknown or unspecified read effects cannot produce a production capability.

For `StatefulSample`, the owner must use the staged/atomic sample path so that the device state and bus-ledger sample publish as one logical operation. The effect must execute exactly once; retries and restore must return the recorded sample and must not repeat the device effect. The machine owner must include the affected device state and the ledger in the same composite snapshot cut.

For `IoRead`, `sample_read_with` is prohibited for both dispositions: its `FnOnce() -> u64` closure can capture mutable state, so the API cannot establish `NoStateMutation`. `NoStateMutation` may use only value-only `sample_read`, after the trusted SMS device owner has obtained the value through a non-mutating read. `StatefulSample` may use only `sample_read_staged`; it must not be accepted by `sample_read` or `sample_read_with`. `sample_read_with` remains available for existing non-`IoRead` operations only. Tests must prove that the IoRead path rejects `sample_read_with` before invoking the closure and rejects non-staged sampling for `StatefulSample`.

Cancellation/recovery remains governed by the existing sample effect policy. `Reversible` is permitted only when demonstrated; `Irreversible` blocks cancellation; `Unknown` blocks cancellation/recovery. This ADR does not make a destructive read reversible merely because the sample value is recorded.

### 3.5 Enforce at every lower-level construction boundary

The following invariants are required:

- Every `BusOperation::IoRead` descriptor contains exactly one valid `IoReadAuthorization`.
- Non-`IoRead` descriptors contain no read authorization.
- The read authorization must match transaction owner, generation, full port address, operation identifier, profile/device context supplied by the SMS machine owner, read boundary and effect/drive contract.
- A write authorization cannot satisfy a read requirement; a read authorization cannot satisfy a write requirement.
- `TransactionDescriptor::new` must reject an `IoRead` descriptor without the capability. A caller must not bypass the rule by avoiding a convenience constructor.
- The convenience `TransactionDescriptor::io_read` must require the capability; there must be no unauthenticated overload.
- The generic `Z80BusAdapter::admit_action` path must reject `IoRead` when no read capability is supplied. Add an explicit typed admission path (or one unified typed-disposition admission API) and reject unexpected, mismatched or duplicate dispositions.
- Descriptor equality, pending/terminal snapshots, restore and idempotent retry must preserve the exact opaque read capability. A capability from another owner/generation or a changed operation/port must fail closed.
- `sample_read`, `sample_read_with` and `sample_read_staged` must validate the descriptor's read capability and the allowed sampling/effect path before accepting a sample or invoking a closure.
- The bridge must run an explicit IoRead admission preflight (analogous to the existing write-boundary preflight) before calling `plan_advance`. Adapter-only validation is insufficient because the current bridge plans the next T-state before adapter admission.
- The preflight validates the current `IoRead` action and the capability's active context, owner, generation, operation, full port, sample boundary, effect disposition and electrical-drive disposition. Missing or mismatched capability returns blocked before `plan_advance`, clock preview/commit, grant-ID allocation, pending endpoint/plan publication, CPU mutation, adapter mutation, device mutation or callback invocation. Only after successful preflight may the normal CHRONOS planning/grant path proceed.

The existing SMS machine-level `BlockUnresolved` remains in place as an additional guard; it is not replaced by the lower-level checks.

### 3.6 SMS machine remains the contextual composition root

The future SMS owner selects the read selector only from its active immutable context and a separately reviewed decode result. The caller must not provide arbitrary profile, device, operation, evidence, drive mask, effect disposition or owner fields.

The machine validates active profile/model/device/hardware identity and owner/generation before passing a capability to the adapter. CHRONOS remains the sole temporal authority. Do not duplicate the BUS-A07 resolver in the coordinator and do not turn A(E) participant admission into I/O authorization.

## 4. Current operation disposition

| Candidate read | Current evidence | Read effect | Electrical drive/resolution | Production disposition |
|---|---|---|---|---|
| VDP data port | OBSERVATION for selected software-visible behavior; not a complete profile matrix | Stateful: read buffer/address/control-pair state changes | UNKNOWN | `BlockUnresolved` |
| VDP status port | FACT for status bits 7/6/5 and status-read interrupt acknowledgement in Mark III software reference; broader state combinations incomplete | Stateful: interrupt/status flags and control-pair state clear in current model | UNKNOWN; logical `0xE0` known mask is not drive mask | `BlockUnresolved` |
| V/H counters | OBSERVATION for mirror behavior; operation/profile coverage incomplete | UNKNOWN | UNKNOWN | `BlockUnresolved` |
| Controller ports `$DC/$DD` | FACT for documented port names/functions; direction/gating and board overrides incomplete | UNKNOWN | UNKNOWN | `BlockUnresolved` |
| `$3E/$3F` readback | UNKNOWN/profile-dependent | UNKNOWN | UNKNOWN | `BlockUnresolved` |
| FM/YM2413 reads | OBSERVATION/UNKNOWN, profile and chip identity not accepted | UNKNOWN | UNKNOWN | `BlockUnresolved` |

This table is a disposition of current evidence, not an implementation plan that silently selects a decode rule.

## 5. Required adversarial tests

### Capability construction and binding

- Compile-fail test: external crates cannot construct `IoReadAuthorization` from public fields.
- Empty production registry always returns `Blocked`.
- Missing capability is rejected by the generic adapter admission path, the typed path with `None`, the convenience descriptor constructor and direct `TransactionDescriptor::new`.
- A write token presented as a read token, or vice versa, is rejected.
- Wrong operation, port, port mask, profile, model, device, hardware requirement, evidence digest, review state, owner or generation is rejected.
- `Unknown`, `Hypothesis`, pending/rejected evidence and observation without a discriminating scenario cannot authorize.
- Stale generation, different owner and restored capability under a different active context are rejected.

### Sample and effects

- Wrong boundary, wrong marker, duplicate/conflicting marker, missing automatic TW, WAIT asserted, out-of-order TW and invalid transaction state do not invoke the device closure.
- A stateful read cannot use the raw value-only sample API.
- A pure read cannot mutate device state.
- A staged stateful read updates device state and sample ledger once; identical retry and restore return the same sample without repeating the effect.
- Conflicting retry does not mutate state and returns the appropriate terminal/error result.
- `EffectReversibility::Unknown` blocks cancellation/recovery after the sample.
- A partial drive mask with no explicit complete bus resolver blocks; no lower bits are synthesized.
- Semantic `known_mask` is never accepted as an electrical drive mask by type or API.

### Temporal and composition boundaries

- Missing/mismatched capability is rejected by bridge preflight before `plan_advance` (not merely before clock commit); tests verify no grant/plan publication and unchanged MachineTime, CPU, adapter/ledger and device snapshots.
- `sample_read_with` is rejected for every `IoRead` disposition before its closure can run; `StatefulSample` cannot use the non-staged value-only path.
- Direct bus-core use cannot bypass the read capability.
- Alternative adapter/bridge compositions receive the same fail-closed behavior.
- Production SMS remains blocked while the production registry is empty.
- Test fixtures cannot be enabled in production dependency graphs.

## 6. Implementation sequence

1. **This ADR:** architecture proposal and review. No code behavior changes.
2. **Device-contracts increment:** add read selector, opaque capability, read-specific contract types, empty production registry and test-only fixture coverage. Do not add a production record.
3. **Bus-core increment:** require the capability in every `IoRead` descriptor and enforce operation/boundary/effect/drive claims in descriptor validation and sample methods.
4. **Adapter/bridge increment:** remove unauthenticated I/O-read admission and sample paths; preserve capability in pending/terminal snapshots and retries. Keep temporal validation before any grant.
5. **SMS composition increment:** select from active context and accepted decode/evidence only. Keep all current production read operations blocked until exact operation evidence and electrical resolution are accepted.

Each implementation increment is a separate branch/PR, with exact-HEAD CI, adversarial tests, `fmt`, Clippy `-D warnings`, workspace tests, Release build and `git diff --check` as applicable. No step is considered complete because a later step exists in the plan.

## 7. Explicit non-goals

- No production read registry entries.
- No SMS read decoder or mirror expansion.
- No controller, counter, VDP or FM production reads.
- No open-bus, keeper, pull-up or undriven-bit default.
- No use of `STATUS_KNOWN_MASK` as an electrical mask.
- No VDP status/data read implementation in the machine.
- No change to Z80 I/O cycle lengths, automatic TW, WAIT semantics or `IoReadT3Inference` classification.
- No physical edge, T-state, phase, ratio, epoch, slot or microtiming claims.
- No VDP/PSG clock integration, ROM/gameplay testing or SG-1000 work.
- No ROM or BIOS files.

## 8. Acceptance criteria for this ADR

- Review confirms the read capability is distinct from write authorization while retaining `sun-device-contracts` as the sole I/O authorization authority.
- The dependency graph remains acyclic and `sun-device-contracts` remains independent of CHRONOS and bus-core.
- All lower-level bypass paths are enumerated and covered by the required invariants.
- Semantic known bits, electrical drive mask and bus resolution are distinct types/concepts.
- Stateful read effects and snapshot/retry semantics are explicit.
- No UNKNOWN is promoted and no production operation is authorized.
- The implementation sequence and test matrix are accepted before code changes begin.

## 8.1 Technical review and acceptance record — 17/12/2026

**Review result:** ACCEPTED FOR IMPLEMENTATION, in serial increments 1–5 below. This is a technical review by the responsible assistant/collaborator under the project's solo-maintainer review policy; it is not represented as an independent third-party review.

The review inspected the production contracts at baseline `3119520f5a31c0fe47e6e2a498af004e8ed0e3bd`. The subsequent merges #1804 and #1807 changed CI classification and a test in `sun-sms-machine`, not the reviewed `device-contracts`, `bus-core`, adapter or bridge API surfaces. Current `main` at review time is `14fa2550af5512098e05889204f4e17da749632d`.

Two review findings were resolved in this ADR:
1. `sample_read_with(FnOnce() -> u64)` is not a purity boundary because the closure may capture mutable state. It is therefore prohibited for every `IoRead`; `NoStateMutation` uses value-only `sample_read`, and `StatefulSample` uses only `sample_read_staged`.
2. Adapter-only validation is too late to satisfy pre-planning rejection. The bridge must preflight the read capability before `plan_advance`, clock preview, grant allocation or pending-plan publication.

The accepted implementation sequence establishes only structural authorization and fail-closed invariants. It does **not** authorize any production read, add a production registry record, establish a decoder, resolve undriven bits, or promote any UNKNOWN. Production `IoRead` remains `BlockUnresolved` until separate operation/profile evidence, electrical drive/resolution, state-effect, snapshot and applicable gate requirements are satisfied.

## 9. References

- `SUN-V2/crates/device-contracts/src/lib.rs` — opaque write capability, private empty registry and evidence/runtime binding.
- `SUN-V2/crates/bus-core/src/lib.rs` — `TransactionDescriptor::io_read`, `plans_valid`, `sample_with` and staged sample lifecycle.
- `SUN-V2/crates/z80-bus-adapter/src/lib.rs` — generic admission and read sample APIs.
- `SUN-V2/crates/sms-machine/src/lib.rs` — existing composition-level `IoReadDecodeUnresolved` guard.
- `SUN-V2/crates/sms-vdp/src/lib.rs` — data/status read state effects and logical `STATUS_KNOWN_MASK`.
- `SUN-V2/docs/sms/SMS_IO_DECODE_EVIDENCE.md` — Mark III port functions, decode observations and electrical bus-ownership UNKNOWNs.
- `SUN-V2/docs/sms/SMS_IO_PINNED_SOURCE_AUDIT_20261216.md` — pinned software-source comparison and destructive-read observations.
- `SUN-V2/docs/sms/SMS_MACHINE_IO_CONTEXT_AND_DECODE_BOUNDARY_20261216.md` — active-context authority and decoder separation.
- `SUN-V2/docs/temporal-core/ADR_BUS_A07_ACTIVE_CONTEXT_AUTHORITY.md` — accepted BUS-A07 authority decision; no production I/O enabled.

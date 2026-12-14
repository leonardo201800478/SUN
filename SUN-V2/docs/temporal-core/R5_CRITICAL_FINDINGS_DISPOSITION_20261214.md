# SUN V2 — R5 critical findings disposition

**Date:** 2026-12-14
**Repository baseline:** main `c50ae9638b24d0c86ca7c850b4fe081dc7b894af` (before this closeout branch)
**Gate state at preparation time:** R0/R1 v0.3.22/R2 v0.3.22 approved; R3/R4 approved with accepted limitations; R5 in progress. This snapshot was superseded by the owner-approved R5 closeout.
**Candidate:** F — semantic architecture accepted by owner. **Production CHRONOS/V2:** conditioned on publication of the revised decision/ADRs and PASS of applicable checks on the final SHA.

> This is a historical status and evidence crosswalk prepared before the R5 closeout. It does not amend R1/R2, close their gates, waive unresolved operations, or supersede the current closeout.

## 1. Executable R5 model evidence

| Package | Scope | Exact candidate HEAD | Linux | Windows | Repository CI |
|---|---|---|---|---|---|
| PR #1702 | BUS-A01/A04 independent model | `119e4ebcb5717055661c7283dbb9f4c8117fc540` | 26/26 PASS, run #49345408168 | 26/26 PASS, run #49345408168 | run #49345408043 SUCCESS for applicable jobs |
| PR #1703 | BUS-A02/A03/A05/A06/A07/A08 + WAIT/IRQ/replay composition model | Model code/test SHA `bf90f067d6043d595177a170b1a23607d5f53280`; latest validated PR HEAD `eef4add5aa6b2180d20a9b4966046c144737dbe1` | 45/45 PASS, run #49347886734 | 45/45 PASS, run #49347886734 | run #49347886794 SUCCESS for applicable jobs |

Conditional Rust workspace, R2, R3, PSG/VDP generator and R4-N02 jobs were SKIPPED where path filters made them inapplicable. They are not PASS and are not claimed as model validation.

Both packages are disposable Python reference models under SUN-V2/verification. They have no dependency on production crates. Their reports identify the candidate HEAD SHA, platform, cases, canonical witness digest and effect count. On PR #1703, the 45-case suite also exercises exact integer-ratio conversion with remainder preservation/chunk invariance and residual snapshot/restore; A(E) batch admission invalidates participant safe horizons; WAIT samples, IRQ transitions and replay entries retain causal instants.

## 2. BUS transaction findings

### BUS-A01 — SAMPLE/COMMIT prefix
- **Current production disposition:** confirmed candidate violation remains unresolved.
- **Model coverage:** independent SAMPLE and COMMIT streams; first still-pending marker in declared plan order; non-contiguous and non-numeric marker IDs; rejection before closure; digest unchanged; idempotent duplicate; snapshot/restore.
- **Production status:** NOT FIXED. Multi-marker operations requiring this behavior remain locally `BlockUnresolved`.

### BUS-A04 — terminal retry identity
- **Current production disposition:** confirmed candidate violation remains unresolved.
- **Model coverage:** complete and cancel separately; identical identity+descriptor returns stored terminal state/result; conflicting descriptor returns InvalidInput before mutation; pending and Failed retries do not recover; explicit owner recovery resumes only the pending suffix; snapshot/restore; capacity rejects without silent eviction.
- **Production status:** NOT FIXED. Ambiguous terminal retries remain locally `BlockUnresolved`.

### BUS-A02 — device effect atomicity
- **Model coverage:** staged pure transformations publish only after all subeffects succeed; alternate explicit partial-effect ledger preserves committed prefix and pending suffix.
- **Remaining:** production device closure atomicity and effect/ledger linearization are not demonstrated. A closure that mutates external state and then fails remains unsupported unless its operation-specific contract proves atomicity or records partial effects.

### BUS-A03 — irreversibility
- **Model coverage:** effect-by-effect irreversible classification; a reversible committed effect does not automatically close cancellation; cancellation after the first declared irreversible effect is rejected without mutation.
- **Remaining:** every real SMS operation/marker needs its own evidence-backed classification. Do not infer that every COMMIT is irreversible.

### BUS-A05 — failure/recovery
- **Model coverage:** Failed preserves error and exact committed/pending sets; identical retry is observational; explicit owner recovery advances only the suffix.
- **Remaining:** production adapter does not yet expose the complete failure/recovery lifecycle. Model coverage is not implementation evidence.

### BUS-A07 — boundary provenance
- **Model coverage:** device, profile, revision, operation, evidence identity/class and contract version must match before authorization; UNKNOWN cannot authorize an effect.
- **Remaining:** the operation × device × profile evidence matrix must be completed for actual SMS devices and revisions.

### BUS-A08 — global A(E)
- **Model coverage:** complete declared participant set and owner inclusion precede max/frontier calculation; an integer-ratio converter preserves division remainder/phase across chunking and snapshot/restore; accepted inputs and cancellation requests both pass through A(E) and invalidate participant horizons; incomplete set -> Blocked; invalid conversion -> IndeterminateCausalOrder; T<=A(E) -> LateInput before mutation; atomic batch admission.
- **Remaining:** the conversion ratio in the model is an abstract fixture, not a selected clock frequency or domain mapping. Production coordinator/adapter composition and exact profile participant sets are NOT RUN. A local adapter watermark is not a substitute for global A(E).

## 3. Snapshot, replay, WAIT and interrupts

### BUS-A06 / W09 / R2-T11/T12
- **Model coverage:** CHRONOS, CPU, bus, WAIT, IRQ, deadlines, memory, mapper, VDP and PSG fixture payloads are typed/versioned/profiled and share one causal cut; missing or inconsistent participants reject capture; restore validates before returning a new state; replay identity/log/digest/cursor are bound; cursor is the exact consumed prefix; future accepted inputs remain in the log with their causal instants.
- **Required participant fixtures:** CHRONOS, CPU, bus, WAIT, IRQ, VDP and PSG. These are abstract fixtures, not claims that the integrated SMS machine currently provides them.
- **Remaining:** full-machine SMS snapshot is NOT IMPLEMENTED/BLOCKED. Candidate-local snapshots do not qualify. Unsupported cuts must fail closed without artifact or mutation.

### WAIT/TW — issue #1456
- **Model coverage:** source distinction (`automatic_tw`, `external_wait`, `fixture_wait`), automatic TW required/consumed, external TW consumed, sample history, WAITING/RUNNING, next sample point and progress token.
- **Remaining:** no physical WAIT source or undocumented sampling point is inferred. UNKNOWN remains Blocked/Unsupported for the affected operation/profile; R2 T11 composition finding remains open.

### IRQ/NMI/acknowledge — issues #1461 and #1463
- **Model coverage:** preserves IFF1/IFF2, EI delay, INT/NMI line levels, timestamped pending transitions, NMI edge, last CPU sample boundary, accepted interrupt, acknowledge, vector and per-device effect ledger; active acknowledge requires accepted INT; sampled vector requires accepted INT and started acknowledge; NMI is not INT acknowledge; closed acknowledge cannot retain a required pending effect; UNKNOWN effect presence/commit returns UnsupportedSnapshot.
- **Remaining:** this is an abstract validator. It does not implement CPU IRQ/NMI behavior or close the R2 oracle findings. The actual CPU/device composition and acknowledge effect boundary remain separately gated.

### Replay/restore identity — issues #1435, #1439, #1624 and #1625
- **R1 authority:** R1 v0.3.22 §16.10.11 and §16.11.9 define replay identity, restore operation identity, retry versus fork, causal-line fencing and caller-owned RestoreRegistry continuity.
- **Model coverage:** replay ID, ROM/initial-state hashes, contract/model/profile revision, causal line, immutable input log/digest/cursor; same restore operation+snapshot+parent is idempotent; conflicting reuse is InvalidInput; a distinct operation creates a sibling line; the complete caller-owned registry is required.
- **Remaining:** R2-T11/T12 and R2-B derived package gaps are not integrated by these R5 models. The accepted #1625 boundary excludes caller loss/rollback/fabrication of the registry; no MAC or anti-rollback guarantee is claimed.
- **Issue #1435 correction:** its older claim that R1 leaves retry-versus-fork undefined is superseded by R1 v0.3.22 §16.11.9. The R2-B implementation/validation gap remains; do not close the issue solely from this documentary correction.

### Irreversibility — issue #1445
- **R1 authority:** R1 §7.3 and §16.7 require classification of the first irreversible effect per operation; they do not make every COMMIT universally irreversible.
- **Model coverage:** reversible and irreversible effects are discriminated.
- **Remaining:** R2 oracle coverage and actual operation classifications remain outstanding; keep the issue open until those are validated.

## 4. SMS device evidence remains a separate blocker

### SMS I/O / VDP — issue #1506
- **FACT — software-visible canonical ports:** the Mark III Software Reference Manual lists $3E/$3F control, $7E/$7F counters (with $7F OUT as PSG), $BE VDP data, $BF VDP command/status, and $DC/$DD controller inputs. $BE/$BF direction semantics and the status-read interrupt side effect are documented.
- **OBSERVATION — mirrors:** SMS Power/Charles MacDonald evidence supports low-byte decode by A7/A6/A0, high-byte ignored, VDP even/odd mirrors and PSG writes across $40-$7F. This is not a Sega-published internal decoder specification or physical capture. The SMS Power Bus Signals PSG equation remains a conflicting source discrepancy; the address table is retained as the bounded compatibility observation.
- The documented 16/29-T-state VDP access interval is a throughput constraint, not proof of the physical write-acceptance/commit edge.
- **VDP source comparison:** pinned Mesen2 and MAME source paths diverge on data writes (queued to modeled available VDP slots versus synchronous handler mutation); pinned ares v148 also mutates synchronously. This is implementation OBSERVATION only. The audit is SOURCE-ONLY: no Mesen2/MAME/ares VDP runtime ROM differential was run. Do not select either scheduling point as physical COMMIT.
- Per-bit electrical bus ownership, lower status-bit drive/hold, open-bus resolution, FM overlap and board/profile overrides remain UNKNOWN where the evidence ledger says so.
- The 315-5124 physical write-acceptance edge remains UNKNOWN. A bounded compatibility event may be selected only if a pinned, reproducible emulator differential constrains the observable operation; if not, keep VDP writes blocked. No new physical measurement is a project prerequisite.
- Do not connect the VDP production I/O path or advance virtual time through an UNKNOWN write boundary.

### SMS1 PSG — issue #1509
- The device-local Rust digital core already exists and its review is **PASS WITH LIMITATIONS** as an isolated slice. It is not integrated into the SMS machine, Z80 I/O decoder or CHRONOS; this R5 package does not modify it. Its current status wording is being clarified by doc-only PR #1704: treat the existing slice as frozen/isolated, with no extension or integration until formal R5 approval.
- The eight-register diagnostic corpus has a four-emulator runtime capture result: 8 ROMs × 4 pinned implementations = 32/32 captures PASS with identical ROM/canonical manifest identities. This is implementation-level OBSERVATION/capture-health evidence, not a physical SMS1 golden vector, waveform-equivalence verdict or write-acceptance edge.
- Gearsystem GEAR-003 completed its 2,048-offset × 2 fresh-load Tone-2 noise-delay sweep (4,096/4,096 PASS) for that implementation. ares runtime for the same GEAR-003 phase discriminant and cross-emulator Tone-2 phase equivalence remain UNKNOWN. Noise-control divider reset behavior and period 0/1 in Tone-2-noise mode remain NOT RUN/UNKNOWN.
- SMS Power documents the /16 input divider, an SMS-specific 16-bit LFSR model and a separate noise countdown whose reload period may derive from Tone 2. The manual's Clock/2, Clock/4, Clock/8 labels remain unreconciled with the reverse-engineered counter model. The derived vectors are not physical golden vectors; absolute reset/divider phase remains UNKNOWN.
- The SMS1 PSG physical latch-acceptance edge remains UNKNOWN. The controlled write-select/acceptance differential is still pending; the physical edge itself is not required if a bounded observable compatibility commit event can be established from pinned independent emulator traces and outputs. Do not assume T3, WR deactivation or the discrete TI SN76489AN handshake.
- Keep digital state separate from PCM/analog gain and board output network. No port `$7F` integration, mixer/CPAL or YM2413 expansion is authorized by these model PRs.

### VDP comparative evidence
- The attached comparison reports divergent results between the SUN V1 emulator and ares on SMS VDP data, misc, sprite and X-scroll tests.
- These are historical software observations, not hardware truth; differing outcomes demonstrate why the VDP boundary/timing questions cannot be resolved by choosing one emulator as authority.

## 5. Inherited limitations and non-claims

- FUP-01: PARTIAL.
- W06: UNKNOWN.
- W07: UNKNOWN/BLOCKED.
- W09: candidate-local only; no full-machine snapshot.
- C16: synthetic experiment only; no Rust runtime, frame pacing, audio underrun or 60 FPS proof.
- N02: accepted only for the exact PSG 12T volume-latch diagnostic and five VDP readback fixtures. No generalization to other operations/profiles.
- R2-B is derived from R2, not an independent second oracle.
- `SKIPPED` and `NOT RUN` never count as PASS.

## 6. R5 architecture decision status at preparation time

This section records the pre-closeout state when this crosswalk was prepared. At that time, no candidate had been selected. The hybrid model remained a proposal for formal decision, not an approved production architecture. `MachineTime(u128)`, `RationalInstant`, `BinaryHeap`, dispatcher shape, single-thread policy, event representation and Z80 microsequencing were not selected by these test packages.

At that time, production CHRONOS/V2 remained prohibited pending formal R5 approval. No code in the model PRs changed the production adapter defects or integrated the SMS machine. The later owner-approved F decision and current production conditions are recorded in `R5_CLOSEOUT_20261214.md`.

## 7. Remaining exit work at preparation time

The following list was the backlog when this crosswalk was written. Its current dispositions are in the R5 closeout and post-approval implementation gates.

1. Independent adversarial review of PRs #1702 and #1703, including model assumptions and test completeness.
2. Reconcile R2-T11/T12/R2-B follow-ups without reopening the approved R2 gate or merging stale stacked branches blindly.
3. Close or explicitly restrict each actual SMS operation/profile whose boundary remains UNKNOWN; preserve W06/W07 indeterminacy.
4. Finish operation × device × profile provenance and determine which operations can be supported under `BlockUnresolved`.
5. Compare temporal architecture proposals against R1/R2 and accepted R3/R4 evidence; issue decision-ready ADRs without selecting unmeasured structures.
6. Conduct adversarial architecture review, resolve all blockers or explicitly scope them out, then prepare R5 closeout and obtain explicit owner approval.

**Historical conclusion at preparation time:** the critical semantic preconditions had executable disposable models and cross-platform passing tests (21/21 for BUS-A01/A04 in PR #1702 and 45/45 for the critical composition model in PR #1703, on both Linux and Windows), with applicable repository CI successful on the exact HEADs recorded above. Production candidate defects, full-machine integration and unresolved hardware boundaries remained open. The owner later approved F in the R5 closeout; that closeout governs current R5 status and production conditions.

---

## Addendum — estado consolidado para R5 closeout (14/12/2026)

O closeout arquitetural vigente é R5_CLOSEOUT_20261214.md. Os resultados de PR #1702 (26/26) e PR #1703 (45/45) permanecem evidência de modelos Python descartáveis, não de adapter Rust ou máquina SMS integrada. BUS-A01/A04 continuam NOT FIXED no adapter e são gates pós-R5 obrigatórios antes de habilitar operações dependentes. R2-T11/T12/R2-B, W05/W06/W07/W09 e os limites de snapshot/replay permanecem conforme classificados no closeout. Jobs condicionais SKIPPED não são PASS.

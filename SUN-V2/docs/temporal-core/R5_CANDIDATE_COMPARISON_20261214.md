# SUN V2 — R5 candidate comparison and decision criteria

**Date:** 2026-12-14
**State:** HISTORICAL DECISION SUPPORT — F ACCEPTED; CONCRETE IMPLEMENTATION OPTIONS DEFERRED
**Gate at comparison time:** R5 was in progress. This historical status was superseded by the owner-approved closeout in `R5_CLOSEOUT_20261214.md`.
**Normative baseline:** R1 v0.3.22 and R2 v0.3.22 approved; R3/R4 approved with accepted limitations.

> This document preserves the historical comparison. Model F is accepted as the semantic architecture in R5_CLOSEOUT_20261214.md; this file does not select a concrete time representation or agenda and does not authorize production code.

> **Supersession — 2026-12-14:** the owner accepted Model F as the semantic architecture. ADR-0006 through ADR-0009 and R5_CLOSEOUT_20261214.md contain the consolidated decision and limits. This comparison remains historical decision support; it no longer states the current candidate-selection status. Concrete time representation and agenda structure remain deferred.

## 1. Decision question

R5 must select a coherent architecture and define the limits of the first SMS vertical slice. The decision must satisfy the approved R1 contracts and use R2 as the independent semantic oracle. R3 is evidence about specific disposable models, not proof of production runtime performance or hardware behavior.

The decision separates six dimensions that must not be conflated:

1. temporal coordination and ownership;
2. time representation and exact domain conversion;
3. advancement, synchronization and autonomous deadlines;
4. CPU/bus suspension and exactly-once effects;
5. causal ordering and simultaneous events;
6. snapshot/replay, concurrency and host isolation.

## 1.1 Comparative validation boundary

- Experimental compatibility comparisons are exclusively between pinned emulators. The project will not perform or require comparative tests with physical consoles, boards, chips, oscilloscopes, logic analyzers or electrical captures.
- Pin emulator name/version/commit, ROM/fixture SHA-256, profile/region, initial state, input sequence, configuration and scenario.
- Manuals, schematics and technical documents may support documentary FACT; they are not physical measurements performed by this project.
- Divergence between emulators is not resolved by majority vote. Preserve OBSERVATION/UNKNOWN and restrict only the affected operation/profile when evidence does not discriminate.
- Agreement between emulators supports software-visible compatibility relative to those references; it does not independently prove the original console's electrical behavior.

## 2. Coordination models A–F

| Model | Strength | Critical limitation as a sole architecture | R5 disposition |
|---|---|---|---|
| A — instruction/budget advancement | Simple baseline; useful for measuring CPU/device catch-up cost | An instruction can cross an observable bus/I/O/WAIT/IRQ boundary; post-instruction catch-up cannot repair a missed earlier observation | Keep as baseline/comparator; insufficient alone unless CPU execution is suspendible at required boundaries |
| B — scanline/quantum interleave | Coarse periodic coordination; useful for raster-oriented workloads | Scanline/quantum is not a universal boundary for intra-line VDP access, counters, IRQ, I/O, or audio | Keep as coarse batching technique; insufficient alone |
| C — cooperative coroutines | Can express resumable device/CPU flows | Adds continuation and snapshot complexity; no R3 evidence establishes that coroutines are necessary or faster | Optional implementation technique, not a required architecture |
| D — central discrete-event agenda | Explicit autonomous deadlines and deterministic dispatch groups | An agenda does not by itself define device advancement, bus sample/commit, or unknown simultaneous-event precedence | Retain selectively for deadlines that must wake/limit advancement; do not make every T-state/dot a global event |
| E — synchronization on demand | Avoids advancing unrelated devices; aligns cross-device reads/writes to causal observations | Does not by itself handle autonomous transitions that must occur without an external observer | Retain for cross-device dependencies, paired with an autonomous-deadline mechanism |
| F — minimal hybrid | Combines bounded advancement, on-demand synchronization and selective autonomous deadlines | Highest conceptual complexity; P-F was not built or measured; no integrated SMS benchmark demonstrates a win | **Preferred candidate for further R5 deliberation only; not selected** |

### 2.1 What the evidence permits

- R1 requires monotonic exact time, bounded advancement, safe horizons, causal admission, owned deadlines, resumable transactions, separate SAMPLE/COMMIT, WAIT/TW distinctions, IRQ/NMI observation, and snapshot/replay correctness. It does not prescribe A–F or a scheduler data structure.
- R2 v0.3.22 is approved as an independent reference model. It establishes semantic expectations, not Rust runtime cost or hardware truth.
- R3 P-A/P-D/P-E provide candidate-local observations. FUP-01 remains PARTIAL; W06 remains UNKNOWN; W07 remains UNKNOWN/BLOCKED; W09 remains candidate-local. P-F has not been prototyped or benchmarked.
- C16 is a synthetic Python experiment. It cannot select the production coordinator, prove 60 FPS, or establish desktop frame pacing/audio behavior.
- R4 accepted only bounded limitations. N02 remains restricted to the exact PSG 12T volume-latch diagnostic and five VDP readback fixtures.

### 2.2 Candidate-level conclusion

F is attractive because it assigns distinct responsibilities to three mechanisms: (1) bounded device advancement, (2) demand synchronization before cross-device observation/effect, and (3) selective deadlines for autonomous transitions. These mechanisms are complementary, not interchangeable.

That argument is a design hypothesis. It does not establish that F is optimal, that P-F works, or that the other models are globally rejected. R5 must preserve the option to simplify or replace a mechanism if an adversarial counterexample or integrated measurement requires it.

## 3. Time representation options

| Option | Benefits | Risks/obligations | Current status |
|---|---|---|---|
| Local integer counters + exact ratio + residual remainder, compared in a common coordinate | Preserves local ownership and phase; exact conversion can avoid cumulative rounding | Requires profile-specific ratios, checked arithmetic, remainder lifecycle and overflow bounds | Policy candidate; not a concrete type selection |
| MachineTime(u128) as common integer coordinate | Wide integer range; existing code is available for inspection | Width/epoch/range must be proven; presence in a crate is not evidence that it is the final production representation | Existing implementation candidate only; NOT SELECTED |
| RationalInstant for all comparisons | Direct representation of fractional cross-domain instants | May introduce cost/complexity in hot paths; normalization and boundedness need proof | Existing type/candidate only; NOT SELECTED |
| u64/fixed-frequency conversion | Potentially smaller/faster in some workloads | Requires a proven session/range bound and exact remainder/overflow behavior; no current runtime benchmark justifies migration | NOT SELECTED; no migration justified by synthetic microbenchmarks |

### 3.1 Required invariant regardless of representation

Conversion must be exact in the declared abstract/profile coordinate, preserve the division remainder/phase, be chunk-invariant, and reject invalid ratios or overflow explicitly. The R5 disposable converter tests prove only these arithmetic properties for an arbitrary integer ratio; they do not select a physical frequency, phase, epoch or production type.

## 4. Deadline agenda options

| Structure | Potential fit | Risks to measure |
|---|---|---|
| BinaryHeap min-oriented | Simple minimum-deadline extraction; useful candidate for sparse autonomous events | Lazy cancellation/tombstones, compaction, deterministic equal-time grouping, normalized snapshot, worst-case growth |
| BTreeMap/ordered tree | Ordered iteration and explicit timestamp groups; existing code may already use ordered maps | Allocation/node overhead, update/cancel cost, memory locality, snapshot normalization |
| Sorted vector/array | Potentially compact and cache-friendly for small bounded agendas | Insert/remove shifts, capacity exhaustion, worst-case bursts and stable identity handling |
| Timing wheel/buckets | Potentially efficient for bounded periodic workloads | Quantization/rounding may conflict with exact deadlines; wrap/overflow, far-future events and profile precision |

No R3 result selects one of these structures for the production workload. The benchmark must include insertion, cancellation/replacement, stale-generation skipping, equal-time batches, dispatch, memory, allocation, snapshot serialization, capacity and worst-case event density. No `BinaryHeap`, `BTreeMap`, vector or timing wheel is selected by this document.

## 5. CPU/bus and causal execution

R5 should approve the semantic boundary, not a universal callback granularity:

- Z80 owns architectural state and microsequence.
- Bus owns pending transaction identity, WAIT/TW, sampling, commit and effect ledger.
- A transaction can suspend/resume only at boundaries justified by the operation/profile contract.
- SAMPLE and COMMIT are separate ordered streams; later markers cannot bypass a pending prefix.
- Identical identity+descriptor retries return recorded state/result; conflicting descriptors fail before mutation.
- Recovery is an explicit owner command; it is not an identical retry.
- Reversibility is classified per operation/effect; COMMIT is not universally irreversible.
- Unknown non-commutative simultaneous events remain Indeterminate/Blocked; insertion order, enum order or worker scheduling is not physical precedence.

PR #1702 and PR #1703 add disposable reference models for these semantics. They do not modify production crates or prove that the current adapter conforms.

## 6. Snapshot/replay and integration boundary

A full SMS snapshot is not currently demonstrated. The abstract R5 model rejects missing participants and inconsistent cuts, preserves WAIT/IRQ/replay fields and caller-owned RestoreRegistry continuity, but its payloads are fixtures.

R5 must explicitly state that only implemented, validated causal cuts are supported. Other cuts return UnsupportedSnapshot without artifact or partial mutation. The first integrated machine must include CPU/microsequence, bus ledger, memory/mapper, VDP, PSG, WAIT/TW, deadlines/generations, IRQ/NMI/acknowledge, replay log/cursor and effect records at one causal cut.

Host policy is invariant: Slint/WGPU/CPAL/SDL3, VSync, OS scheduling and wall-clock time do not advance or alter virtual time. Any future parallel worker must operate on immutable/versioned inputs and publish results at an owner-authorized boundary.

## 7. Decision criteria and blockers

A candidate may be selected only if the decision record answers all of the following:

1. Which R1 clauses and R2 properties each mechanism implements, and which are unsupported?
2. How does the coordinator calculate A(E) using the complete participant set and exact conversions, and invalidate affected horizons after admission?
3. How are simultaneous events grouped without inventing W06/W07 precedence?
4. How do bus transactions preserve marker prefixes, terminal retry identity, partial effects, failure and explicit recovery?
5. Which operations/devices/profiles have typed boundary provenance, and which remain BlockUnresolved?
6. Which snapshot/replay cuts are actually supported, and how does restore remain atomic?
7. Which decisions are semantic contracts and which are still data-structure choices?
8. What integrated benchmark and compatibility evidence is required before freezing performance-sensitive choices?

Unresolved hardware semantics do not need invented answers to approve an architecture. They must instead be scoped out of the supported operation/profile set and enforced by BlockUnresolved. The following remain inherited constraints: W06/W07 UNKNOWN, W09 candidate-local, FUP-01 PARTIAL, C16 synthetic only, and N02 narrowly bounded.

## 8. Proposed decision path

1. Complete independent adversarial review of the R5-02 and R5-03 reference models.
2. Reconcile R2-T11/T12/R2-B gaps as coverage/composition follow-ups; do not call them closed merely because the R5 models pass.
3. Freeze an explicit supported SMS operation/profile subset with typed provenance and local BlockUnresolved behavior for the rest.
4. Select the gameplay-first first-slice target from a local SMS ROM, recording title, region/revision, profile, ROM SHA-256, scenario and inputs; diagnostic ROMs remain auxiliary fixtures and ROMs/BIOS are not versioned.
5. Compare F against A–E using R1/R2 contract coverage and a post-approval integrated measurement plan; keep the agenda structure and numeric representation open unless a proof selects them.
6. Publish decision-ready ADRs with alternatives, rejected options, evidence, risks, limitations and rollback criteria.
7. Conduct adversarial architecture review and obtain explicit owner approval before any production implementation.

**Historical disposition at comparison time:** F was the preferred candidate to examine next; no architecture had yet been approved. No time type, agenda structure, dispatcher, threading model or microsequencing granularity was selected by this comparison. The owner later approved F as a semantic architecture; current production conditions are in `R5_CLOSEOUT_20261214.md`.

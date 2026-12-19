# ADR BUS-A07-N02 — rejeição da máscara de sete dimensões

**Status:** ACCEPTED BY OWNER — SEVEN-FIELD MASK REJECTED; NINE DIMENSIONS REQUIRED
**Date:** 2026-12-19
**Decision baseline:** `main` `90f29bc5fb07f506cb97278e5824a78bd6fae05f`
**Scope:** hardware identity admission for PSG N02 and any production SMS I/O authorization governed by the current nine-field identity contract.
**Related:** PR #1802; ADR `ADR_BUS_A07_ACTIVE_CONTEXT_AUTHORITY.md`; audit `SMS_N02_MEMORYWRITE_CLOCK_AUDIT_20261219.md`.

## 1. Decision

The owner explicitly **rejects** the operation-local seven-field mask proposed by PR #1802:

`[true, true, true, true, true, true, true, false, false]`

No N02-specific exception is accepted. The following nine dimensions remain mandatory, independently represented and independently evidenced, in this stable order:

1. Board part number.
2. Board revision / assembly identity.
3. Internal silicon revision.
4. I/O ASIC part number.
5. VDP part number.
6. CPU part number.
7. Region / video standard.
8. Clock profile.
9. Active BIOS state.

A field is admissible only when its value is explicit and its own evidence is reviewed as **Accepted**. FACT evidence may satisfy a field within the source's actual scope. OBSERVATION evidence must identify its scenario and exact source revision. HYPOTHESIS and UNKNOWN never satisfy a requirement. Pending or rejected evidence never satisfies a requirement. No field may be inferred from another field, a model name, a generic clock table, an emulator implementation, or absence of a known difference.

## 2. Rationale

The seven-field proposal treated clock profile and active BIOS state as irrelevant to the isolated software-visible N02 register mutation. The owner does not accept that separation as sufficient to admit production hardware. The existing nine-dimensional identity is retained as the minimum admission boundary; convenience or a narrow software test does not justify weakening the hardware identity contract.

The N02 compatibility disposition remains narrow and unchanged: Tone-0 volume-latch/DATA, exact sequence `9F,00,9F,05,9F,0A`, full Z80 I/O addresses `0x9F7E/0x9F7F`, and the documented 12-T-state test stimulus between OUT starts. The accepted event is software-visible I/O-write completion. This does not establish a physical PSG latch edge, /WR edge, clock phase, device timing, general decoder, or other PSG operation.

## 3. Evidence status — candidate MK-2000 / M4J MAIN

The inventory `SMS1_JAPANESE_MK2000_HARDWARE_PROFILE_EVIDENCE_20261217.md` is a candidate inventory, not evidence accepted for a concrete physical unit. Its current status does not satisfy this ADR:

| Required dimension | Current candidate status | Admission |
|---|---|---|
| Board part number `171-5541` | OBSERVATION; pending review | BLOCKED |
| Board revision `837-6418 / M4J MAIN` | OBSERVATION; pending review | BLOCKED |
| Internal silicon revision | UNKNOWN | BLOCKED |
| I/O ASIC `315-5297` | OBSERVATION; pending review | BLOCKED |
| VDP `315-5124` | OBSERVATION; pending review | BLOCKED |
| CPU `Zilog Z0840004PSC` | OBSERVATION; pending review | BLOCKED |
| Region / video `Japan / NTSC candidate` | Mixed FACT + OBSERVATION; composite not fully accepted | BLOCKED |
| Clock profile | UNKNOWN for this board; generic NTSC figures are not board measurements | BLOCKED |
| Active BIOS state | UNKNOWN for a concrete session; ROM metadata is not active-state evidence | BLOCKED |

In particular, do not derive internal silicon revision from board labels or part numbers. Do not derive the board clock profile from nominal CPU specifications or generic NTSC rates. Do not equate BIOS file metadata with the active BIOS state of a concrete session.

## 4. Alternate path — evidence completion, not authorization relaxation

The next permitted path is to complete and review the nine-field evidence record for the exact target unit:

1. Bind the evidence package to a concrete physical unit and its board/assembly identity.
2. Capture and source each board, ASIC, VDP and CPU marking independently; record source locator, source revision, evidence class and review disposition per field.
3. Establish the internal silicon revision from direct, attributable evidence. If it cannot be established, leave it UNKNOWN and keep admission blocked.
4. Establish region/video identity for that unit; split compound claims where the source strength differs.
5. Establish its clock profile from unit-specific measurement or a primary source that unambiguously applies to the exact board/revision. Record tolerance and measurement provenance; do not infer phase, epoch or reset alignment.
6. Establish active BIOS state from the concrete session's boot/configuration provenance. Do not commit or upload BIOS binaries.
7. Have every field reviewed and marked Accepted before any production admission record is considered.

If any field remains UNKNOWN, HYPOTHESIS, Pending or Rejected, the result remains BLOCKED. The evidence work may proceed independently of runtime changes; it must not create a production registry entry by itself.

## 5. Implementation disposition

Inspection of the decision baseline established:

- `SmsMachine::resolve_io_write_authorization` constructs the conservative requirement set with all nine entries `true`.
- The machine-side authorization validation compares the authorization's requirement set against the expected all-nine set and checks that the identity satisfies it.
- `PRODUCTION_REGISTRY` and `PRODUCTION_READ_REGISTRY` in `sun-device-contracts` are empty.
- The structured hardware identity carries all nine fields independently.
- The PSG N02 fixture path is test-only; it is not a production authorization.

This PR hardens the central `sun-device-contracts` production resolvers: both production write and read resolution now reject any requirement mask that does not require all nine dimensions, before registry lookup. A focused unit test distinguishes the accepted all-nine requirement from the rejected seven-field proposal. Partial masks remain representable for test fixtures and untrusted selector values, but cannot authorize production I/O.

No production registry entry is added. The generic requirement-mask type remains a selector description, not evidence or authority; only a reviewed crate-owned record can authorize an operation, and no N02 production record is approved here.

Preserve:
- production `IoRead` and `IoWrite` as `BlockUnresolved`;
- both production registries empty;
- all nine dimensions required for N02;
- owner/generation binding and exact active-context matching;
- serial execution and CHRONOS temporal authority;
- all UNKNOWN values without inference;
- no physical-edge, phase, epoch, divider or microtiming claims;
- no ROM/BIOS binaries or hashes in version control.

## 6. PR #1802 disposition

PR #1802 is rejected as an authorization proposal and must remain unmerged. Its seven-field matrix is not adopted as policy or implementation. This ADR supersedes the proposal's pending decision status. The proposal may be retained in GitHub history for traceability, but it must not be merged as a normative requirement.

## 6A. Documentary evidence dossier

The revision-level documentary investigation is consolidated in [SMS_MK2000_NINE_FIELD_EVIDENCE_DOSSIER_20261219.md](../sms/SMS_MK2000_NINE_FIELD_EVIDENCE_DOSSIER_20261219.md). It corroborates the MK-2000 / M4J MAIN / 837-6418 candidate profile from public board catalogs and source references, but accepts **zero of nine fields for a concrete physical unit**. Internal silicon revision and unit-specific clock profile remain UNKNOWN; active BIOS state remains unverified. The documentary research stage is complete, while physical evidence acquisition and production admission remain BLOCKED. This does not authorize N02 or change the nine-field rule.

## 7. Gates

This decision does not promote any gate:

- G0: PASS (unchanged).
- G1: DEFERRED until an executable SMS runtime.
- G2: PARTIAL / OPEN; hardware admission remains blocked.
- G3: not closed; no executable SMS runtime with composed VDP/PSG clocks.
- G4–G7: NOT RUN.
- SG-1000 remains deferred until SMS is stable.

**Disposition:** seven-field mask rejected; nine dimensions remain mandatory; no production I/O authorization is granted.

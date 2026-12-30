> **Atualização de pré-condição — 30/12/2026:** o runtime SMS V2 e a composição Z80/CHRONOS/VDP existem; a afirmação de que a máquina ainda não está integrada está supersedida. Esta regressão específica de Road Rash continua **NOT RUN** até executar uma ROM local autorizada e registrar o SHA/perfil/trace. A integração do probe 2048-SMS pela PR #2240 não é evidência para Road Rash nem para a semântica Pause/NMI deste teste.

---

# SMS-GAME-REG-001 — Road Rash title-screen regression guard

**Status:** SPECIFIED / BLOCKED FOR EXECUTION — machine SMS V2 is not integrated.
**Priority:** P0 compatibility regression for the first complete SMS vertical slice.
**Primary target:** Sega Master System, Road Rash (SMS).
**Related input path:** physical console Pause → Z80 NMI.
**No ROM binary is stored in this repository.**

## 1. Why this regression is tracked

There are two distinct but related historical observations. They must not be collapsed into one assumed root cause.

### 1.1 SUN V1 symptom and Pause/NMI history

The V1 planning record merged in PR #336 documented this Road Rash symptom as a historical observation:

- The intro/title lettering that should scroll from right to left does not visually progress.
- Music continues while the visual animation appears stuck.
- Repeated Pause presses advance the animation in steps until the menu appears; the game is then playable.
- The record explicitly listed Pause/NMI delivery, frontend F5 pause, frame progression, VDP scanline timing and rendering as separate hypotheses, not conclusions.

The V1 implementation history separately records SMS console Pause as a dedicated, edge-triggered Z80 NMI input (PR #284; later BIOS/pause integration PR #295 and commit `d8c65544f7ac126e7c2ff0cac991d51de194790a`). Its tests cover NMI vector entry and one NMI per press/release cycle. Preserve this behavior as a compatibility baseline; do not reinterpret frontend F5 as console Pause.

**V1 disposition:** the user subsequently confirmed that Road Rash was tested on the V1 build and was working correctly; this confirmation was recorded in the closing discussion of PR #913 on 2026-11-16. The historical observation is therefore **not an open V1 defect**. The exact code PR/commit associated with the corrected V1 behavior has not yet been identified from the available history. Use the latest user-confirmed working V1 build as the compatibility reference when its exact SHA and ROM conditions can be recovered.

### 1.2 MAME Testers MT09493 — independent VDP timing evidence

MAME Testers issue [#09493](https://mametesters.org/view.php?id=9493) records Road Rash SMS hanging while drawing the title logo, with the wrong part of the screen shifted. The report says the regression appeared after the new generatable Z80 core entered MAME (0.267); that was an initial temporal correlation/suspicion, not proof that NMI was the cause.

The merged MAME correction is [PR #15837](https://github.com/mamedev/mame/pull/15837), merge commit `31aa54d2661b9e2c02919f1d69d910702196bb19`. Its one-line code change is in `video/315_5124.cpp`:

- `DISPLAY_CB_HPOS`: **2 → 12**
- The adjacent comment identifies the behavior as Road Rash title scrolling, due to **line counter reload timing**.

**Important interpretation:** the published MAME patch changes a VDP 315-5124 display callback/line-counter reload position. It does not change the Z80 NMI implementation. Therefore, do not label MT09493 as proven to be an NMI bug. The V1 Pause/NMI symptom and MAME's VDP line-counter correction are separate evidence streams that converge on the same game and title-screen failure class.

MAME's value 12 is comparative implementation evidence only. It is **not** a hardware FACT and must not be copied as a V2 constant without independent evidence.

## 2. Evidence classification

| Statement | Class | Basis / limitation |
|---|---|---|
| Road Rash V1 showed stalled title lettering while music continued; repeated Pause presses advanced it | **OBSERVATION** | V1 regression plan merged by PR #336; the exact ROM SHA and execution trace are not recorded there |
| V1 has a dedicated edge-triggered SMS Pause → Z80 NMI path and unit/adapter tests | **FACT about V1 implementation** | PRs #284/#295 and commit `d8c65544...`; not proof of V2 support |
| Road Rash was subsequently confirmed working on a V1 build | **USER-CONFIRMED OBSERVATION** | Closing discussion of PR #913 (2026-11-16); exact V1 SHA/ROM conditions and code-fix PR are not identified here |
| MAME MT09493 reported wrong title-screen shift and hang | **OBSERVATION** | MAME Testers #09493; issue report is emulator regression evidence |
| MAME fixed it by changing `DISPLAY_CB_HPOS` from 2 to 12 for line-counter reload timing | **FACT about MAME source change** | MAME PR #15837 / merge commit above |
| The Z80 core change itself caused the defect | **UNKNOWN** | The issue report suspected correlation; the merged fix is in the VDP device |
| Pause/NMI is required to make the title screen progress | **NOT ESTABLISHED** | Repeated Pause was a symptom/workaround in V1, not an accepted operating requirement |
| MAME's HPos 12 is the physical SMS line-counter reload point | **UNKNOWN** | No independent physical measurement is supplied by this source |

## 3. Required V2 regression scenarios

### RR-SMS-01 — autonomous title progression (primary P0)

- Boot the SMS Road Rash ROM with a fixed SMS profile and deterministic initial state.
- Do not press console Pause, Start, or any mapped NMI input.
- Do not invoke frontend F5 pause/resume.
- Let the intro/title sequence run for a fixed, recorded number of frames.
- Verify that the title logo/lettering scrolls and the sequence reaches its expected next state without input.
- Verify that the title screen does not freeze and that screen regions are not shifted by an incorrect line boundary.
- Record framebuffer checkpoints/hashes and the first divergent frame against the accepted reference capture.

This scenario must fail if the only way to make progress is to press Pause. A manual Pause press is never an acceptable workaround or pass condition.

### RR-SMS-02 — VDP line-counter reload boundary

Capture the VDP callback/reload boundary associated with the title-screen sequence. Record, at minimum:

- scanline and horizontal phase/position in the V2 time coordinate;
- line-counter value before and after reload;
- callback/deadline identity and generation, where applicable;
- VDP display-enable/raster state relevant to the callback;
- CPU-visible VDP reads/writes and their sample/commit boundaries;
- framebuffer region affected by the line transition.

Use the MAME change (2 → 12) to identify a discriminating comparison, not to prescribe the V2 value. The V2 boundary must be established from the SUN evidence matrix, independent tests and, where available, hardware observation.

### RR-SMS-03 — Pause/NMI isolation

- Run a separate deterministic case with one Pause rising edge, a held interval, release, and a second rising edge.
- Verify the existing V1 compatibility contract: one NMI request per press edge, no retrigger while held, and re-arm only after release.
- Capture NMI line/request state, CPU acceptance/sample boundary, PC/stack transition, IFF1/IFF2 and RETN restoration where observable.
- Distinguish console Pause/NMI from frontend F5 pause/resume.
- Confirm that Pause handling does not alter VDP line-counter progression or create a missed/duplicated VDP callback.

This scenario validates input/NMI semantics. It does not substitute for RR-SMS-01 or RR-SMS-02.

## 4. Deterministic trace and comparison protocol

Once the full SMS machine exists, every run must record:

1. SUN V2 commit SHA and toolchain.
2. Road Rash ROM title/revision, file size, SHA-256, region and mapper/profile identification. Keep the ROM local; never commit it or upload it to CI.
3. Exact video profile/ASIC and initial machine state; BIOS selection or direct-boot mode.
4. Input trace, explicitly proving no Pause and no F5 in RR-SMS-01.
5. Frame number and framebuffer hashes at fixed checkpoints.
6. VDP line/reload events, H/V counter observations and CPU-visible VDP I/O boundaries.
7. Z80 PC, relevant architectural/interrupt state, NMI request/acceptance/sample trace and bus transactions at coarse-grained diagnostic boundaries.
8. First divergent timestamp/frame/event, not only the final frozen screenshot.
9. Comparison against the latest validated V1 baseline and a known-good MAME build containing commit `31aa54d2661b9e2c02919f1d69d910702196bb19`. Record exact binary/revision and identical ROM/profile/input conditions. MAME/ares are comparators, not sole hardware authorities.

Instrumentation must not add callbacks per instruction or advance virtual time. Traces are passive observations of events already owned by CHRONOS and the devices.

## 5. Architecture guardrails

- CHRONOS remains the only virtual-time authority. Z80, VDP and NMI transitions must be observed at explicit temporal boundaries.
- NMI publication, CPU sampling/acceptance and any device-side acknowledge/commit remain distinct events. Do not infer their physical order from host call order.
- A VDP line-counter reload callback must not be silently shifted to a convenient HPos to make Road Rash pass. Establish the observable boundary and preserve its profile/phase provenance.
- A simultaneous VDP callback and CPU/NMI observation must retain all tied causes. If physical precedence is unknown, preserve UNKNOWN; do not invent a priority.
- Frontend pause/F5, host frame pacing and wall-clock scheduling cannot modify virtual VDP/Z80 time.
- Do not port MAME's constant 12 directly, copy V1 runtime code, or add a game-specific timing hack.
- The V1 Pause/NMI implementation is a behavioral reference only; V2 must implement the contract independently in Rust/CHRONOS.
- Do not claim this regression fixed until all three scenarios pass in the integrated SMS V2 machine.

## 5.1 First-write implementation contract — VDP temporal foundation

This section is normative for the **first production VDP implementation**, not a later compatibility patch. The Road Rash regression must shape the initial device/time interface so that the known failure class cannot be reintroduced by a frame-driven or input-driven shortcut.

### Required invariants from the first production commit

1. **Independent raster progression:** VDP raster/line-counter state progresses from elapsed virtual machine time under CHRONOS, not as a side effect of CPU instruction completion, frame presentation, Pause/NMI delivery, frontend callbacks, or user input.
2. **Single temporal authority:** the VDP never owns or advances a second free-running machine clock. It participates in CHRONOS using the approved time representation, conversion, phase/epoch and reset semantics for the selected hardware profile. If any required clock/phase evidence is missing, retain UNKNOWN and block the affected integration; do not invent a ratio, phase, epoch, HPos or reset value.
3. **Explicit temporal boundaries:** line transitions, line-counter reload, display callbacks, VBlank/HBlank and interrupt-related transitions must be represented as observable device events/boundaries where the accepted evidence requires them. Do not collapse a line into one opaque frame update when that loses an observable boundary.
4. **CPU/VDP causality:** CPU bus operations that can observe or modify VDP state must synchronize through the approved CHRONOS/bus contract at the required sample/commit boundaries. Instruction duration alone is not a substitute for VDP progression, and host call order is not physical event precedence.
5. **Pause/NMI orthogonality:** console Pause/NMI is an input/interrupt path. It may affect CPU execution according to its own contract but must neither advance, pause, reset, reload nor repair the VDP raster/line counter. Frontend F5 pause/resume is host control and must not alter virtual time.
6. **Simultaneous events:** preserve all causes that share a timestamp. Apply precedence only where supported by accepted evidence; otherwise preserve the tie/UNKNOWN rather than selecting an arbitrary order.
7. **Deterministic continuation:** any pending VDP deadline/callback, line-counter state, phase and generation needed to resume execution must be represented in the device snapshot/restore contract from the first implementation. A device-local snapshot is not proof of composite machine replay.
8. **Passive observability:** traces expose already-scheduled/committed CHRONOS and VDP events without adding per-instruction callbacks, advancing time, or changing execution behavior.

### Minimum tests before the first VDP integration is accepted

- **VDP-TIME-01 — autonomous raster:** advance CHRONOS with no CPU instructions and no input; verify that VDP time/raster advances according to the accepted profile contract. Do not assume a numeric frequency/ratio until its evidence is accepted.
- **VDP-TIME-02 — CPU-independent progression:** compare equal virtual-time intervals reached through different legal CPU execution chunkings; VDP state and event sequence must agree.
- **VDP-TIME-03 — Pause/NMI isolation:** compare runs with no Pause and with isolated Pause rising/held/release edges; at equal virtual timestamps the VDP line-counter/raster progression must be identical unless an independently evidenced CPU-visible VDP write differs.
- **VDP-TIME-04 — line-counter reload:** test reload before/at/after the candidate boundary using a synthetic fixture and explicit event trace. Keep the exact physical boundary UNKNOWN until evidence establishes it. MAME HPos 12 is a comparison probe only, not an expected constant.
- **VDP-TIME-05 — simultaneous boundary:** create a deterministic tie between a VDP line/reload event and a CPU/NMI observation; assert preservation of tied causes and no undocumented precedence.
- **VDP-TIME-06 — snapshot continuation:** snapshot with a pending line/reload event, restore, and verify deterministic continuation, exactly-once event effects and no lost/duplicated callback. Keep device-local and composite-machine claims distinct.
- **VDP-TIME-07 — partition invariance:** reach the same endpoint using one advance and multiple bounded advances; compare VDP state, pending obligations and event trace.
- **RR-SMS-01/02/03:** retain the game-level acceptance scenarios above. Synthetic tests are necessary for early development but do not replace the commercial-game regression once the complete SMS machine and locally held ROM are available.

These tests must be added alongside the first relevant VDP/CHRONOS integration code, not deferred until gameplay testing. Where a test depends on an unaccepted physical boundary or unavailable game ROM, mark it BLOCKED/NOT RUN with the missing evidence identified; never weaken the invariant or mark SKIPPED as PASS.

### Implementation review checklist

Before accepting the first production VDP integration, review the diff for these failure patterns:

- VDP advances only from `step_frame`, CPU instructions, render calls, or Pause/NMI;
- VDP state is recomputed from frame number rather than elapsed CHRONOS time and retained phase;
- line-counter reload is hard-coded to MAME HPos 12 or copied from V1 without accepted evidence;
- a CPU instruction boundary is treated as the VDP boundary without a causal contract;
- Pause/F5 is used as a workaround to force raster progress;
- simultaneous VDP/CPU/NMI events are ordered by insertion order or host call order;
- pending callbacks/deadlines or their generations are omitted from snapshots;
- diagnostic tracing itself changes scheduling or time.

Any such pattern is a blocker, not a follow-up optimization. This contract is about architecture and testability; it does not prescribe an unsupported microtiming value.

## 6. Gate and current status

| Item | Status |
|---|---|
| External MAME regression evidence researched | **PASS — source reviewed** |
| V1 Pause/NMI implementation history identified | **PASS — commits/PRs reviewed** |
| V1 Road Rash disposition | **USER CONFIRMED WORKING — PR #913 discussion** |
| V2 test specification | **SPECIFIED** |
| V2 SMS machine / integrated VDP + Z80 + CHRONOS | **BLOCKED / NOT RUN** |
| Road Rash ROM identity/hash in this campaign | **NOT RECORDED** |
| RR-SMS-01/02/03 execution | **BLOCKED / NOT RUN** |
| MAME HPos 12 adopted as hardware truth | **NO — explicitly prohibited** |

**Release gate:** Road Rash SMS is a mandatory P0 compatibility regression for the first complete SMS V2 vertical slice. It must run without Pause intervention. Failure blocks SMS compatibility acceptance and any release claiming Road Rash support.

Game Gear is a separate future profile. MAME also merged a separate Game Gear correction (PR #15841, commit `00d56f0`) in `video/315_5124.cpp`; do not treat that as proof that the SMS profile is correct or bring GG into the current SMS gate.

## 7. Sources

- SUN V1 history: PR #284 (edge-triggered SMS Pause/NMI), PR #295 (BIOS and Pause integration), commit `d8c65544f7ac126e7c2ff0cac991d51de194790a`.
- SUN V1 Road Rash symptom/investigation plan: PR #336, `docs/architecture/input-per-device-xinput-road-rash-plan.md`.
- MAME Testers [MT09493](https://mametesters.org/view.php?id=9493).
- MAME [PR #15837](https://github.com/mamedev/mame/pull/15837), merge commit `31aa54d2661b9e2c02919f1d69d910702196bb19`.
- MAME source: [315_5124.cpp](https://github.com/mamedev/mame/blob/31aa54d2661b9e2c02919f1d69d910702196bb19/src/devices/video/315_5124.cpp).
- MAME Game Gear companion fix: PR #15841, commit `00d56f0` (future GG scope only).

> **Atualização de estado — 31/12/2026:** a matriz continua sendo o formato normativo de registro, mas o inventário inicial e a afirmação de ausência de máquina SMS integrada são históricos. O runtime executável existe e o probe 2048-SMS foi integrado pela PR #2240. Isso não estabelece compatibilidade geral nem atualiza automaticamente os resultados de Road Rash, Kenseiden ou outros títulos. Cada entrada precisa de execução/revalidação própria no SHA atual e ROM local autorizada.

---

# SUN V2 — game compatibility matrix

**Status:** normative test-record format; initial inventory only
**Scope:** commercial software, homebrew, ports, conversions, translations and hacks
**Current implementation priority:** SMS1/SMS2 and SG-1000 runtime integrated; Game Gear is the next implementation phase. Compatibility evidence remains system/profile-specific.

## 1. Purpose

The matrix turns the product compatibility strategy into reproducible engineering work. It records which software is selected, what behavior it exercises, what was actually tested and what remains unknown.

It is not a promise of universal compatibility and does not authorize implementation outside the current roadmap/gates.

## 2. Identity and provenance

Every test artifact must be identified by bytes and execution context, not only by its display name.

Required fields:

| Field | Meaning |
|---|---|
| Test ID | Stable project identifier, e.g. `SMS-GAME-0001` |
| Title / artifact name | Game, demo, test ROM, port or hack name |
| Artifact class | Commercial, unlicensed, homebrew, port, conversion, translation, hack, diagnostic |
| ROM SHA-256 | Exact file identity; mandatory before an execution result is accepted |
| File size | Exact byte size |
| Base ROM / patch provenance | For patched artifacts, base SHA-256 and patch identity/hash when known |
| System | SG-1000, SMS, GG, MD, CD, 32X, etc. |
| Region / board / ASIC profile | Exact profile; do not infer from title name alone |
| Mapper / cartridge hardware | Detected/declared mapper and special hardware |
| BIOS / firmware | Exact identity/hash or explicit absence |
| Inputs | Deterministic input trace or scenario description |
| Expected behavior | Observable gameplay, video, audio, register or bus outcome |
| Evidence | Primary source, diagnostic, reference emulator SHA, capture or issue |
| Result / status | Controlled vocabulary in §5 |
| First divergence | First frame/event/address/operation where output differs |
| Limitations | Unknowns, unavailable reference, unsupported path or untested scope |

ROMs and BIOS files remain local. Never commit, attach to CI or publish copyrighted ROM/BIOS binaries. Public test metadata and scripts may be committed when legally appropriate.

## 3. Initial compatibility inventory

Only entries with evidence in current SUN documentation are populated. The inventory intentionally does not invent a large title list before ROM identity and test conditions are established.

| Test ID | Target | Artifact | Purpose / required behavior | Priority | Current status | Evidence / limitation |
|---|---|---|---|---|---|---|
| SMS-GAME-0001 | Master System | Road Rash (SMS) | Autonomous title progression; VDP line-counter/reload behavior; separate Pause/NMI validation | P0 | SPECIFIED / BLOCKED FOR EXECUTION | [SMS_GAME_COMPATIBILITY_REGRESSIONS.md](SMS_GAME_COMPATIBILITY_REGRESSIONS.md). ROM SHA/profile still need recording; integrated SMS V2 machine not available. |
| SMS-DIAG-0001 | Master System / SMS1 profile | SmsVdpTest v1.31 | Discriminating VDP tests for counters, IRQ, status, TH, scroll, CRAM and sprite behavior | P0/P1 by test subset | SPECIFIED / NOT REEXECUTED ON CURRENT SHA | [VDP_OBSERVABLE_BOUNDARIES.md](../architecture/VDP_OBSERVABLE_BOUNDARIES.md). Test ROM and subset hashes/conditions must be recorded before execution. |
| SMS-KR-0001 | SMS / Samsung Gam*Boy regional software | Korean mapper and Korean multi-cartridge catalog | Exercise bank selection and register decode across 11 Korean multicart variants | P1 | IMPLEMENTED / GAMEPLAY VALIDATION PER ROM | [SMS_REGIONAL_SYSTEMS_AND_KOREAN_PLATFORM_PLAN_20261226.md](../architecture/SMS_REGIONAL_SYSTEMS_AND_KOREAN_PLATFORM_PLAN_20261226.md) and [sms-memory README](../../crates/sms-memory/README.md). CRC classification is not physical board identity. |
| SG-DIAG-0001 | SG-1000 | Synthetic SG-1000 machine fixture | Boot, TMS9918A frame, VBlank IRQ, PSG capture, snapshot/restore determinism | P0 | AUTOMATED MACHINE TESTS INTEGRATED | [sg1000-machine](../../crates/sg1000-machine/). Synthetic fixture does not establish commercial-game compatibility. |

No other game is promoted into the initial inventory without a source, reproducible artifact identity and a clear compatibility question.

## 4. Selection strategy

Grow the corpus by adding software that contributes a distinct behavior or compatibility value.

### 4.1 SMS1/SMS2 and regional SMS

Prioritize representative software and regression cases across SMS1, SMS2, regional profiles, Korean mapper families and SRAM variants. The Samsung Gam*Boy is documented as a Korean SMS-family variant, not a separate Nintendo Game Boy implementation.

### 4.2 SG-1000

Maintain a separate corpus for standard cartridges and special RAM mappings (The Castle, Othello and supported Taiwan adapter profiles), video standards, TMS9918A modes, VBlank IRQ, PSG and input. Do not merge SG-1000 results into SMS acceptance.

### 4.3 SMS first

Prioritize:
- representative commercial games that exercise the standard SMS machine;
- games that expose Z80 instruction/interrupt behavior required by gameplay;
- mapper and SRAM variants demonstrated by target ROMs;
- VDP counters, status reads, raster/scroll changes, sprites and IRQ behavior;
- PSG behavior and later Japanese SMS/YM2413 cases;
- controllers, Pause/NMI and other peripherals;
- known regressions and games with reproducible failures.

### 4.4 Contemporary ecosystem

After the SMS base is stable, include:
- homebrew and technical demos;
- ports and conversions from other systems;
- unlicensed releases;
- translations and hacks;
- modern releases that exercise unusual mapper, video, audio or timing behavior.

A candidate is selected because it adds a meaningful test or user-facing compatibility outcome, not merely because it is unusual.

### 4.5 Future systems

Game Gear is the next authorized platform and requires its own profile and compatibility inventory. Mega Drive/Genesis, Sega CD and 32X remain phase-gated. Do not mix system-specific hardware behavior into SMS or SG-1000 acceptance corpora. Do not mix system-specific hardware behavior into the SMS acceptance corpus.

## 5. Status vocabulary

Use these exact states and do not collapse them:

- `NOT SELECTED`: candidate not yet prioritized.
- `SELECTED`: accepted into the planned corpus; execution not implied.
- `SPECIFIED`: scenario and expected observation are documented.
- `BLOCKED`: cannot run because a required implementation, fixture, source or environment is unavailable.
- `NOT RUN`: no execution has occurred.
- `RUNNING`: execution currently underway.
- `PASS`: declared criteria passed at the exact recorded SHA/profile/ROM.
- `FAIL`: declared criteria failed; include first divergence and reproduction.
- `PARTIAL`: only explicitly named scenarios/segments passed.
- `NOT COMPARABLE`: no semantically equivalent counterpart or result exists.
- `UNKNOWN`: evidence is insufficient to classify the behavior.

A title-level PASS is allowed only when its declared acceptance scope is complete. Passing the boot test does not mean the game is playable or completable.

## 6. Required scenario record

For each execution, append a record with:

```yaml
test_id: SMS-GAME-0001
run_id: <stable-run-id>
sun_commit: <full-sha>
build_profile: <debug-or-release-and-features>
toolchain: <rustc-and-target>
system: SMS
hardware_profile: <board-revision-region-vdp-asic>
rom:
  title: <title>
  revision: <revision-or-unknown>
  size_bytes: <integer>
  sha256: <64-hex>
  artifact_class: <commercial-homebrew-port-hack-diagnostic>
  base_rom_sha256: <optional>
  patch_sha256: <optional>
bios:
  present: <true-or-false>
  sha256: <hash-or-null>
inputs:
  scenario: <description>
  trace_sha256: <hash-or-null>
observation:
  expected: <observable>
  actual: <observable>
  first_divergence: <frame-event-address-or-null>
references:
  - name: <emulator-or-source>
    revision: <full-sha-or-document-revision>
    role: <comparison-only-or-primary-source>
result: <PASS-FAIL-PARTIAL-BLOCKED-NOT-RUN-NOT-COMPARABLE-UNKNOWN>
limitations:
  - <explicit-limit>
```

This is a schema example, not a test result. Replace placeholders and never commit private ROM data.

## 7. Comparison and acceptance rules

- Compare equivalent system, region, board/ASIC profile, BIOS, mapper, ROM bytes, initial state and input sequence.
- Record each reference emulator's full SHA and relevant core/frontend configuration.
- Capture the first divergence, not only a final screenshot or subjective impression.
- A reference emulator is a comparator, not the acceptance oracle by default.
- If references disagree, investigate source lineage and the hardware question; do not vote.
- A matching framebuffer does not prove audio, bus, interrupt or internal state correctness.
- A passing synthetic test does not prove a commercial game is playable.
- A successful boot does not prove a full playthrough.
- A compatibility exception must be scoped to the affected profile/title and have a reopening trigger.

## 8. Integration with CI

- CI may run synthetic ROM fixtures and project-authored tests.
- Do not place copyrighted ROMs/BIOS in the repository or CI artifacts.
- Local ROM campaign results may be summarized as metadata/log digests without uploading the ROM.
- A test is tied to the exact SUN commit SHA, ROM SHA-256, profile and input trace.
- Changes to a CPU/device contract must run the relevant discriminating corpus subset and focused regressions under risk-proportional governance.
- Do not execute every emulator or every game on every documentation or code commit.

## 9. Relationship to existing SMS regressions

The existing [Road Rash regression guard](SMS_GAME_COMPATIBILITY_REGRESSIONS.md) remains the detailed P0 case. It separates autonomous title progression, VDP line-counter reload and Pause/NMI isolation. This matrix indexes it; it does not duplicate or weaken its acceptance criteria.

The VDP boundary inventory in [VDP_OBSERVABLE_BOUNDARIES.md](../architecture/VDP_OBSERVABLE_BOUNDARIES.md) remains the current technical source for the SMS1 software-observable VDP boundaries and their limitations.

# SUN V2 — reference emulator research policy

**Status:** owner-authorized research policy, documented 12/12/2026  
**Purpose:** select, pin and interpret external emulator implementations as comparative engineering references  
**Precedence:** complements the validation policy and product strategy; does not alter hardware FACT classifications, gates or implementation authorization.

## 1. Why SUN studies other emulators

The SUN project studies mature Sega emulators to understand:

- hardware and software compatibility coverage;
- subsystem decomposition and ownership;
- CPU/device synchronization strategies;
- VDP, audio, mapper and peripheral behavior;
- state serialization and replay design;
- debugging, tracing and regression techniques;
- performance trade-offs and known compatibility exceptions.

The goal is to learn from implementation experience, identify discriminating tests and avoid repeating known engineering mistakes. It is not to copy another emulator's architecture or to adopt its output as hardware truth.

## 2. Evidence hierarchy

Use sources in this order:

1. official hardware manuals, service manuals, schematics and primary technical documentation;
2. reproducible ROM tests, measurements and well-described software-visible observations;
3. independently developed reference implementations, pinned to exact revisions;
4. issue reports, test databases and community reverse engineering, with provenance;
5. secondary summaries, used only as navigation to stronger evidence.

A source-code statement proves what that revision of that emulator does. It does not prove that the original console behaves identically.

Two implementations agreeing on an output establishes an **OBSERVATION of agreement** under the tested configuration. It does not prove a physical edge, clock phase, WAIT source or internal acceptance point. Do not use majority vote.

## 3. Current reference ecosystem

The table is a research routing guide, not a claim that every system/profile/ROM has been validated in every emulator.

| Reference | Relevant Sega coverage (as documented) | Best use in SUN | Limits / cautions |
|---|---|---|---|
| **MAME** | Sega 8/16-bit systems and arcade hardware through individual drivers/devices; inspect exact driver and revision per target | Independent implementation comparison, device-level source history, regressions and edge-case investigation | Broad coverage does not mean every title or profile is complete. MAME-derived code exists in other projects, so independence must be assessed per subsystem. |
| **ares** | SG-1000, Master System/Mark III, Game Gear, Mega Drive/Genesis, Mega CD and 32X are listed in the project ecosystem | Broad Sega-family cross-check; architecture and device implementation study; compatibility database and regression comparisons | Project explicitly values clarity/preservation and documents trade-offs that can cost speed. A supported-system label is not a per-game PASS. Check its current compatibility table and exact revision. |
| **Mesen2 (SourMesen upstream)** | Master System and Game Gear in the archived Mesen2 2.1.1 repository | SMS/GG comparative behavior, debugger/trace workflow and implementation cross-check | The upstream repository is archived around 2.1.1. Its README does not establish Sega CD, 32X or Mega Drive coverage. Treat forks advertising additional cores as separate projects until their source/revision is audited. |
| **Genesis Plus GX** | SG-1000, Master System/Mark III, Game Gear, Mega Drive/Genesis and Sega CD | Sega 8/16-bit compatibility, mapper/peripheral handling, PSG/FM, CD behavior and software regression comparison | Does not support 32X. Main core license is non-commercial; do not copy code into SUN. Some portions have MAME provenance, reducing independence for those portions. |
| **PicoDrive** | Mega Drive/Genesis, Sega CD and 32X, plus additional Sega compatibility modes depending on build | Specialist 32X and Sega CD comparison; SH-2, 32X VDP/PWM and title-specific behavior | Its own project documentation prioritizes speed and does not claim absolute accuracy. Use as a specialist comparator, not sole oracle. |
| **Gearsystem / other focused SMS references** | System-specific coverage varies by project and revision | Targeted SMS/GG compatibility, test harness comparison and implementation alternatives | Pin exact revision and establish actual system/profile support before assigning a role. |

### 3.1 Coverage correction and scope boundaries

The Sega coverage matrix must distinguish systems rather than say that an emulator “covers the whole project”.

- ares is currently the broadest single comparator in this set for the planned Sega family, including 32X.
- Genesis Plus GX is valuable across SG-1000 through Sega CD, but **not 32X**.
- The archived SourMesen Mesen2 upstream is relevant to SMS/Game Gear; it is not a Sega CD or 32X reference. A separate fork or branch advertising Genesis support must be identified and audited independently.
- PicoDrive is the dedicated additional 32X comparison target.
- MAME remains useful for independent driver/device behavior and issue history, but support must be confirmed at the exact driver/profile level.

This matrix is a research plan. It does not expand the current SMS-first implementation scope.

## 4. Pinned research baseline — 12/12/2026

Every audit must pin a complete SHA, not just a moving branch name.

| Project | Repository | Inspected revision | Commit date | Role |
|---|---|---|---|---|
| Genesis Plus GX | https://github.com/ekeeke/Genesis-Plus-GX | `2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0` | 2026-11-11 | Detailed Sega 8/16/CD audit |
| ares | https://github.com/ares-emulator/ares | `99a40a48677075c4b6b120ef69c656fe48fbed98` | 2026-12-02 | Broad Sega-family comparator |
| MAME | https://github.com/mamedev/mame | `8049e6195ea0cdf1b82da4e9945fd5f76e833f9d` | 2026-12-12 | Independent driver/device comparator |
| PicoDrive | https://github.com/notaz/picodrive | `91a378c503e3ae7fa1966b19b55b18f234b98f60` | 2026-11-22 | 32X/CD specialist comparator |
| Mesen2 upstream | https://github.com/SourMesen/Mesen2 | `fabc9a62174f8734a113df6d244f5539ef6b8fcf` | 2025-07-15 | SMS/GG comparator; archived upstream |

These pins are an audit baseline, not permanent recommendations. Re-pin when a new revision is material to a specific investigation and preserve the old SHA in the relevant record.

## 5. How to run a comparative investigation

For each question:

1. State the exact hardware question or game-visible symptom.
2. Identify the target system, board/ASIC revision, region and configuration.
3. Identify the expected observation and what outcomes distinguish the competing hypotheses.
4. Select the smallest set of emulators that actually implement the relevant system and behavior.
5. Pin each emulator SHA, build configuration and frontend/core version.
6. Record ROM title/revision, size and SHA-256; keep copyrighted ROMs/BIOS out of the repository and CI.
7. Fix initial state, BIOS, mapper, region, inputs, frame count and relevant options.
8. Capture the same observable: CPU state, memory, I/O result, VDP status/counter, framebuffer, audio stream or first divergence.
9. Record output, first divergent frame/event, logs and reproduction command.
10. Classify each result as FACT about source, OBSERVATION, HYPOTHESIS/INFERENCE or UNKNOWN.
11. Check code lineage before treating two implementations as independent.
12. Decide whether the evidence changes implementation, a test, compatibility priority or only a documented UNKNOWN.

Do not run every emulator for every commit. Use references when an impasse, regression, game incompatibility or material architectural question justifies it.

## 6. Independence and provenance

- Record known code ancestry, imported components and shared algorithms.
- Genesis Plus GX explicitly credits some portions to Nicola Salmoria and the MAME team. Therefore, agreement between GPGX and MAME is not automatically independent for those portions.
- ares is a descendant of higan/bsnes; record relevant lineage when comparing shared components.
- If two references share code or a design lineage, treat their agreement as correlated evidence.
- A third implementation is useful only if it contributes an independent observation or a different failure mode.
- Do not infer physical truth from the number of emulators that agree.

## 7. Licensing and code-reuse boundary

Researching behavior, architecture and public documentation is distinct from reusing source code.

- Genesis Plus GX's main license prohibits sale and use in a commercial product or commercial activity and imposes source redistribution conditions for modified source. Its repository also contains separately licensed components. **Do not copy, translate or port GPGX source into SUN.**
- Mesen2 is GPL-3.0; do not copy or derive SUN implementation code from it without a separate license decision.
- Check MAME, ares, PicoDrive and each dependency's exact license before any code reuse. Never assume the repository's top-level license covers every bundled component.
- The default SUN method is clean-room implementation from hardware documentation, contracts and independently designed tests. Comparative study may inform questions and tests, not source transplantation.
- Any proposed reuse requires a file-level provenance and license review before it enters a branch.

This section is an engineering guardrail, not legal advice.

## 8. Required audit record

Every substantive emulator audit should record:

- project, repository URL, pinned SHA, commit date and inspected files;
- systems/profiles and features actually covered;
- architecture and subsystem ownership;
- timing/synchronization model and what is observable;
- CPU, memory, mapper, VDP, audio, interrupt and peripheral behavior relevant to the question;
- state/save/replay scope;
- known compatibility limitations and title-specific exceptions;
- code lineage and license;
- exact findings classified FACT/OBSERVATION/HYPOTHESIS/UNKNOWN;
- implications for SUN and what must not be inferred;
- sources and reproduction details.

See [Genesis Plus GX technical audit](GENESIS_PLUS_GX_TECHNICAL_AUDIT.md) for the first detailed record.

## 9. Sources

- [ares official repository](https://github.com/ares-emulator/ares) and [official compatibility table](https://ares-emu.net/compatibility/).
- [MAME repository](https://github.com/mamedev/mame).
- [Mesen2 upstream repository](https://github.com/SourMesen/Mesen2).
- [Genesis Plus GX repository](https://github.com/ekeeke/Genesis-Plus-GX), [README](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/README.md) and [LICENSE](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/LICENSE.txt).
- [PicoDrive repository](https://github.com/notaz/picodrive).
- [Libretro Genesis Plus GX core documentation](https://docs.libretro.com/library/genesis_plus_gx/), including the explicit 32X exclusion.

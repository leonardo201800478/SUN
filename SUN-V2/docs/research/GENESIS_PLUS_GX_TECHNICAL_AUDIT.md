# SUN V2 — Genesis Plus GX technical audit

**Audit date:** 12/12/2026
**Repository:** https://github.com/ekeeke/Genesis-Plus-GX
**Pinned revision:** `2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0`
**Commit date:** 2026-11-11
**Language:** C
**Purpose:** comparative source/architecture research; no code reuse and no change to SUN gates.

## 1. Executive result

Genesis Plus GX (GPGX) is a valuable software reference for the Sega 8/16-bit family and Sega CD. Its documented coverage includes SG-1000, Master System/Mark III, Game Gear, Mega Drive/Genesis and Sega CD. It does **not** support 32X.

Its value to SUN is the breadth of compatibility work, the explicit handling of multiple Sega hardware profiles, mapper and peripheral exceptions, and its long-lived VDP/audio/CD implementation. It is a comparative implementation, not a physical hardware oracle and not a CHRONOS architecture template.

**Licensing is a hard constraint:** the main GPGX license prohibits sale and use in a commercial product/activity. SUN must not copy, translate or port its source into the Rust V2 codebase. Study public behavior and architecture only; implement independently from primary sources and SUN contracts.

## 2. Scope and compatibility claims

The pinned README describes GPGX as a Sega 8/16-bit emulator focused on accuracy and portability, derived from Genesis Plus by Charles MacDonald and heavily modified. It claims compatibility with released software for Genesis/Mega Drive, Sega/Mega CD, Master System, Game Gear and SG-1000, including unlicensed/pirate known dumps and backwards-compatibility modes.

Treat that as the project's own broad compatibility claim, not as an independently verified 100% playthrough result. Its compatibility documentation and caveats must be read per system and title. A supported system is not proof that every game/profile is complete.

Libretro's core documentation explicitly states that 32X games are not supported. Therefore:
- GPGX is a reference through Sega CD for the documented systems;
- it is not the SUN 32X comparator;
- ares, MAME and PicoDrive remain the relevant additional 32X references, each with its own limits.

## 3. Source organization and architecture

The codebase is organized around a shared C emulation core plus platform/front-end ports (GameCube/Wii, libretro, SDL and other integrations).

Relevant source map at the pinned revision:

| Path | Role observed in source |
|---|---|
| `core/system.c` | System lifecycle, frame/scanline execution paths and system-level coordination |
| `core/genesis.c` | Genesis/console initialization, system mode selection and 68K/Z80 coordination |
| `core/memz80.c` | Z80 memory and I/O port dispatch |
| `core/vdp_ctrl.c` | VDP control, data, DMA and timing-related state |
| `core/vdp_render.c` | Rendering pipeline and output composition |
| `core/z80/z80.c` | Z80 CPU implementation |
| `core/sound/psg.c` | SN76489-compatible PSG model and timestamp synchronization |
| `core/sound/sound.c` | Audio integration/mixing |
| `core/sound/opll.c` | YM2413/OPLL path |
| `core/io_ctrl.c` | Controller and I/O register behavior |
| `core/cart_hw/sms_cart.c` | SMS/Mark III cartridge mapper and special hardware handling |
| `core/state.c` | Save/load state serialization |
| `core/mem68k.c` and related CPU files | 68000 memory mapping and execution support |
| `core/cd_hw/` | Sega CD devices and subsystem logic |

This separation is useful as an inventory and navigation aid. It does not imply that SUN should copy the same boundaries or C-level interfaces.

## 4. Timing and CPU/device synchronization

### 4.1 Frame and scanline execution

In the inspected `core/system.c` path, `system_frame_sms()` is structured around line-by-line execution. The broader system paths maintain counters such as `mcycles_vdp`, and the Genesis path advances the 68K and Z80 toward scanline/frame boundaries.

The Z80 execution interface is `z80_run(cycles)`. In the inspected implementation it runs CPU instructions; the caller's requested cycle budget should not be assumed to be an exact arbitrary-instruction suspension point. An instruction may cross the requested coarse boundary depending on the core's execution model.

**Classification:** FACT about the pinned source structure; not a statement about the original hardware's physical event ordering.

### 4.2 No CHRONOS-equivalent causal transaction model found in the inspected path

The reviewed execution path does not expose the full SUN CHRONOS contract as one explicit model with:
- a global safe-horizon/admission authority A(E);
- participant-owned deadlines with identity/generation;
- a global causal event ledger;
- suspended/resumable bus transactions with distinct sample and commit;
- a per-operation irreversible-effect boundary;
- a snapshot of a complete pending causal queue and in-flight transaction lifecycle.

This is a bounded source audit, not a proof that no similar mechanism exists anywhere in every platform branch. Do not describe GPGX as having no timing sophistication; it has substantial device-specific timing logic. The narrower finding is that the reviewed path is not the same explicit architecture as SUN's proposed temporal contracts.

**SUN implication:** use GPGX to compare device behavior and compatibility. Do not import its scheduler or frame loop as CHRONOS design evidence.

## 5. I/O dispatch and timestamp behavior

The inspected `core/memz80.c` port dispatch demonstrates different timestamp interfaces:

- PSG writes call `psg_write(Z80.cycles, data)`.
- FM writes call `fm_write(Z80.cycles, port, data)`.
- I/O writes call `io_z80_write(..., Z80.cycles + offset)`.
- VDP data/control writes call functions such as `vdp_z80_data_w(data)` and `vdp_z80_ctrl_w(data)`, whose interfaces in this call path do not explicitly carry the same timestamp argument.

The function call site is not automatically the physical device acceptance edge. Timestamped audio interfaces show how the implementation synchronizes those models; they do not prove the physical latch instant.

**Classification:** FACT about the pinned source interfaces; UNKNOWN about the corresponding physical acceptance edges unless established independently.

## 6. PSG and FM

The pinned `core/sound/psg.c` contains:
- `psg_write(clocks, data)`, which updates the PSG model to the supplied timestamp before applying the write;
- `PSG_MCYCLES_RATIO = 15 * 16`, reflecting the software model's clock conversion;
- a clock alignment/quantization step when advancing the internal PSG clock;
- discrete/integrated PSG configuration paths selected by system/profile logic.

This is a useful reference for timestamp-driven audio synchronization and profile-specific configuration. The ratio and rounding are facts about this implementation, not proof of the SMS1 chip's physical write-acceptance edge.

The project also includes a YM2413/OPLL path and YM2612 support for Mega Drive. Japanese SMS/YM2413 behavior is relevant to SUN's later FM phase, but must be researched against the correct Japanese SMS profile, chip, routing and clock evidence. Do not promote GPGX's configuration defaults to hardware FACT.

## 7. VDP behavior and profiles

GPGX contains substantial VDP logic for:
- SMS/Mark III and Game Gear;
- Genesis/Mega Drive modes;
- backwards compatibility paths;
- raster, H/V timing, interrupts, DMA, FIFO and mid-frame state changes.

The codebase includes separate behavior paths and title/profile exceptions. These are useful candidate test cases and implementation observations. They must not be generalized across SMS1, SMS2, Mark III, Game Gear and Genesis VDP variants.

A function call, callback position or internal counter in GPGX is a software implementation boundary unless corroborated by primary documentation or independent measurement. In particular, do not copy GPGX constants or event order into SUN solely because a game works in GPGX.

## 8. Cartridge, mapper and compatibility database

The inspected `core/cart_hw/sms_cart.c` contains a broad cartridge initialization and mapper path, including:
- CRC-based game identification and per-title entries;
- Sega and Codemasters mapper behavior;
- Korean and other regional/unlicensed mapper variants;
- SRAM/RAM handling;
- EEPROM and special cartridge hardware paths;
- title-specific configuration/compatibility exceptions.

This makes GPGX valuable for discovering software that exercises mapper or cartridge edge cases. Its game database is a source of test candidates, not an authoritative hardware specification.

For SUN, each candidate must be independently described by ROM SHA-256, mapper/profile, observed behavior, primary source where available and a discriminating test. Never copy the database or code into SUN.

## 9. Sega CD subsystem

GPGX contains a dedicated `core/cd_hw/` implementation with the Sega CD subsystem and its devices (including CD command/drive, controller/data path, graphics, PCM and memory resources).

Use it as a comparative source for:
- device decomposition and state ownership;
- 68K/sub-CPU synchronization;
- CDC/CDD behavior;
- PCM and memory interactions;
- save-state boundaries and CD media state.

Sega CD is outside SUN's current SMS implementation scope. This audit does not establish readiness to implement it and does not replace primary Sega CD documentation or the ECMA-130 standard where applicable.

## 10. Save-state and restore scope

The inspected `core/state.c` serializes system-specific RAM, I/O registers, VDP context, audio context and cartridge state. Device-specific context routines serialize their own internal state.

The inspected public save-state path does not demonstrate a SUN-style serialized global causal queue containing arbitrary in-flight, suspendable bus transactions with sample/commit/irreversibility state. Do not infer arbitrary-instant bus transaction restoration from the presence of save states.

For SUN, compare state semantics only after defining the exact save boundary, pending events, transaction identity, applied effects and replay guarantees.

## 11. Compatibility caveats and profile separation

GPGX documentation and source contain system and title-specific caveats. Relevant categories include:
- Japanese Mark III/SMS1 behavior versus export SMS profiles;
- SMS2/Game Gear extended display compatibility;
- BIOS-dependent or backwards-compatibility scenarios;
- mapper and special cartridge exceptions;
- regional timing differences;
- Sega CD media/drive state and subsystem interactions.

Do not collapse profiles merely because the software title or marketing system name is the same. The SUN matrix must identify board/ASIC revision and region where known.

## 12. Code lineage and independence

The GPGX top-level license explicitly credits portions to Nicola Salmoria and the MAME team. This creates a provenance dependency for some code paths.

Therefore:
- agreement between GPGX and MAME is not necessarily independent for code with shared ancestry;
- identify the exact subsystem/file before treating a comparison as independent;
- triangulate with ares, PicoDrive, Mesen2 where supported, primary documentation and discriminating tests;
- never resolve physical UNKNOWNs by majority vote.

## 13. License and clean-room rule

The main GPGX license states that redistribution may not be sold or used in a commercial product/activity and that modified-source redistributions must include complete corresponding source, subject to its conditions. The repository contains additional components under separate licenses (including LGPL, BSD, CC0 and other notices).

**SUN rule:** GPGX is a read-only research/reference target. Do not copy, translate, port, mechanically rewrite or derive SUN source code from it. Do not add it as a dependency. Before any contemplated reuse of a component, perform a file-level license/provenance review and obtain appropriate legal authorization. This audit is not a legal opinion.

## 14. Findings for SUN

| Finding | Class | SUN disposition |
|---|---|---|
| GPGX covers SG-1000, SMS/Mark III, GG, MD and Sega CD in its documented scope | FACT about project documentation | Retain as reference candidate; validate per exact core build/system |
| GPGX does not support 32X | FACT about Libretro core documentation | Do not assign it a 32X reference role |
| GPGX has a broad C core with platform ports and system/device-specific modules | FACT about pinned source tree | Useful architectural inventory, not a template |
| GPGX uses line/frame-oriented coordination and timestamped subsystem calls in inspected paths | FACT about pinned source | Compare outputs; do not treat as CHRONOS or physical timing proof |
| PSG writes advance a timestamped software PSG model using a 240-unit ratio/alignment | FACT about pinned source | Candidate comparative behavior; physical latch edge UNKNOWN |
| VDP write interfaces in inspected call path do not all carry explicit timestamps | FACT about pinned source interfaces | Do not equate call order with device acceptance time |
| GPGX save states cover device/system context | FACT about pinned source | Does not establish SUN's arbitrary in-flight transaction snapshot semantics |
| GPGX compatibility claims prove 100% physical compatibility | NOT ESTABLISHED | Do not repeat as SUN claim |
| GPGX/MAME agreement is always independent | FALSE / not established | Check source lineage per subsystem |
| GPGX code can be incorporated into SUN | PROHIBITED by current project policy/license constraints | Clean-room implementation only |

## 15. Reproduction and follow-up

Pinned source URLs:

- [Repository at pinned SHA](https://github.com/ekeeke/Genesis-Plus-GX/tree/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0)
- [system.c](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/core/system.c)
- [memz80.c](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/core/memz80.c)
- [psg.c](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/core/sound/psg.c)
- [sms_cart.c](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/core/cart_hw/sms_cart.c)
- [state.c](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/core/state.c)
- [LICENSE.txt](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/LICENSE.txt)
- [Libretro core documentation](https://docs.libretro.com/library/genesis_plus_gx/)

This is a static source audit. No ROM execution, timing capture or differential run is claimed by this document. The existing SUN PSG differential protocol remains NOT RUN until executed and recorded separately.


## 16. SDL2 standalone port: research harness suitability

The pinned upstream contains `sdl/Makefile.sdl2`, `sdl/config.c` and `sdl/sdl2/main.c`. This is enough to identify a buildable SDL2 frontend target, but the upstream `sdl/README.txt` explicitly describes the SDL port as very basic and unstable, intended for core debugging on Windows rather than end-user distribution. It recommends the libretro port for end users.

**Disposition:** use the SDL2 target only as a disposable research/build harness if its pinned build is reproducible. Do not treat it as a stable desktop frontend or as the SUN runtime. The Makefile's existence does not prove every host platform or CI environment is supported.

### 16.1 OPLL build and runtime selection

At the pinned revision:

- `sdl/Makefile.sdl2` defines `HAVE_OPLL_CORE`, so the optional Nuked OPLL implementation is compiled into this target.
- `sdl/config.c` defaults `config.ym2413 = 2` (AUTO) and `config.opll = 0`.
- In `core/sound/sound.c`, `config.opll != 0` selects the Nuked OPLL path; `config.opll == 0` selects the alternate `YM2413Init/YM2413Update` implementation.
- `config.ym2413 = 1` forces YM2413 enabled; `config.ym2413 = 0` disables it. AUTO is profile/game detection and must not be confused with a forced Japanese SMS configuration.

For a future Japanese SMS FM experiment, the disposable harness should record the exact system/region profile and explicitly set both the YM2413 enable policy and OPLL core. Run the alternate OPLL implementations as separate configurations; never collapse them into one generic “Genesis Plus GX” result.

For PSG-only R4-N02 experiments, disable YM2413 and preserve the same PSG ROM fixture and profile across references. The OPLL selection must not be allowed to contaminate a PSG-only result.

### 16.2 Observable PCM extraction path

The pinned source exposes a useful internal path:

1. `core/sound/psg.c` advances PSG state to the supplied clock timestamp in `psg_write(clocks, data)`. Its transition deltas are accumulated into `snd.blips[0]`.
2. `core/sound/sound.c` advances the PSG and optional FM generator to the frame boundary. FM output is also converted to timestamped deltas in the same Blip stream.
3. `core/system.c:audio_update` calls `sound_update(mcycles_vdp)`, then reads the mixed PSG/FM Blip stream through `blip_read_samples` (or `blip_mix_samples` when other sound streams are present).
4. The same function subsequently applies the optional low-pass filter / EQ and mono conversion.
5. The SDL2 frontend calls `audio_update(soundframe)` and copies those samples to its SDL audio buffer.

The Blip API returns signed 16-bit stereo samples and has a caller-selected output sample rate. `audio_set_rate` configures the Blip input rate from the emulated master-clock/frame-rate model and the output rate from the frontend's requested sample rate. Therefore, do not label a hard-coded rate as an intrinsic GPGX PSG rate without recording the frontend configuration.

**Capture candidate:** instrument a disposable build immediately after `blip_read_samples` and before host filtering, with the FM path disabled for PSG-only fixtures. Alternatively capture the `audio_update` output with all optional filters/EQ/mono disabled and document that exact boundary. The first option is preferable for separating chip-model resampling from host-facing audio filters.

This source inspection establishes a candidate capture point, not a completed PCM capture. The runner still needs to prove headless ROM execution, deterministic frame advancement, reset state, exact sample count, and a timestamp relation to the first controlled PSG write.

### 16.3 Minimum validation sequence

1. Pin the full source commit and record the Makefile/config/source blob identities.
2. Compile the SDL2 target in a disposable worktree; do not patch the upstream repository.
3. Confirm the exact system and region profile, BIOS policy, PSG type, YM2413 enable state, OPLL core, output sample rate, filter/EQ/mono settings and frame-rate input.
4. Run the existing SUN `tone-period 254` and `volume-data` fixtures as independent cold-start scenarios.
5. Capture raw stereo PCM at the documented internal boundary, plus ROM/source/config/PCM SHA-256 and sample-count metadata.
6. Repeat the same run to test byte-for-byte determinism.
7. Compare signal metrics and write-relative timing; do not compare absolute sample indices across different resamplers or infer physical SMS1 behavior from emulator agreement.
8. Only after PSG-only capture is validated, add a separate Japanese SMS/YM2413 experiment with MAME OPLL and Nuked OPLL as two explicitly distinct configurations.

No SDL2 build, ROM execution or PCM artifact is claimed by this static audit update.

### 16.4 Pinned source locations

- [SDL2 Makefile](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/sdl/Makefile.sdl2)
- [SDL config defaults](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/sdl/config.c)
- [SDL2 frontend](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/sdl/sdl2/main.c)
- [SDL port limitations](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/sdl/README.txt)
- [PSG core](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/core/sound/psg.c)
- [Audio integration](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/core/sound/sound.c)
- [Audio resampling and output](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/core/system.c)
- [Blip Buffer API](https://github.com/ekeeke/Genesis-Plus-GX/blob/2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0/core/sound/blip_buf.h)


## 17. Runtime PSG PCM experiment — 2026-12-13

**Status:** PASS for disposable build and both captures; implementation-level OBSERVATION only.

- Upstream revision: `2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0`.
- SUN harness commit: `682df4ac6f8ef983f1a3e935d5e9aa4b51309608`.
- GitHub Actions run: `49048480572` — build, Tone 0 period-254 capture and volume-data capture all PASS.
- Runtime profile: SMS NTSC diagnostic ROM; YM2413 explicitly disabled; host filters/EQ/mono processing disabled.
- PCM boundary: after `blip_read_samples`, before optional host-side filters; stereo output downmixed by arithmetic average to mono signed int16 at 48 kHz.
- Both captures executed exactly 18 frames and produced 14,418 samples (300.375 ms).

### 17.1 Tone period 254

- ROM SHA-256: `f1bd57f53489bcda646acee562ffcecfad5ed7564ae38f46fb3bafb08acb48ab`.
- PCM SHA-256: `54a732801b2522001bf56bb2d4c00b21cb9ce0710072fb096a5a6b658fe3d380`.
- DC-removed RMS: 2041.4491; sample transitions: 13,658; zero crossings: 252.
- Peak: 4,157; mean/DC: 74.7918.

### 17.2 Volume-data

- ROM SHA-256: `1ca63ea3f3d2e545a72a670c32ab3734591f1b09fa2f07f9500fa37383476c94`.
- PCM SHA-256: `e3992db859617a6213d8019a977ac90652061a19abdcec86a96c2c28ac7b722f`.
- DC-removed RMS: 2032.6308; sample transitions: 13,569; zero crossings: 257.
- Peak: 4,211; mean/DC: 74.5383.
- The capture contains a sustained active signal. This is consistent with the Gearsystem observation and differs from the near-silent ares v148 capture for this fixture. It is an implementation-level distinction only; it does not decide which write behavior matches physical SMS1 silicon.

### 17.3 Performance interpretation and limits

The 18-frame runner process took approximately 0.1314 s (about 137 emulated frames/s including process startup and ROM loading). This is a short headless throughput observation, not a controlled benchmark, not frame pacing, and not evidence of real-time 60 FPS audio stability. A comparative performance conclusion requires a longer fixed-frame run on the same host with repeated measurements.

The successful captures validate the disposable GPGX harness and provide an additional software implementation observation. They do not establish hardware accuracy, analog output fidelity, or R4-N02 closure. No upstream source was modified and no production CHRONOS/V2 code was changed.

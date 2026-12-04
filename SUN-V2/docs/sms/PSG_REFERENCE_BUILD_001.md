# SMS1 PSG — pinned reference build 001

**Date:** 2026-12-04
**Status:** ARES-ONLY BUILD PASS; MAME SOURCE-ONLY
**Purpose:** Produce a reproducible ares v148 SMS reference binary for disposable SMS1 PSG instrumentation.
**Production impact:** None.

## 1. Pinned sources

The source of truth is `SUN-V2/tools/psg-reference/reference-pins.json`.

| Reference | Revision | Commit | Use |
|---|---|---|---|
| ares | v148 | `0aafd85789215e84e1e43415c07d4c88461b7899` | Build only the Master System core (`ARES_CORES=ms`) |
| MAME | pinned master snapshot | `20d278a27f121c8ef0ca561622267775fa9cab9d` | Source inspection only; **do not build** |
| MAME control | 0.289 | `f34f02505e32c1993c6a782b6814232cbfc74e36` | Optional source-level comparison only; **do not build** |

MAME system identity remains shortname `sms1`; `sms1_ntsc` is the machine configuration. These identifiers are retained as source-analysis metadata only.

## 2. Reproducible ares build entry points

- Script: `SUN-V2/tools/psg-reference/build_reference_emulators.sh`
- Workflow: `.github/workflows/psg-reference-build.yml` (manual dispatch and main changes to the workflow/build script)
- Host: Ubuntu 24.04 x86-64
- Compiler, CMake and Ninja versions are captured in `metadata.json`.
- Build parallelism defaults to three jobs and can be overridden with `BUILD_JOBS`.

The script clones the exact pinned ares commit, initializes its submodules, configures only the SMS core, and builds the desktop UI target:

```bash
cmake -S ares -B ares/build -G Ninja -DCMAKE_BUILD_TYPE=Release -DARES_CORES=ms
cmake --build ares/build --target desktop-ui --parallel 3
```

The expected staging executable is `build/rundir/bin/ares`. The script records its SHA-256, packages the ares runtime directory, and writes metadata that explicitly marks MAME as source-only and not built.

Build reference: https://github.com/ares-emulator/ares/wiki/Build-Instructions

## 3. MAME source-only boundary

The pinned MAME revision and SMS1 source locations remain available for code review and source-level comparison. No MAME clone/build, driver subtarget, executable, or `-listfull` smoke test is part of the workflow.

Source locations retained for inspection:
- `src/mame/sega/sms.cpp` — SMS1 I/O map and PSG routing.
- `src/devices/video/315_5124.h` — VDP PSG forwarding boundary.
- `src/devices/sound/sn76496.cpp` — PSG write and internal divider/counter/LFSR implementation.
- `src/devices/cpu/z80/z80.lst` — optional Z80 full-port observation point.

**MAME is source-only under SUN V2. Do not build MAME.** The MAME pin in `reference-pins.json` is documentary evidence, not an enabled build target.

## 4. Workflow behavior

The workflow:
1. Installs the ares Ubuntu build dependencies.
2. Clones and verifies the exact ares v148 commit and submodules.
3. Configures and builds only the SMS core.
4. Runs `ares --help` as an executable smoke check.
5. Records source commit, build-tool versions, binary path and SHA-256.
6. Records MAME source pin metadata with `status: SOURCE_ONLY_NOT_BUILT`.
7. Uploads the ares binary/runtime staging files, metadata and build log as a 14-day artifact.

The workflow does not execute diagnostic ROMs, reset APIs, PSG trace instrumentation, or PCM capture. Those remain separate runtime activities.

## 5. Status and limits

| Activity | Status |
|---|---|
| ares source commit pinned | PASS (manifest) |
| MAME source commit pinned | PASS (manifest only) |
| ares build script shell syntax | PASS after this correction's CI |
| Workflow YAML/action lint | PASS after this correction's CI |
| ares source build | NOT RUN in this closeout; workflow dispatch/push will provide evidence |
| MAME build | **NOT RUN — SOURCE-ONLY** |
| ares executable smoke (`--help`) | PASS — workflow 47314790123 |
| Disposable instrumentation | NOT RUN by this build workflow |
| Diagnostic ROM execution | NOT RUN by this build workflow |
| Reset/software-init execution | NOT RUN |
| PSG internal trace comparison | NOT RUN by this build workflow |
| PCM corroboration | NOT RUN |

A successful compile or `ares --help` result is not PSG compatibility evidence. No source emulator is treated as physical hardware truth. Runtime differences remain implementation-specific observations requiring separate analysis.

## 6. Production boundary

This is reference-build infrastructure only. It does not change SUN production PSG behavior, SMS I/O decoding, CHRONOS, VDP, mixer, CPAL or YM2413. `Tone2NoiseClockPolicy::BlockUnresolved` remains the default. No R0–R5 gate is promoted by this build workflow.


## 7. Build closeout — 2026-12-04

**ares-only build: PASS** — [workflow 47314790123](https://github.com/leonardo201800478/SUN/actions/runs/47314790123), artifact [15831545207](https://github.com/leonardo201800478/SUN/actions/runs/47314790123).

The artifact's `metadata.json` was independently inspected:
- ares commit: `0aafd85789215e84e1e43415c07d4c88461b7899`.
- Configured core: `ms`.
- Binary SHA-256: `3840e684dd3b983544000a1c8a281cbf0d8b85ce5bb87edc2ae01b2d2e947c21`.
- Host: Ubuntu 24.04 x86-64; GCC 13.3.0; CMake 3.31.6; Ninja 1.13.2; Python 3.12.3.
- `ares --help`: PASS.
- Metadata: `ARES_BUILD_PASS; MAME_SOURCE_ONLY_NOT_BUILT; EMULATOR_RUNTIME_NOT_RUN`.
- ZIP SHA-256: `b7ab8b7eb5a61b73841a78aff34b31017c919399494ac4dc646d701b8c8cd604`.

**MAME boundary:** PR [#1548](https://github.com/leonardo201800478/SUN/pull/1548) merged as `af426831dfaa15c43228fb1da4d6c31b233c0452`. The legacy workflow run [47313155767](https://github.com/leonardo201800478/SUN/actions/runs/47313155767) was cancelled while its MAME compile step was in progress. Its log shows compilation had started but the operation was cancelled before completion; no MAME executable was produced or accepted as evidence. The corrected workflow run 47314790123 builds ares only, and its metadata explicitly marks MAME `SOURCE_ONLY_NOT_BUILT`.

This build validates ares source checkout, compilation and executable startup only. It does not validate PSG compatibility, execute diagnostic ROMs, run instrumentation or capture PCM. Runtime evidence remains in the separate GEAR-001–006 workflows.

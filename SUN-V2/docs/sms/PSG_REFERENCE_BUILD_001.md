# SMS1 PSG — pinned reference build 001

**Date:** 2026-12-03
**Status:** BUILD WORKFLOW PREPARED — NOT RUN
**Purpose:** Produce reproducible reference binaries for disposable SMS1 PSG instrumentation.
**Production impact:** None.

## 1. Pinned sources

The source of truth is SUN-V2/tools/psg-reference/reference-pins.json.

| Reference | Revision | Commit | Build scope |
|---|---|---|---|
| ares | v148 | 0aafd85789215e84e1e43415c07d4c88461b7899 | CMake, ARES_CORES=ms, desktop-ui target |
| MAME | pinned master snapshot | 20d278a27f121c8ef0ca561622267775fa9cab9d | Driver-scoped subtarget smspsg, src/mame/sega/sms.cpp |
| MAME control | 0.289 | f34f02505e32c1993c6a782b6814232cbfc74e36 | Optional independent control; not built by this workflow |

MAME system identity is shortname sms1; sms1_ntsc is the machine configuration. Do not use sms1_ntsc as the system shortname.

## 2. Reproducible build entry points

- Script: SUN-V2/tools/psg-reference/build_reference_emulators.sh
- Workflow: .github/workflows/psg-reference-build.yml (manual dispatch + main pin/build changes)
- Host: Ubuntu 24.04 x86-64
- Compiler: runner GCC toolchain; version captured in metadata.json
- CMake/Ninja versions captured in metadata.json
- Build parallelism defaults to three jobs and can be overridden with BUILD_JOBS.

### ares

The script clones the exact pinned commit, initializes its submodules, configures only the ms core, and builds the desktop-ui target:

    cmake -S ares -B ares/build -G Ninja -DCMAKE_BUILD_TYPE=Release -DARES_CORES=ms
    cmake --build ares/build --target desktop-ui --parallel 3

The expected staging executable is build/rundir/bin/ares. The script records its SHA-256 and packages the rundir contents.

Build reference: https://github.com/ares-emulator/ares/wiki/Build-Instructions

### MAME

The script clones the exact pinned commit and builds the SMS driver dependency closure using MAME's supported SOURCES mechanism:

    make SUBTARGET=smspsg SOURCES=src/mame/sega/sms.cpp REGENIE=1 NO_OPENGL=1 NO_USE_PORTAUDIO=1 NO_USE_PULSEAUDIO=1 USE_QTDEBUG=0 -j3

It then locates mame_smspsg and runs -listfull sms1 as a machine-registration smoke test. This is a build/registration check, not ROM execution.

Build reference: https://docs.mamedev.org/initialsetup/compilingmame.html

## 3. Workflow behavior

The workflow is manual (workflow_dispatch) so a normal PR does not trigger two large emulator builds.

It:

1. Installs the documented GTK3/SDL2 and build dependencies.
2. Clones and verifies both exact source commits.
3. Builds the ares Master System core.
4. Builds the MAME SMS driver subset.
5. Runs ares --help and mame_smspsg -listfull sms1.
6. Records source commits, build tool versions, binary paths and SHA-256 values.
7. Uploads binaries, ares runtime staging files, metadata and build log as a 14-day artifact.

The workflow does not execute diagnostic ROMs, reset APIs, audio output, or PSG trace instrumentation.

## 4. Trace anchors confirmed by source inspection

These are candidate disposable instrumentation locations, not production modifications:

| Emulator | Source location | Observation point |
|---|---|---|
| ares | ares/ms/cpu/memory.cpp | CPU::out(n16 address, n8 data) before SMS port routing; preserves full 16-bit I/O address |
| ares | ares/ms/psg/psg.cpp | PSG thread clock domain and call into SN76489::clock() |
| ares | ares/component/audio/sn76489/sn76489.cpp | SN76489::write() and per-clock state transition |
| ares | ares/component/audio/sn76489/sn76489.hpp | Tone/Noise counters, outputs, LFSR and latch state |
| MAME | src/mame/sega/sms.cpp | SMS1 I/O map; global mask 0xFF, PSG route at low-byte ports $40-$7F |
| MAME | src/devices/video/315_5124.h | Inline VDP psg_w() forwarding boundary |
| MAME | src/devices/sound/sn76496.cpp | PSG write() and internal divider/counter/LFSR advancement in sound_stream_update() |
| MAME (optional) | src/devices/cpu/z80/z80.lst | OUT (C),A full 16-bit port before the SMS 8-bit address map, if high-byte capture is needed |

The disposable trace design should use fixed-size binary records and buffered output. Avoid formatted text and heap allocation in every PSG tick. Record writes separately from internal ticks; capture the exact selected latch/register state and the divider phase at each write.

## 5. Status and limits

| Activity | Status |
|---|---|
| Source commits pinned | PASS (manifest only) |
| Build script shell syntax | PASS locally |
| Workflow YAML / action lint | PASS — PR #1542 CI #47226753015; trigger configuration actionlint PASS — PR #1543 CI #47227226472 |
| Main push-trigger execution | NOT CONFIRMED — no run observed for merge SHA def3aa2e44b813c64afc17171a02596a3a641ba8 |
| Manual workflow dispatch | NOT RUN |
| ares source build | NOT RUN |
| MAME driver-scoped build | NOT RUN |
| Binary smoke tests | NOT RUN |
| Disposable instrumentation | NOT RUN |
| Diagnostic ROM execution | NOT RUN |
| Reset/software-init execution | NOT RUN |
| Fixed-noise 65,536-shift trace | NOT RUN |
| PSG internal trace comparison | NOT RUN |
| PCM corroboration | NOT RUN |

A successful compile or -listfull result will not be represented as PSG compatibility evidence. No source emulator is treated as hardware truth by itself. Any disagreement remains an explicit differential result requiring investigation or a third independent implementation.

## 6. Production boundary

This work is build infrastructure and source inspection only. It does not change SUN production PSG behavior, SMS I/O decoding, CHRONOS, VDP, mixer, CPAL or YM2413. Tone2NoiseClockPolicy::BlockUnresolved remains the default.

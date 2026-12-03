# SUN SMS1 PSG reference fixture generator

This directory contains an original, standard-library-only Python generator for deterministic SMS1 NTSC-U diagnostic ROMs. The ROMs are test inputs for the pinned ares/MAME differential campaign; they are not production assets.

## Generate a fixture

Run from this directory:

    python build_fixture.py --scenario tone2-rewrite-sweep --output ../../tests/roms/psg-differential/tone2-rewrite.sms --manifest ../../tests/roms/psg-differential/tone2-rewrite.manifest.json
    python build_fixture.py --scenario fixed-noise --noise-control 0xE5 --output ../../tests/roms/psg-differential/white-rate1.sms --manifest ../../tests/roms/psg-differential/white-rate1.manifest.json

The generator writes a 32 KiB ROM and a JSON manifest containing the ROM SHA-256, scenario, PSG write sequence, instruction T-state positions and explicit delay intervals. For first-data cold-start/reset scenarios, BIOS must be disabled or independently verified to have made no earlier PSG writes; the manifest records this precondition.

Supported scenarios:

- **cold-start-first-data** — first PSG write is a data byte after a cold power-on, before any latch byte.
- **reset-first-data** — same ROM bytes, but the manifest requires an explicitly recorded emulator reset/software-init path before the first data byte. The ROM cannot trigger or identify the emulator's internal reset path; the harness must do so.
- **volume-data-byte** — tests data bytes while attenuation register 1 is selected.
- **address-alias-sweep** — tests $40, $41, $5E, $5F, $7E, $7F and negative controls $C0/$C1.
- **high-byte-sweep** — tests OUT (C),A with B = $00, $40, $80, $C0.
- **tone-period-boundaries** — tests tone periods 0, 1, 2, 3 and $3FF.
- **fixed-noise** — emits one fixed-noise mode per ROM; select E0/E1/E2 for periodic rates 0..2 or E4/E5/E6 for white rates 0..2 with the noise-control parameter. The ROM halts after the control write; the reference trace harness must capture at least 65,535 LFSR shifts for a full-cycle comparison.
- **noise-control-rewrite-sweep** — repeats noise-control writes across a deterministic phase schedule.
- **tone2-rewrite-sweep** — starts Tone-2 periodic noise at N1=$40, then alternates N2=$20 and N1=$40 for 32 writes. The generated write schedule covers all 16 residues modulo the 16-T-state PSG input divider and spans more than the candidate 2*N1 interval. This is a property of the generated instruction schedule, not a hardware result.

The delay generator uses documented Z80 instruction timings. Its residue-correction instructions can modify general registers or scratch RAM at $C000; BC and A are reloaded before every PSG write. It does not issue any extra I/O operation.

## Validate the generator

Run:

    python -m unittest -v

The tests validate ROM size/determinism, register-byte encoding, exact delay T-state accounting, address matrices, cold-start write ordering and the Tone-2 phase schedule.

## Artifact and evidence rules

- Generated .sms binaries and .manifest.json files are local artifacts and are ignored by Git.
- Do not put generated ROM binaries in commits, releases or public CI artifacts.
- Record the actual emulator BIOS/reset configuration for each run; the generated ROM itself contains no BIOS.
- The manifest status is GENERATED_NOT_EXECUTED. Generation and unit tests do not mean ares/MAME runtime validation has passed.
- No physical hardware, capture device or measurement is required.
- The fixture generator is verification tooling only. It does not change SUN production PSG semantics, I/O or CHRONOS.

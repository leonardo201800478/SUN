#!/usr/bin/env python3
"""Build original, scenario-isolated SMS1 PSG diagnostic ROMs.

Only standard-library Python is required. Generated .sms files belong in the
ignored SUN-V2/tests/roms directory and must never be committed.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROM_SIZE = 0x8000
HEADER_OFFSET = 0x7FF0
BOOTSTRAP_OFFSET = 0x0100
TEST_ENTRY = 0x0200
CPU_CLOCK_HZ = 3_579_545
OUT_C_A = (0xED, 0x79)
ADDRESS_PORTS = (0x40, 0x41, 0x5E, 0x5F, 0x7E, 0x7F)
ADDRESS_HIGH_BYTES = (0x00, 0x40, 0x80, 0xC0)
NOISE_CONTROLS = (0xE0, 0xE4, 0xE1, 0xE5, 0xE2, 0xE6)


class Z80Builder:
    """Emit the small, fixed Z80 instruction subset used by the ROM fixtures."""

    def __init__(self) -> None:
        self.code = bytearray()
        self.labels: dict[str, int] = {}
        self.fixups: list[tuple[int, str, str]] = []
        self.writes: list[dict[str, int | str]] = []
        self.delay_counts: list[int] = []
        self.exact_gaps: list[int] = []
        self.tstates = 0

    def emit(self, *values: int) -> None:
        self.code.extend(value & 0xFF for value in values)

    def label(self, name: str) -> None:
        if name in self.labels:
            raise ValueError(f"duplicate label: {name}")
        self.labels[name] = len(self.code)

    def jp(self, name: str) -> None:
        self.emit(0xC3, 0, 0)
        self.fixups.append((len(self.code) - 2, name, "abs16"))

    def call(self, name: str) -> None:
        self.emit(0xCD, 0, 0)
        self.fixups.append((len(self.code) - 2, name, "abs16"))

    def jr_nz(self, name: str) -> None:
        self.emit(0x20, 0)
        self.fixups.append((len(self.code) - 1, name, "rel8"))

    def ld_bc(self, address: int) -> None:
        self.emit(0x01, address & 0xFF, (address >> 8) & 0xFF)

    def ld_de(self, count: int) -> None:
        if not 1 <= count <= 0xFFFF:
            raise ValueError("delay loop count must be in 1..65535")
        self.emit(0x11, count & 0xFF, (count >> 8) & 0xFF)
        self.delay_counts.append(count)

    def ld_a(self, value: int) -> None:
        self.emit(0x3E, value)

    def out_c_a(self, address: int, value: int, stage: str) -> None:
        if not 0 <= address <= 0xFFFF:
            raise ValueError("OUT (C),A address must be 16-bit")
        self.ld_bc(address)
        self.ld_a(value)
        start = self.tstates + 17
        self.emit(*OUT_C_A)
        self.tstates += 29
        self.writes.append({
            "stage": stage,
            "port16": address,
            "data": value,
            "rom_offset": BOOTSTRAP_OFFSET + len(self.code) - 2,
            "out_instruction_start_tstate": start,
            "out_instruction_end_tstate": self.tstates,
        })

    def delay_loop(self, count: int = 0xFFFF) -> None:
        """Wait exactly 26*count+32 T-states from LD DE through RET."""
        self.ld_de(count)
        self.call("delay_de")
        self.tstates += 26 * count + 32

    def exact_gap(self, cycles: int) -> None:
        """Emit a deterministic gap using only NOP (4T) and LD A,0 (7T)."""
        if cycles < 0:
            raise ValueError("gap cannot be negative")
        reachable = [False] * (cycles + 1)
        reachable[0] = True
        for total in range(1, cycles + 1):
            reachable[total] = (total >= 4 and reachable[total - 4]) or (total >= 7 and reachable[total - 7])
        if not reachable[cycles]:
            raise ValueError(f"gap {cycles}T is not representable by 4T/7T padding; use >=18T")
        remaining = cycles
        while remaining:
            if remaining >= 4 and reachable[remaining - 4]:
                self.emit(0x00)
                remaining -= 4
                self.tstates += 4
            else:
                self.emit(0x3E, 0x00)
                remaining -= 7
                self.tstates += 7
        self.exact_gaps.append(cycles)

    def finish(self) -> bytes:
        for offset, name, kind in self.fixups:
            if name not in self.labels:
                raise ValueError(f"undefined label: {name}")
            target = self.labels[name]
            if kind == "abs16":
                absolute = BOOTSTRAP_OFFSET + target
                self.code[offset] = absolute & 0xFF
                self.code[offset + 1] = (absolute >> 8) & 0xFF
            else:
                displacement = target - (offset + 1)
                if not -128 <= displacement <= 127:
                    raise ValueError(f"JR target out of range: {name} ({displacement})")
                self.code[offset] = displacement & 0xFF
        return bytes(self.code)


def emit_bootstrap(z: Z80Builder) -> None:
    z.emit(0xF3)
    z.emit(0x31, 0xF0, 0xDF)
    z.jp("start")
    if len(z.code) > BOOTSTRAP_OFFSET:
        raise ValueError("bootstrap exceeds $0100")
    z.code.extend([0x00] * (BOOTSTRAP_OFFSET - len(z.code)))
    z.label("start")


def emit_tone0_setup(z: Z80Builder, *, period: int = 254) -> None:
    z.out_c_a(0x007F, 0x80 | (period & 0x0F), "tone0_period_latch")
    z.out_c_a(0x007F, (period >> 4) & 0x3F, "tone0_period_data")
    z.out_c_a(0x007F, 0x90, "tone0_volume_max")
    z.out_c_a(0x007F, 0xBF, "tone1_volume_mute")
    z.out_c_a(0x007F, 0xDF, "tone2_volume_mute")
    z.out_c_a(0x007F, 0xFF, "noise_volume_mute")


def emit_noise_setup(z: Z80Builder) -> None:
    z.out_c_a(0x007F, 0x9F, "tone0_volume_mute")
    z.out_c_a(0x007F, 0xBF, "tone1_volume_mute")
    z.out_c_a(0x007F, 0xDF, "tone2_volume_mute")
    z.out_c_a(0x007F, 0xF0, "noise_volume_max")


def build_scenario(scenario: str, parameter: int | None) -> tuple[bytes, dict[str, object]]:
    z = Z80Builder()
    emit_bootstrap(z)

    if scenario in ("cold-start", "reset-first-data"):
        first_stage = "cold_start_first_data_byte" if scenario == "cold-start" else "reset_first_data_byte"
        z.out_c_a(0x007F, 0x0F, first_stage)
        z.out_c_a(0x007F, 0x8E, "cold_start_tone0_low_nibble_only")
        z.out_c_a(0x007F, 0x90, "tone0_volume_max")
        z.out_c_a(0x007F, 0xBF, "tone1_volume_mute")
        z.out_c_a(0x007F, 0xDF, "tone2_volume_mute")
        z.out_c_a(0x007F, 0xFF, "noise_volume_mute")
        z.delay_loop()

    elif scenario == "volume-data":
        emit_tone0_setup(z)
        z.out_c_a(0x007F, 0x9F, "volume_latch_mute")
        z.delay_loop()
        z.out_c_a(0x007F, 0x00, "volume_data_byte_unmute")
        z.delay_loop()
        z.out_c_a(0x007F, 0x0F, "volume_data_byte_mute")
        z.delay_loop()

    elif scenario == "address-matrix":
        emit_tone0_setup(z)
        for low in ADDRESS_PORTS:
            for high in ADDRESS_HIGH_BYTES:
                stage = f"address_{low:02X}_high_{high:02X}"
                z.out_c_a(0x007F, 0x90, stage + "_canonical_restore")
                z.delay_loop(0x3FFF)
                address = (high << 8) | low
                for index, value in enumerate((0x9F, 0x90, 0x9F, 0x90)):
                    z.out_c_a(address, value, f"{stage}_toggle_{index}")
                    z.delay_loop(0x3FFF)
                z.out_c_a(0x007F, 0x90, stage + "_canonical_end")
                z.delay_loop(0x3FFF)
        for low in (0xC0, 0xC1):
            stage = f"negative_{low:02X}"
            z.out_c_a(0x007F, 0x90, stage + "_canonical_restore")
            z.delay_loop(0x3FFF)
            for index, value in enumerate((0x9F, 0x90, 0x9F, 0x90)):
                z.out_c_a(low, value, f"{stage}_toggle_{index}")
                z.delay_loop(0x3FFF)
            z.out_c_a(0x007F, 0x90, stage + "_canonical_end")
            z.delay_loop(0x3FFF)

    elif scenario == "tone-period":
        if parameter not in (0, 1, 2, 3, 0x3FF):
            raise ValueError("tone-period parameter must be 0, 1, 2, 3 or 0x3FF")
        z.out_c_a(0x007F, 0x90, "tone0_volume_max")
        z.out_c_a(0x007F, 0xBF, "tone1_volume_mute")
        z.out_c_a(0x007F, 0xDF, "tone2_volume_mute")
        z.out_c_a(0x007F, 0xFF, "noise_volume_mute")
        z.out_c_a(0x007F, 0x80 | (parameter & 0x0F), f"tone_period_{parameter}_latch")
        z.out_c_a(0x007F, (parameter >> 4) & 0x3F, f"tone_period_{parameter}_data")
        z.delay_loop()

    elif scenario == "tone2-boundaries":
        z.out_c_a(0x007F, 0x9F, "tone0_volume_mute")
        z.out_c_a(0x007F, 0xBF, "tone1_volume_mute")
        z.out_c_a(0x007F, 0xC0, "tone2_period64_latch")
        z.out_c_a(0x007F, 0x04, "tone2_period64_data")
        z.out_c_a(0x007F, 0xDF, "tone2_volume_mute")
        z.out_c_a(0x007F, 0xF0, "noise_volume_max")
        z.out_c_a(0x007F, 0xE3, "tone2_noise_periodic_enable")
        for period in (0, 1, 2):
            z.out_c_a(0x007F, 0xC0 | (period & 0x0F), f"tone2_noise_period_{period}_latch")
            z.out_c_a(0x007F, (period >> 4) & 0x3F, f"tone2_noise_period_{period}_data")
            z.delay_loop(0x3FFF)

    elif scenario == "noise-control":
        if parameter not in NOISE_CONTROLS:
            raise ValueError("noise-control parameter must be one of E0,E1,E2,E4,E5,E6")
        emit_noise_setup(z)
        z.out_c_a(0x007F, parameter, f"noise_control_{parameter:02X}")
        z.delay_loop()

    elif scenario == "tone2-steady":
        if parameter not in (0xE3, 0xE7):
            raise ValueError("tone2-steady parameter must be E3 (periodic) or E7 (white)")
        z.out_c_a(0x007F, 0x9F, "tone0_volume_mute")
        z.out_c_a(0x007F, 0xBF, "tone1_volume_mute")
        z.out_c_a(0x007F, 0xC0, "tone2_period64_latch")
        z.out_c_a(0x007F, 0x04, "tone2_period64_data")
        z.out_c_a(0x007F, 0xDF, "tone2_volume_mute")
        z.out_c_a(0x007F, 0xF0, "noise_volume_max")
        z.out_c_a(0x007F, parameter, f"tone2_noise_control_{parameter:02X}")
        z.delay_loop()

    elif scenario == "tone2-rewrite":
        if parameter is None or not 18 <= parameter <= 4096:
            raise ValueError("tone2-rewrite parameter must be an exact gap of 18..4096 T-states")
        z.out_c_a(0x007F, 0x9F, "tone0_volume_mute")
        z.out_c_a(0x007F, 0xBF, "tone1_volume_mute")
        z.out_c_a(0x007F, 0xC0, "tone2_period64_latch")
        z.out_c_a(0x007F, 0x04, "tone2_period64_data")
        z.out_c_a(0x007F, 0xDF, "tone2_volume_mute")
        z.out_c_a(0x007F, 0xF0, "noise_volume_max")
        z.out_c_a(0x007F, 0xE3, "tone2_noise_periodic_enable")
        z.exact_gap(parameter)
        z.out_c_a(0x007F, 0xC0, "tone2_rewrite_period32_latch")
        z.out_c_a(0x007F, 0x02, "tone2_rewrite_period32_data")
        z.delay_loop(0x3FFF)

    elif scenario == "noise-control-rewrite":
        if parameter is None or not 18 <= parameter <= 4096:
            raise ValueError("noise-control-rewrite parameter must be an exact gap of 18..4096 T-states")
        z.out_c_a(0x007F, 0x9F, "tone0_volume_mute")
        z.out_c_a(0x007F, 0xBF, "tone1_volume_mute")
        z.out_c_a(0x007F, 0xC0, "tone2_period64_latch")
        z.out_c_a(0x007F, 0x04, "tone2_period64_data")
        z.out_c_a(0x007F, 0xDF, "tone2_volume_mute")
        z.out_c_a(0x007F, 0xF0, "noise_volume_max")
        z.out_c_a(0x007F, 0xE3, "noise_control_initial_tone2_periodic")
        z.exact_gap(parameter)
        z.out_c_a(0x007F, 0xE3, "noise_control_rewrite_same_value")
        z.delay_loop(0x3FFF)

    else:
        raise ValueError(f"unknown scenario: {scenario}")


    z.label("halt_forever")
    z.emit(0x76)
    z.emit(0x18, 0xFD)
    z.label("delay_de")
    z.emit(0x1B, 0x7A, 0xB3)
    z.jr_nz("delay_de")
    z.emit(0xC9)

    program = z.finish()
    rom = bytearray([0xFF]) * ROM_SIZE
    rom[0:3] = bytes((0xC3, 0x00, 0x01))
    rom[BOOTSTRAP_OFFSET:BOOTSTRAP_OFFSET + len(program)] = program
    rom[HEADER_OFFSET:HEADER_OFFSET + 16] = b"TMR SEGA" + bytes(8)
    checksum = sum(rom[:HEADER_OFFSET] + rom[HEADER_OFFSET + 16:]) & 0xFFFF
    rom[HEADER_OFFSET + 10] = checksum & 0xFF
    rom[HEADER_OFFSET + 11] = (checksum >> 8) & 0xFF
    rom[HEADER_OFFSET + 12:HEADER_OFFSET + 15] = bytes((0, 0, 0))
    rom[HEADER_OFFSET + 15] = 0x42

    digest = hashlib.sha256(rom).hexdigest()
    duration_tstates = z.tstates
    manifest: dict[str, object] = {
        "title": "SUN SMS1 PSG Diagnostic 001",
        "scenario": scenario,
        "parameter": parameter,
        "profile": "SMS1 NTSC-U / VDP 315-5124 / MAME sms1_ntsc",
        "bios": "record actual BIOS/reset configuration; first-write fixtures require BIOS disabled/absent or verified no prior PSG writes",
        "reset_procedure": "cold_power_on" if scenario == "cold-start" else ("emulator_reset_or_software_init_before_boot" if scenario == "reset-first-data" else None),
        "post_halt_trace_requirement": "capture_at_least_65536_LFSR_shifts_or_establish_complete_repeated_state_cycle" if scenario == "noise-control" else None,
        "rom_size_bytes": ROM_SIZE,
        "header_offset": HEADER_OFFSET,
        "header_region_size_byte": "0x42 (SMS export, 32 KiB)",
        "reset_entry": 0x0000,
        "bootstrap_entry": BOOTSTRAP_OFFSET,
        "test_entry": TEST_ENTRY,
        "sync_marker": "Z80 PC=$0200 at scenario entry; first scenario instruction, before any scenario PSG write",
        "program_end": BOOTSTRAP_OFFSET + len(program) - 1,
        "sha256": digest,
        "write_count": len(z.writes),
        "timestamp_basis": "OUT instruction start/end T-states relative to test_entry; not a PSG physical/internal commit-edge claim",
        "writes": z.writes,
        "delay_loop_counts": z.delay_counts,
        "delay_loop_tstates": "26*n + 5 in delay_de; LD DE + CALL overhead adds 27 T-states",
        "exact_gap_tstates": z.exact_gaps,
        "program_tstates_before_halt": duration_tstates,
        "estimated_emulated_seconds_at_sms1_ntsc_u": duration_tstates / CPU_CLOCK_HZ,
        "limitations": [
            "Original SUN-authored stimulus; no third-party ROM code or binary data.",
            "Generated .sms binaries and per-run manifests belong only in the ignored SUN-V2/tests/roms directory; never commit them.",
            "The ROM is a deterministic stimulus generator, not a physical hardware oracle.",
            "Internal PSG/LFSR state and sub-cycle acceptance require disposable instrumented emulator builds; PCM alone is insufficient.",
            "Tone periods 0 and 1 require digital traces; ordinary PCM cannot resolve their output frequency reliably.",
            "Tone-2 rewrite scenarios are independent cold-start runs. The chosen offset set must be recorded; one offset does not close the full phase sweep."
        ]
    }
    validate_artifacts(bytes(rom), manifest)
    return bytes(rom), manifest


def validate_artifacts(rom: bytes, manifest: dict[str, object]) -> None:
    if len(rom) != ROM_SIZE:
        raise ValueError(f"unexpected ROM size: {len(rom)}")
    if rom[0:3] != bytes((0xC3, 0x00, 0x01)):
        raise ValueError("reset vector must jump to bootstrap at $0100")
    if rom[0x100:0x107] != bytes((0xF3, 0x31, 0xF0, 0xDF, 0xC3, 0x00, 0x02)):
        raise ValueError("bootstrap must DI, set SP=$DFF0 and jump to $0200")
    if rom[HEADER_OFFSET:HEADER_OFFSET + 8] != b"TMR SEGA":
        raise ValueError("SMS header signature missing")
    if rom[HEADER_OFFSET + 15] != 0x42:
        raise ValueError("header must identify SMS export / 32 KiB")
    checksum = rom[HEADER_OFFSET + 10] | (rom[HEADER_OFFSET + 11] << 8)
    if checksum != sum(rom[:HEADER_OFFSET] + rom[HEADER_OFFSET + 16:]) & 0xFFFF:
        raise ValueError("SMS header checksum mismatch")
    if hashlib.sha256(rom).hexdigest() != manifest.get("sha256"):
        raise ValueError("manifest SHA-256 does not match ROM")
    if int(manifest["program_end"]) >= HEADER_OFFSET:
        raise ValueError("program overlaps the SMS header")
    writes = manifest.get("writes")
    if not isinstance(writes, list) or not writes:
        raise ValueError("scenario has no PSG writes")
    starts = [int(write["out_instruction_start_tstate"]) for write in writes]
    if starts != sorted(starts) or len(starts) != len(set(starts)):
        raise ValueError("OUT instruction timestamps are not strictly increasing")
    if any(not BOOTSTRAP_OFFSET <= int(write["rom_offset"]) < HEADER_OFFSET for write in writes):
        raise ValueError("write instruction offset overlaps header or lies outside ROM")
    if manifest["scenario"] in ("cold-start", "reset-first-data"):
        first = writes[0]
        expected_stage = "cold_start_first_data_byte" if manifest["scenario"] == "cold-start" else "reset_first_data_byte"
        if first["stage"] != expected_stage or first["port16"] != 0x007F or first["data"] != 0x0F:
            raise ValueError("first-write scenario must begin with an unlatch data byte to $007F")
        if len(writes) < 2 or writes[1]["data"] != 0x8E:
            raise ValueError("cold-start discriminator must next select tone 0 low nibble")
    if manifest["scenario"] == "address-matrix":
        stages = {str(write["stage"]) for write in writes}
        for low in ADDRESS_PORTS:
            for high in ADDRESS_HIGH_BYTES:
                prefix = f"address_{low:02X}_high_{high:02X}_toggle_"
                if any(prefix + str(index) not in stages for index in range(4)):
                    raise ValueError(f"missing address/high-byte fixture: {low:02X}/{high:02X}")
        for low in (0xC0, 0xC1):
            if f"negative_{low:02X}_toggle_0" not in stages:
                raise ValueError(f"missing negative control: {low:02X}")


def parse_parameter(value: str | None) -> int | None:
    return None if value is None else int(value, 0)


def write_scenario(output_dir: Path, scenario: str, parameter: int | None) -> dict[str, object]:
    rom, manifest = build_scenario(scenario, parameter)
    output_dir.mkdir(parents=True, exist_ok=True)
    suffix = "" if parameter is None else f"_{parameter:04X}"
    stem = f"sms1_psg_diag_001_{scenario}{suffix}"
    rom_path = output_dir / f"{stem}.sms"
    manifest_path = output_dir / f"{stem}.json"
    rom_path.write_bytes(rom)
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return {
        "rom": str(rom_path),
        "manifest": str(manifest_path),
        "sha256": manifest["sha256"],
        "writes": manifest["write_count"],
        "duration": manifest["estimated_emulated_seconds_at_sms1_ntsc_u"],
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="Build original scenario-isolated SUN SMS1 PSG diagnostic ROMs.")
    parser.add_argument("--scenario", choices=(
        "cold-start", "reset-first-data", "volume-data", "address-matrix", "tone-period",
        "noise-control", "tone2-steady", "tone2-boundaries", "tone2-rewrite", "noise-control-rewrite"
    ))
    parser.add_argument("--parameter", help="scenario parameter: period, noise control byte, or exact T-state gap (use 0x prefix for hex)")
    parser.add_argument("--batch-tone2-sweep", action="store_true", help="generate one cold-start ROM for every 18..2065 T-state gap")
    parser.add_argument("--batch-noise-control-rewrite-sweep", action="store_true", help="generate one cold-start ROM for every 18..2065 T-state noise-control rewrite gap")
    parser.add_argument("--out-dir", type=Path, default=Path("SUN-V2/tests/roms"), help="local ignored ROM directory")
    args = parser.parse_args()

    if args.batch_tone2_sweep and args.batch_noise_control_rewrite_sweep:
        parser.error("choose only one batch sweep")
    if args.batch_tone2_sweep or args.batch_noise_control_rewrite_sweep:
        if args.scenario is not None or args.parameter is not None:
            parser.error("batch sweep cannot be combined with --scenario or --parameter")
        scenario = "tone2-rewrite" if args.batch_tone2_sweep else "noise-control-rewrite"
        results = [write_scenario(args.out_dir, scenario, gap) for gap in range(18, 2066)]
        print("Static ROM validation: PASS")
        print(f"Generated {len(results)} independent cold-start {scenario} ROMs (gaps 18..2065 T-states).")
        print(f"Output: {args.out_dir}")
        print(f"First SHA-256: {results[0]['sha256']}")
        print(f"Last SHA-256: {results[-1]['sha256']}")
        return

    if args.scenario is None:
        parser.error("--scenario is required unless a batch sweep is used")
    parameter = parse_parameter(args.parameter)
    result = write_scenario(args.out_dir, args.scenario, parameter)
    print("Static ROM validation: PASS")
    print(f"Scenario: {args.scenario} / parameter={parameter}")
    print(f"ROM: {result['rom']} ({ROM_SIZE} bytes)")
    print(f"SHA-256: {result['sha256']}")
    print(f"Writes: {result['writes']}")
    print(f"Estimated emulated duration: {result['duration']:.6f} s")


if __name__ == "__main__":
    main()

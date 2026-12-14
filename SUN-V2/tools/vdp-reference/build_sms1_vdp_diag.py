#!/usr/bin/env python3
"""Build original, deterministic SMS1 VDP port diagnostic ROMs.

Generated .sms files and manifests are local test artifacts and must not be
committed. This tool creates stimulus only; it does not assert hardware timing.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROM_SIZE = 0x8000
HEADER_OFFSET = 0x7FF0
SMS_HEADER_REGION_SIZE = 0x4C
BOOTSTRAP_OFFSET = 0x0100
TEST_ENTRY = 0x0200
CPU_CLOCK_HZ = 3_579_545
DATA_PORT = 0x00BE
CONTROL_PORT = 0x00BF
READBACK_BASE = 0xC000

SCENARIOS = (
    "vram-write",
    "vram-back-to-back",
    "vram-back-to-back-readback",
    "one-byte-control-read-address",
    "one-byte-control-write-address",
    "cram-write",
    "write-status-write",
    "write-status-write-readback",
    "write-then-read",
    "read-ahead",
    "control-first-status-second",
    "vram-wrap",
    "status-repeat",
)


class Z80Builder:
    """Emit the small Z80 instruction subset used by the VDP fixtures."""

    def __init__(self) -> None:
        self.code = bytearray()
        self.events: list[dict[str, int | str]] = []
        self.tstates = 0
        self.read_index = 0

    def emit(self, *values: int) -> None:
        self.code.extend(value & 0xFF for value in values)

    def ld_bc(self, address: int) -> None:
        self.emit(0x01, address & 0xFF, (address >> 8) & 0xFF)
        self.tstates += 10

    def ld_a(self, value: int) -> None:
        self.emit(0x3E, value & 0xFF)
        self.tstates += 7

    def out_c_a(self, address: int, value: int, stage: str) -> None:
        self.ld_bc(address)
        self.ld_a(value)
        start = self.tstates
        self.emit(0xED, 0x79)  # OUT (C),A
        self.tstates += 12
        self.events.append({
            "kind": "OUT",
            "stage": stage,
            "port16": address,
            "value": value & 0xFF,
            "rom_offset": TEST_ENTRY + len(self.code) - 2,
            "instruction_start_tstate": start,
            "instruction_end_tstate": self.tstates,
        })

    def in_a_c(self, address: int, stage: str) -> None:
        self.ld_bc(address)
        start = self.tstates
        self.emit(0xED, 0x78)  # IN A,(C)
        self.tstates += 12
        store = READBACK_BASE + self.read_index
        self.emit(0x32, store & 0xFF, (store >> 8) & 0xFF)  # LD (nn),A
        self.tstates += 13
        self.events.append({
            "kind": "IN",
            "stage": stage,
            "port16": address,
            "rom_offset": TEST_ENTRY + len(self.code) - 5,
            "instruction_start_tstate": start,
            "instruction_end_tstate": start + 12,
            "store_address": store,
            "store_end_tstate": self.tstates,
        })
        self.read_index += 1

    def command(self, address: int, code: int, stage: str) -> None:
        if not 0 <= address <= 0x3FFF or code not in (0, 1, 2, 3):
            raise ValueError("VDP command requires a 14-bit address and code 0..3")
        low = address & 0xFF
        high = ((code & 0x03) << 6) | ((address >> 8) & 0x3F)
        self.out_c_a(CONTROL_PORT, low, stage + "_first")
        self.out_c_a(CONTROL_PORT, high, stage + "_second")

    def finish(self) -> bytes:
        self.emit(0x76)  # HALT; interrupts remain disabled.
        return bytes(self.code)


def build_scenario(scenario: str, parameter: int | None = None) -> tuple[bytes, dict[str, object]]:
    if scenario not in SCENARIOS:
        raise ValueError(f"unknown scenario: {scenario}")
    z = Z80Builder()
    if scenario == "vram-write":
        address = 0x0200 if parameter is None else parameter
        z.command(address, 1, "vram_write_command")
        for index, value in enumerate((0x12, 0x34)):
            z.out_c_a(DATA_PORT, value, f"vram_data_{index}")
    elif scenario == "vram-back-to-back":
        address = 0x0200 if parameter is None else parameter
        z.command(address, 1, "vram_write_command")
        for index, value in enumerate((0x12, 0x34, 0x56, 0x78)):
            z.out_c_a(DATA_PORT, value, f"vram_back_to_back_{index}")
    elif scenario == "vram-back-to-back-readback":
        z.command(0x0200, 1, "vram_back_to_back_write_command")
        for index, value in enumerate((0x12, 0x34, 0x56, 0x78)):
            z.out_c_a(DATA_PORT, value, f"vram_back_to_back_readback_write_{index}")
        z.command(0x0200, 0, "vram_back_to_back_readback_command")
        for index in range(4):
            z.in_a_c(DATA_PORT, f"vram_back_to_back_readback_{index}")
    elif scenario == "one-byte-control-read-address":
        z.command(0x0234, 1, "seed_vram_write_command")
        z.out_c_a(DATA_PORT, 0x5A, "seed_readback_byte_at_0234")
        z.command(0x0200, 0, "read_command_before_one_byte_control")
        z.out_c_a(CONTROL_PORT, 0x34, "one_byte_control_low_address")
        z.in_a_c(DATA_PORT, "one_byte_control_read_buffer")
        z.in_a_c(DATA_PORT, "one_byte_control_readback")
    elif scenario == "one-byte-control-write-address":
        z.command(0x0200, 1, "write_command_before_one_byte_control")
        z.out_c_a(DATA_PORT, 0x11, "seed_write_at_0200")
        z.out_c_a(CONTROL_PORT, 0x34, "one_byte_control_low_address")
        z.out_c_a(DATA_PORT, 0xA5, "one_byte_control_write")
        z.command(0x0234, 0, "one_byte_control_write_read_command")
        z.in_a_c(DATA_PORT, "one_byte_control_write_readback")
    elif scenario == "cram-write":
        address = 0x001F if parameter is None else parameter
        z.command(address, 3, "cram_write_command")
        for index, value in enumerate((0x03, 0x0C, 0x0F)):
            z.out_c_a(DATA_PORT, value, f"cram_data_{index}")
    elif scenario == "write-status-write":
        z.command(0x0200, 1, "initial_vram_write_command")
        z.out_c_a(DATA_PORT, 0xA5, "vram_write_before_status")
        z.in_a_c(CONTROL_PORT, "status_read_between_writes")
        z.out_c_a(DATA_PORT, 0x5A, "vram_write_after_status")
    elif scenario == "write-status-write-readback":
        z.command(0x0200, 1, "initial_vram_write_command")
        z.out_c_a(DATA_PORT, 0xA5, "vram_write_before_status")
        z.in_a_c(CONTROL_PORT, "status_read_between_writes")
        z.out_c_a(DATA_PORT, 0x5A, "vram_write_after_status")
        z.command(0x0200, 0, "status_write_readback_command")
        z.in_a_c(DATA_PORT, "status_write_readback_0")
        z.in_a_c(DATA_PORT, "status_write_readback_1")
    elif scenario == "write-then-read":
        z.command(0x0200, 1, "initial_vram_write_command")
        z.out_c_a(DATA_PORT, 0xA5, "vram_write_before_read_command")
        z.command(0x0200, 0, "vram_read_command")
        z.in_a_c(DATA_PORT, "data_read_0")
        z.in_a_c(DATA_PORT, "data_read_1")
    elif scenario == "read-ahead":
        address = 0x0200 if parameter is None else parameter
        z.command(address, 0, "vram_read_command")
        for index in range(3):
            z.in_a_c(DATA_PORT, f"data_read_{index}")
    elif scenario == "control-first-status-second":
        low = 0x34 if parameter is None else parameter & 0xFF
        z.out_c_a(CONTROL_PORT, low, "control_first_byte_only")
        z.in_a_c(CONTROL_PORT, "status_read_between_control_bytes")
        z.out_c_a(CONTROL_PORT, 0x40, "control_second_byte_after_status")
        z.out_c_a(DATA_PORT, 0xA5, "data_write_after_control_sequence")
    elif scenario == "vram-wrap":
        z.command(0x3FFF, 1, "vram_write_command_at_last_address")
        z.out_c_a(DATA_PORT, 0xA5, "vram_write_at_3fff")
        z.out_c_a(DATA_PORT, 0x5A, "vram_write_after_wrap")
    elif scenario == "status-repeat":
        z.in_a_c(CONTROL_PORT, "status_read_0")
        z.in_a_c(CONTROL_PORT, "status_read_1")
    else:
        raise AssertionError("scenario dispatch incomplete")

    program = z.finish()
    rom = bytearray([0xFF]) * ROM_SIZE
    rom[0:3] = bytes((0xC3, 0x00, 0x01))  # JP $0100
    bootstrap = bytes((0xF3, 0x31, 0xF0, 0xDF, 0xC3, 0x00, 0x02))
    rom[BOOTSTRAP_OFFSET:BOOTSTRAP_OFFSET + len(bootstrap)] = bootstrap
    rom[TEST_ENTRY:TEST_ENTRY + len(program)] = program
    rom[HEADER_OFFSET:HEADER_OFFSET + 16] = b"TMR SEGA" + bytes(8)
    checksum = sum(rom[:HEADER_OFFSET] + rom[HEADER_OFFSET + 16:]) & 0xFFFF
    rom[HEADER_OFFSET + 10] = checksum & 0xFF
    rom[HEADER_OFFSET + 11] = (checksum >> 8) & 0xFF
    rom[HEADER_OFFSET + 15] = SMS_HEADER_REGION_SIZE

    image = bytes(rom)
    manifest: dict[str, object] = {
        "title": "SUN SMS1 VDP Diagnostic 001",
        "scenario": scenario,
        "parameter": parameter,
        "profile": "SMS1 NTSC-U / VDP 315-5124",
        "rom_size_bytes": ROM_SIZE,
        "sha256": hashlib.sha256(image).hexdigest(),
        "sync_marker": "Z80 PC=$0200 before the first scenario I/O instruction",
        "cpu_clock_hz_reference": CPU_CLOCK_HZ,
        "timestamp_basis": "Z80 instruction-boundary T-states relative to $0200; not a VDP physical SAMPLE/COMMIT edge",
        "program_tstates_before_halt": z.tstates,
        "io_event_count": len(z.events),
        "readback_storage": {"start": READBACK_BASE, "bytes": z.read_index},
        "events": z.events,
        "expected_readback": ({"vram-back-to-back-readback": [0x12, 0x34, 0x56, 0x78], "write-status-write-readback": [0xA5, 0x5A], "one-byte-control-read-address": [0x5A], "one-byte-control-write-address": [0xA5], "write-then-read": [0xA5]}.get(scenario, [])),
        "expected_readback_stages": ({"vram-back-to-back-readback": [f"vram_back_to_back_readback_{i}" for i in range(4)], "write-status-write-readback": ["status_write_readback_0", "status_write_readback_1"], "one-byte-control-read-address": ["one_byte_control_readback"], "one-byte-control-write-address": ["one_byte_control_write_readback"], "write-then-read": ["data_read_0"]}.get(scenario, [])),
        "limitations": [
            "Original SUN-authored stimulus; no third-party ROM code or binary data.",
            "Generated ROMs/manifests are local test artifacts and must not be committed.",
            "The ROM is stimulus only, not a physical hardware oracle.",
            "IN/OUT instruction timestamps do not identify a 315-5124 internal acceptance edge.",
            "No display-phase sweep is performed by these base fixtures.",
            "Snapshot/restore requires an external emulator harness and is not tested by the ROM itself.",
            "VRAM/CRAM state and pending operations require disposable emulator instrumentation for direct observation.",
        ],
    }
    validate_artifacts(image, manifest)
    return image, manifest


def validate_artifacts(rom: bytes, manifest: dict[str, object]) -> None:
    if len(rom) != ROM_SIZE:
        raise ValueError(f"unexpected ROM size: {len(rom)}")
    if rom[:3] != bytes((0xC3, 0x00, 0x01)):
        raise ValueError("reset vector must jump to $0100")
    if rom[0x100:0x107] != bytes((0xF3, 0x31, 0xF0, 0xDF, 0xC3, 0x00, 0x02)):
        raise ValueError("invalid bootstrap")
    if rom[HEADER_OFFSET:HEADER_OFFSET + 8] != b"TMR SEGA":
        raise ValueError("SMS header signature missing")
    if rom[HEADER_OFFSET + 15] != SMS_HEADER_REGION_SIZE:
        raise ValueError("unexpected SMS header region/checksum range")
    expected = sum(rom[:HEADER_OFFSET] + rom[HEADER_OFFSET + 16:]) & 0xFFFF
    actual = rom[HEADER_OFFSET + 10] | (rom[HEADER_OFFSET + 11] << 8)
    if actual != expected:
        raise ValueError("SMS header checksum mismatch")
    if hashlib.sha256(rom).hexdigest() != manifest.get("sha256"):
        raise ValueError("manifest SHA-256 mismatch")
    if int(manifest["program_tstates_before_halt"]) < 0:
        raise ValueError("invalid program T-state count")
    events = manifest.get("events")
    if not isinstance(events, list) or not events:
        raise ValueError("scenario has no I/O events")
    starts = [int(event["instruction_start_tstate"]) for event in events]
    if starts != sorted(starts) or len(starts) != len(set(starts)):
        raise ValueError("I/O event timestamps must be strictly increasing")
    for event in events:
        port = int(event["port16"])
        if port not in (DATA_PORT, CONTROL_PORT):
            raise ValueError(f"unexpected VDP port {port:#06x}")
        if event["kind"] == "OUT" and not 0 <= int(event["value"]) <= 0xFF:
            raise ValueError("OUT data byte is outside u8")
        if event["kind"] == "IN" and not READBACK_BASE <= int(event["store_address"]) < READBACK_BASE + 256:
            raise ValueError("IN readback store outside reserved RAM window")
    if manifest["scenario"] == "vram-wrap" and not any(
        event.get("stage") == "vram_write_after_wrap" for event in events
    ):
        raise ValueError("wrap fixture missing second data write")


def write_scenario(output_dir: Path, scenario: str, parameter: int | None = None) -> dict[str, object]:
    rom, manifest = build_scenario(scenario, parameter)
    output_dir.mkdir(parents=True, exist_ok=True)
    suffix = "" if parameter is None else f"_{parameter:04X}"
    stem = f"sms1_vdp_diag_001_{scenario}{suffix}"
    rom_path = output_dir / f"{stem}.sms"
    manifest_path = output_dir / f"{stem}.json"
    rom_path.write_bytes(rom)
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8", newline="\n")
    return {"rom": str(rom_path), "manifest": str(manifest_path), "sha256": manifest["sha256"]}


def main() -> None:
    parser = argparse.ArgumentParser(description="Build original SUN SMS1 VDP diagnostic ROMs.")
    parser.add_argument("--scenario", choices=SCENARIOS)
    parser.add_argument("--parameter", help="14-bit VRAM/CRAM address or low control byte; use 0x prefix")
    parser.add_argument("--batch", action="store_true", help="generate all base VDP diagnostic scenarios")
    parser.add_argument("--out-dir", type=Path, default=Path("SUN-V2/tests/roms"))
    args = parser.parse_args()
    if args.batch:
        if args.scenario is not None or args.parameter is not None:
            parser.error("--batch cannot be combined with --scenario or --parameter")
        results = [write_scenario(args.out_dir, scenario) for scenario in SCENARIOS]
        print("Static ROM validation: PASS")
        print(f"Generated {len(results)} VDP diagnostic ROMs in {args.out_dir}")
        for result in results:
            print(f"{result['sha256']}  {result['rom']}")
        return
    if args.scenario is None:
        parser.error("--scenario is required unless --batch is used")
    parameter = None if args.parameter is None else int(args.parameter, 0)
    result = write_scenario(args.out_dir, args.scenario, parameter)
    print("Static ROM validation: PASS")
    print(f"Scenario: {args.scenario}")
    print(f"ROM: {result['rom']}")
    print(f"SHA-256: {result['sha256']}")


if __name__ == "__main__":
    main()

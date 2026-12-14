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
SMS_HEADER_REGION_SIZE = 0x4C  # SMS Export + 32 KiB checksum range
SWEEP_GAPS = range(18, 2066)
BOOTSTRAP_OFFSET = 0x0100
TEST_ENTRY = 0x0200
CPU_CLOCK_HZ = 3_579_545
OUT_C_A = (0xED, 0x79)
ADDRESS_PORTS = (0x40, 0x41, 0x5E, 0x5F, 0x7E, 0x7F)
ADDRESS_HIGH_BYTES = (0x00, 0x40, 0x80, 0xC0)
NOISE_CONTROLS = (0xE0, 0xE4, 0xE1, 0xE5, 0xE2, 0xE6)
REGISTER_SWEEP_DELAY = 0x2000  # ~59.6 ms per data value at SMS1 NTSC-U.
REGISTER_SWEEP_REGISTERS = tuple(range(8))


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
        self.emit(0xC3, 0, 0)  # JP nn
        self.fixups.append((len(self.code) - 2, name, "abs16"))

    def call(self, name: str) -> None:
        self.emit(0xCD, 0, 0)  # CALL nn
        self.fixups.append((len(self.code) - 2, name, "abs16"))

    def jr_nz(self, name: str) -> None:
        self.emit(0x20, 0)  # JR NZ,e
        self.fixups.append((len(self.code) - 1, name, "rel8"))

    def ld_bc(self, address: int) -> None:
        self.emit(0x01, address & 0xFF, (address >> 8) & 0xFF)  # LD BC,nn

    def ld_de(self, count: int) -> None:
        if not 1 <= count <= 0xFFFF:
            raise ValueError("delay loop count must be in 1..65535")
        self.emit(0x11, count & 0xFF, (count >> 8) & 0xFF)  # LD DE,nn
        self.delay_counts.append(count)

    def ld_a(self, value: int) -> None:
        self.emit(0x3E, value)  # LD A,n

    def out_c_a(self, address: int, value: int, stage: str) -> None:
        if not 0 <= address <= 0xFFFF:
            raise ValueError("OUT (C),A address must be 16-bit")
        self.ld_bc(address)
        self.ld_a(value)
        start = self.tstates + 17  # LD BC,nn (10) + LD A,n (7).
        self.emit(*OUT_C_A)
        self.tstates += 29  # LD BC,nn (10) + LD A,n (7) + OUT (C),A (12).
        self.writes.append({
            "stage": stage,
            "port16": address,
            "data": value,
            "rom_offset": BOOTSTRAP_OFFSET + len(self.code) - 2,
            "out_instruction_start_tstate": start,
            "out_instruction_end_tstate": self.tstates,
        })

    def out_c_r_current_port(self, address: int, register: str, value: int, stage: str) -> None:
        """Emit one 12T OUT (C),r and record its source register."""
        opcodes = {
            "B": (0xED, 0x41),
            "D": (0xED, 0x51),
            "E": (0xED, 0x59),
            "H": (0xED, 0x61),
            "L": (0xED, 0x69),
            "A": (0xED, 0x79),
        }
        if register not in opcodes:
            raise ValueError(f"unsupported OUT (C),r register: {register}")
        if not 0 <= address <= 0xFFFF or not 0 <= value <= 0xFF:
            raise ValueError("OUT (C),r address/data out of range")
        start = self.tstates
        self.emit(*opcodes[register])
        self.tstates += 12
        self.writes.append({
            "stage": stage,
            "port16": address,
            "data": value,
            "source_register": register,
            "rom_offset": BOOTSTRAP_OFFSET + len(self.code) - 2,
            "out_instruction_start_tstate": start,
            "out_instruction_end_tstate": self.tstates,
        })

    def delay_loop(self, count: int = 0xFFFF) -> None:
        """Wait exactly 26*count+32 T-states from LD DE through RET."""
        self.ld_de(count)
        self.call("delay_de")
        self.tstates += 26 * count + 32  # LD DE 10 + CALL 17 + (26*n+5).

    def exact_gap(self, cycles: int) -> None:
        """Emit a deterministic gap using only NOP (4T) and LD A,0 (7T)."""
        if cycles < 0:
            raise ValueError("gap cannot be negative")
        # Linear-time reachability DP; reconstruct any exact 4T/7T sequence.
        reachable = [False] * (cycles + 1)
        reachable[0] = True
        for total in range(1, cycles + 1):
            reachable[total] = (total >= 4 and reachable[total - 4]) or (total >= 7 and reachable[total - 7])
        if not reachable[cycles]:
            raise ValueError(f"gap {cycles}T is not representable by 4T/7T padding; use >=18T")
        remaining = cycles
        while remaining:
            if remaining >= 4 and reachable[remaining - 4]:
                self.emit(0x00)  # NOP (4T)
                remaining -= 4
                self.tstates += 4
            else:
                self.emit(0x3E, 0x00)  # LD A,0 (7T)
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
    z.emit(0xF3)  # DI
    z.emit(0x31, 0xF0, 0xDF)  # LD SP,$DFF0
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


def emit_all_channels_muted(z: Z80Builder) -> None:
    for channel in range(4):
        z.out_c_a(0x007F, 0x9F | (channel << 5), f"channel_{channel}_volume_mute")


def emit_tone_period(z: Z80Builder, channel: int, period: int, stage: str) -> None:
    if channel not in (0, 1, 2) or not 0 <= period <= 0x3FF:
        raise ValueError("tone channel must be 0..2 and period must be 0..0x3FF")
    z.out_c_a(0x007F, 0x80 | (channel << 5) | (period & 0x0F), stage + "_latch")
    z.out_c_a(0x007F, (period >> 4) & 0x3F, stage + "_data")


def build_scenario(scenario: str, parameter: int | None, reset_procedure: str | None = None) -> tuple[bytes, dict[str, object]]:
    z = Z80Builder()
    emit_bootstrap(z)

    if scenario in ("cold-start", "reset-first-data"):
        # First PSG write is intentionally a data byte before any latch byte.
        z.out_c_a(0x007F, 0x0F, "cold_start_first_data_byte")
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

    elif scenario == "register-data-sweep":
        if parameter not in REGISTER_SWEEP_REGISTERS:
            raise ValueError("register-data-sweep parameter must be register index 0..7")
        register = int(parameter)
        channel = register >> 1
        is_volume = bool(register & 1)
        emit_all_channels_muted(z)
        if channel < 3:
            emit_tone_period(z, channel, 254, f"register_{register}_carrier_tone{channel}")
        else:
            z.out_c_a(0x007F, 0xE4, "register_6_noise_carrier_white_rate0")
        if is_volume:
            # Use an explicit latch byte for each attenuation value so every
            # sweep write selects its target register. The separate volume-data
            # scenario tests continuation bytes after a volume latch.
            values = range(16)
        elif register == 6:
            z.out_c_a(0x007F, 0xF0, "register_6_noise_volume_full")
            z.out_c_a(0x007F, 0xE0, "register_6_noise_control_latch")
            values = range(8)
        else:
            z.out_c_a(0x007F, 0x90 | (channel << 5), f"register_{register}_tone_volume_full")
            z.out_c_a(0x007F, 0x80 | (channel << 5) | 0x0E, f"register_{register}_tone_period_latch")
            values = range(64)
        for value in values:
            data = (0x90 | (channel << 5) | value) if is_volume else value
            z.out_c_a(0x007F, data, f"register_{register}_data_{value:02X}")
            z.delay_loop(REGISTER_SWEEP_DELAY)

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
            # Negative controls only with B=0 on the plain SMS1 profile.
        for low in (0xC0, 0xC1):
            stage = f"negative_{low:02X}"
            z.out_c_a(0x007F, 0x90, stage + "_canonical_restore")
            z.delay_loop(0x3FFF)
            for index, value in enumerate((0x9F, 0x90, 0x9F, 0x90)):
                z.out_c_a(low, value, f"{stage}_toggle_{index}")
                z.delay_loop(0x3FFF)
            z.out_c_a(0x007F, 0x90, stage + "_canonical_end")
            z.delay_loop(0x3FFF)

    elif scenario == "fast-burst":
        # Preload all source registers, then issue six consecutive 12T OUTs.
        # Repeat on both SMS PSG decode ports, 7E and 7F.
        values = (
            ("B", 0x9F),  # latch channel-0 volume = 15
            ("D", 0x00),  # continuation data = 0
            ("E", 0x9F),  # relatch channel-0 volume = 15
            ("H", 0x05),  # continuation data = 5
            ("L", 0x9F),  # relatch channel-0 volume = 15
            ("A", 0x0A),  # continuation data = 10
        )
        for low in (0x7E, 0x7F):
            address = (0x9F << 8) | low
            prefix = f"fast_burst_{low:02X}"
            z.ld_bc(address)
            z.tstates += 10
            z.emit(0x11, 0x9F, 0x00)  # LD DE,$009F
            z.tstates += 10
            z.emit(0x21, 0x9F, 0x05)  # LD HL,$059F
            z.tstates += 10
            z.ld_a(0x0A)
            z.tstates += 7
            for index, (register, value) in enumerate(values):
                z.out_c_r_current_port(
                    address, register, value, f"{prefix}_write_{index}_{register}"
                )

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

    elif scenario == "noise-control":
        if parameter not in NOISE_CONTROLS:
            raise ValueError("noise-control parameter must be one of E0,E1,E2,E4,E5,E6")
        emit_noise_setup(z)
        z.out_c_a(0x007F, parameter, f"noise_control_{parameter:02X}")
        z.delay_loop()

    elif scenario == "tone2-noise-period":
        if parameter not in (0, 1, 2):
            raise ValueError("tone2-noise-period parameter must be 0, 1 or 2")
        z.out_c_a(0x007F, 0x9F, "tone0_volume_mute")
        z.out_c_a(0x007F, 0xBF, "tone1_volume_mute")
        z.out_c_a(0x007F, 0xC0, "tone2_initial_period64_latch")
        z.out_c_a(0x007F, 0x04, "tone2_initial_period64_data")
        z.out_c_a(0x007F, 0xDF, "tone2_volume_mute")
        z.out_c_a(0x007F, 0xF0, "noise_volume_max")
        z.out_c_a(0x007F, 0xE3, "tone2_noise_periodic_enable")
        z.out_c_a(0x007F, 0xC0 | parameter, f"tone2_period_{parameter}_latch_while_noise_active")
        z.out_c_a(0x007F, 0x00, f"tone2_period_{parameter}_data_while_noise_active")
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
    z.emit(0x76)  # HALT with interrupts disabled.
    z.emit(0x18, 0xFD)  # JR back to HALT if execution is resumed.
    z.label("delay_de")
    z.emit(0x1B, 0x7A, 0xB3)  # DEC DE; LD A,D; OR E
    z.jr_nz("delay_de")
    z.emit(0xC9)  # RET

    program = z.finish()
    rom = bytearray([0xFF]) * ROM_SIZE
    rom[0:3] = bytes((0xC3, 0x00, 0x01))  # JP $0100
    rom[BOOTSTRAP_OFFSET:BOOTSTRAP_OFFSET + len(program)] = program
    rom[HEADER_OFFSET:HEADER_OFFSET + 16] = b"TMR SEGA" + bytes(8)
    checksum = sum(rom[:HEADER_OFFSET] + rom[HEADER_OFFSET + 16:]) & 0xFFFF
    rom[HEADER_OFFSET + 10] = checksum & 0xFF
    rom[HEADER_OFFSET + 11] = (checksum >> 8) & 0xFF
    rom[HEADER_OFFSET + 12:HEADER_OFFSET + 15] = bytes((0, 0, 0))
    rom[HEADER_OFFSET + 15] = SMS_HEADER_REGION_SIZE

    digest = hashlib.sha256(rom).hexdigest()
    duration_tstates = z.tstates
    manifest: dict[str, object] = {
        "title": "SUN SMS1 PSG Diagnostic 001",
        "scenario": scenario,
        "parameter": parameter,
        "profile": "SMS1 NTSC-U / VDP 315-5124 / MAME shortname sms1, machine configuration sms1_ntsc",
        "bios": "disabled/absent; cold-start fixtures require no prior PSG writes",
        "reset_procedure": reset_procedure if scenario == "reset-first-data" else ("cold_power_on; no emulator reset API invoked" if scenario == "cold-start" else "fresh_cold_power_on"),
        "capture_policy": (
            {"continue_after_cpu_halt": True, "minimum_lfsr_shifts": 65536, "stop_if_complete_state_cycle_repeats": True, "cycle_detection_fields": ["noise_lfsr", "noise_counter", "noise_flip", "noise_output", "noise_control", "divider_phase"]}
            if scenario == "noise-control" else
            {"continue_after_cpu_halt": True, "minimum_psg_ticks_after_last_noise_write": 4096}
            if scenario in ("tone2-steady", "tone2-noise-period") else
            {"continue_after_cpu_halt": True, "minimum_psg_ticks_after_target_write": 1024}
            if scenario in ("tone2-rewrite", "noise-control-rewrite") else
            {"continue_after_cpu_halt": False, "data_value_count": (16 if int(parameter) & 1 else (8 if int(parameter) == 6 else 64)), "minimum_cpu_tstates_after_each_register_write": 26 * REGISTER_SWEEP_DELAY + 32, "sample_window_basis": "one delay interval after each register write; use manifest write timestamps to segment PCM"}
            if scenario == "register-data-sweep" else
            {"continue_after_cpu_halt": False}
        ),
        "rom_size_bytes": ROM_SIZE,
        "header_offset": HEADER_OFFSET,
        "header_region_size_byte": "0x4C (SMS export, 32 KiB checksum range)",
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
            "Tone-2 rewrite scenarios are independent cold-start runs. The chosen offset set must be recorded; one offset does not close the full phase sweep.",
            "register-data-sweep exercises all eight selected registers, but PCM level is descriptive only; capture digital register/channel state for semantic comparison."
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
    if rom[HEADER_OFFSET + 15] != SMS_HEADER_REGION_SIZE:
        raise ValueError("header must identify SMS export / 32 KiB checksum range (0x4C)")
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
        if first["stage"] != "cold_start_first_data_byte" or first["port16"] != 0x007F or first["data"] != 0x0F:
            raise ValueError("cold-start scenario must begin with an unlatch data byte to $007F")
        if len(writes) < 2 or writes[1]["data"] != 0x8E:
            raise ValueError("first-data discriminator must next select tone 0 low nibble")
        reset_path = manifest.get("reset_procedure")
        if manifest["scenario"] == "reset-first-data" and (not isinstance(reset_path, str) or not reset_path.strip()):
            raise ValueError("reset-first-data requires an explicit external reset procedure")
    if manifest["scenario"] == "register-data-sweep":
        register = int(manifest["parameter"])
        expected_values = list(range(16 if register & 1 else (8 if register == 6 else 64)))
        prefix = f"register_{register}_data_"
        data_writes = [write for write in writes if str(write["stage"]).startswith(prefix)]
        expected_bytes = (
            [0x90 | ((register >> 1) << 5) | value for value in expected_values]
            if register & 1 else expected_values
        )
        if [int(write["data"]) for write in data_writes] != expected_bytes:
            raise ValueError("register-data-sweep does not emit the complete ordered register-value range")
        if register & 1:
            if any((int(write["data"]) & 0x90) != 0x90 for write in data_writes):
                raise ValueError("volume register sweep must use latch bytes with bit 7 and bit 4 set")
            if any(((int(write["data"]) >> 5) & 0x03) != (register >> 1) for write in data_writes):
                raise ValueError("volume register sweep latch bytes target the wrong channel")
        elif any(int(write["data"]) & 0x80 for write in data_writes):
            raise ValueError("tone-period/noise continuation data bytes must have bit 7 clear")
        if len([count for count in manifest["delay_loop_counts"] if count == REGISTER_SWEEP_DELAY]) != len(expected_values):
            raise ValueError("register-data-sweep must provide one bounded observation window per register value")
    if manifest["scenario"] == "tone2-noise-period":
        period = int(manifest["parameter"])
        stages = {str(write["stage"]) for write in writes}
        enable_index = next((i for i, write in enumerate(writes) if write["stage"] == "tone2_noise_periodic_enable"), -1)
        period_index = next((i for i, write in enumerate(writes) if write["stage"] == f"tone2_period_{period}_latch_while_noise_active"), -1)
        if f"tone2_period_{period}_data_while_noise_active" not in stages or enable_index < 0 or period_index <= enable_index:
            raise ValueError("Tone-2 boundary period must be rewritten after Tone-2 noise is active")
    if manifest["scenario"] == "noise-control":
        policy = manifest.get("capture_policy", {})
        if not isinstance(policy, dict) or policy.get("minimum_lfsr_shifts") != 65536:
            raise ValueError("fixed-noise fixtures must request at least 65,536 LFSR shifts")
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


def write_scenario(output_dir: Path, scenario: str, parameter: int | None, reset_procedure: str | None = None) -> dict[str, object]:
    rom, manifest = build_scenario(scenario, parameter, reset_procedure)
    output_dir.mkdir(parents=True, exist_ok=True)
    suffix = "" if parameter is None else f"_{parameter:04X}"
    stem = f"sms1_psg_diag_001_{scenario}{suffix}"
    rom_path = output_dir / f"{stem}.sms"
    manifest_path = output_dir / f"{stem}.json"
    rom_path.write_bytes(rom)
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8", newline="\n")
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
        "cold-start", "reset-first-data", "volume-data", "register-data-sweep", "address-matrix", "fast-burst", "tone-period",
        "noise-control", "tone2-noise-period", "tone2-steady", "tone2-rewrite", "noise-control-rewrite"
    ))
    parser.add_argument("--parameter", help="scenario parameter: period, noise control byte, or exact T-state gap (use 0x prefix for hex)")
    parser.add_argument("--reset-procedure", help="exact external emulator reset API/path used for reset-first-data; required for that scenario")
    parser.add_argument("--batch-tone2-sweep", action="store_true", help="generate one cold-start ROM for each Tone-2 rewrite gap 18..2065")
    parser.add_argument("--batch-noise-control-sweep", action="store_true", help="generate one cold-start ROM for each noise-control rewrite gap 18..2065")
    parser.add_argument("--batch-register-data-sweep", action="store_true", help="generate eight ROMs, one for each PSG register, sweeping all legal data values")
    parser.add_argument("--out-dir", type=Path, default=Path("SUN-V2/tests/roms"), help="local ignored ROM directory")
    args = parser.parse_args()

    batch_modes = (args.batch_tone2_sweep, args.batch_noise_control_sweep, args.batch_register_data_sweep)
    if sum(bool(value) for value in batch_modes) > 1:
        parser.error("choose only one batch sweep per invocation")
    if any(batch_modes):
        if args.scenario is not None or args.parameter is not None or args.reset_procedure is not None:
            parser.error("batch sweeps cannot be combined with --scenario, --parameter or --reset-procedure")
        if args.batch_register_data_sweep:
            results = [write_scenario(args.out_dir, "register-data-sweep", register) for register in REGISTER_SWEEP_REGISTERS]
            print("Static ROM validation: PASS")
            print("Generated 8 register-data sweep ROMs covering all PSG registers.")
            print(f"Output: {args.out_dir}")
            for result in results:
                print(f"writes={result['writes']} SHA-256={result['sha256']}")
            return
        scenario = "tone2-rewrite" if args.batch_tone2_sweep else "noise-control-rewrite"
        results = [write_scenario(args.out_dir, scenario, gap) for gap in SWEEP_GAPS]
        print("Static ROM validation: PASS")
        print(f"Generated {len(results)} independent cold-start {scenario} ROMs (gaps 18..2065 T-states).")
        print(f"Output: {args.out_dir}")
        print(f"First SHA-256: {results[0]['sha256']}")
        print(f"Last SHA-256: {results[-1]['sha256']}")
        return

    if args.scenario is None:
        parser.error("--scenario is required unless a batch sweep is used")
    if args.scenario == "reset-first-data" and not args.reset_procedure:
        parser.error("--scenario reset-first-data requires --reset-procedure with the exact external reset API/path")
    if args.scenario != "reset-first-data" and args.reset_procedure is not None:
        parser.error("--reset-procedure is valid only for reset-first-data")
    parameter = parse_parameter(args.parameter)
    result = write_scenario(args.out_dir, args.scenario, parameter, args.reset_procedure)
    print("Static ROM validation: PASS")
    print(f"Scenario: {args.scenario} / parameter={parameter}")
    print(f"ROM: {result['rom']} ({ROM_SIZE} bytes)")
    print(f"SHA-256: {result['sha256']}")
    print(f"Writes: {result['writes']}")
    print(f"Estimated emulated duration: {result['duration']:.6f} s")


if __name__ == "__main__":
    main()

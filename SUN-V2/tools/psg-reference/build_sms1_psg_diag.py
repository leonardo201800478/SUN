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
            {"continue_after_cpu_halt": False}
        ),
        "rom_size_bytes": ROM_SIZE,

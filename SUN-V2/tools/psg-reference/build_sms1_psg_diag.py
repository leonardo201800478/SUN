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

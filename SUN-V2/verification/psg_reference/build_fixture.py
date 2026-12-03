from __future__ import annotations

import argparse
import hashlib
import json
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

ROM_SIZE = 0x8000
DEFAULT_PORT = 0x007F
TONE0 = 0
TONE2 = 2


@dataclass(frozen=True)
class WriteEvent:
    ordinal: int
    label: str
    port: int
    data: int
    out_start_tstate: int
    out_end_tstate: int


class Program:
    """Small deterministic emitter for the Z80 instructions used by the PSG ROM."""

    def __init__(self) -> None:
        self.code = bytearray()
        self.tstates = 0
        self.writes: list[WriteEvent] = []
        self.delays: list[dict[str, int]] = []

    def emit(self, data: bytes | bytearray | list[int], cycles: int) -> None:
        self.code.extend(data)
        self.tstates += cycles

    def preamble(self) -> None:
        self.emit([0xF3], 4)                 # DI
        self.emit([0x31, 0xF0, 0xDF], 10)    # LD SP,$DFF0

    def psg_write(self, port: int, data: int, label: str) -> None:
        if not 0 <= port <= 0xFFFF:
            raise ValueError("I/O port must be a 16-bit value")
        if not 0 <= data <= 0xFF:
            raise ValueError("PSG data must be one byte")
        self.emit([0x01, port & 0xFF, (port >> 8) & 0xFF], 10)  # LD BC,port
        self.emit([0x3E, data], 7)                             # LD A,data
        start = self.tstates
        self.emit([0xED, 0x79], 12)                            # OUT (C),A
        self.writes.append(
            WriteEvent(
                ordinal=len(self.writes),
                label=label,
                port=port,
                data=data,
                out_start_tstate=start,
                out_end_tstate=self.tstates,
            )
        )

    def delay(self, cycles: int) -> None:
        """Emit an exact side-effect-bounded delay in Z80 T-states.

        Delays below 11 T-states are rejected. The residue-correction
        instructions may touch general registers or scratch RAM at $C000;
        the caller reloads BC and A before the next PSG write. No I/O is used.
        """
        if cycles < 0:
            raise ValueError("delay cannot be negative")
        if cycles == 0:
            return
        if cycles < 11:
            raise ValueError("non-zero delay must be at least 11 T-states")

        delay_start = self.tstates
        residue = cycles % 4
        adjustment = 0
        if residue == 1:
            self.emit([0x32, 0x00, 0xC0], 13)  # LD ($C000),A; scratch RAM only
            adjustment = 13
        elif residue == 2:
            self.emit([0x23], 6)               # INC HL
            adjustment = 6
        elif residue == 3:
            self.emit([0x3E, 0x00], 7)         # LD A,0
            adjustment = 7

        remaining = cycles - adjustment
        if remaining < 0 or remaining % 4:
            raise AssertionError("delay decomposition failed")
        nops = remaining // 4
        self.emit(bytes([0x00]) * nops, remaining)  # NOP
        self.delays.append(
            {
                "ordinal": len(self.delays),
                "requested_tstates": cycles,
                "start_tstate": delay_start,
                "end_tstate": self.tstates,
            }
        )

    def finish(self) -> bytes:
        self.emit([0x76], 4)  # HALT; interrupts remain disabled
        if len(self.code) > ROM_SIZE:
            raise ValueError(f"fixture code exceeds {ROM_SIZE} bytes")
        return bytes(self.code).ljust(ROM_SIZE, b"\x00")


def tone_latch(channel: int, period: int) -> int:
    if channel not in (0, 1, 2):
        raise ValueError("tone channel must be 0, 1 or 2")
    if not 0 <= period <= 0x3FF:
        raise ValueError("tone period must be 10-bit")
    return 0x80 | (channel << 5) | (period & 0x0F)


def tone_data(period: int) -> int:
    if not 0 <= period <= 0x3FF:
        raise ValueError("tone period must be 10-bit")
    return (period >> 4) & 0x3F


def volume_latch(channel: int, attenuation: int) -> int:
    if not 0 <= channel <= 3:
        raise ValueError("channel must be 0..3")
    if not 0 <= attenuation <= 0x0F:
        raise ValueError("attenuation must be 0..15")
    return 0x90 | (channel << 5) | attenuation


def build_fixture(
    scenario: str,
    *,
    delay_tstates: int = 512,
    sweep_count: int = 32,
    noise_control: int = 0xE0,
) -> tuple[bytes, dict[str, Any]]:
    valid = {
        "cold-start-first-data",
        "reset-first-data",
        "volume-data-byte",
        "address-alias-sweep",
        "high-byte-sweep",
        "tone-period-boundaries",
        "fixed-noise",
        "noise-control-rewrite-sweep",
        "tone2-rewrite-sweep",
    }
    if scenario not in valid:
        raise ValueError(f"unknown scenario: {scenario}")
    if sweep_count < 1 or sweep_count > 256:
        raise ValueError("sweep_count must be in 1..256")
    if delay_tstates and delay_tstates < 11:
        raise ValueError("delay_tstates must be zero or at least 11")
    if noise_control not in (0xE0, 0xE1, 0xE2, 0xE4, 0xE5, 0xE6):
        raise ValueError("noise_control must select fixed periodic/white rate 0..2")

    p = Program()
    p.preamble()

    if scenario in {"cold-start-first-data", "reset-first-data"}:
        label = "first-data-byte-after-cold-start" if scenario == "cold-start-first-data" else "first-data-byte-after-reset-software-init"
        p.psg_write(DEFAULT_PORT, 0x01, label)

    elif scenario == "volume-data-byte":
        p.psg_write(DEFAULT_PORT, tone_latch(TONE0, 0x80), "tone0-period-latch")
        p.psg_write(DEFAULT_PORT, tone_data(0x80), "tone0-period-data")
        p.psg_write(DEFAULT_PORT, volume_latch(TONE0, 0), "tone0-volume-latch-max")
        p.psg_write(DEFAULT_PORT, 0x0F, "volume-data-mute")
        p.delay(delay_tstates)
        p.psg_write(DEFAULT_PORT, 0x00, "volume-data-unmute")

    elif scenario == "address-alias-sweep":
        p.psg_write(DEFAULT_PORT, tone_latch(TONE0, 0x80), "tone0-period-latch")
        p.psg_write(DEFAULT_PORT, tone_data(0x80), "tone0-period-data")
        p.psg_write(DEFAULT_PORT, volume_latch(TONE0, 0), "tone0-volume-max")
        aliases = [0x0040, 0x0041, 0x005E, 0x005F, 0x007E, 0x007F, 0x00C0, 0x00C1]
        for port in aliases:
            p.psg_write(port, volume_latch(TONE0, 0x0F), f"mute-via-{port:04X}")
            p.delay(delay_tstates)
            p.psg_write(port, volume_latch(TONE0, 0), f"unmute-via-{port:04X}")
            p.delay(delay_tstates)

    elif scenario == "high-byte-sweep":
        p.psg_write(DEFAULT_PORT, tone_latch(TONE0, 0x80), "tone0-period-latch")
        p.psg_write(DEFAULT_PORT, tone_data(0x80), "tone0-period-data")
        p.psg_write(DEFAULT_PORT, volume_latch(TONE0, 0), "tone0-volume-max")
        for high in (0x00, 0x40, 0x80, 0xC0):
            port = (high << 8) | 0x7F
            p.psg_write(port, volume_latch(TONE0, 0x0F), f"mute-high-{high:02X}")
            p.delay(delay_tstates)
            p.psg_write(port, volume_latch(TONE0, 0), f"unmute-high-{high:02X}")
            p.delay(delay_tstates)

    elif scenario == "tone-period-boundaries":
        p.psg_write(DEFAULT_PORT, volume_latch(TONE0, 0), "tone0-volume-max")
        for period in (0, 1, 2, 3, 0x3FF):
            p.psg_write(DEFAULT_PORT, tone_latch(TONE0, period), f"tone0-period-{period}-latch")
            p.psg_write(DEFAULT_PORT, tone_data(period), f"tone0-period-{period}-data")
            p.delay(delay_tstates)

    elif scenario == "fixed-noise":
        p.psg_write(DEFAULT_PORT, volume_latch(3, 0), "noise-volume-max")
        p.psg_write(DEFAULT_PORT, noise_control, "fixed-noise-control")

    elif scenario == "noise-control-rewrite-sweep":
        p.psg_write(DEFAULT_PORT, volume_latch(3, 0), "noise-volume-max")
        p.psg_write(DEFAULT_PORT, 0xE0, "initial-periodic-rate-0")
        for i in range(sweep_count):
            p.delay(11 + (i % 16))
            control = 0xE4 if i % 2 == 0 else 0xE0
            p.psg_write(DEFAULT_PORT, control, f"noise-control-rewrite-{i}")

    elif scenario == "tone2-rewrite-sweep":
        n1, n2 = 0x40, 0x20
        p.psg_write(DEFAULT_PORT, tone_latch(TONE2, n1), "tone2-initial-latch")
        p.psg_write(DEFAULT_PORT, tone_data(n1), "tone2-initial-data")
        p.psg_write(DEFAULT_PORT, volume_latch(TONE2, 0x0F), "tone2-muted")
        p.psg_write(DEFAULT_PORT, volume_latch(3, 0), "noise-volume-max")
        p.psg_write(DEFAULT_PORT, 0xE3, "initial-periodic-tone2-noise")
        for i in range(sweep_count):
            p.delay(11 + (i % 16))
            period = n2 if i % 2 == 0 else n1
            p.psg_write(DEFAULT_PORT, tone_latch(TONE2, period), f"tone2-rewrite-{i}-latch")
            p.psg_write(DEFAULT_PORT, tone_data(period), f"tone2-rewrite-{i}-data")

    rom = p.finish()
    digest = hashlib.sha256(rom).hexdigest()
    manifest = {
        "schema": 1,
        "scenario": scenario,
        "profile": "SMS1 NTSC-U",
        "rom_size": len(rom),
        "rom_sha256": digest,
        "entry_point": "0x0000",
        "bios_assumption": "record actual emulator BIOS/reset configuration; ROM itself contains no BIOS",
        "reset_procedure": "cold_power_on" if scenario == "cold-start-first-data" else ("emulator_reset_or_software_init_before_boot" if scenario == "reset-first-data" else None),
        "bios_requirement": "disabled_or_verified_no_prior_PSG_writes" if scenario in {"cold-start-first-data", "reset-first-data"} else "record_presence_version_and_startup_path",
        "uniform_delay_tstates": delay_tstates if scenario in {"volume-data-byte", "address-alias-sweep", "high-byte-sweep", "tone-period-boundaries"} else None,
        "sweep_count": sweep_count if scenario in {"noise-control-rewrite-sweep", "tone2-rewrite-sweep"} else None,
        "noise_control": noise_control if scenario == "fixed-noise" else None,
        "tstates_through_halt": p.tstates,
        "writes": [asdict(w) for w in p.writes],
        "delays": p.delays,
        "status": "GENERATED_NOT_EXECUTED",
    }
    return rom, manifest


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate original deterministic SUN SMS1 PSG diagnostic ROMs.")
    parser.add_argument("--scenario", required=True, choices=sorted({
        "cold-start-first-data", "reset-first-data", "volume-data-byte", "address-alias-sweep",
        "high-byte-sweep", "tone-period-boundaries", "fixed-noise",
        "noise-control-rewrite-sweep", "tone2-rewrite-sweep",
    }))
    parser.add_argument("--delay-tstates", type=int, default=512)
    parser.add_argument("--sweep-count", type=int, default=32)
    parser.add_argument("--noise-control", type=lambda value: int(value, 0), default=0xE0)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, required=True)
    args = parser.parse_args()

    rom, manifest = build_fixture(
        args.scenario,
        delay_tstates=args.delay_tstates,
        sweep_count=args.sweep_count,
        noise_control=args.noise_control,
    )
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.manifest.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(rom)
    args.manifest.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(f"ROM: {args.output}")
    print(f"Size: {len(rom)}")
    print(f"SHA-256: {manifest['rom_sha256']}")
    print(f"Writes: {len(manifest['writes'])}")
    print("Status: GENERATED_NOT_EXECUTED")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

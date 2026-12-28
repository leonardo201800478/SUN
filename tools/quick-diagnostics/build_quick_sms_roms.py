#!/usr/bin/env python3
"""Build four small, original SMS diagnostic ROMs for the SUN fast loop.

These are behavior-focused smoke programs inspired by public diagnostic goals;
they do not copy third-party ROM code or data. Only Python's standard library
is required. Generated ROMs/manifests stay in the ignored tests/roms directory.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROM_SIZE = 0x8000
HEADER = 0x7FF0
ENTRY = 0x0200
BOOT = 0x0100

# SMS1 CRAM layout is --BBGGRR (two bits per component).
CRAM_BLUE = 0x30
CRAM_GREEN = 0x0C
CRAM_RED = 0x03


class Z80:
    """Tiny assembler for the exact instruction subset used by these fixtures."""

    def __init__(self) -> None:
        self.code = bytearray()
        self.labels: dict[str, int] = {}
        self.fixups: list[tuple[int, str, str]] = []
        self.events: list[dict[str, object]] = []
        self.failure_codes: dict[str, str] = {}
        self.check_index = 0

    def emit(self, *values: int) -> None:
        self.code.extend(v & 0xFF for v in values)

    def label(self, name: str) -> None:
        if name in self.labels:
            raise ValueError(f"duplicate label: {name}")
        self.labels[name] = len(self.code)

    def jp(self, label: str, condition: str = "always") -> None:
        op = {"always": 0xC3, "nz": 0xC2, "z": 0xCA}[condition]
        self.emit(op, 0, 0)
        self.fixups.append((len(self.code) - 2, label, "abs16"))

    def fail_with(self, code: int, description: str) -> None:
        if not 1 <= code <= 0xFF:
            raise ValueError("failure code must fit in one non-zero byte")
        self.failure_codes[str(code)] = description
        self.emit(0x16, code)  # LD D,code; set_result preserves D for runtime inspection.
        self.jp("fail")

    def ld_a(self, value: int) -> None:
        self.emit(0x3E, value)

    def ld_bc(self, value: int) -> None:
        self.emit(0x01, value & 0xFF, value >> 8)

    def out(self, port: int, value: int, stage: str) -> None:
        self.ld_bc(port)
        self.ld_a(value)
        offset = ENTRY + len(self.code)
        self.emit(0xED, 0x79)  # OUT (C),A
        self.events.append({"kind": "OUT", "stage": stage, "port": port, "value": value, "rom_offset": offset})

    def out_many(self, port: int, values: list[int], stage: str) -> None:
        self.ld_bc(port)
        start = ENTRY + len(self.code)
        for value in values:
            self.ld_a(value)
            self.emit(0xED, 0x79)
        self.events.append({
            "kind": "OUT_BULK", "stage": stage, "port": port,
            "count": len(values), "first_value": values[0] if values else None,
            "last_value": values[-1] if values else None, "rom_offset": start,
        })

    def inp(self, port: int, label: str, store: int) -> None:
        self.ld_bc(port)
        offset = ENTRY + len(self.code)
        self.emit(0xED, 0x78)  # IN A,(C)
        self.emit(0x32, store & 0xFF, store >> 8)  # LD (nn),A
        self.events.append({"kind": "IN", "stage": label, "port": port, "store": store, "rom_offset": offset})

    def expect_a(self, expected: int, code: int, description: str) -> None:
        """Fail only when A differs; preserve the observed byte in E."""
        success = f"check_ok_{self.check_index}"
        self.check_index += 1
        self.emit(0xFE, expected)  # CP n
        self.jp(success, "z")
        self.emit(0x5F)  # LD E,A: preserve the observed value on failure.
        self.fail_with(code, description)
        self.label(success)

    def expect_ram(self, address: int, expected: int, code: int, description: str) -> None:
        self.emit(0x3A, address & 0xFF, address >> 8)  # LD A,(nn)
        self.expect_a(expected, code, description)

    def vdp_address(self, address: int, write: bool, stage: str) -> None:
        if not 0 <= address <= 0x3FFF:
            raise ValueError("VDP address must be 14-bit")
        code = 1 if write else 0
        self.out(0x00BF, address & 0xFF, stage + "_low")
        self.out(0x00BF, (code << 6) | ((address >> 8) & 0x3F), stage + "_high")

    def write_vdp_register(self, register: int, value: int) -> None:
        self.out(0x00BF, value, f"vdp_r{register}_value")
        self.out(0x00BF, 0x80 | register, f"vdp_r{register}_select")

    def set_vdp_color(self, color: int) -> None:
        self.out(0x00BF, 0x00, "cram_address_low")
        self.out(0x00BF, 0xC0, "cram_address_high")
        self.out(0x00BE, color, "cram_color0")

    def finish(self) -> bytes:
        for pos, label, kind in self.fixups:
            if label not in self.labels:
                raise ValueError(f"undefined label: {label}")
            target = ENTRY + self.labels[label]
            if kind == "abs16":
                self.code[pos] = target & 0xFF
                self.code[pos + 1] = target >> 8
        return bytes(self.code)


def video_start(z: Z80) -> None:
    """Create a deterministic solid-color Mode 4 screen independent of VRAM power-on state."""
    z.write_vdp_register(0, 0x16)
    z.write_vdp_register(1, 0x40)  # blank display during deterministic setup
    z.write_vdp_register(2, 0x0E)  # name table at $3800
    z.write_vdp_register(4, 0x00)  # pattern table at $0000
    z.write_vdp_register(5, 0x7E)  # sprite table at $3F00
    z.write_vdp_register(6, 0x04)
    z.write_vdp_register(7, 0x00)  # backdrop palette index 0
    z.set_vdp_color(CRAM_BLUE)  # blue means running/incomplete
    z.vdp_address(0x0000, True, "clear_pattern0")
    z.out_many(0x00BE, [0] * 32, "pattern0_zero")
    z.vdp_address(0x3800, True, "clear_name_table")
    z.out_many(0x00BE, [0] * (32 * 28 * 2), "name_table_zero")
    z.vdp_address(0x3F00, True, "sprite_terminator")
    z.out(0x00BE, 0xD0, "sprite_table_terminator")
    z.write_vdp_register(1, 0x00)  # unblank display after deterministic setup


def set_result(z: Z80, passed: bool) -> None:
    z.set_vdp_color(CRAM_GREEN if passed else CRAM_RED)  # green / red
    z.out(0x0040, 0x80, "psg_tone0_latch")
    z.out(0x0040, 0x10 if passed else 0x04, "psg_tone0_period_high")
    z.out(0x0040, 0x90, "psg_tone0_volume")


def build_zexdoc() -> tuple[bytes, dict[str, object]]:
    z = Z80()
    video_start(z)
    # 7F + 01 = 80; check the result separately from the documented flags.
    z.emit(0x3E, 0x7F, 0xC6, 0x01, 0xF5, 0xC1)
    z.emit(0x78, 0xFE, 0x80)  # LD A,B; CP 80
    z.jp("add_result_ok", "z")
    z.emit(0x58)  # LD E,B: preserve the observed result for the failure trace.
    z.fail_with(1, "ADD result (expected 0x80; actual in E)")
    z.label("add_result_ok")
    z.emit(0x79, 0xE6, 0xD5, 0xFE, 0x94)  # LD A,C; mask S/Z/H/PV/C
    z.jp("add_flags_ok", "z")
    z.emit(0x59)  # LD E,C: preserve the observed F register for the failure trace.
    z.fail_with(2, "ADD S/Z/H/PV/C (actual F in E)")
    z.label("add_flags_ok")
    # 80 - 01 = 7F; H/PV/N set, C clear.
    z.emit(0x3E, 0x80, 0xD6, 0x01, 0xF5, 0xC1)
    z.emit(0x78, 0xFE, 0x7F)  # LD A,B; CP 7F
    z.jp("sub_result_ok", "z")
    z.emit(0x58)  # LD E,B: preserve the observed result for the failure trace.
    z.fail_with(3, "SUB result (expected 0x7F; actual in E)")
    z.label("sub_result_ok")
    z.emit(0x79, 0xE6, 0x17, 0xFE, 0x16)  # LD A,C; mask H/PV/N/C
    z.jp("sub_flags_ok", "z")
    z.emit(0x59)  # LD E,C: preserve the observed F register for the failure trace.
    z.fail_with(4, "SUB H/PV/N/C (actual F in E)")
    z.label("sub_flags_ok")
    z.label("pass")
    z.emit(0x16, 0x00)  # LD D,0: no failure
    set_result(z, True)
    z.emit(0x76)
    z.label("fail")
    set_result(z, False)
    z.emit(0x76)
    return package(z, "zexdoc-smoke", "Documented ALU result/flag subset; green + higher tone means pass.",
                   ["ADD result/flags", "SUB result/flags", "PUSH AF / POP BC; failure detail preserved in E"])


def build_zexall() -> tuple[bytes, dict[str, object]]:
    z = Z80()
    video_start(z)
    # BIT 3,A copies undocumented F3/F5 from operand bits 3/5 on NMOS Z80.
    z.emit(0x3E, 0x28, 0xCB, 0x5F, 0xF5, 0xC1, 0x79, 0xE6, 0x28)
    z.expect_a(0x28, 1, "BIT 3,A undocumented F3/F5")
    # Indexed-CB and ED absolute register-pair transfer.
    z.emit(0x21, 0x00, 0xC1, 0x36, 0x80)  # LD HL,C100; LD (HL),80
    z.emit(0xDD, 0x21, 0x00, 0xC1, 0xDD, 0xCB, 0x00, 0x46)  # LD IX,C100; BIT 0,(IX+0)
    z.emit(0xF5, 0xC1, 0x79, 0xE6, 0x40)  # inspect Z in F after indexed BIT
    z.expect_a(0x40, 2, "DD-CB indexed BIT Z flag")
    z.emit(0x01, 0x38, 0x28)  # LD BC,2838: deterministic ED readback payload
    z.emit(0xED, 0x43, 0x02, 0xC1)  # LD (C102),BC
    z.emit(0x3A, 0x02, 0xC1)  # read back C102
    z.expect_a(0x38, 3, "ED LD (nn),BC low-byte readback")
    z.emit(0x3A, 0x03, 0xC1)  # read back C103
    z.expect_a(0x28, 4, "ED LD (nn),BC high-byte readback")
    z.events.extend([
        {"kind": "MEM_READ", "stage": "ed_abs_bc_low_readback", "address": 0xC102, "expected": 0x38},
        {"kind": "MEM_READ", "stage": "ed_abs_bc_high_readback", "address": 0xC103, "expected": 0x28},
    ])
    z.label("pass")
    z.emit(0x16, 0x00)  # LD D,0: no failure
    set_result(z, True)
    z.emit(0x76)
    z.label("fail")
    set_result(z, False)
    z.emit(0x76)
    return package(z, "zexall-smoke", "Focused undocumented flag, indexed-CB and ED smoke; not full ZEXALL.",
                   ["BIT 3,A undocumented F3/F5", "DD-CB indexed BIT", "ED absolute BC store/readback"])


def build_vdp() -> tuple[bytes, dict[str, object]]:
    z = Z80()
    video_start(z)
    z.vdp_address(0x2000, True, "vram_write")
    z.out(0x00BE, 0x5A, "vram_write_0")
    z.out(0x00BE, 0xA5, "vram_write_1")
    z.vdp_address(0x2000, False, "vram_read")
    z.inp(0x00BE, "vram_read_0", 0xC001)
    z.expect_ram(0xC001, 0x5A, 1, "VRAM write/readback byte 0")
    z.inp(0x00BE, "vram_read_1", 0xC002)
    z.expect_ram(0xC002, 0xA5, 2, "VRAM write/readback byte 1")
    # Exercise SMS1 software-compatibility status read and verify its clean byte.
    z.inp(0x00BF, "vdp_status_ack", 0xC003)
    z.expect_ram(0xC003, 0x00, 3, "VDP status read byte")
    z.label("pass")
    z.emit(0x16, 0x00)  # LD D,0: no failure
    set_result(z, True)
    z.emit(0x76)
    z.label("fail")
    set_result(z, False)
    z.emit(0x76)
    return package(z, "smsvdptest-smoke", "VRAM write/read-buffer and destructive status-read path.",
                   ["VRAM write", "VRAM read-ahead", "status read/ack", "visible + audible completion marker"])


def build_system() -> tuple[bytes, dict[str, object]]:
    z = Z80()
    video_start(z)
    # Select ROM bank 3 in slot 3 ($8000-$BFFF), verify its marker, then restore bank 2.
    z.emit(0x3E, 0x03, 0x32, 0xFF, 0xFF, 0x3A, 0x00, 0x80)  # select bank 3; read slot marker
    z.expect_a(0xA7, 1, "Sega mapper bank 3 marker")
    z.events.extend([
        {"kind": "MEM_WRITE", "stage": "mapper_slot3_bank3", "address": 0xFFFF, "value": 3},
        {"kind": "MEM_READ", "stage": "mapper_bank3_marker", "address": 0x8000, "expected": 0xA7},
    ])
    z.emit(0x3E, 0x02, 0x32, 0xFF, 0xFF, 0x3A, 0x00, 0x80)  # select bank 2; read slot marker
    z.expect_a(0x52, 2, "Sega mapper bank 2 marker")
    z.events.extend([
        {"kind": "MEM_WRITE", "stage": "mapper_slot3_bank2", "address": 0xFFFF, "value": 2},
        {"kind": "MEM_READ", "stage": "mapper_bank2_marker", "address": 0x8000, "expected": 0x52},
    ])
    z.inp(0x00DC, "controller_p1", 0xC010)
    z.inp(0x007E, "v_counter", 0xC011)
    z.out(0x0040, 0x80, "psg_tone0_latch")
    z.out(0x0040, 0x08, "psg_tone0_period_high")
    z.out(0x0040, 0x90, "psg_tone0_volume")
    z.emit(0x16, 0x00)  # LD D,0: no failure
    set_result(z, True)  # green + higher PSG tone marks successful probes
    z.emit(0x76)
    z.label("fail")
    set_result(z, False)
    z.emit(0x76)
    rom, manifest = package(z, "sms-test-suite-smoke", "Sega mapper bank probe, controller/VCounter and PSG.",
                            ["mapper slot 3 bank 3/2 readback", "controller IN $DC", "VCounter IN $7E", "PSG tone", "blue running, green pass, red failure markers"],
                            rom_size=0x10000, size_code=0x4E)
    # Distinct signatures in banks 2 and 3; the Z80 reads them through slot 3.
    image = bytearray(rom)
    image[0x8000] = 0x52
    image[0xC000] = 0xA7
    checksum = sum(image[:HEADER] + image[HEADER + 16:]) & 0xFFFF
    image[HEADER + 10] = checksum & 0xFF
    image[HEADER + 11] = checksum >> 8
    manifest["rom_sha256"] = hashlib.sha256(image).hexdigest()
    manifest["bank_markers"] = {"bank2": "0x52", "bank3": "0xA7"}
    validate(image, manifest)
    return bytes(image), manifest


def package(z: Z80, name: str, purpose: str, checks: list[str], rom_size: int = ROM_SIZE, size_code: int = 0x4C) -> tuple[bytes, dict[str, object]]:
    program = z.finish()
    if ENTRY + len(program) >= HEADER:
        raise ValueError("diagnostic program overlaps SMS header")
    rom = bytearray(rom_size)
    rom[0:3] = bytes((0xC3, BOOT & 0xFF, BOOT >> 8))
    rom[BOOT:BOOT + 7] = bytes((0xF3, 0x31, 0xF0, 0xDF, 0xC3, ENTRY & 0xFF, ENTRY >> 8))
    rom[ENTRY:ENTRY + len(program)] = program
    rom[HEADER:HEADER + 16] = b"TMR SEGA" + bytes(8)
    checksum = sum(rom[:HEADER] + rom[HEADER + 16:]) & 0xFFFF
    rom[HEADER + 10] = checksum & 0xFF
    rom[HEADER + 11] = checksum >> 8
    rom[HEADER + 15] = size_code
    manifest = {
        "format": 1, "name": name, "purpose": purpose,
        "profile": "SMS1_NTSC_JAPAN", "rom_size": len(rom), "size_code": size_code,
        "rom_sha256": hashlib.sha256(rom).hexdigest(),
        "entry_pc": ENTRY, "checks": checks, "events": z.events,
        "failure_codes": z.failure_codes,
        "running_indicator": "blue backdrop before result",
        "pass_indicator": "green backdrop + higher PSG tone",
        "failure_indicator": "red backdrop + lower PSG tone",
        "limitations": [
            "Original SUN-authored quick smoke program, not a byte-for-byte clone of a third-party diagnostic ROM.",
            "Python validates ROM generation only; only executing the ROM in SUN validates the emulator runtime."
        ]
    }
    validate(rom, manifest)
    return bytes(rom), manifest


def validate(rom: bytes, manifest: dict[str, object]) -> None:
    if len(rom) != manifest["rom_size"] or rom[HEADER:HEADER + 8] != b"TMR SEGA" or rom[HEADER + 15] != manifest["size_code"]:
        raise ValueError("invalid SMS ROM header/size")
    expected = sum(rom[:HEADER] + rom[HEADER + 16:]) & 0xFFFF
    actual = rom[HEADER + 10] | (rom[HEADER + 11] << 8)
    if expected != actual:
        raise ValueError("SMS checksum mismatch")
    if hashlib.sha256(rom).hexdigest() != manifest["rom_sha256"]:
        raise ValueError("manifest SHA-256 mismatch")
    if rom[:3] != bytes((0xC3, BOOT & 0xFF, BOOT >> 8)):
        raise ValueError("reset vector mismatch")
    if rom[BOOT:BOOT + 7] != bytes((0xF3, 0x31, 0xF0, 0xDF, 0xC3, ENTRY & 0xFF, ENTRY >> 8)):
        raise ValueError("bootstrap mismatch")
    if not manifest["events"]:
        raise ValueError("missing observable I/O events")


BUILDERS = {
    "zexdoc": build_zexdoc,
    "zexall": build_zexall,
    "smsvdptest": build_vdp,
    "smstestsuite": build_system,
}


def write_all(out_dir: Path) -> list[Path]:
    out_dir.mkdir(parents=True, exist_ok=True)
    paths = []
    for key, builder in BUILDERS.items():
        rom, manifest = builder()
        rom_path = out_dir / f"sun-{key}-quick.sms"
        manifest_path = out_dir / f"sun-{key}-quick.json"
        rom_path.write_bytes(rom)
        manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        paths.extend((rom_path, manifest_path))
    return paths


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", type=Path, default=Path("tests/roms"))
    args = parser.parse_args()
    for path in write_all(args.out_dir):
        print(path)


if __name__ == "__main__":
    main()

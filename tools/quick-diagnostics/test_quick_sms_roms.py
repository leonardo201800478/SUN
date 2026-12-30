"""Four fast, original diagnostic-ROM smoke tests; standard library only."""
from __future__ import annotations

import importlib.util
from pathlib import Path
import unittest

BUILDER_PATH = Path(__file__).with_name("build_quick_sms_roms.py")
SPEC = importlib.util.spec_from_file_location("build_quick_sms_roms", BUILDER_PATH)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("cannot load quick SMS ROM builder")
BUILDER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BUILDER)


class QuickSmsDiagnosticRomTests(unittest.TestCase):
    def build(self, key: str):
        rom, manifest = BUILDER.BUILDERS[key]()
        BUILDER.validate(rom, manifest)
        self.assertEqual(len(rom), manifest["rom_size"])
        self.assertEqual(rom[0x7FF0:0x7FF8], b"TMR SEGA")
        self.assertEqual(manifest["profile"], "SMS1_NTSC_JAPAN")
        r1_values = [event["value"] for event in manifest["events"] if event.get("stage") == "vdp_r1_value"]
        self.assertEqual(r1_values, [0x00, 0x40], "R1 bit 6 must blank (0) during setup and enable display (1) before frame capture")
        name_table = next(event for event in manifest["events"] if event.get("stage") == "name_table_zero")
        self.assertEqual(name_table["count"], 32 * 28 * 2, "clear all 32x28 two-byte SMS name-table entries")
        return rom, manifest

    def assert_comparison_branches_to_success(self, program: bytes, load: bytes, expected: int):
        """Ensure a CP n is followed by JP Z before the failure path."""
        offset = program.find(load)
        self.assertGreaterEqual(offset, 0, f"missing comparison load {load.hex()}")
        compare = offset + len(load)
        self.assertEqual(program[compare:compare + 2], bytes((0xFE, expected)))
        self.assertEqual(program[compare + 2], 0xCA, "comparison must branch on Z to its success path")

    def test_zexdoc_documented_alu_and_flags_smoke_rom(self):
        rom, manifest = self.build("zexdoc")
        program = rom[BUILDER.ENTRY:0x7FF0]
        self.assertIn(bytes((0xC6, 0x01)), program)  # ADD A,1
        self.assertIn(bytes((0xD6, 0x01)), program)  # SUB 1
        self.assertIn(bytes((0xF5, 0xC1)), program)  # PUSH AF / POP BC
        self.assertIn(bytes((0xE6, 0xD5)), program)  # include carry in ADD flag check
        self.assertIn(bytes((0xE6, 0x17)), program)  # include carry in SUB flag check
        self.assertIn("ADD result/flags", manifest["checks"])
        self.assertEqual(
            manifest["failure_codes"],
            {
                "1": "ADD result (expected 0x80; actual in E)",
                "2": "ADD S/Z/H/PV/C (actual F in E)",
                "3": "SUB result (expected 0x7F; actual in E)",
                "4": "SUB H/PV/N/C (actual F in E)",
            },
        )
        self.assertIn(bytes((0x78, 0xFE, 0x80)), program)
        self.assertIn(bytes((0x79, 0xE6, 0xD5, 0xFE, 0x94)), program)
        self.assertIn(bytes((0x78, 0xFE, 0x7F)), program)
        self.assertIn(bytes((0x79, 0xE6, 0x17, 0xFE, 0x16)), program)
        self.assertTrue(any(e["kind"] == "OUT" and e["port"] == 0x40 for e in manifest["events"]))

    def test_zexall_undocumented_flags_and_prefix_smoke_rom(self):
        rom, manifest = self.build("zexall")
        program = rom[BUILDER.ENTRY:0x7FF0]
        self.assertIn(bytes((0xCB, 0x5F)), program)  # BIT 3,A
        self.assertIn(bytes((0x21, 0x00, 0xC1, 0x36, 0x80, 0xDD, 0x21, 0x00, 0xC1, 0xDD, 0xCB, 0x00, 0x46)), program)
        self.assertIn(bytes((0xED, 0x43)), program)
        self.assertIn(bytes((0x3A, 0x02, 0xC1, 0xFE, 0x38)), program)
        self.assertIn(bytes((0x3A, 0x03, 0xC1, 0xFE, 0x28)), program)
        self.assertTrue(any(e.get("stage") == "ed_abs_bc_low_readback" and e["expected"] == 0x38 for e in manifest["events"]))
        self.assertTrue(any(e.get("stage") == "ed_abs_bc_high_readback" and e["expected"] == 0x28 for e in manifest["events"]))
        self.assertIn("ED absolute BC store/readback", manifest["checks"])
        self.assert_comparison_branches_to_success(
            program, bytes((0x3E, 0x28, 0xCB, 0x5F, 0xF5, 0xC1, 0x79, 0xE6, 0x28)), 0x28
        )
        self.assert_comparison_branches_to_success(
            program, bytes((0xDD, 0xCB, 0x00, 0x46, 0xF5, 0xC1, 0x79, 0xE6, 0x40)), 0x40
        )
        self.assert_comparison_branches_to_success(program, bytes((0x3A, 0x02, 0xC1)), 0x38)
        self.assert_comparison_branches_to_success(program, bytes((0x3A, 0x03, 0xC1)), 0x28)
        self.assertEqual(
            manifest["failure_codes"],
            {
                "1": "BIT 3,A undocumented F3/F5",
                "2": "DD-CB indexed BIT Z flag",
                "3": "ED LD (nn),BC low-byte readback",
                "4": "ED LD (nn),BC high-byte readback",
            },
        )

    def test_smsvdptest_vram_readback_and_status_ack_smoke_rom(self):
        _, manifest = self.build("smsvdptest")
        events = manifest["events"]
        cram_values = {
            e["value"] for e in events
            if e.get("stage") == "cram_color0"
        }
        self.assertIn(BUILDER.CRAM_BLUE, cram_values)
        self.assertIn(BUILDER.CRAM_GREEN, cram_values)
        self.assertIn(BUILDER.CRAM_RED, cram_values)
        self.assertEqual((BUILDER.CRAM_BLUE, BUILDER.CRAM_GREEN, BUILDER.CRAM_RED),
                         (0x30, 0x0C, 0x03))
        self.assertTrue(any(e["stage"] == "vram_write_0" and e["port"] == 0xBE for e in events))
        self.assertTrue(any(e["stage"] == "vram_read_1" and e["kind"] == "IN" for e in events))
        self.assertTrue(any(e["stage"] == "vdp_status_ack" and e["port"] == 0xBF for e in events))
        self.assertTrue(any(e.get("stage") == "sprite_table_terminator" and e["value"] == 0xD0 for e in events))
        rom, _ = self.build("smsvdptest")
        program = rom[BUILDER.ENTRY:0x7FF0]
        self.assertIn(bytes((0x3A, 0x01, 0xC0, 0xFE, 0x5A)), program)
        self.assertIn(bytes((0x3A, 0x03, 0xC0, 0xFE, 0x00)), program)
        self.assertIn(bytes((0x3A, 0x02, 0xC0, 0xFE, 0xA5)), program)
        self.assert_comparison_branches_to_success(program, bytes((0x3A, 0x01, 0xC0)), 0x5A)
        self.assert_comparison_branches_to_success(program, bytes((0x3A, 0x02, 0xC0)), 0xA5)
        self.assert_comparison_branches_to_success(program, bytes((0x3A, 0x03, 0xC0)), 0x00)
        self.assertEqual(
            manifest["failure_codes"],
            {
                "1": "VRAM write/readback byte 0",
                "2": "VRAM write/readback byte 1",
                "3": "VDP status read byte",
            },
        )

    def test_sms_test_suite_mapper_controller_vcounter_and_psg_smoke_rom(self):
        rom, manifest = self.build("smstestsuite")
        program = rom[BUILDER.ENTRY:0x7FF0]
        self.assertEqual(len(rom), 0x10000)
        self.assertEqual(rom[0x8000], 0x52)
        self.assertEqual(rom[0xC000], 0xA7)
        events = manifest["events"]
        self.assertTrue(any(e["kind"] == "MEM_WRITE" and e["address"] == 0xFFFF and e["value"] == 3 for e in events))
        self.assertTrue(any(e["kind"] == "MEM_READ" and e["expected"] == 0xA7 for e in events))
        self.assertTrue(any(e["kind"] == "IN" and e["port"] == 0xDC for e in events))
        self.assertTrue(any(e["kind"] == "IN" and e["port"] == 0x7E for e in events))
        self.assertTrue(any(e["kind"] == "OUT" and e["port"] == 0x40 for e in events))
        cram_values = {
            e["value"] for e in events
            if e.get("stage") == "cram_color0"
        }
        self.assertIn(BUILDER.CRAM_BLUE, cram_values)
        self.assertIn(BUILDER.CRAM_GREEN, cram_values)
        self.assertIn(BUILDER.CRAM_RED, cram_values)
        self.assertEqual(
            manifest["failure_codes"],
            {
                "1": "Sega mapper bank 3 marker",
                "2": "Sega mapper bank 2 marker",
            },
        )
        self.assert_comparison_branches_to_success(program, bytes((0x3A, 0x00, 0x80)), 0xA7)
        # The second bank comparison follows the bank-2 selection sequence.
        bank2_select = bytes((0x3E, 0x02, 0x32, 0xFF, 0xFF, 0x3A, 0x00, 0x80))
        self.assert_comparison_branches_to_success(program, bank2_select, 0x52)


if __name__ == "__main__":
    unittest.main(verbosity=2)

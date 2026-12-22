import importlib.util
from pathlib import Path
import unittest

MODULE_PATH = Path(__file__).with_name("build_sms1_vdp_diag.py")
SPEC = importlib.util.spec_from_file_location("build_sms1_vdp_diag", MODULE_PATH)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("could not load VDP ROM builder")
BUILDER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BUILDER)


def execute_rom_subset(rom, input_values=(), max_steps=10000):
    """Execute only the Z80 opcodes emitted by the VDP fixture builder."""
    memory = bytearray(0x10000)
    memory[:len(rom)] = rom
    pc = 0
    sp = 0
    a = b = c = 0
    tstates = None
    writes = []
    reads = []
    input_values = iter(input_values)
    steps = 0
    while steps < max_steps:
        if pc == BUILDER.TEST_ENTRY and tstates is None:
            tstates = 0
        opcode_pc = pc
        opcode = memory[pc]
        pc = (pc + 1) & 0xFFFF
        steps += 1
        if opcode == 0xF3:  # DI
            if tstates is not None:
                tstates += 4
        elif opcode == 0xC3:  # JP nn
            pc = memory[pc] | (memory[(pc + 1) & 0xFFFF] << 8)
            if tstates is not None:
                tstates += 10
        elif opcode == 0x31:  # LD SP,nn
            sp = memory[pc] | (memory[(pc + 1) & 0xFFFF] << 8)
            pc = (pc + 2) & 0xFFFF
            if tstates is not None:
                tstates += 10
        elif opcode == 0x01:  # LD BC,nn
            value = memory[pc] | (memory[(pc + 1) & 0xFFFF] << 8)
            pc = (pc + 2) & 0xFFFF
            b, c = (value >> 8) & 0xFF, value & 0xFF
            if tstates is not None:
                tstates += 10
        elif opcode == 0x3E:  # LD A,n
            a = memory[pc]
            pc = (pc + 1) & 0xFFFF
            if tstates is not None:
                tstates += 7
        elif opcode == 0xED:
            sub = memory[pc]
            pc = (pc + 1) & 0xFFFF
            if sub == 0x79:  # OUT (C),A
                writes.append({
                    "port16": (b << 8) | c,
                    "value": a,
                    "rom_offset": opcode_pc,
                    "instruction_start_tstate": tstates,
                    "instruction_end_tstate": None if tstates is None else tstates + 12,
                })
            elif sub == 0x78:  # IN A,(C)
                value = next(input_values, 0xFF)
                a = value & 0xFF
                reads.append({
                    "port16": (b << 8) | c,
                    "value": a,
                    "rom_offset": opcode_pc,
                    "instruction_start_tstate": tstates,
                    "instruction_end_tstate": None if tstates is None else tstates + 12,
                })
            else:
                raise AssertionError(f"unsupported ED opcode {sub:02X} at {opcode_pc:04X}")
            if tstates is not None:
                tstates += 12
        elif opcode == 0x32:  # LD (nn),A
            address = memory[pc] | (memory[(pc + 1) & 0xFFFF] << 8)
            pc = (pc + 2) & 0xFFFF
            memory[address] = a
            if tstates is not None:
                tstates += 13
        elif opcode == 0x76:  # HALT
            break
        else:
            raise AssertionError(f"unsupported opcode {opcode:02X} at {opcode_pc:04X}")
    else:
        raise AssertionError("ROM execution exceeded instruction budget")
    return writes, reads, memory


class Sms1VdpDiagnosticRomTests(unittest.TestCase):
    def build(self, scenario, parameter=None):
        rom, manifest = BUILDER.build_scenario(scenario, parameter)
        BUILDER.validate_artifacts(rom, manifest)
        return rom, manifest

    def test_all_scenarios_build_with_valid_sms_header_and_hash(self):
        for scenario in BUILDER.SCENARIOS:
            rom, manifest = self.build(scenario)
            self.assertEqual(len(rom), 0x8000)
            self.assertEqual(rom[0x7FF0:0x7FF8], b"TMR SEGA")
            self.assertEqual(rom[0x7FFF], 0x4C)
            self.assertEqual(BUILDER.hashlib.sha256(rom).hexdigest(), manifest["sha256"])

    def test_vram_write_uses_two_byte_code_one_command_and_data_port(self):
        _, manifest = self.build("vram-write", 0x2345)
        events = manifest["events"]
        self.assertEqual([(e["port16"], e["value"]) for e in events if e["kind"] == "OUT"], [
            (0x00BF, 0x45), (0x00BF, 0x63), (0x00BE, 0x12), (0x00BE, 0x34)
        ])

    def test_back_to_back_write_readback_fixture_preserves_all_four_bytes(self):
        _, manifest = self.build("vram-back-to-back-readback")
        events = manifest["events"]
        writes = [e for e in events if e["stage"].startswith("vram_back_to_back_readback_write_")]
        reads = [e for e in events if e["stage"].startswith("vram_back_to_back_readback_") and e["kind"] == "IN"]
        self.assertEqual([e["value"] for e in writes], [0x12, 0x34, 0x56, 0x78])
        self.assertEqual([e["store_address"] for e in reads], [0xC000, 0xC001, 0xC002, 0xC003])
        self.assertEqual(manifest["expected_readback"], [0x12, 0x34, 0x56, 0x78])

    def test_status_interleaved_write_readback_fixture_preserves_order(self):
        _, manifest = self.build("write-status-write-readback")
        events = manifest["events"]
        stages = [e["stage"] for e in events]
        self.assertLess(stages.index("vram_write_before_status"), stages.index("status_read_between_writes"))
        self.assertLess(stages.index("status_read_between_writes"), stages.index("vram_write_after_status"))
        self.assertEqual(manifest["expected_readback"], [0xA5, 0x5A])
        reads = [e for e in events if e["kind"] == "IN" and e["port16"] == BUILDER.DATA_PORT]
        self.assertEqual([e["store_address"] for e in reads], [0xC001, 0xC002])

    def test_write_then_read_returns_written_vram_byte(self):
        _, manifest = self.build("write-then-read")
        self.assertEqual(manifest["expected_readback"], [0xA5])
        self.assertEqual(manifest["expected_readback_stages"], ["data_read_0"])

    def test_one_byte_control_read_address_updates_readback_pointer(self):
        _, manifest = self.build("one-byte-control-read-address")
        events = manifest["events"]
        stages = [event["stage"] for event in events]
        self.assertLess(stages.index("one_byte_control_low_address"), stages.index("one_byte_control_readback"))
        self.assertEqual(manifest["expected_readback"], [0x5A])
        self.assertEqual(manifest["expected_readback_stages"], ["one_byte_control_readback"])

    def test_one_byte_control_write_address_updates_write_pointer(self):
        _, manifest = self.build("one-byte-control-write-address")
        events = manifest["events"]
        stages = [event["stage"] for event in events]
        self.assertLess(stages.index("one_byte_control_low_address"), stages.index("one_byte_control_write"))
        self.assertEqual(manifest["expected_readback"], [0xA5])
        self.assertEqual(manifest["expected_readback_stages"], ["one_byte_control_write_readback"])

    def test_cram_write_uses_code_three_and_data_port(self):
        _, manifest = self.build("cram-write", 0x001F)
        events = manifest["events"]
        self.assertEqual([(e["port16"], e["value"]) for e in events if e["kind"] == "OUT"], [
            (0x00BF, 0x1F), (0x00BF, 0xC0), (0x00BE, 0x03), (0x00BE, 0x0C), (0x00BE, 0x0F)
        ])

    def test_back_to_back_writes_have_no_inserted_io_or_delay(self):
        _, manifest = self.build("vram-back-to-back")
        data = [e for e in manifest["events"] if e["stage"].startswith("vram_back_to_back_")]
        self.assertEqual([e["value"] for e in data], [0x12, 0x34, 0x56, 0x78])
        self.assertEqual(
            [b["instruction_start_tstate"] - a["instruction_end_tstate"] for a, b in zip(data, data[1:])],
            [17, 17, 17],
        )

    def test_status_read_is_between_two_data_writes(self):
        _, manifest = self.build("write-status-write")
        stages = [e["stage"] for e in manifest["events"]]
        self.assertLess(stages.index("vram_write_before_status"), stages.index("status_read_between_writes"))
        self.assertLess(stages.index("status_read_between_writes"), stages.index("vram_write_after_status"))

    def test_read_ahead_records_three_data_port_reads(self):
        _, manifest = self.build("read-ahead", 0x0123)
        reads = [e for e in manifest["events"] if e["kind"] == "IN"]
        self.assertEqual([e["port16"] for e in reads], [0x00BE] * 3)
        self.assertEqual([e["store_address"] for e in reads], [0xC000, 0xC001, 0xC002])

    def test_control_first_status_second_sequence_is_explicit(self):
        _, manifest = self.build("control-first-status-second", 0x34)
        events = manifest["events"]
        stages = [e["stage"] for e in events]
        self.assertEqual(stages, [
            "control_first_byte_only",
            "status_read_between_control_bytes",
            "control_second_byte_after_status",
            "data_write_after_control_sequence",
        ])

    def test_vram_wrap_fixture_starts_at_last_address(self):
        _, manifest = self.build("vram-wrap")
        events = manifest["events"]
        self.assertEqual(events[0]["value"], 0xFF)
        self.assertEqual(events[1]["value"], 0x7F)
        self.assertEqual(events[-2]["stage"], "vram_write_at_3fff")
        self.assertEqual(events[-1]["stage"], "vram_write_after_wrap")

    def test_machine_code_io_schedule_matches_manifest(self):
        input_values = [0xA5, 0x5A, 0xC3, 0x7E, 0x81, 0x42, 0x19, 0x20]
        for scenario in BUILDER.SCENARIOS:
            rom, manifest = self.build(scenario)
            writes, reads, memory = execute_rom_subset(rom, input_values)
            declared_writes = [e for e in manifest["events"] if e["kind"] == "OUT"]
            declared_reads = [e for e in manifest["events"] if e["kind"] == "IN"]
            self.assertEqual(len(writes), len(declared_writes), scenario)
            self.assertEqual(len(reads), len(declared_reads), scenario)
            for observed, declared in zip(writes, declared_writes):
                for key in ("port16", "value", "rom_offset", "instruction_start_tstate", "instruction_end_tstate"):
                    self.assertEqual(observed[key], declared[key], f"{scenario}: {key}")
            for index, (observed, declared) in enumerate(zip(reads, declared_reads)):
                for key in ("port16", "rom_offset", "instruction_start_tstate", "instruction_end_tstate"):
                    self.assertEqual(observed[key], declared[key], f"{scenario}: {key}")
                self.assertEqual(memory[declared["store_address"]], input_values[index] & 0xFF)

    def test_all_batch_fixtures_are_deterministic(self):
        for scenario in BUILDER.SCENARIOS:
            first_rom, first_manifest = self.build(scenario)
            second_rom, second_manifest = self.build(scenario)
            self.assertEqual(first_rom, second_rom)
            self.assertEqual(first_manifest, second_manifest)


if __name__ == "__main__":
    unittest.main()

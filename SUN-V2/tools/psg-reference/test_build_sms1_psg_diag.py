import importlib.util
from pathlib import Path
import unittest

MODULE_PATH = Path(__file__).with_name("build_sms1_psg_diag.py")
SPEC = importlib.util.spec_from_file_location("build_sms1_psg_diag", MODULE_PATH)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("could not load ROM builder module")
BUILDER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BUILDER)


def execute_rom_subset(rom, max_steps=10_000_000):
    """Execute the emitted ROM's used Z80 subset and return observed OUT writes."""
    memory = bytearray(0x10000)
    memory[:len(rom)] = rom
    pc = 0
    sp = 0
    a = b = c = d = e = 0
    zero = False
    tstates = None
    writes = []
    steps = 0

    def read16(address):
        return memory[address] | (memory[(address + 1) & 0xFFFF] << 8)

    def push(value):
        nonlocal sp
        sp = (sp - 1) & 0xFFFF
        memory[sp] = (value >> 8) & 0xFF
        sp = (sp - 1) & 0xFFFF
        memory[sp] = value & 0xFF

    def pop():
        nonlocal sp
        low = memory[sp]
        sp = (sp + 1) & 0xFFFF
        high = memory[sp]
        sp = (sp + 1) & 0xFFFF
        return low | (high << 8)

    while steps < max_steps:
        if pc == BUILDER.TEST_ENTRY and tstates is None:
            tstates = 0
        opcode_pc = pc
        opcode = memory[pc]
        pc = (pc + 1) & 0xFFFF
        steps += 1

        if opcode == 0x00:  # NOP
            if tstates is not None:
                tstates += 4
        elif opcode == 0xF3:  # DI
            if tstates is not None:
                tstates += 4
        elif opcode == 0xC3:  # JP nn
            pc = read16(pc)
            if tstates is not None:
                tstates += 10
        elif opcode == 0x31:  # LD SP,nn
            sp = read16(pc)
            pc = (pc + 2) & 0xFFFF
            if tstates is not None:
                tstates += 10
        elif opcode == 0x01:  # LD BC,nn
            value = read16(pc)
            pc = (pc + 2) & 0xFFFF
            b, c = (value >> 8) & 0xFF, value & 0xFF
            if tstates is not None:
                tstates += 10
        elif opcode == 0x11:  # LD DE,nn
            value = read16(pc)
            pc = (pc + 2) & 0xFFFF
            d, e = (value >> 8) & 0xFF, value & 0xFF
            if tstates is not None:
                tstates += 10
        elif opcode == 0x3E:  # LD A,n
            a = memory[pc]
            pc = (pc + 1) & 0xFFFF
            if tstates is not None:
                tstates += 7
        elif opcode == 0xED:  # ED-prefixed I/O
            sub = memory[pc]
            pc = (pc + 1) & 0xFFFF
            if sub != 0x79:
                raise AssertionError(f"unsupported ED opcode {sub:02X} at {opcode_pc:04X}")
            writes.append({
                "port16": (b << 8) | c,
                "data": a,
                "rom_offset": opcode_pc,
                "out_instruction_start_tstate": tstates,
                "out_instruction_end_tstate": None if tstates is None else tstates + 12,
            })
            if tstates is not None:
                tstates += 12
        elif opcode == 0xCD:  # CALL nn
            target = read16(pc)
            pc = (pc + 2) & 0xFFFF
            push(pc)
            pc = target
            if tstates is not None:
                tstates += 17
        elif opcode == 0x1B:  # DEC DE (flags unchanged)
            value = (((d << 8) | e) - 1) & 0xFFFF
            d, e = (value >> 8) & 0xFF, value & 0xFF
            if tstates is not None:
                tstates += 6
        elif opcode == 0x7A:  # LD A,D (flags unchanged)
            a = d
            if tstates is not None:
                tstates += 4
        elif opcode == 0xB3:  # OR E
            a = (a | e) & 0xFF
            zero = a == 0
            if tstates is not None:
                tstates += 4
        elif opcode == 0x20:  # JR NZ,e
            displacement = memory[pc]
            pc = (pc + 1) & 0xFFFF
            if not zero:
                if displacement & 0x80:
                    displacement -= 0x100
                pc = (pc + displacement) & 0xFFFF
                if tstates is not None:
                    tstates += 12
            elif tstates is not None:
                tstates += 7
        elif opcode == 0xC9:  # RET
            pc = pop()
            if tstates is not None:
                tstates += 10
        elif opcode == 0x76:  # HALT
            break
        elif opcode == 0x18:  # JR e
            displacement = memory[pc]
            pc = (pc + 1) & 0xFFFF
            if displacement & 0x80:
                displacement -= 0x100
            pc = (pc + displacement) & 0xFFFF
            if tstates is not None:
                tstates += 12
        else:
            raise AssertionError(f"unsupported opcode {opcode:02X} at {opcode_pc:04X}")
    else:
        raise AssertionError(f"ROM execution exceeded {max_steps} instructions")
    return writes


class Sms1PsgDiagnosticRomTests(unittest.TestCase):
    def build(self, scenario, parameter=None):
        rom, manifest = BUILDER.build_scenario(scenario, parameter)
        BUILDER.validate_artifacts(rom, manifest)
        return rom, manifest

    def test_cold_start_first_data_byte_precedes_any_latch(self):
        _, manifest = self.build("cold-start")
        writes = manifest["writes"]
        self.assertEqual(writes[0]["stage"], "cold_start_first_data_byte")
        self.assertEqual((writes[0]["port16"], writes[0]["data"]), (0x007F, 0x0F))
        self.assertEqual(writes[1]["data"], 0x8E)

    def test_reset_first_write_uses_same_rom_with_distinct_manifest(self):
        cold_rom, cold = self.build("cold-start")
        reset_rom, reset = self.build("reset-first-data")
        self.assertEqual(reset_rom, cold_rom)
        self.assertEqual(reset["reset_procedure"], "emulator_reset_or_software_init_before_boot")
        self.assertEqual(reset["bios"], cold["bios"])
        self.assertEqual(reset["writes"][0]["stage"], "reset_first_data_byte")

    def test_volume_data_byte_isolated_scenario(self):
        _, manifest = self.build("volume-data")
        stages = {write["stage"] for write in manifest["writes"]}
        self.assertEqual(manifest["scenario"], "volume-data")
        self.assertTrue({"volume_latch_mute", "volume_data_byte_unmute", "volume_data_byte_mute"}.issubset(stages))

    def test_full_address_and_high_byte_matrix(self):
        _, manifest = self.build("address-matrix")
        stages = {write["stage"] for write in manifest["writes"]}
        for low in BUILDER.ADDRESS_PORTS:
            for high in BUILDER.ADDRESS_HIGH_BYTES:
                prefix = f"address_{low:02X}_high_{high:02X}_toggle_"
                for index in range(4):
                    self.assertIn(prefix + str(index), stages)
        self.assertIn("negative_C0_toggle_0", stages)
        self.assertIn("negative_C1_toggle_0", stages)

    def test_tone_period_scenarios_are_independent(self):
        for period in (0, 1, 2, 3, 0x3FF):
            _, manifest = self.build("tone-period", period)
            stages = {write["stage"] for write in manifest["writes"]}
            self.assertIn(f"tone_period_{period}_latch", stages)
            self.assertIn(f"tone_period_{period}_data", stages)

    def test_each_fixed_noise_control_has_a_separate_rom(self):
        for control in BUILDER.NOISE_CONTROLS:
            _, manifest = self.build("noise-control", control)
            self.assertEqual(manifest["parameter"], control)
            self.assertIn(f"noise_control_{control:02X}", {w["stage"] for w in manifest["writes"]})

    def test_tone2_noise_boundary_periods(self):
        rom, manifest = self.build("tone2-boundaries")
        stages = [write["stage"] for write in manifest["writes"]]
        enable_index = stages.index("tone2_noise_periodic_enable")
        for period in (0, 1, 2):
            self.assertIn(f"tone2_noise_period_{period}_latch", stages)
            self.assertIn(f"tone2_noise_period_{period}_data", stages)
            self.assertGreater(stages.index(f"tone2_noise_period_{period}_data"), enable_index)
        actual = execute_rom_subset(rom)
        self.assertEqual(len(actual), len(manifest["writes"]))

    def test_tone2_steady_periodic_and_white_are_separate(self):
        for control in (0xE3, 0xE7):
            _, manifest = self.build("tone2-steady", control)
            self.assertIn(f"tone2_noise_control_{control:02X}", {w["stage"] for w in manifest["writes"]})

    def test_fixed_noise_requires_full_lfsr_trace_capture(self):
        _, manifest = self.build("noise-control", 0xE0)
        self.assertEqual(
            manifest["post_halt_trace_requirement"],
            "capture_at_least_65536_LFSR_shifts_or_establish_complete_repeated_state_cycle",
        )

    def test_address_matrix_machine_code_matches_manifest(self):
        rom, manifest = self.build("address-matrix")
        actual = execute_rom_subset(rom, max_steps=30_000_000)
        expected = manifest["writes"]
        self.assertEqual(len(actual), len(expected))
        for observed, declared in zip(actual, expected):
            for key in ("port16", "data", "rom_offset", "out_instruction_start_tstate", "out_instruction_end_tstate"):
                self.assertEqual(observed[key], declared[key], key)

    def test_exact_tstate_gap_is_preserved(self):
        for gap in (18, 19, 20, 31, 32, 33, 255, 1024):
            _, manifest = self.build("tone2-rewrite", gap)
            self.assertEqual(manifest["exact_gap_tstates"], [gap])
            writes = manifest["writes"]
            noise_write = next(w for w in writes if w["stage"] == "tone2_noise_periodic_enable")
            rewrite = next(w for w in writes if w["stage"] == "tone2_rewrite_period32_latch")
            self.assertEqual(rewrite["out_instruction_start_tstate"] - noise_write["out_instruction_end_tstate"], gap + 17)

    def test_noise_control_rewrite_has_exact_gap(self):
        for gap in (18, 73, 2065):
            _, manifest = self.build("noise-control-rewrite", gap)
            self.assertEqual(manifest["exact_gap_tstates"], [gap])

    def test_full_candidate_2048_tone2_gap_window_is_representable(self):
        for gap in range(18, 2066):
            builder = BUILDER.Z80Builder()
            builder.exact_gap(gap)
            self.assertEqual(builder.tstates, gap)
            self.assertEqual(builder.exact_gaps, [gap])

    def test_emitted_machine_code_matches_manifest_schedule(self):
        for scenario, parameter in (("cold-start", None), ("reset-first-data", None), ("volume-data", None), ("tone2-boundaries", None), ("tone2-rewrite", 18)):
            rom, manifest = self.build(scenario, parameter)
            actual = execute_rom_subset(rom)
            expected = manifest["writes"]
            self.assertEqual(len(actual), len(expected), scenario)
            for observed, declared in zip(actual, expected):
                for key in ("port16", "data", "rom_offset", "out_instruction_start_tstate", "out_instruction_end_tstate"):
                    self.assertEqual(observed[key], declared[key], f"{scenario}: {key}")

    def test_header_checksum_hash_and_timestamps(self):
        for scenario, parameter in (("cold-start", None), ("reset-first-data", None), ("address-matrix", None), ("tone2-boundaries", None), ("tone2-rewrite", 18)):
            rom, manifest = self.build(scenario, parameter)
            self.assertEqual(len(rom), 0x8000)
            self.assertEqual(rom[0x7FF0:0x7FF8], b"TMR SEGA")
            checksum = rom[0x7FFA] | (rom[0x7FFB] << 8)
            self.assertEqual(checksum, sum(rom[:0x7FF0] + rom[0x8000:]) & 0xFFFF)
            starts = [w["out_instruction_start_tstate"] for w in manifest["writes"]]
            self.assertEqual(starts, sorted(starts))
            self.assertEqual(BUILDER.hashlib.sha256(rom).hexdigest(), manifest["sha256"])


if __name__ == "__main__":
    unittest.main()

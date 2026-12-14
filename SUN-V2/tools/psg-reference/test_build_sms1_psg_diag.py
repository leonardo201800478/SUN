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
    a = b = c = d = e = h = l = 0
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
        elif opcode == 0x21:  # LD HL,nn
            value = read16(pc)
            pc = (pc + 2) & 0xFFFF
            h, l = (value >> 8) & 0xFF, value & 0xFF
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
            registers = {
                0x41: ("B", b), 0x51: ("D", d), 0x59: ("E", e),
                0x61: ("H", h), 0x69: ("L", l), 0x79: ("A", a),
            }
            if sub not in registers:
                raise AssertionError(f"unsupported ED opcode {sub:02X} at {opcode_pc:04X}")
            source_register, data = registers[sub]
            writes.append({
                "port16": (b << 8) | c,
                "data": data,
                "source_register": source_register,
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
    def build(self, scenario, parameter=None, reset_procedure=None):
        rom, manifest = BUILDER.build_scenario(scenario, parameter, reset_procedure)
        BUILDER.validate_artifacts(rom, manifest)
        return rom, manifest

    def test_cold_start_first_data_byte_precedes_any_latch(self):
        _, manifest = self.build("cold-start")
        writes = manifest["writes"]
        self.assertEqual(writes[0]["stage"], "cold_start_first_data_byte")
        self.assertEqual((writes[0]["port16"], writes[0]["data"]), (0x007F, 0x0F))
        self.assertEqual(writes[1]["data"], 0x8E)

    def test_reset_first_data_reuses_rom_and_records_exact_reset_path(self):
        cold_rom, cold_manifest = self.build("cold-start")
        reset_rom, reset_manifest = self.build("reset-first-data", reset_procedure="ares reference harness: explicit reset API path under test")
        self.assertEqual(cold_rom, reset_rom)
        self.assertEqual(cold_manifest["sha256"], reset_manifest["sha256"])
        self.assertEqual(reset_manifest["scenario"], "reset-first-data")
        self.assertEqual(reset_manifest["reset_procedure"], "ares reference harness: explicit reset API path under test")

    def test_reset_first_data_requires_explicit_reset_path(self):
        with self.assertRaises(ValueError):
            self.build("reset-first-data")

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

    def test_fast_burst_uses_consecutive_12t_out_c_r_instructions(self):
        rom, manifest = self.build("fast-burst")
        writes = manifest["writes"]
        executed = execute_rom_subset(rom)
        self.assertEqual(len(writes), 12)
        self.assertEqual(len(executed), 12)
        expected = [
            ("B", 0x9F), ("D", 0x00), ("E", 0x9F),
            ("H", 0x0F), ("L", 0x9F), ("A", 0x00),
        ]
        for low in (0x7E, 0x7F):
            prefix = f"fast_burst_{low:02X}_"
            group = [item for item in writes if str(item["stage"]).startswith(prefix)]
            self.assertEqual(len(group), 6)
            self.assertEqual(
                [(item["source_register"], item["data"]) for item in group],
                expected,
            )
            self.assertTrue(all(item["port16"] == (0x9F00 | low) for item in group))
            starts = [int(item["out_instruction_start_tstate"]) for item in group]
            self.assertEqual([b - a for a, b in zip(starts, starts[1:])], [12] * 5)
        self.assertEqual(
            [(item["port16"], item["data"], item["source_register"]) for item in executed],
            [(item["port16"], item["data"], item["source_register"]) for item in writes],
        )
        self.assertEqual(
            [b["out_instruction_start_tstate"] - a["out_instruction_start_tstate"]
             for a, b in zip(executed, executed[1:]) if (a["port16"] & 0xFF) == (b["port16"] & 0xFF)],
            [12] * 10,
        )
        self.assertEqual(
            executed[6]["out_instruction_start_tstate"] - executed[5]["out_instruction_start_tstate"],
            49,
        )

    def test_address_protocol_sends_complete_setup_through_each_candidate(self):
        _, manifest = self.build("address-protocol")
        writes = manifest["writes"]
        self.assertEqual(len(writes), 24 * 11)
        setup_values = [0x8E, 0x0F, 0x9F, 0x90, 0xBF, 0xDF, 0xFF]
        toggle_values = [0x9F, 0x90, 0x9F, 0x90]
        for low in BUILDER.ADDRESS_PORTS:
            for high in BUILDER.ADDRESS_HIGH_BYTES:
                prefix = f"protocol_{low:02X}_high_{high:02X}"
                group = [w for w in writes if str(w["stage"]).startswith(prefix + "_")]
                self.assertEqual(len(group), 11, prefix)
                self.assertEqual([w["data"] for w in group[:7]], setup_values, prefix)
                self.assertEqual([w["data"] for w in group[7:]], toggle_values, prefix)
                self.assertTrue(all(w["port16"] == ((high << 8) | low) for w in group), prefix)
                self.assertEqual(group[2]["stage"], prefix + "_tone0_volume_mute")
                self.assertEqual(group[3]["stage"], prefix + "_tone0_volume_max")

    def test_address_protocol_back_to_back_spacing_has_no_explicit_delay(self):
        _, manifest = self.build("address-protocol")
        writes = manifest["writes"]
        for low in BUILDER.ADDRESS_PORTS:
            for high in BUILDER.ADDRESS_HIGH_BYTES:
                prefix = f"protocol_{low:02X}_high_{high:02X}"
                group = [w for w in writes if str(w["stage"]).startswith(prefix + "_")]
                for previous, current in zip(group, group[1:]):
                    self.assertEqual(
                        current["out_instruction_start_tstate"] - previous["out_instruction_end_tstate"],
                        7,
                        current["stage"],
                    )

    def test_address_protocol_machine_code_matches_manifest(self):
        rom, manifest = self.build("address-protocol")
        actual = execute_rom_subset(rom, max_steps=100_000)
        expected = manifest["writes"]
        self.assertEqual(len(actual), 264)
        self.assertEqual(len(actual), len(expected))
        for observed, declared in zip(actual, expected):
            for key in ("port16", "data", "rom_offset", "out_instruction_start_tstate", "out_instruction_end_tstate"):
                self.assertEqual(observed[key], declared[key], key)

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

    def test_tone2_boundary_periods_are_written_while_tone2_noise_is_active(self):
        for period in (0, 1, 2):
            _, manifest = self.build("tone2-noise-period", period)
            stages = {w["stage"] for w in manifest["writes"]}
            latch = next(i for i, w in enumerate(manifest["writes"]) if w["stage"] == "tone2_noise_periodic_enable")
            period_latch = next(i for i, w in enumerate(manifest["writes"]) if w["stage"] == f"tone2_period_{period}_latch_while_noise_active")
            self.assertLess(latch, period_latch)
            self.assertIn(f"tone2_period_{period}_data_while_noise_active", stages)
            self.assertEqual(manifest["capture_policy"]["minimum_psg_ticks_after_last_noise_write"], 4096)

    def test_fixed_noise_capture_policy_requires_65536_shifts(self):
        for control in BUILDER.NOISE_CONTROLS:
            _, manifest = self.build("noise-control", control)
            policy = manifest["capture_policy"]
            self.assertTrue(policy["continue_after_cpu_halt"])
            self.assertEqual(policy["minimum_lfsr_shifts"], 65536)
            self.assertTrue(policy["stop_if_complete_state_cycle_repeats"])
            required_fields = {"noise_lfsr", "noise_counter", "noise_flip", "noise_output", "noise_control", "divider_phase"}
            self.assertTrue(required_fields.issubset(set(policy["cycle_detection_fields"])))

    def test_noise_control_rewrite_batch_window_is_2048_offsets(self):
        gaps = list(BUILDER.SWEEP_GAPS)
        self.assertEqual(len(gaps), 2048)
        self.assertEqual((gaps[0], gaps[-1]), (18, 2065))
        for gap in (18, 2065):
            _, manifest = self.build("noise-control-rewrite", gap)
            self.assertEqual(manifest["exact_gap_tstates"], [gap])
            self.assertEqual(manifest["capture_policy"]["minimum_psg_ticks_after_target_write"], 1024)

    def test_tone2_steady_periodic_and_white_are_separate(self):
        for control in (0xE3, 0xE7):
            _, manifest = self.build("tone2-steady", control)
            self.assertIn(f"tone2_noise_control_{control:02X}", {w["stage"] for w in manifest["writes"]})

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
        _, manifest = self.build("noise-control-rewrite", 73)
        self.assertEqual(manifest["exact_gap_tstates"], [73])

    def test_full_candidate_2048_tone2_gap_window_is_representable(self):
        for gap in range(18, 2066):
            builder = BUILDER.Z80Builder()
            builder.exact_gap(gap)
            self.assertEqual(builder.tstates, gap)
            self.assertEqual(builder.exact_gaps, [gap])

    def test_emitted_machine_code_matches_manifest_schedule(self):
        for scenario, parameter, reset_path in (("cold-start", None, None), ("reset-first-data", None, "test harness reset path"), ("volume-data", None, None), ("tone2-rewrite", 18, None), ("tone2-noise-period", 1, None)):
            rom, manifest = self.build(scenario, parameter, reset_path)
            actual = execute_rom_subset(rom)
            expected = manifest["writes"]
            self.assertEqual(len(actual), len(expected), scenario)
            for observed, declared in zip(actual, expected):
                for key in ("port16", "data", "rom_offset", "out_instruction_start_tstate", "out_instruction_end_tstate"):
                    self.assertEqual(observed[key], declared[key], f"{scenario}: {key}")

    def test_header_checksum_hash_and_timestamps(self):
        for scenario, parameter in (("cold-start", None), ("address-matrix", None), ("tone2-rewrite", 18)):
            rom, manifest = self.build(scenario, parameter)
            self.assertEqual(len(rom), 0x8000)
            self.assertEqual(rom[0x7FF0:0x7FF8], b"TMR SEGA")
            self.assertEqual(rom[0x7FFF], 0x4C)
            checksum = rom[0x7FFA] | (rom[0x7FFB] << 8)
            self.assertEqual(checksum, sum(rom[:0x7FF0] + rom[0x8000:]) & 0xFFFF)
            starts = [w["out_instruction_start_tstate"] for w in manifest["writes"]]
            self.assertEqual(starts, sorted(starts))
            self.assertEqual(BUILDER.hashlib.sha256(rom).hexdigest(), manifest["sha256"])


if __name__ == "__main__":
    unittest.main()

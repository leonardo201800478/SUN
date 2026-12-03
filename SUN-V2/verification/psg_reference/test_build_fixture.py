import unittest

from build_fixture import ROM_SIZE, Program, build_fixture, tone_data, tone_latch, volume_latch


class FixtureGeneratorTests(unittest.TestCase):
    def test_tone_register_encoding(self):
        self.assertEqual(tone_latch(0, 0x40), 0x80)
        self.assertEqual(tone_data(0x40), 0x04)
        self.assertEqual(tone_latch(2, 0x20), 0xC0)
        self.assertEqual(tone_data(0x20), 0x02)
        self.assertEqual(tone_latch(0, 0x3FF), 0x8F)
        self.assertEqual(tone_data(0x3FF), 0x3F)

    def test_volume_encoding(self):
        self.assertEqual(volume_latch(0, 0), 0x90)
        self.assertEqual(volume_latch(2, 0x0F), 0xDF)
        self.assertEqual(volume_latch(3, 0), 0xF0)

    def test_exact_delay_tstates(self):
        for delay in (11, 12, 13, 14, 15, 16, 31, 512, 1024):
            p = Program()
            p.delay(delay)
            self.assertEqual(p.tstates, delay, delay)

    def test_rom_size_and_determinism(self):
        first, manifest1 = build_fixture("tone2-rewrite-sweep", sweep_count=32)
        second, manifest2 = build_fixture("tone2-rewrite-sweep", sweep_count=32)
        self.assertEqual(len(first), ROM_SIZE)
        self.assertEqual(first, second)
        self.assertEqual(manifest1["rom_sha256"], manifest2["rom_sha256"])
        self.assertEqual(manifest1["status"], "GENERATED_NOT_EXECUTED")

    def test_cold_start_first_write_is_data_byte(self):
        rom, manifest = build_fixture("cold-start-first-data")
        writes = manifest["writes"]
        self.assertEqual(len(writes), 1)
        self.assertEqual(writes[0]["port"], 0x007F)
        self.assertEqual(writes[0]["data"], 0x01)
        self.assertEqual(writes[0]["out_start_tstate"], 31)
        self.assertEqual(rom[:2], bytes([0xF3, 0x31]))
        reset_rom, reset_manifest = build_fixture("reset-first-data")
        self.assertEqual(reset_rom, rom)
        self.assertEqual(reset_manifest["reset_procedure"], "emulator_reset_or_software_init_before_boot")
        self.assertEqual(reset_manifest["writes"][0]["label"], "first-data-byte-after-reset-software-init")
        self.assertEqual(reset_manifest["bios_requirement"], "disabled_or_verified_no_prior_PSG_writes")

    def test_volume_data_byte_sequence(self):
        _, manifest = build_fixture("volume-data-byte")
        values = [(w["port"], w["data"]) for w in manifest["writes"]]
        self.assertIn((0x007F, 0x90), values)
        self.assertIn((0x007F, 0x0F), values)
        self.assertIn((0x007F, 0x00), values)

    def test_address_alias_and_high_byte_matrix(self):
        _, aliases = build_fixture("address-alias-sweep")
        ports = {w["port"] for w in aliases["writes"]}
        self.assertTrue({0x0040, 0x0041, 0x005E, 0x005F, 0x007E, 0x007F, 0x00C0, 0x00C1}.issubset(ports))
        _, high = build_fixture("high-byte-sweep")
        high_ports = {w["port"] for w in high["writes"]}
        self.assertTrue({0x007F, 0x407F, 0x807F, 0xC07F}.issubset(high_ports))

    def test_tone_period_boundaries(self):
        _, manifest = build_fixture("tone-period-boundaries")
        data_bytes = [w["data"] for w in manifest["writes"]]
        self.assertIn(0x80, data_bytes)
        self.assertIn(0x81, data_bytes)
        self.assertIn(0x82, data_bytes)
        self.assertIn(0x83, data_bytes)
        self.assertIn(0x8F, data_bytes)

    def test_noise_and_tone2_sweeps(self):
        _, noise = build_fixture("noise-control-rewrite-sweep", sweep_count=32)
        self.assertEqual(len(noise["writes"]), 34)
        _, fixed = build_fixture("fixed-noise", noise_control=0xE5)
        self.assertEqual(len(fixed["writes"]), 2)
        self.assertEqual(fixed["writes"][-1]["data"], 0xE5)
        self.assertEqual(fixed["noise_control"], 0xE5)
        _, tone2 = build_fixture("tone2-rewrite-sweep", sweep_count=32)
        self.assertEqual(len(tone2["writes"]), 5 + 32 * 2)
        self.assertTrue(all(w["port"] == 0x007F for w in tone2["writes"]))

    def test_tone2_sweep_covers_all_divider_phases_and_period(self):
        _, manifest = build_fixture("tone2-rewrite-sweep", sweep_count=32)
        rewrite_writes = [
            w for w in manifest["writes"]
            if w["label"].startswith("tone2-rewrite-")
        ]
        self.assertEqual(len(rewrite_writes), 64)
        self.assertEqual(
            {w["out_start_tstate"] % 16 for w in rewrite_writes},
            set(range(16)),
        )
        noise_start = next(
            w["out_end_tstate"] for w in manifest["writes"]
            if w["label"] == "initial-periodic-tone2-noise"
        )
        elapsed_ticks = (manifest["tstates_through_halt"] - noise_start) / 16
        self.assertGreater(elapsed_ticks, 128)  # 2 * N1, where N1 = 0x40

    def test_invalid_delay_is_rejected(self):
        with self.assertRaises(ValueError):
            build_fixture("tone2-rewrite-sweep", delay_tstates=5)


if __name__ == "__main__":
    unittest.main()

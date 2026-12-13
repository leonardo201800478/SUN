from __future__ import annotations

import hashlib
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent


def load_module(name: str, filename: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / filename)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {filename}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BUILDER = load_module("sms1_psg_diag_for_sweep_test", "build_sms1_psg_diag.py")
RUNNER = load_module("sms1_psg_register_sweep_for_test", "run_sms1_psg_register_sweep.py")


class RegisterSweepRunnerTests(unittest.TestCase):
    def test_all_eight_rom_pairs_validate_and_have_bounded_duration(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            for register in range(8):
                BUILDER.write_scenario(root, "register-data-sweep", register)
                rom_path, manifest_path, loaded_data = RUNNER.load_rom_pair(root, register)
                self.assertEqual(rom_path.name, f"sms1_psg_diag_001_register-data-sweep_{register:04X}.sms")
                self.assertEqual(loaded_data["scenario"], "register-data-sweep")
                self.assertEqual(loaded_data["parameter"], register)
                self.assertEqual(hashlib.sha256(rom_path.read_bytes()).hexdigest(), loaded_data["sha256"])
                self.assertGreater(RUNNER.expected_duration(loaded_data), 0.25)

    def test_rom_hash_mismatch_is_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            BUILDER.write_scenario(root, "register-data-sweep", 1)
            rom_path = root / "sms1_psg_diag_001_register-data-sweep_0001.sms"
            rom = rom_path.read_bytes()
            rom_path.write_bytes(rom[:-1] + bytes([rom[-1] ^ 1]))
            with self.assertRaisesRegex(ValueError, "ROM SHA-256"):
                RUNNER.load_rom_pair(root, 1)

    def test_manifest_hash_mismatch_is_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            BUILDER.write_scenario(root, "register-data-sweep", 1)
            manifest_path = root / "sms1_psg_diag_001_register-data-sweep_0001.json"
            manifest_path.write_text(manifest_path.read_text(encoding="utf-8") + " ", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "pinned diagnostic corpus"):
                RUNNER.load_rom_pair(root, 1)


if __name__ == "__main__":
    unittest.main()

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
                rom, manifest = BUILDER.build_scenario("register-data-sweep", register)
                stem = f"sms1_psg_diag_001_register-data-sweep_{register:04d}"
                rom_path = root / f"{stem}.sms"
                manifest_path = root / f"{stem}.json"
                rom_path.write_bytes(rom)
                manifest_path.write_text(json.dumps(manifest), encoding="utf-8")

                loaded_rom, loaded_manifest, loaded_data = RUNNER.load_rom_pair(root, register)
                self.assertEqual(loaded_rom, rom_path)
                self.assertEqual(loaded_manifest, manifest_path)
                self.assertEqual(loaded_data["scenario"], "register-data-sweep")
                self.assertEqual(loaded_data["parameter"], register)
                self.assertEqual(loaded_data["sha256"], manifest["sha256"])
                self.assertEqual(hashlib.sha256(rom).hexdigest(), manifest["sha256"])
                self.assertGreater(RUNNER.expected_duration(manifest), 0.25)

    def test_rom_hash_mismatch_is_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            rom, manifest = BUILDER.build_scenario("register-data-sweep", 1)
            stem = "sms1_psg_diag_001_register-data-sweep_0001"
            (root / f"{stem}.sms").write_bytes(rom[:-1] + bytes([rom[-1] ^ 1]))
            (root / f"{stem}.json").write_text(json.dumps(manifest), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                RUNNER.load_rom_pair(root, 1)


if __name__ == "__main__":
    unittest.main()

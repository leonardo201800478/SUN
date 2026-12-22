from __future__ import annotations

import contextlib
import hashlib
import io
import json
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import compare_sms1_psg_register_sweep as collator


class RegisterSweepCollatorTests(unittest.TestCase):
    def _write_capture_set(self, root: Path, *, split_head: bool = False) -> Path:
        source_head = "a" * 40
        for emulator_index, emulator in enumerate(collator.EMULATORS):
            base = root / f"capture-{emulator}"
            base.mkdir(parents=True)
            results = []
            for register in range(8):
                case = base / f"register-{register}"
                case.mkdir()
                pcm = b"SUNPCM1\\0" + struct.pack("<h", register + emulator_index) * 512
                pcm_hash = hashlib.sha256(pcm).hexdigest()
                pcm_path = case / "capture.pcm"
                pcm_path.write_bytes(pcm)
                rom_hash = hashlib.sha256(f"rom-{register}".encode()).hexdigest()
                manifest_hash = hashlib.sha256(f"manifest-{register}".encode()).hexdigest()
                metadata_path = case / "capture.json"
                metadata_path.write_text(
                    json.dumps({
                        "status": "PASS",
                        "rom": {"sha256": rom_hash},
                        "capture": {
                            "pcm_sha256": pcm_hash,
                            "channel": "test channel",
                            "sample_rate_hz": 48000,
                        },
                    }),
                    encoding="utf-8",
                )
                results.append({
                    "register": register,
                    "rom_sha256": rom_hash,
                    "manifest_sha256": manifest_hash,
                    "pcm_sha256": pcm_hash,
                    "capture_samples": 512,
                    "capture_sample_rate_hz": 48000,
                    "capture_duration_seconds": 512 / 48000,
                    "metadata": f"register-{register}/capture.json",
                    "status": "PASS",
                })
            commit = collator.EXPECTED_COMMITS[emulator]
            index = {
                "status": "PASS",
                "emulator": emulator,
                "source_head": ("b" if split_head and emulator_index == 3 else "a") * 40,
                "reference": {"commit": commit},
                "build_provenance": {
                    "emulator_source_commit": commit,
                    "binary_sha256": hashlib.sha256(f"binary-{emulator}".encode()).hexdigest(),
                    "instrumentation_patch_sha256": hashlib.sha256(f"patch-{emulator}".encode()).hexdigest(),
                },
                "results": results,
            }
            (base / "sweep-index.json").write_text(
                json.dumps(index), encoding="utf-8"
            )
        return root

    def test_collects_source_heads_before_validating_them(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "captures"
            root.mkdir()
            self._write_capture_set(root)
            output = Path(temp) / "comparison.json"
            with patch.object(sys, "argv", [
                "compare_sms1_psg_register_sweep.py",
                "--capture-root", str(root),
                "--output", str(output),
            ]), contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(collator.main(), 0)
            result = json.loads(output.read_text(encoding="utf-8"))
            self.assertEqual(result["status"], "PASS")
            self.assertEqual(result["sun_source_head"], "a" * 40)
            self.assertEqual(len(result["registers"]), 8)

    def test_rejects_artifacts_from_different_sun_heads(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / "captures"
            root.mkdir()
            self._write_capture_set(root, split_head=True)
            output = Path(temp) / "comparison.json"
            with patch.object(sys, "argv", [
                "compare_sms1_psg_register_sweep.py",
                "--capture-root", str(root),
                "--output", str(output),
            ]), contextlib.redirect_stdout(io.StringIO()):
                with self.assertRaisesRegex(ValueError, "different SUN HEADs"):
                    collator.main()


if __name__ == "__main__":
    unittest.main()

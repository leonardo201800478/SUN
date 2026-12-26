import importlib.util
import tempfile
import unittest
from pathlib import Path

MODULE_PATH = Path(__file__).with_name("run_ares_noise_control_rewrite.py")
SPEC = importlib.util.spec_from_file_location("run_ares_noise_control_rewrite", MODULE_PATH)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("could not load ares rewrite probe")
PROBE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PROBE)


def record(kind, tick, **values):
    fields = {name: 0 for name in PROBE.FIELDS}
    fields.update({"kind": kind, "tick": tick, "address": 0x007F})
    fields.update(values)
    packed = PROBE.RECORD.pack(*(fields[name] for name in PROBE.FIELDS))
    return dict(zip(PROBE.FIELDS, PROBE.RECORD.unpack(packed), strict=True))


class AresNoiseControlRewriteProbeTests(unittest.TestCase):
    def test_decode_trace_rejects_bad_magic_and_partial_record(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "trace.bin"
            path.write_bytes(b"BADMAGIC")
            with self.assertRaises(RuntimeError):
                PROBE.decode_trace(path)
            path.write_bytes(PROBE.MAGIC + b"partial")
            with self.assertRaises(RuntimeError):
                PROBE.decode_trace(path)

    def test_summary_compares_adjacent_pre_and_post_rewrite_states(self):
        declared = [
            {"stage": f"setup_{index}", "data": value, "out_instruction_start_tstate": index * 29,
             "out_instruction_end_tstate": index * 29 + 12}
            for index, value in enumerate((0x9F, 0xBF, 0xC0, 0x04, 0xDF, 0xF0, 0xE3))
        ]
        declared.append({
            "stage": "noise_control_rewrite_same_value", "data": 0xE3,
            "out_instruction_start_tstate": 6 * 29 + 12 + 73 + 17,
            "out_instruction_end_tstate": 6 * 29 + 12 + 73 + 29,
        })
        records = []
        for index, item in enumerate(declared):
            if index == 7:
                records.append(record(
                    3, 41, noise_counter=7, noise_pitch=64, noise_lfsr=0x8123,
                    noise_rate=3, noise_enable=1, noise_flip=1, noise_output=1,
                    tone2_counter=9, tone2_pitch=64, tone2_output=1,
                ))
            records.append(record(1, 41, data=item["data"]))
            records.append(record(
                2, 41, data=item["data"], noise_counter=7, noise_pitch=64,
                noise_lfsr=0x8000 if index == 7 else 0x8123,
                noise_rate=3, noise_enable=1, noise_flip=1, noise_output=1,
                tone2_counter=9, tone2_pitch=64, tone2_output=1,
            ))
        for tick in range(42, 42 + PROBE.MIN_POST_WRITE_TICKS):
            records.append(record(
                3, tick, noise_counter=7 - (tick % 7), noise_pitch=64,
                noise_lfsr=0x8000 if tick < 50 else 0x4000,
                noise_rate=3, noise_enable=1, noise_flip=1, noise_output=1,
                tone2_counter=9, tone2_pitch=64, tone2_output=1,
            ))
        summary = PROBE.summarize_trace(records, {"writes": declared, "sha256": "fixture"}, 73)
        self.assertEqual(summary["actual_write_start_delta_tstates"], 90)
        self.assertEqual(summary["pre_write"]["noise_counter"], summary["post_write"]["noise_counter"])
        self.assertTrue(summary["same_value_rewrite_preserved"]["noise_flip"])
        self.assertTrue(summary["lfsr_reseeded_to_8000"])
        self.assertEqual(summary["first_post_write_lfsr_change"]["tick"], 50)


if __name__ == "__main__":
    unittest.main()

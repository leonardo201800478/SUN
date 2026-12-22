#!/usr/bin/env python3
"""Capture fixed periodic/white-noise LFSR sequences in pinned Gearsystem."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import tempfile
from pathlib import Path

from gearsystem_mcp_smoke import (
    McpProcess,
    PROTOCOL_VERSION,
    require_success,
    set_breakpoint,
    tool_payload,
    wait_for_breakpoint,
)

SAMPLE_COUNT = 20
SHIFT_INTERVAL_TSTATES = 512


def make_rom(noise_control: int, destination: Path) -> tuple[list[str], str]:
    """Create a ROM with one exact 512-T-state interval per LFSR sample."""
    if noise_control not in (0xE0, 0xE4):
        raise ValueError("noise control must select periodic N/512 or white N/512")
    code = bytearray([0x3E, 0xF0, 0xD3, 0x7F, noise_control ^ 0xF0, 0x00])
    # Replace the temporary bytes with explicit LD A,noise_control / OUT.
    code = bytearray([0x3E, 0xF0, 0xD3, 0x7F, 0x3E, noise_control, 0xD3, 0x7F])
    sample_pcs: list[str] = [f"{len(code):04X}"]
    for _ in range(SAMPLE_COUNT):
        code.extend([0x00] * (SHIFT_INTERVAL_TSTATES // 4))
        sample_pcs.append(f"{len(code):04X}")
    code.extend([0x18, 0xFE])
    if len(code) >= 0x4000:
        raise ValueError("GEAR-005 fixture exceeds first ROM bank")
    image = bytearray(0x8000)
    image[:len(code)] = code
    destination.write_bytes(image)
    return sample_pcs, hashlib.sha256(image).hexdigest()


def capture_mode(client: McpProcess, temp_dir: str, name: str, control: int) -> dict:
    """Capture reset and 20 consecutive 512-T-state LFSR intervals."""
    rom_path = Path(temp_dir) / f"sun_gear005_{name}.sms"
    sample_pcs, rom_sha256 = make_rom(control, rom_path)
    loaded = tool_payload(client, "load_media", {"file_path": str(rom_path), "stop_at_start": True})
    if loaded.get("success") is not True:
        raise RuntimeError(f"GEAR-005 ROM load failed for {name}: {loaded}")

    tool_payload(client, "debug_pause")
    set_breakpoint(client, sample_pcs[0])
    tool_payload(client, "debug_continue")
    wait_for_breakpoint(client, sample_pcs[0])

    samples = []
    for index, pc in enumerate(sample_pcs):
        if index:
            tool_payload(client, "remove_breakpoint", {"address": sample_pcs[index - 1], "memory_area": "rom_ram"})
            set_breakpoint(client, pc)
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, pc)

        payload = tool_payload(client, "get_psg_status")
        channels = payload.get("channels")
        if not isinstance(channels, list) or len(channels) != 4:
            raise RuntimeError(f"Unexpected PSG state at {name}/{index}: {payload}")
        noise = channels[3]
        samples.append({
            "sample_index": index,
            "pc": pc,
            "noise_shifter": int(noise["noise_shifter"]),
            "noise_lsb": int(noise["noise_shifter"]) & 1,
            "noise_white": bool(noise["noise_white"]),
            "noise_rate": int(noise["noise_rate"]),
            "volume_reg": int(noise["volume_reg"]),
            "noise_feedback": int(payload["noise_feedback"]),
        })

    # Gearsystem's pinned Sms_Noise::run() shifts right and XORs the selected
    # feedback mask when the old LFSR low bit is one. This recurrence is used
    # only to validate the implementation's exposed sequence.
    feedback = 0x9000 if control & 0x04 else 0x8000
    expected = 0x8000
    for sample in samples:
        if sample["noise_shifter"] != expected:
            raise RuntimeError(
                f"{name} LFSR mismatch at sample {sample['sample_index']}: "
                f"expected 0x{expected:04X}, got 0x{sample['noise_shifter']:04X}"
            )
        if sample["noise_white"] != bool(control & 0x04):
            raise RuntimeError(f"{name} white-noise mode mismatch: {sample}")
        expected_feedback = 0x9000 if (control & 0x04) else 0x8000
        if sample["noise_feedback"] != expected_feedback:
            raise RuntimeError(
                f"{name} active feedback mask mismatch: expected 0x{expected_feedback:04X}, "
                f"got 0x{sample['noise_feedback']:04X}"
            )
        if sample["noise_rate"] != 0 or sample["volume_reg"] != 0:
            raise RuntimeError(f"{name} rate/volume configuration mismatch: {sample}")
        expected = ((feedback if (expected & 1) else 0) ^ (expected >> 1)) & 0xFFFF

    # The source emits an amplitude transition when the pre-shift LFSR bits
    # 0 and 1 differ. Report this source-derived event sequence separately
    # from the directly exposed LFSR samples; no PCM/output buffer is claimed.
    transition_events = []
    for before, after in zip(samples, samples[1:]):
        transition_events.append({
            "after_sample": after["sample_index"],
            "source_transition_condition": ((before["noise_shifter"] + 1) & 0x02) != 0,
            "lfsr_before": before["noise_shifter"],
            "lfsr_after": after["noise_shifter"],
        })

    return {
        "mode": name,
        "noise_control": f"0x{control:02X}",
        "rom_sha256": rom_sha256,
        "samples": samples,
        "source_derived_transition_events": transition_events,
    }


def main() -> int:
    """Run periodic and white-noise fixtures and compare their exposed states."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"Gearsystem binary is missing or not executable: {binary}")

    client = McpProcess(binary)
    try:
        initialized = require_success(
            client.request(
                "initialize",
                {
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {},
                    "clientInfo": {"name": "sun-gearsystem-gear005-noise-sequence", "version": "1.0.0"},
                },
            ),
            "initialize",
        )
        server = initialized.get("serverInfo", {})
        if server.get("name") != "gearsystem-mcp-server" or server.get("version") != "3.9.27":
            raise RuntimeError(f"Unexpected Gearsystem identity/version: {server}")
        client.notify("notifications/initialized")
        names = {
            item.get("name")
            for item in require_success(client.request("tools/list"), "tools/list").get("tools", [])
            if isinstance(item, dict)
        }
        required = {"load_media", "debug_pause", "debug_continue", "get_psg_status", "set_breakpoint", "remove_breakpoint"}
        if required - names:
            raise RuntimeError(f"Gearsystem MCP tools missing: {sorted(required - names)}")

        with tempfile.TemporaryDirectory(prefix="sun-gear005-noise-sequence-") as temp_dir:
            periodic = capture_mode(client, temp_dir, "periodic", 0xE0)
            white = capture_mode(client, temp_dir, "white", 0xE4)

        periodic_states = [sample["noise_shifter"] for sample in periodic["samples"]]
        white_states = [sample["noise_shifter"] for sample in white["samples"]]
        if periodic_states == white_states:
            raise RuntimeError("Periodic and white-noise LFSR sequences did not diverge in 20 shifts")
        periodic_feedback = periodic["samples"][-1]["noise_feedback"]
        white_feedback = white["samples"][-1]["noise_feedback"]
        if periodic_feedback == white_feedback:
            raise RuntimeError("Periodic and white-noise modes exposed the same active feedback mask")
        if periodic_feedback != 0x8000 or white_feedback != 0x9000:
            raise RuntimeError(
                f"Unexpected active feedback masks: periodic=0x{periodic_feedback:04X}, "
                f"white=0x{white_feedback:04X}"
            )

        print(json.dumps({
            "case": "GEAR-005 fixed periodic and white-noise LFSR sequences",
            "gear_system_version": server.get("version"),
            "shift_interval_tstates": SHIFT_INTERVAL_TSTATES,
            "sample_count_per_mode_including_reset_state": SAMPLE_COUNT + 1,
            "periodic": periodic,
            "white": white,
            "sequences_diverged": True,
            "status": "PASS",
            "interpretation": "Gearsystem 3.9.27 exposed distinct periodic and white-noise LFSR sequences with the expected mode flag, rate, reset seed and source-derived recurrence. Transition-event list is derived from the pinned Sms_Noise::run() condition, not a direct PCM/output-buffer capture. Implementation-specific runtime observation; not a physical hardware verdict or ares differential.",
        }, indent=2, sort_keys=True))
        return 0
    finally:
        client.close()


if __name__ == "__main__":
    raise SystemExit(main())

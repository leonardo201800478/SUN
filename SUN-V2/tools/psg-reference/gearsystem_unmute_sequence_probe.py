#!/usr/bin/env python3
"""Probe the first fixed-noise sequence after attenuation mute/unmute."""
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


def build_rom(destination: Path) -> tuple[dict[str, str], str]:
    """Build periodic N/512 noise, mute, wait, unmute, then sample after 512T."""
    code = bytearray([
        0x3E, 0xE0, 0xD3, 0x7F,  # periodic N/512
        0x3E, 0xF0, 0xD3, 0x7F,  # noise attenuation 0 (audible)
    ])
    code.extend([0x00] * 384)  # 1536T audible interval
    code.extend([0x3E, 0xFF, 0xD3, 0x7F])  # latch noise attenuation 15 (mute)
    after_mute = len(code)
    code.extend([0x3E, 0xF0])  # load volume latch byte for unmute
    code.extend([0x00] * 640)  # 2560T muted interval; A remains 0xF0
    before_unmute = len(code)
    code.extend([0xD3, 0x7F])  # latch noise attenuation 0 (unmute)
    after_unmute = len(code)
    code.extend([0x00] * 128)  # exactly 512T after unmute write
    code.extend([0xD3, 0x7F])  # same-value volume latch: commits elapsed PSG time
    after_first_segment = len(code)
    code.extend([0x18, 0xFE])
    if len(code) >= 0x4000:
        raise ValueError("GEAR-006 fixture exceeds first ROM bank")

    image = bytearray(0x8000)
    image[:len(code)] = code
    destination.write_bytes(image)
    pcs = {
        "after_mute": f"{after_mute:04X}",
        "before_unmute": f"{before_unmute:04X}",
        "after_unmute": f"{after_unmute:04X}",
        "after_first_segment": f"{after_first_segment:04X}",
    }
    return pcs, hashlib.sha256(image).hexdigest()


def read_noise_state(client: McpProcess) -> dict[str, int | bool]:
    """Read exposed noise mode, attenuation and LFSR state."""
    payload = tool_payload(client, "get_psg_status")
    channels = payload.get("channels")
    if not isinstance(channels, list) or len(channels) != 4:
        raise RuntimeError(f"Unexpected PSG state: {payload}")
    noise = channels[3]
    return {
        "noise_shifter": int(noise["noise_shifter"]),
        "noise_white": bool(noise["noise_white"]),
        "noise_rate": int(noise["noise_rate"]),
        "volume_reg": int(noise["volume_reg"]),
        "noise_feedback": int(payload["noise_feedback"]),
    }


def main() -> int:
    """Verify mute preservation and the first post-unmute LFSR shift."""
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
                    "clientInfo": {"name": "sun-gearsystem-gear006-unmute-sequence", "version": "1.0.0"},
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

        with tempfile.TemporaryDirectory(prefix="sun-gear006-unmute-") as temp_dir:
            rom_path = Path(temp_dir) / "sun_gear006_unmute_sequence.sms"
            pcs, rom_sha256 = build_rom(rom_path)
            loaded = tool_payload(client, "load_media", {"file_path": str(rom_path), "stop_at_start": True})
            if loaded.get("success") is not True:
                raise RuntimeError(f"GEAR-006 ROM load failed: {loaded}")

            tool_payload(client, "debug_pause")
            set_breakpoint(client, pcs["after_mute"])
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, pcs["after_mute"])
            after_mute = read_noise_state(client)

            tool_payload(client, "remove_breakpoint", {"address": pcs["after_mute"], "memory_area": "rom_ram"})
            set_breakpoint(client, pcs["before_unmute"])
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, pcs["before_unmute"])
            before_unmute = read_noise_state(client)

            tool_payload(client, "remove_breakpoint", {"address": pcs["before_unmute"], "memory_area": "rom_ram"})
            set_breakpoint(client, pcs["after_unmute"])
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, pcs["after_unmute"])
            after_unmute = read_noise_state(client)

            tool_payload(client, "remove_breakpoint", {"address": pcs["after_unmute"], "memory_area": "rom_ram"})
            set_breakpoint(client, pcs["after_first_segment"])
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, pcs["after_first_segment"])
            after_first_segment = read_noise_state(client)

            if after_mute["volume_reg"] != 15 or before_unmute["volume_reg"] != 15:
                raise RuntimeError(f"Noise was not muted at expected boundaries: {after_mute}, {before_unmute}")
            if after_unmute["volume_reg"] != 0 or after_first_segment["volume_reg"] != 0:
                raise RuntimeError(f"Noise did not return to audible attenuation: {after_unmute}, {after_first_segment}")
            for state in (after_mute, before_unmute, after_unmute, after_first_segment):
                if state["noise_white"] or state["noise_rate"] != 0 or state["noise_feedback"] != 0x8000:
                    raise RuntimeError(f"Unexpected fixed periodic N/512 mode: {state}")
            if after_mute["noise_shifter"] == 0x8000:
                raise RuntimeError("LFSR did not advance during the audible pre-mute interval")
            if before_unmute["noise_shifter"] != after_mute["noise_shifter"]:
                raise RuntimeError("LFSR advanced during the muted interval")
            def periodic_step(value: int) -> int:
                return ((0x8000 if (value & 1) else 0) ^ (value >> 1)) & 0xFFFF

            state_before_unmute = int(before_unmute["noise_shifter"])
            state_at_unmute_boundary = int(after_unmute["noise_shifter"])
            state_after_first_segment = int(after_first_segment["noise_shifter"])
            one_shift_at_unmute = periodic_step(state_before_unmute)
            if state_at_unmute_boundary not in (state_before_unmute, one_shift_at_unmute):
                raise RuntimeError(
                    "Unexpected LFSR change at the unmute boundary; expected zero or one first shift: "
                    f"after_mute={after_mute}, before_unmute={before_unmute}, "
                    f"after_unmute={after_unmute}, after_first_segment={after_first_segment}"
                )

            expected_after_first_segment = periodic_step(state_at_unmute_boundary)
            if state_after_first_segment != expected_after_first_segment:
                raise RuntimeError(
                    "First post-unmute 512-T-state segment did not produce exactly one additional periodic LFSR shift: "
                    f"after_unmute=0x{state_at_unmute_boundary:04X}, "
                    f"expected=0x{expected_after_first_segment:04X}, got=0x{state_after_first_segment:04X}; "
                    f"after_mute={after_mute}, before_unmute={before_unmute}"
                )

            print(json.dumps({
                "case": "GEAR-006 first fixed-noise segment after mute/unmute",
                "gear_system_version": server.get("version"),
                "rom_sha256": rom_sha256,
                "breakpoints": pcs,
                "states": {
                    "after_mute_write": after_mute,
                    "after_muted_interval_before_unmute": before_unmute,
                    "immediately_after_unmute_write": after_unmute,
                    "after_first_512_tstate_audible_segment": after_first_segment,
                },
                "first_shift_at_unmute_boundary": state_at_unmute_boundary == one_shift_at_unmute,
                "expected_after_first_512_tstate_segment": f"0x{expected_after_first_segment:04X}",
                "status": "PASS",
                "interpretation": "Gearsystem 3.9.27 preserved the LFSR during the muted interval. At the post-unmute instruction boundary it had either preserved state or advanced by the first source-defined periodic shift; the following 512-T-state audible segment advanced exactly one additional shift. The first shift boundary is reported explicitly. Implementation-specific runtime observation; not a physical hardware verdict or ares differential.",
            }, indent=2, sort_keys=True))
        return 0
    finally:
        client.close()


if __name__ == "__main__":
    raise SystemExit(main())

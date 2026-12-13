#!/usr/bin/env python3
"""Probe Gearsystem volume-register data bytes without a new latch byte."""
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

# Latch channel-0 attenuation at 0, then send two data bytes without relatching.
# Expected volume_reg sequence: 0 -> 15 -> 3.
ROM_PROGRAM = bytes([
    0x3E, 0x90, 0xD3, 0x7F,
    0x3E, 0x0F, 0xD3, 0x7F,
    0x3E, 0x03, 0xD3, 0x7F,
    0x18, 0xFE,
])


def channel0_volume(client: McpProcess) -> int:
    """Read channel 0's reported attenuation register."""
    payload = tool_payload(client, "get_psg_status")
    channels = payload.get("channels")
    if not isinstance(channels, list) or len(channels) != 4:
        raise RuntimeError(f"Unexpected PSG channel state: {payload}")
    return int(channels[0]["volume_reg"])


def main() -> int:
    """Run the latch/data-byte sequence and verify each write boundary."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument(
        "--instrumented",
        action="store_true",
        help="accept the pinned source-instrumented Gearsystem build identity",
    )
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
                    "clientInfo": {"name": "sun-gearsystem-gear004-volume-data", "version": "1.0.0"},
                },
            ),
            "initialize",
        )
        server = initialized.get("serverInfo", {})
        expected_version = (
            server.get("version") == "3.9.27"
            or (
                args.instrumented
                and str(server.get("version", "")).startswith("7babc53")
            )
        )
        if server.get("name") != "gearsystem-mcp-server" or not expected_version:
            raise RuntimeError(f"Unexpected Gearsystem identity/version: {server}")
        if initialized.get("protocolVersion") != PROTOCOL_VERSION:
            raise RuntimeError(f"Unexpected MCP protocol version: {initialized}")
        client.notify("notifications/initialized")

        tools = require_success(client.request("tools/list"), "tools/list").get("tools", [])
        names = {item.get("name") for item in tools if isinstance(item, dict)}
        required = {"load_media", "debug_pause", "debug_continue", "get_psg_status", "set_breakpoint", "remove_breakpoint"}
        missing = required - names
        if missing:
            raise RuntimeError(f"Gearsystem MCP tools missing: {sorted(missing)}")

        with tempfile.TemporaryDirectory(prefix="sun-gear004-volume-data-") as temp_dir:
            rom_path = Path(temp_dir) / "sun_gear004_volume_data.sms"
            image = bytearray(0x8000)
            image[:len(ROM_PROGRAM)] = ROM_PROGRAM
            rom_path.write_bytes(image)
            rom_sha256 = hashlib.sha256(image).hexdigest()

            loaded = tool_payload(client, "load_media", {"file_path": str(rom_path), "stop_at_start": True})
            if loaded.get("success") is not True:
                raise RuntimeError(f"GEAR-004 ROM load failed: {loaded}")

            tool_payload(client, "debug_pause")
            set_breakpoint(client, "0004")
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, "0004")
            after_latch = channel0_volume(client)
            if after_latch != 0:
                raise RuntimeError(f"Attenuation latch did not set channel 0 volume=0: {after_latch}")

            tool_payload(client, "remove_breakpoint", {"address": "0004", "memory_area": "rom_ram"})
            set_breakpoint(client, "0008")
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, "0008")
            after_first_data = channel0_volume(client)
            if after_first_data != 15:
                raise RuntimeError(f"Data byte 0x0F without a new latch did not set volume 15: {after_first_data}")

            tool_payload(client, "remove_breakpoint", {"address": "0008", "memory_area": "rom_ram"})
            set_breakpoint(client, "000C")
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, "000C")
            after_second_data = channel0_volume(client)
            if after_second_data != 3:
                raise RuntimeError(f"Data byte 0x03 without a new latch did not set volume 3: {after_second_data}")

            print(json.dumps({
                "case": "GEAR-004 attenuation data bytes without a new latch",
                "gear_system_version": server.get("version"),
                "rom_sha256": rom_sha256,
                "writes": [
                    {"kind": "latch", "data": "0x90", "channel": 0, "expected_volume": 0, "observed_volume": after_latch},
                    {"kind": "data_without_latch", "data": "0x0F", "expected_volume": 15, "observed_volume": after_first_data},
                    {"kind": "data_without_latch", "data": "0x03", "expected_volume": 3, "observed_volume": after_second_data},
                ],
                "status": "PASS",
                "interpretation": "The pinned Gearsystem runtime updated the selected channel-0 attenuation register for both subsequent data bytes without another latch. Implementation-specific runtime observation; not a physical hardware verdict or ares differential.",
            }, indent=2, sort_keys=True))
        return 0
    finally:
        client.close()


if __name__ == "__main__":
    raise SystemExit(main())

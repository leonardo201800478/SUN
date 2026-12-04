#!/usr/bin/env python3
"""Run a deterministic SMS PSG mute/unmute probe against pinned Gearsystem."""

from __future__ import annotations

import argparse
import json
import os
import select
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any


PROTOCOL_VERSION = "2025-11-25"
REQUIRED_TOOLS = {
    "load_media",
    "debug_get_status",
    "debug_step_frame",
    "get_psg_status",
    "set_breakpoint",
    "remove_breakpoint",
    "debug_continue",
}

# GEAR-002 ROM: Tone 2 period changes from 0x040 to 0x080 while
# noise is configured to rate 3 (Tone 2-derived).
ROM_TONE2_PROGRAM = bytes(
    [
        0x3E, 0xC0,       # LD A,0xC0: latch Tone 2, low period nibble 0
        0xD3, 0x7F,       # OUT (0x7F),A
        0x3E, 0x04,       # LD A,0x04: Tone 2 period = 0x040 = 64
        0xD3, 0x7F,       # OUT (0x7F),A
        0x3E, 0xE3,       # LD A,0xE3: periodic noise, rate 3 (Tone 2)
        0xD3, 0x7F,       # OUT (0x7F),A
        0x3E, 0xF0,       # LD A,0xF0: noise channel volume = 0 (maximum)
        0xD3, 0x7F,       # OUT (0x7F),A
        0x3E, 0xC0,       # LD A,0xC0: relatch Tone 2
        0xD3, 0x7F,       # OUT (0x7F),A
        0x3E, 0x08,       # LD A,0x08: Tone 2 period = 0x080 = 128
        0xD3, 0x7F,       # OUT (0x7F),A
        0x18, 0xFE,       # JR 0018
    ]
)


# GEAR-001 ROM:
#   0000: configure periodic N/512 noise and max volume
#   0008: initialize BC and loop until the mute write
#   0010: set noise attenuation to 15 (mute)
#   0014: initialize BC and loop while muted
#   001C: next instruction would restore max volume
#   0020: stable infinite loop after unmute
#
# The PSG is synchronized by each OUT (0x7F),A write. Breakpoints at 000B,
# 0014 and 001C sample before the audible loop, after the audible interval,
# and after the muted interval but BEFORE the unmute write.
ROM_PROGRAM = bytes(
    [
        0x3E, 0xE0,       # LD A,0xE0: periodic noise, N/512
        0xD3, 0x7F,       # OUT (0x7F),A
        0x3E, 0xF0,       # LD A,0xF0: noise channel volume = 0 (maximum)
        0xD3, 0x7F,       # OUT (0x7F),A
        0x01, 0xFF, 0xFF, # LD BC,0xFFFF
        0x0B,             # DEC BC
        0x78,             # LD A,B
        0xB1,             # OR C
        0x20, 0xFB,       # JR NZ,000B
        0x3E, 0xFF,       # LD A,0xFF: noise channel attenuation = 15
        0xD3, 0x7F,       # OUT (0x7F),A
        0x01, 0xFF, 0xFF, # LD BC,0xFFFF
        0x0B,             # DEC BC
        0x78,             # LD A,B
        0xB1,             # OR C
        0x20, 0xFB,       # JR NZ,0017
        0x3E, 0xF0,       # LD A,0xF0: unmute noise channel
        0xD3, 0x7F,       # OUT (0x7F),A
        0x18, 0xFE,       # JR 0020
    ]
)


class McpProcess:
    def __init__(self, binary: Path) -> None:
        self.stderr_file = tempfile.TemporaryFile(mode="w+t")
        env = os.environ.copy()
        env.setdefault("SDL_AUDIODRIVER", "dummy")
        env.setdefault("SDL_VIDEODRIVER", "dummy")
        self.process = subprocess.Popen(
            [str(binary), "--headless", "--mcp-stdio", "--portable"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=self.stderr_file,
            text=True,
            bufsize=1,
            env=env,
        )
        self.next_id = 1

    def close(self) -> None:
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=5)
        self.stderr_file.seek(0)
        diagnostics = self.stderr_file.read()
        if diagnostics.strip():
            print("Gearsystem stderr:")
            print(diagnostics[-6000:])
        self.stderr_file.close()

    def request(self, method: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
        request_id = self.next_id
        self.next_id += 1
        message: dict[str, Any] = {
            "jsonrpc": "2.0",
            "id": request_id,
            "method": method,
        }
        if params is not None:
            message["params"] = params
        assert self.process.stdin is not None
        self.process.stdin.write(json.dumps(message, separators=(",", ":")) + "\n")
        self.process.stdin.flush()
        return self.read_response(request_id)

    def notify(self, method: str, params: dict[str, Any] | None = None) -> None:
        message: dict[str, Any] = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            message["params"] = params
        assert self.process.stdin is not None
        self.process.stdin.write(json.dumps(message, separators=(",", ":")) + "\n")
        self.process.stdin.flush()

    def read_response(self, expected_id: int, timeout: float = 30.0) -> dict[str, Any]:
        assert self.process.stdout is not None
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RuntimeError(f"Gearsystem exited with code {self.process.returncode}")
            remaining = max(0.0, deadline - time.monotonic())
            ready, _, _ = select.select([self.process.stdout], [], [], remaining)
            if not ready:
                break
            line = self.process.stdout.readline()
            if not line:
                continue
            try:
                response = json.loads(line)
            except json.JSONDecodeError:
                print(f"Ignoring non-JSON stdout line: {line.rstrip()!r}")
                continue
            if response.get("id") == expected_id:
                return response
        raise TimeoutError(f"Timed out waiting for MCP response id={expected_id}")

    def call_tool(self, name: str, arguments: dict[str, Any] | None = None) -> dict[str, Any]:
        return self.request(
            "tools/call",
            {"name": name, "arguments": arguments or {}},
        )


def require_success(response: dict[str, Any], operation: str) -> dict[str, Any]:
    if "error" in response:
        raise RuntimeError(f"{operation} returned JSON-RPC error: {response['error']}")
    result = response.get("result")
    if not isinstance(result, dict):
        raise RuntimeError(f"{operation} returned no result object: {response}")
    if result.get("isError") is True:
        raise RuntimeError(f"{operation} returned MCP tool error: {result}")
    return result


def tool_payload(client: McpProcess, name: str, arguments: dict[str, Any] | None = None) -> dict[str, Any]:
    result = require_success(client.call_tool(name, arguments), name)
    content = result.get("content", [])
    if not content or not isinstance(content[0], dict) or not isinstance(content[0].get("text"), str):
        raise RuntimeError(f"{name} returned no JSON text payload: {result}")
    payload = json.loads(content[0]["text"])
    if not isinstance(payload, dict) or "error" in payload:
        raise RuntimeError(f"{name} failed: {payload}")
    return payload


def wait_for_breakpoint(client: McpProcess, expected_pc: str, timeout: float = 30.0) -> dict[str, Any]:
    deadline = time.monotonic() + timeout
    last_status: dict[str, Any] = {}
    while time.monotonic() < deadline:
        last_status = tool_payload(client, "debug_get_status")
        if (
            last_status.get("paused") is True
            and last_status.get("at_breakpoint") is True
            and last_status.get("pc") == expected_pc
        ):
            return last_status
        time.sleep(0.01)
    raise TimeoutError(f"Did not reach breakpoint {expected_pc}; last status: {last_status}")


def set_breakpoint(client: McpProcess, address: str) -> None:
    tool_payload(
        client,
        "set_breakpoint",
        {"address": address, "memory_area": "rom_ram", "execute": True},
    )


def remove_breakpoint(client: McpProcess, address: str) -> None:
    tool_payload(
        client,
        "remove_breakpoint",
        {"address": address, "memory_area": "rom_ram"},
    )


def psg_status(client: McpProcess) -> dict[str, Any]:
    return tool_payload(client, "get_psg_status")


def noise_state(client: McpProcess) -> dict[str, int]:
    payload = psg_status(client)
    channels = payload.get("channels")
    if not isinstance(channels, list) or len(channels) != 4:
        raise RuntimeError(f"Unexpected PSG channel state: {payload}")
    noise = channels[3]
    return {
        "volume_reg": int(noise["volume_reg"]),
        "noise_shifter": int(noise["noise_shifter"]),
        "noise_rate": int(noise["noise_rate"]),
    }


def run_tone2_delay_variant(
    client: McpProcess,
    temp_dir: str,
    variant_name: str,
    high_period_byte: int,
) -> dict[str, int]:
    rom = bytearray(ROM_TONE2_PROGRAM)
    # Offset 21 is the final Tone 2 high-period data byte: 0x04 is the
    # same-period control, while 0x08 doubles the period.
    rom[21] = high_period_byte
    rom_path = Path(temp_dir) / f"sun_tone2_delay_{variant_name}.sms"
    image = bytearray(0x8000)
    image[: len(rom)] = rom
    rom_path.write_bytes(image)

    load_result = tool_payload(
        client,
        "load_media",
        {"file_path": str(rom_path), "stop_at_start": True},
    )
    if load_result.get("success") is not True:
        raise RuntimeError(f"Tone 2 delay ROM load failed ({variant_name}): {load_result}")

    tool_payload(client, "debug_pause")
    set_breakpoint(client, "0010")
    tool_payload(client, "debug_continue")
    wait_for_breakpoint(client, "0010")
    remove_breakpoint(client, "0010")
    set_breakpoint(client, "0018")
    tool_payload(client, "debug_continue")
    wait_for_breakpoint(client, "0018")

    payload = psg_status(client)
    channels = payload.get("channels", [])
    if len(channels) != 4:
        raise RuntimeError(f"Unexpected instrumented PSG status ({variant_name}): {payload}")
    noise = channels[3]
    required = ("noise_delay", "noise_period_ticks", "apu_last_time", "noise_shifter")
    missing = [key for key in required if key not in noise]
    if missing:
        raise RuntimeError(
            f"Instrumented fields missing for {variant_name}: {missing}; noise={noise}"
        )
    return {key: int(noise[key]) for key in required}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument(
        "--instrumented",
        action="store_true",
        help="run GEAR-003 against the disposable source-instrumented Gearsystem build",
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
                    "clientInfo": {"name": "sun-gearsystem-psg-probe", "version": "1.0.0"},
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
            raise RuntimeError(f"Unexpected MCP server identity/version: {server}")
        if initialized.get("protocolVersion") != PROTOCOL_VERSION:
            raise RuntimeError(f"Unexpected MCP protocol version: {initialized}")

        client.notify("notifications/initialized")
        listed = require_success(client.request("tools/list"), "tools/list")
        tools = listed.get("tools", [])
        names = {item.get("name") for item in tools if isinstance(item, dict)}
        missing = REQUIRED_TOOLS - names
        if missing:
            raise RuntimeError(f"Gearsystem MCP tools missing: {sorted(missing)}")

        with tempfile.TemporaryDirectory(prefix="sun-gearsystem-psg-") as temp_dir:
            rom_path = Path(temp_dir) / "sun_noise_mute_probe.sms"
            rom = bytearray(0x8000)
            rom[: len(ROM_PROGRAM)] = ROM_PROGRAM
            rom_path.write_bytes(rom)

            load_result = tool_payload(
                client,
                "load_media",
                {"file_path": str(rom_path), "stop_at_start": True},
            )
            if load_result.get("success") is not True:
                raise RuntimeError(f"ROM load did not report success: {load_result}")

            # Freeze before installing the first breakpoint. The ROM loops at 000B
            # until the mute write, so this remains safe if startup has progressed.
            tool_payload(client, "debug_pause")
            set_breakpoint(client, "000B")
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, "000B")
            audible_start = noise_state(client)
            if audible_start["volume_reg"] != 0:
                raise RuntimeError(f"Noise channel did not start at max volume: {audible_start}")

            remove_breakpoint(client, "000B")
            set_breakpoint(client, "0014")
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, "0014")
            muted = noise_state(client)
            if muted["volume_reg"] != 15:
                raise RuntimeError(f"Noise channel did not enter attenuation 15: {muted}")
            if muted["noise_shifter"] == audible_start["noise_shifter"]:
                raise RuntimeError(
                    "LFSR did not advance during the audible interval; "
                    f"start={audible_start}, muted={muted}"
                )

            remove_breakpoint(client, "0014")
            set_breakpoint(client, "001C")
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, "001C")
            after_muted_interval = noise_state(client)
            if after_muted_interval["volume_reg"] != 15:
                raise RuntimeError(
                    "Noise channel was not still muted before the unmute write: "
                    f"{after_muted_interval}"
                )
            if after_muted_interval["noise_shifter"] != muted["noise_shifter"]:
                raise RuntimeError(
                    "Gearsystem LFSR advanced during attenuation-15 interval; "
                    f"muted_start={muted}, muted_end={after_muted_interval}"
                )

            gear001_samples = {
                "audible_start": audible_start,
                "after_audible_interval_and_mute_write": muted,
                "after_muted_interval_before_unmute_write": after_muted_interval,
            }
            remove_breakpoint(client, "001C")

            # GEAR-002: verify that rate 3 follows the live Tone 2 period register.
            tone2_rom_path = Path(temp_dir) / "sun_noise_tone2_period_probe.sms"
            tone2_rom = bytearray(0x8000)
            tone2_rom[: len(ROM_TONE2_PROGRAM)] = ROM_TONE2_PROGRAM
            tone2_rom_path.write_bytes(tone2_rom)
            load_result = tool_payload(
                client,
                "load_media",
                {"file_path": str(tone2_rom_path), "stop_at_start": True},
            )
            if load_result.get("success") is not True:
                raise RuntimeError(f"Tone 2 probe ROM load failed: {load_result}")

            tool_payload(client, "debug_pause")
            set_breakpoint(client, "0010")
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, "0010")
            before_tone2_rewrite = psg_status(client)
            before_channels = before_tone2_rewrite.get("channels", [])
            if len(before_channels) != 4:
                raise RuntimeError(f"Unexpected PSG state before Tone 2 rewrite: {before_tone2_rewrite}")
            before_tone2_period = int(before_channels[2]["period"])
            before_noise = before_channels[3]
            before_noise_frequency = float(before_noise["frequency_hz"])
            if before_tone2_period != 0x40 or int(before_noise["noise_rate"]) != 3:
                raise RuntimeError(
                    "Tone 2-derived noise was not configured as expected: "
                    f"Tone2={before_tone2_period:#x}, noise={before_noise}"
                )

            remove_breakpoint(client, "0010")
            set_breakpoint(client, "0018")
            tool_payload(client, "debug_continue")
            wait_for_breakpoint(client, "0018")
            after_tone2_rewrite = psg_status(client)
            after_channels = after_tone2_rewrite.get("channels", [])
            if len(after_channels) != 4:
                raise RuntimeError(f"Unexpected PSG state after Tone 2 rewrite: {after_tone2_rewrite}")
            after_tone2_period = int(after_channels[2]["period"])
            after_noise = after_channels[3]
            after_noise_frequency = float(after_noise["frequency_hz"])
            if after_tone2_period != 0x80 or int(after_noise["noise_rate"]) != 3:
                raise RuntimeError(
                    "Tone 2 period rewrite or noise rate was not retained: "
                    f"Tone2={after_tone2_period:#x}, noise={after_noise}"
                )
            ratio = after_noise_frequency / before_noise_frequency
            if abs(ratio - 0.5) > 0.001:
                raise RuntimeError(
                    "Tone 2-derived noise frequency did not halve when Tone 2 period doubled: "
                    f"before={before_noise_frequency}, after={after_noise_frequency}, ratio={ratio}"
                )

            gear003_result: dict[str, Any] | None = None
            if args.instrumented:
                control = run_tone2_delay_variant(client, temp_dir, "control", 0x04)
                rewritten = run_tone2_delay_variant(client, temp_dir, "period_doubled", 0x08)
                if control["noise_period_ticks"] != 2048:
                    raise RuntimeError(f"Unexpected control noise period: {control}")
                if rewritten["noise_period_ticks"] != 4096:
                    raise RuntimeError(f"Unexpected rewritten noise period: {rewritten}")
                if control["noise_delay"] <= 0 or control["noise_delay"] >= 2048:
                    raise RuntimeError(
                        "Control did not produce a discriminating nonzero old-period remainder: "
                        f"{control}"
                    )
                if rewritten["noise_delay"] != control["noise_delay"]:
                    raise RuntimeError(
                        "Tone 2 period rewrite changed/reset the carried noise delay: "
                        f"control={control}, rewritten={rewritten}"
                    )
                if rewritten["apu_last_time"] != control["apu_last_time"]:
                    raise RuntimeError(
                        "Control and rewrite ROMs did not reach the same APU timestamp: "
                        f"control={control}, rewritten={rewritten}"
                    )
                if rewritten["noise_shifter"] != control["noise_shifter"]:
                    raise RuntimeError(
                        "Control and rewrite ROMs produced different LFSR state at the write boundary: "
                        f"control={control}, rewritten={rewritten}"
                    )
                gear003_result = {
                    "status": "PASS",
                    "description": "Tone 2 period rewrite preserves pre-existing Sms_Noise::delay",
                    "control_same_period_rewrite": control,
                    "period_doubled_rewrite": rewritten,
                    "interpretation": (
                        "In the pinned Gearsystem source-instrumented build, the nonzero noise "
                        "delay and LFSR state at the final write boundary were identical for "
                        "same-period and doubled-period rewrites, while noise_period_ticks changed "
                        "from 2048 to 4096. This confirms delay carry for this exact sequence in this "
                        "implementation; it is not a hardware verdict or an ares comparison."
                    ),
                }

            print(
                json.dumps(
                    {
                        "status": "PASS",
                        "binary": str(binary),
                        "server": server,
                        "protocol_version": initialized["protocolVersion"],
                        "discovered_tool_count": len(names),
                        "rom": rom_path.name,
                        "tests": {
                            "GEAR-001": {
                                "status": "PASS",
                                "description": "fixed periodic noise; audible progression vs attenuation-15 interval",
                                "samples": gear001_samples,
                                "interpretation": (
                                    "The exposed noise LFSR advanced during the audible interval and "
                                    "remained unchanged during the attenuation-15 interval, sampled before "
                                    "the unmute write. Implementation observation, not a hardware verdict."
                                ),
                            },
                            "GEAR-002": {
                                "status": "PASS",
                                "description": "rate-3 noise follows live Tone 2 period rewrite",
                                "samples": {
                                    "before_tone2_rewrite": {
                                        "tone2_period": before_tone2_period,
                                        "noise_rate": int(before_noise["noise_rate"]),
                                        "noise_frequency_hz": before_noise_frequency,
                                    },
                                    "after_tone2_rewrite": {
                                        "tone2_period": after_tone2_period,
                                        "noise_rate": int(after_noise["noise_rate"]),
                                        "noise_frequency_hz": after_noise_frequency,
                                    },
                                    "frequency_ratio": ratio,
                                },
                                "interpretation": (
                                    "The runtime-reported rate-3 noise frequency tracked the live Tone 2 "
                                    "period register: doubling Tone 2 period halved the derived frequency. "
                                    "This confirms register coupling in this implementation, not divider "
                                    "remainder preservation."
                                ),
                            },
                            **({"GEAR-003": gear003_result} if gear003_result is not None else {}),
                        },
                    },
                    indent=2,
                    sort_keys=True,
                )
            )
        return 0
    finally:
        client.close()


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        raise

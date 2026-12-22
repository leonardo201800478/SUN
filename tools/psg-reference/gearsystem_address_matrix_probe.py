#!/usr/bin/env python3
"""Probe the pinned Gearsystem SMS1 PSG address matrix through its debug MCP API.

This captures device-visible PSG volume state after each diagnostic OUT (C),A.
It does not expose a physical latch edge, bus waveform, or PCM equivalence.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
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
GEARSYSTEM_COMMIT = "7babc530c30b5bfd06f300a899e44074f8cadcbc"
GEARSYSTEM_RELEASE_SHA256 = "ea12ab58bcb79a37ea222607d071a99884b7e922088a98ac1fc99005f9ed0ee7"
REQUIRED_TOOLS = {
    "load_media", "debug_get_status", "debug_pause", "set_breakpoint",
    "remove_breakpoint", "debug_continue", "get_psg_status", "get_media_info",
}


class McpProcess:
    def __init__(self, binary: Path) -> None:
        self.stderr_file = tempfile.TemporaryFile(mode="w+t")
        env = os.environ.copy()
        env.setdefault("SDL_AUDIODRIVER", "dummy")
        env.setdefault("SDL_VIDEODRIVER", "dummy")
        self.process = subprocess.Popen(
            [str(binary), "--headless", "--mcp-stdio", "--portable"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=self.stderr_file, text=True, bufsize=1, env=env,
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
            print(diagnostics[-6000:], file=sys.stderr)
        self.stderr_file.close()

    def request(self, method: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
        request_id = self.next_id
        self.next_id += 1
        message: dict[str, Any] = {"jsonrpc": "2.0", "id": request_id, "method": method}
        if params is not None:
            message["params"] = params
        assert self.process.stdin is not None
        self.process.stdin.write(json.dumps(message, separators=(",", ":")) + "\n")
        self.process.stdin.flush()
        return self.read_response(request_id)

    def notify(self, method: str) -> None:
        assert self.process.stdin is not None
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "method": method}) + "\n")
        self.process.stdin.flush()

    def read_response(self, expected_id: int, timeout: float = 30.0) -> dict[str, Any]:
        assert self.process.stdout is not None
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RuntimeError(f"Gearsystem exited with code {self.process.returncode}")
            ready, _, _ = select.select([self.process.stdout], [], [], max(0.0, deadline-time.monotonic()))
            if not ready:
                break
            line = self.process.stdout.readline()
            if not line:
                continue
            try:
                response = json.loads(line)
            except json.JSONDecodeError:
                continue
            if response.get("id") == expected_id:
                return response
        raise TimeoutError(f"Timed out waiting for MCP response id={expected_id}")

    def call_tool(self, name: str, arguments: dict[str, Any] | None = None) -> dict[str, Any]:
        return self.request("tools/call", {"name": name, "arguments": arguments or {}})


def require_success(response: dict[str, Any], operation: str) -> dict[str, Any]:
    if "error" in response:
        raise RuntimeError(f"{operation} JSON-RPC error: {response['error']}")
    result = response.get("result")
    if not isinstance(result, dict) or result.get("isError") is True:
        raise RuntimeError(f"{operation} failed: {response}")
    return result


def tool_payload(client: McpProcess, name: str, arguments: dict[str, Any] | None = None) -> dict[str, Any]:
    result = require_success(client.call_tool(name, arguments), name)
    content = result.get("content", [])
    if not content or not isinstance(content[0].get("text"), str):
        raise RuntimeError(f"{name} returned no JSON text: {result}")
    payload = json.loads(content[0]["text"])
    if not isinstance(payload, dict) or "error" in payload:
        raise RuntimeError(f"{name} payload failed: {payload}")
    return payload


def wait_for_breakpoint(client: McpProcess, expected_pc: str, timeout: float = 30.0) -> dict[str, Any]:
    deadline = time.monotonic() + timeout
    last: dict[str, Any] = {}
    while time.monotonic() < deadline:
        last = tool_payload(client, "debug_get_status")
        if last.get("paused") is True and last.get("at_breakpoint") is True and str(last.get("pc", "")).upper() == expected_pc:
            return last
        time.sleep(0.01)
    raise TimeoutError(f"Breakpoint {expected_pc} not reached; last status={last}")


def set_breakpoint(client: McpProcess, address: int) -> None:
    tool_payload(client, "set_breakpoint", {
        "address": f"{address:04X}", "memory_area": "rom_ram", "execute": True,
    })


def remove_breakpoint(client: McpProcess, address: int) -> None:
    tool_payload(client, "remove_breakpoint", {
        "address": f"{address:04X}", "memory_area": "rom_ram",
    })


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--expected-commit", default=GEARSYSTEM_COMMIT)
    parser.add_argument("--scenario", choices=("address-matrix", "address-protocol", "fast-burst"), default="address-matrix")
    args = parser.parse_args()

    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"Gearsystem binary is missing or not executable: {binary}")

    module_path = Path(__file__).with_name("build_sms1_psg_diag.py")
    spec = importlib.util.spec_from_file_location("sms1_psg_diag", module_path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load diagnostic ROM builder")
    builder = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(builder)
    rom, manifest = builder.build_scenario(args.scenario, None)
    builder.validate_artifacts(rom, manifest)
    rom_sha256 = hashlib.sha256(rom).hexdigest()

    targets = (
        list(manifest["writes"])
        if args.scenario in ("address-protocol", "fast-burst")
        else [item for item in manifest["writes"] if "_toggle_" in item["stage"]]
    )
    expected_count = 12 if args.scenario == "fast-burst" else 264 if args.scenario == "address-protocol" else 104
    if len(targets) != expected_count:
        raise RuntimeError(f"expected {expected_count} {args.scenario} writes, found {len(targets)}")
    cases = []
    for item in targets:
        stage = item["stage"]
        negative = stage.startswith("negative_")
        state_checked = not stage.endswith(("tone0_period_latch", "tone0_period_data"))
        if negative:
            expected = 0
        elif stage.endswith(("tone0_volume_max", "tone1_volume_mute", "tone2_volume_mute", "noise_volume_mute")):
            expected = 0
        else:
            expected = item["data"] & 0x0F
        cases.append({
            "stage": stage, "port16": item["port16"], "data": item["data"],
            "source_register": item.get("source_register"),
            "out_instruction_start_tstate": item["out_instruction_start_tstate"],
            "out_instruction_end_tstate": item["out_instruction_end_tstate"],
            "pc_after_out": item["rom_offset"] + 2,
            "expected_volume_reg": expected if state_checked else None,
            "state_checked": state_checked,
            "negative_control": negative,
        })

    args.output_dir.mkdir(parents=True, exist_ok=True)
    result_path = args.output_dir / f"gearsystem-{args.scenario}.json"
    result_path.unlink(missing_ok=True)
    config_text = (
        "[General]\nVersion=10\n\n"
        "[Emulator]\nSystem=1\nZone=2\nRegion=1\n"
        "SMSBootrom=false\nSMSBootromPath=\n"
    )
    config_path = binary.parent / "config.ini"
    config_existed = config_path.exists()
    previous_config = config_path.read_bytes() if config_existed else None
    config_sha256 = hashlib.sha256(config_text.encode("utf-8")).hexdigest()
    client: McpProcess | None = None
    observations: list[dict[str, Any]] = []
    media_info: dict[str, Any] | None = None
    server: dict[str, Any] = {}
    try:
        config_path.write_text(config_text, encoding="utf-8")
        client = McpProcess(binary)
        initialized = require_success(client.request("initialize", {
            "protocolVersion": PROTOCOL_VERSION, "capabilities": {},
            "clientInfo": {"name": "sun-gearsystem-address-matrix", "version": "1.0.0"},
        }), "initialize")
        server = initialized.get("serverInfo", {})
        if server.get("name") != "gearsystem-mcp-server" or server.get("version") != "3.9.27":
            raise RuntimeError(f"unexpected Gearsystem identity: {server}")
        if initialized.get("protocolVersion") != PROTOCOL_VERSION:
            raise RuntimeError(f"unexpected MCP protocol: {initialized}")
        client.notify("notifications/initialized")
        listed = require_success(client.request("tools/list"), "tools/list")
        available = {item.get("name") for item in listed.get("tools", []) if isinstance(item, dict)}
        missing = REQUIRED_TOOLS - available
        if missing:
            raise RuntimeError(f"missing MCP tools: {sorted(missing)}")

        with tempfile.TemporaryDirectory(prefix="sun-gearsystem-address-matrix-") as temp:
            rom_path = Path(temp) / f"sms1-psg-{args.scenario}.sms"
            rom_path.write_bytes(rom)
            loaded = tool_payload(client, "load_media", {
                "file_path": str(rom_path), "stop_at_start": True,
            })
            if loaded.get("success") is not True:
                raise RuntimeError(f"diagnostic ROM load failed: {loaded}")
            media_info = tool_payload(client, "get_media_info")
            expected_media = (
                media_info.get("ready") is True
                and media_info.get("is_game_gear") is False
                and media_info.get("is_sg1000") is False
                and media_info.get("is_pal") is False
                and media_info.get("cartridge_system") == "Sega Master System"
                and media_info.get("cartridge_zone") == "Export SMS"
            )
            if not expected_media:
                raise RuntimeError(f"runtime profile assertion failed: {media_info}")
            tool_payload(client, "debug_pause")
            set_breakpoint(client, cases[0]["pc_after_out"])
            for index, case in enumerate(cases):
                if index == 0:
                    tool_payload(client, "debug_continue")
                status = wait_for_breakpoint(client, f'{case["pc_after_out"]:04X}')
                psg = tool_payload(client, "get_psg_status")
                channels = psg.get("channels")
                if not isinstance(channels, list) or len(channels) != 4:
                    raise RuntimeError(f"unexpected PSG status at {case['stage']}: {psg}")
                observed = int(channels[0]["volume_reg"])
                row = {**case, "observed_volume_reg": observed, "pc": status.get("pc")}
                row["state_checked"] = case["state_checked"]
                row["runtime_port_low_byte"] = int(case["port16"]) & 0xFF
                row["runtime_io_address_width_bits"] = 8
                row["port16_is_manifest_metadata_only"] = True
                row["pass"] = (observed == case["expected_volume_reg"]) if case["state_checked"] else None
                observations.append(row)
                remove_breakpoint(client, case["pc_after_out"])
                if index + 1 < len(cases):
                    set_breakpoint(client, cases[index + 1]["pc_after_out"])
                    tool_payload(client, "debug_continue")

        failures = [row for row in observations if row["pass"] is False]
        result = {
            "status": "PASS" if not failures else "FAIL",
            "classification": "OBSERVATION",
            "reference": {
                "name": "Gearsystem", "release": "3.9.27",
                "commit": args.expected_commit,
                "release_asset_sha256": GEARSYSTEM_RELEASE_SHA256,
                "role": "secondary independent runtime implementation; not a hardware oracle",
            },
            "server": server,
            "profile": "SMS1 NTSC-U target; Gearsystem reports Export SMS, NTSC, Sega Master System. SMS1 ASIC/model distinction is not exposed by this runtime.",
            "runtime_media_info": media_info,
            "runtime_config": {
                "file": "config.ini", "sha256": config_sha256,
                "version": 10, "system": "SMS", "zone": "Export SMS",
                "region": "NTSC", "sms_bootrom_enabled": False,
                "sms_bootrom_path": "",
            },
            "rom": {"scenario": args.scenario, "sha256": rom_sha256, "size_bytes": len(rom)},
            "capture": "PSG channel-0 volume register sampled after each diagnostic OUT instruction",
            "runtime_io_address_width_bits": 8,
            "runtime_full_16bit_address_observed": False,
            "high_byte_variants_independently_tested": False,
            "runtime_address_note": "The pinned Gearsystem Z80 OUT (C),A path passes BC.GetLow() to SmsIOPorts::DoOutput(u8,...); B is discarded before the SMS port handler. port16 values in cases are ROM-manifest metadata only.",
            "stimulus": ("fastest consecutive OUT (C),r burst; 12T between OUT starts" if args.scenario == "fast-burst" else "candidate-specific complete setup and no-explicit-delay writes" if args.scenario == "address-protocol" else "bounded address matrix with canonical setup"),
            "cases": observations,
            "pass_count": sum(1 for row in observations if row["pass"] is True),
            "state_checked_count": sum(1 for row in observations if row["state_checked"]),
            "state_not_checked_count": sum(1 for row in observations if not row["state_checked"]),
            "fail_count": len(failures),
            "limitations": [
                "No physical bus waveform or internal PSG latch signal was captured.",
                "A debugger breakpoint after OUT observes post-instruction software state, not the chip's internal acceptance edge.",
                "No PCM or analog output equivalence is claimed.",
                "Runtime configuration is forced to NTSC Export SMS with SMS boot ROM disabled; Gearsystem does not expose an SMS1 versus SMS2 ASIC identity.",
                "The Gearsystem CPU I/O API passes only BC low byte to the SMS handler; high-byte variants are not independently observed by this runtime.",
            ],
        }
        result_path.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(json.dumps(result, indent=2, sort_keys=True))
        return 0 if not failures else 1
    except Exception as exc:
        partial = {
            "status": "INCOMPLETE",
            "classification": "OBSERVATION",
            "incomplete": True,
            "error": {"type": type(exc).__name__, "message": str(exc)},
            "reference": {
                "name": "Gearsystem", "release": "3.9.27",
                "commit": args.expected_commit,
                "release_asset_sha256": GEARSYSTEM_RELEASE_SHA256,
                "role": "secondary independent runtime implementation; not a hardware oracle",
            },
            "server": server,
            "profile": "SMS1 NTSC-U target; runtime profile is not a physical ASIC identity",
            "runtime_media_info": media_info,
            "runtime_config": {
                "file": "config.ini", "sha256": config_sha256,
                "version": 10, "system": "SMS", "zone": "Export SMS",
                "region": "NTSC", "sms_bootrom_enabled": False,
                "sms_bootrom_path": "",
            },
            "rom": {"scenario": args.scenario, "sha256": rom_sha256, "size_bytes": len(rom)},
            "expected_case_count": len(cases),
            "completed_case_count": len(observations),
            "cases": observations,
            "pass_count": sum(1 for row in observations if row.get("pass") is True),
            "state_checked_count": sum(1 for row in observations if row.get("state_checked") is True),
            "fail_count": sum(1 for row in observations if row.get("pass") is False),
            "limitations": [
                "Partial observations are diagnostic only and are not a completed PASS/FAIL run.",
                "A debugger breakpoint after OUT observes post-instruction software state, not the chip's internal acceptance edge.",
                "No physical bus waveform, internal PSG latch signal, PCM, or analog output equivalence is claimed.",
            ],
        }
        result_path.write_text(json.dumps(partial, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(json.dumps(partial, indent=2, sort_keys=True))
        raise
    finally:
        try:
            if client is not None:
                client.close()
        finally:
            if config_existed:
                assert previous_config is not None
                config_path.write_bytes(previous_config)
            else:
                config_path.unlink(missing_ok=True)


if __name__ == "__main__":
    raise SystemExit(main())

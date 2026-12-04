#!/usr/bin/env python3
"""Smoke-test the pinned Gearsystem desktop binary through its stdio MCP server."""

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
}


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

    def read_response(self, expected_id: int, timeout: float = 15.0) -> dict[str, Any]:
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


def main() -> int:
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
                    "clientInfo": {"name": "sun-gearsystem-smoke", "version": "1.0.0"},
                },
            ),
            "initialize",
        )
        server = initialized.get("serverInfo", {})
        if server.get("name") != "gearsystem-mcp-server":
            raise RuntimeError(f"Unexpected MCP server identity: {server}")
        if initialized.get("protocolVersion") != PROTOCOL_VERSION:
            raise RuntimeError(f"Unexpected MCP protocol version: {initialized}")

        client.notify("notifications/initialized")
        listed = require_success(client.request("tools/list"), "tools/list")
        tools = listed.get("tools", [])
        names = {item.get("name") for item in tools if isinstance(item, dict)}
        missing = REQUIRED_TOOLS - names
        if missing:
            raise RuntimeError(f"Gearsystem MCP tools missing: {sorted(missing)}")

        psg = require_success(client.call_tool("get_psg_status"), "get_psg_status")
        if not isinstance(psg.get("content"), list):
            raise RuntimeError(f"PSG status did not return MCP content: {psg}")

        print(
            json.dumps(
                {
                    "status": "PASS",
                    "binary": str(binary),
                    "server": server,
                    "protocol_version": initialized["protocolVersion"],
                    "required_tools": sorted(REQUIRED_TOOLS),
                    "discovered_tool_count": len(names),
                    "psg_status_tool": "PASS",
                    "scope": "headless startup, MCP handshake, tool discovery, PSG status request; no ROM execution",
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
    except Exception as exc:  # print a concise failure suitable for CI logs
        print(f"FAIL: {exc}", file=sys.stderr)
        raise

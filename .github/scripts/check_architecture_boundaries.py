#!/usr/bin/env python3
"""Fail-closed dependency-boundary guard for the SUN V2 Cargo workspace."""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

UNIVERSAL_PACKAGES = {
    "sun-audio-policy",
    "sun-bus-core",
    "sun-chronos-coordinator",
    "sun-chronos-time",
    "sun-device-contracts",
    "sun-frame-pipeline",
    "sun-observability",
    "sun-performance",
    "sun-z80-bus-adapter",
    "sun-z80-chronos-bridge",
    "sun-z80-core",
}

SYSTEM_PACKAGES = {
    "sun-sms-machine",
    "sun-sms-runtime",
    "sun-sms-firmware",
    "sun-sms-vdp",
    "sun-sms-audio-session",
    "sun-sms-audio-host",
    "sun-sms-presenter",
    "sun-sg1000-machine",
    "sun-gg-machine",
}

# Existing cross-system edges are migration debt recorded by ADR-0015.
# New edges are rejected. Remove each allowlist entry when its contract is extracted.
TRANSITIONAL_CROSS_SYSTEM_EDGES = {
    ("sun-sg1000-machine", "sun-sms-machine"),
    ("sun-sg1000-machine", "sun-sms-runtime"),
    ("sun-sg1000-machine", "sun-sms-vdp"),
    ("sun-gg-machine", "sun-sms-machine"),
    ("sun-gg-machine", "sun-sms-runtime"),
    ("sun-gg-machine", "sun-sms-vdp"),
}

SYSTEM_OWNERS = {
    "sun-sms-machine": "sms",
    "sun-sms-runtime": "sms",
    "sun-sms-firmware": "sms",
    "sun-sms-audio-session": "sms",
    "sun-sms-audio-host": "sms",
    "sun-sms-presenter": "sms",
    "sun-sms-vdp": "sms",
    "sun-sg1000-machine": "sg1000",
    "sun-gg-machine": "gamegear",
}


def dependency_names(manifest: dict) -> set[str]:
    """Return direct dependency package names from normal/dev/build sections."""
    names: set[str] = set()
    for section in ("dependencies", "dev-dependencies", "build-dependencies"):
        for key, value in manifest.get(section, {}).items():
            if isinstance(value, dict):
                names.add(value.get("package", key))
            else:
                names.add(key)
    return names


def main() -> int:
    manifests = sorted((ROOT / "crates").glob("*/Cargo.toml"))
    manifests.extend(sorted((ROOT / "apps").glob("*/Cargo.toml")))
    packages: dict[str, set[str]] = {}
    errors: list[str] = []
    transitional_seen: set[tuple[str, str]] = set()

    for path in manifests:
        try:
            manifest = tomllib.loads(path.read_text(encoding="utf-8"))
        except (OSError, tomllib.TOMLDecodeError) as error:
            errors.append(f"{path.relative_to(ROOT)}: cannot parse manifest: {error}")
            continue
        package = manifest.get("package", {}).get("name")
        if not package:
            continue
        packages[package] = dependency_names(manifest)

    missing_universal = sorted(UNIVERSAL_PACKAGES - packages.keys())
    if missing_universal:
        errors.append("Universal package missing from workspace manifests: " + ", ".join(missing_universal))

    for owner, dependencies in sorted(packages.items()):
        for dependency in sorted(dependencies):
            if owner in UNIVERSAL_PACKAGES and dependency in SYSTEM_PACKAGES:
                errors.append(f"universal package {owner} depends on system package {dependency}")

            owner_family = SYSTEM_OWNERS.get(owner)
            dependency_family = SYSTEM_OWNERS.get(dependency)
            if owner_family and dependency_family and owner_family != dependency_family:
                edge = (owner, dependency)
                if edge in TRANSITIONAL_CROSS_SYSTEM_EDGES:
                    transitional_seen.add(edge)
                else:
                    errors.append(f"new cross-system dependency is forbidden: {owner} -> {dependency}")

    missing_allowlist = TRANSITIONAL_CROSS_SYSTEM_EDGES - transitional_seen
    if missing_allowlist:
        print("INFO: transitional edges already removed: " + ", ".join(
            f"{owner}->{dependency}" for owner, dependency in sorted(missing_allowlist)
        ))

    if errors:
        print("FAIL: SUN architecture dependency boundaries violated:")
        for error in errors:
            print(f" - {error}")
        return 1

    print("PASS: no universal-to-system dependency and no new cross-system runtime dependency.")
    if transitional_seen:
        print("TRANSITIONAL: " + ", ".join(
            f"{owner}->{dependency}" for owner, dependency in sorted(transitional_seen)
        ))
    return 0


if __name__ == "__main__":
    sys.exit(main())

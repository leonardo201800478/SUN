#!/usr/bin/env python3
"""Fail-closed classification for the required SUN V2 Rust regression job."""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import PurePosixPath
from typing import Iterable

DOCUMENTATION_SUFFIXES = {".md", ".mdx", ".rst"}


def is_documentation_path(path: str) -> bool:
    """Return True only for paths that are unambiguously documentation.

    Markdown/MDX/reStructuredText files are documentation regardless of folder.
    Plain-text files are documentation only when stored under a docs directory.
    Every other extension or extensionless path is treated as code/unclassified.
    """
    normalized = path.replace("\\", "/")
    parts = tuple(part.lower() for part in PurePosixPath(normalized).parts)
    suffix = PurePosixPath(normalized).suffix.lower()
    if suffix in DOCUMENTATION_SUFFIXES:
        return True
    return suffix == ".txt" and "docs" in parts


def is_ci_path(path: str) -> bool:
    """Return True for CI control-plane files validated by workflow-specific gates.

    Keep this allowlist narrow. Unknown paths remain Rust-required so that a new
    build/configuration surface cannot silently bypass the workspace regression.
    """
    normalized = path.replace("\\", "/").lower()
    return (
        normalized.startswith(".github/workflows/")
        or normalized.startswith(".github/actions/")
        or normalized.startswith(".github/scripts/")
        or normalized.startswith(".actionlint")
    )


def classify_paths(paths: Iterable[str]) -> dict[str, bool]:
    """Classify docs/CI-only changes separately; unknown and mixed code paths fail closed."""
    normalized = [path for path in paths if path != ""]
    if not normalized:
        raise ValueError("changed-path set is empty; refusing a permissive classification")
    docs_only = all(is_documentation_path(path) for path in normalized)
    ci_only = all(is_documentation_path(path) or is_ci_path(path) for path in normalized)
    return {
        "docs_only": docs_only,
        "ci_only": ci_only and not docs_only,
        "rust_workspace": not ci_only,
    }


def changed_paths(base_sha: str, head_sha: str) -> list[str]:
    """Read changed paths from the exact base/head range using NUL delimiters."""
    if not base_sha or not head_sha:
        raise ValueError("both base SHA and head SHA are required")
    if set(base_sha) == {"0"}:
        command = [
            "git", "diff-tree", "--root", "--no-commit-id", "--name-only",
            "-r", "-z", head_sha,
        ]
    else:
        command = ["git", "diff", "--name-only", "-z", f"{base_sha}...{head_sha}"]
    completed = subprocess.run(command, check=True, capture_output=True)
    return [
        item.decode("utf-8", errors="surrogateescape")
        for item in completed.stdout.split(b"\0")
        if item
    ]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--base-sha", required=True)
    parser.add_argument("--head-sha", required=True)
    parser.add_argument("--output", default="")
    args = parser.parse_args()

    paths = changed_paths(args.base_sha, args.head_sha)
    result = classify_paths(paths)
    classification = (
        "DOCS_ONLY" if result["docs_only"]
        else "CI_ONLY" if result["ci_only"]
        else "RUST_REQUIRED"
    )

    print(f"HEAD SHA: {args.head_sha}")
    print(f"Path classification: {classification}")
    print(f"Changed paths ({len(paths)}):")
    for path in paths:
        print(f"  - {path}")
    print("Rust workspace regression: " + ("REQUIRED" if result["rust_workspace"] else "NOT APPLICABLE"))

    if args.output:
        with open(args.output, "a", encoding="utf-8") as output:
            output.write(f"rust_workspace={'true' if result['rust_workspace'] else 'false'}\n")
            output.write(f"docs_only={'true' if result['docs_only'] else 'false'}\n")
            output.write(f"ci_only={'true' if result['ci_only'] else 'false'}\n")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, subprocess.CalledProcessError, ValueError) as error:
        print(f"ERROR: fail-closed path classification failed: {error}", file=sys.stderr)
        raise SystemExit(1)

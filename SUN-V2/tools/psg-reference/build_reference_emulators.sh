#!/usr/bin/env bash
set -euo pipefail

WORK_DIR="${1:-${RUNNER_TEMP:-/tmp}/sun-sms1-psg-ares-reference-build}"
ARTIFACT_DIR="${2:-${RUNNER_TEMP:-/tmp}/sun-sms1-psg-ares-reference-artifacts}"
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PINS_FILE="$SCRIPT_DIR/reference-pins.json"
JOBS="${BUILD_JOBS:-3}"

mapfile -t PIN_VALUES < <(python3 - "$PINS_FILE" <<'PY'
import json
import sys

pins = json.load(open(sys.argv[1], encoding="utf-8"))
print(pins["ares"]["repository"])
print(pins["ares"]["commit"])
print(pins["ares"]["core"])
print(pins["mame"]["repository"])
print(pins["mame"]["commit"])
print(",".join(pins["mame"]["sources"]))
print(pins["mame"]["machine_shortname"])
print(pins["mame"]["machine_configuration"])
PY
)

ARES_REPO="${PIN_VALUES[0]}"
ARES_COMMIT="${PIN_VALUES[1]}"
ARES_CORE="${PIN_VALUES[2]}"
MAME_REPO="${PIN_VALUES[3]}"
MAME_COMMIT="${PIN_VALUES[4]}"
MAME_SOURCES="${PIN_VALUES[5]}"
MAME_SHORTNAME="${PIN_VALUES[6]}"
MAME_CONFIGURATION="${PIN_VALUES[7]}"

if [[ ! "$ARES_COMMIT" =~ ^[0-9a-f]{40}$ || ! "$MAME_COMMIT" =~ ^[0-9a-f]{40}$ ]]; then
  printf "Invalid pinned source commit in %s\n" "$PINS_FILE" >&2
  exit 2
fi
if [[ "$ARES_CORE" != "ms" || "$MAME_SOURCES" != "src/mame/sega/sms.cpp" || "$MAME_SHORTNAME" != "sms1" || "$MAME_CONFIGURATION" != "sms1_ntsc" ]]; then
  printf "Reference pin manifest does not describe the expected SMS1 profile\n" >&2
  exit 2
fi

mkdir -p "$WORK_DIR" "$ARTIFACT_DIR"

clone_at_commit() {
  local repo="$1" dir="$2" commit="$3"
  if [[ ! -d "$dir/.git" ]]; then
    git clone --filter=blob:none --no-checkout "$repo" "$dir"
  fi
  git -C "$dir" fetch --filter=blob:none origin "$commit"
  git -C "$dir" checkout --detach "$commit"
  test "$(git -C "$dir" rev-parse HEAD)" = "$commit"
}

printf '\n== ares source ==\n'
ARES_DIR="$WORK_DIR/ares"
clone_at_commit "$ARES_REPO" "$ARES_DIR" "$ARES_COMMIT"
git -C "$ARES_DIR" submodule update --init --recursive

printf '\n== ares configure/build ==\n'
cmake -S "$ARES_DIR" -B "$ARES_DIR/build" -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DARES_CORES="$ARES_CORE"
cmake --build "$ARES_DIR/build" --target desktop-ui --parallel "$JOBS"

ARES_RUNDIR="$ARES_DIR/build/rundir"
ARES_BIN="$ARES_RUNDIR/bin/ares"
if [[ ! -x "$ARES_BIN" ]]; then
  ARES_BIN="$(find "$ARES_DIR/build" -type f -name ares -perm -u+x -print -quit)"
fi
test -n "$ARES_BIN" && test -x "$ARES_BIN"
"$ARES_BIN" --help > "$ARTIFACT_DIR/ares-help.txt" 2>&1

mkdir -p "$ARTIFACT_DIR/ares"
if [[ -d "$ARES_RUNDIR" ]]; then
  cp -a "$ARES_RUNDIR/." "$ARTIFACT_DIR/ares/"
else
  mkdir -p "$ARTIFACT_DIR/ares/bin"
  cp "$ARES_BIN" "$ARTIFACT_DIR/ares/bin/ares"
fi

printf '\n== metadata ==\n'
python3 - "$ARTIFACT_DIR/metadata.json" "$ARES_DIR" "$ARES_BIN" "$ARES_CORE" "$MAME_REPO" "$MAME_COMMIT" "$MAME_SOURCES" "$MAME_SHORTNAME" "$MAME_CONFIGURATION" <<'PY'
import json
import platform
import subprocess
import sys
from pathlib import Path

(
    out, ares_dir, ares_bin, ares_core, mame_repo, mame_commit,
    mame_sources, mame_shortname, mame_configuration,
) = sys.argv[1:]

def run(*args):
    return subprocess.check_output(args, text=True).strip()

metadata = {
    "status": "ARES_BUILD_PASS; MAME_SOURCE_ONLY_NOT_BUILT; EMULATOR_RUNTIME_NOT_RUN",
    "host": platform.platform(),
    "python": platform.python_version(),
    "cmake": run("cmake", "--version").splitlines()[0],
    "ninja": run("ninja", "--version"),
    "compiler": run("g++", "--version").splitlines()[0],
    "ares": {
        "repository": "https://github.com/ares-emulator/ares",
        "commit": run("git", "-C", ares_dir, "rev-parse", "HEAD"),
        "cores": [ares_core],
        "binary": str(Path(ares_bin).resolve()),
        "binary_sha256": run("sha256sum", ares_bin).split()[0],
    },
    "mame": {
        "repository": mame_repo,
        "commit": mame_commit,
        "sources": mame_sources.split(","),
        "machine_shortname": mame_shortname,
        "machine_configuration": mame_configuration,
        "status": "SOURCE_ONLY_NOT_BUILT",
        "binary": None,
        "binary_sha256": None,
    },
    "runtime_execution": "NOT RUN",
    "instrumentation": "NOT RUN",
}
Path(out).write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
PY

printf 'ares binary: %s\n' "$ARES_BIN"
printf 'MAME: source-only; no build attempted\n'
printf 'Artifacts: %s\n' "$ARTIFACT_DIR"

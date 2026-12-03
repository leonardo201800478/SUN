#!/usr/bin/env bash
set -euo pipefail

WORK_DIR="${1:-${RUNNER_TEMP:-/tmp}/sun-sms1-psg-reference-build}"
ARTIFACT_DIR="${2:-${RUNNER_TEMP:-/tmp}/sun-sms1-psg-reference-artifacts}"
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PINS_FILE="$SCRIPT_DIR/reference-pins.json"
JOBS="${BUILD_JOBS:-3}"
mapfile -t PIN_VALUES < <(python3 - "$PINS_FILE" <<'PY'
import json
import sys
pins = json.load(open(sys.argv[1], encoding="utf-8"))
print(pins["ares"]["repository"])
print(pins["ares"]["commit"])
print(pins["mame"]["repository"])
print(pins["mame"]["commit"])
print(pins["mame"]["subtarget"])
print(",".join(pins["mame"]["sources"]))
print(pins["mame"]["machine_shortname"])
print(pins["mame"]["machine_configuration"])
PY
)
ARES_REPO="${PIN_VALUES[0]}"
ARES_COMMIT="${PIN_VALUES[1]}"
MAME_REPO="${PIN_VALUES[2]}"
MAME_COMMIT="${PIN_VALUES[3]}"
MAME_SUBTARGET="${PIN_VALUES[4]}"
MAME_SOURCES="${PIN_VALUES[5]}"
MAME_SHORTNAME="${PIN_VALUES[6]}"
MAME_CONFIGURATION="${PIN_VALUES[7]}"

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
  -DARES_CORES=ms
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

printf '\n== MAME source ==\n'
MAME_DIR="$WORK_DIR/mame"
clone_at_commit "$MAME_REPO" "$MAME_DIR" "$MAME_COMMIT"

printf '\n== MAME SMS driver-scoped configure/build ==\n'
make -C "$MAME_DIR" \
  SUBTARGET="$MAME_SUBTARGET" \
  SOURCES="$MAME_SOURCES" \
  REGENIE=1 \
  NO_OPENGL=1 \
  NO_USE_PORTAUDIO=1 \
  NO_USE_PULSEAUDIO=1 \
  USE_QTDEBUG=0 \
  -j"$JOBS"
MAME_BIN="$(find "$MAME_DIR/build" -type f -name mame_smspsg -perm -u+x -print -quit)"
test -n "$MAME_BIN" && test -x "$MAME_BIN"
"$MAME_BIN" -listfull "$MAME_SHORTNAME" > "$ARTIFACT_DIR/mame-sms1-list.txt" 2>&1
grep -q "$MAME_SHORTNAME" "$ARTIFACT_DIR/mame-sms1-list.txt"
mkdir -p "$ARTIFACT_DIR/mame"
cp "$MAME_BIN" "$ARTIFACT_DIR/mame/mame_smspsg"

printf '\n== metadata ==\n'
python3 - "$ARTIFACT_DIR/metadata.json" "$ARES_DIR" "$MAME_DIR" "$ARES_BIN" "$MAME_BIN" <<'PY'
import json
import platform
import subprocess
import sys
from pathlib import Path

out, ares_dir, mame_dir, ares_bin, mame_bin = sys.argv[1:]
def run(*args):
    return subprocess.check_output(args, text=True).strip()
metadata = {
    "status": "BUILD_PASS; EMULATOR_RUNTIME_NOT_RUN",
    "host": platform.platform(),
    "python": platform.python_version(),
    "cmake": run("cmake", "--version").splitlines()[0],
    "ninja": run("ninja", "--version"),
    "compiler": run("g++", "--version").splitlines()[0],
    "ares": {
        "repository": "https://github.com/ares-emulator/ares",
        "commit": run("git", "-C", ares_dir, "rev-parse", "HEAD"),
        "cores": ["ms"],
        "binary": str(Path(ares_bin).resolve()),
        "binary_sha256": run("sha256sum", ares_bin).split()[0],
    },
    "mame": {
        "repository": "https://github.com/mamedev/mame",
        "commit": run("git", "-C", mame_dir, "rev-parse", "HEAD"),
        "subtarget": MAME_SUBTARGET,
        "sources": MAME_SOURCES.split(","),
        "machine_shortname": MAME_SHORTNAME,
        "machine_configuration": MAME_CONFIGURATION,
        "binary": str(Path(mame_bin).resolve()),
        "binary_sha256": run("sha256sum", mame_bin).split()[0],
    },
    "runtime_execution": "NOT RUN",
    "instrumentation": "NOT RUN",
}
Path(out).write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
PY

printf 'ares binary: %s\n' "$ARES_BIN"
printf 'MAME binary: %s\n' "$MAME_BIN"
printf 'Artifacts: %s\n' "$ARTIFACT_DIR"

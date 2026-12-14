#!/usr/bin/env bash
set -euo pipefail

MESEN_BIN="${1:?usage: run_mesen2_kenseiden_attract.sh MESEN ROM FM_ENABLED OUTPUT_DIR}"
ROM_PATH="${2:?ROM path required}"
FM_ENABLED="${3:?FM mode must be true or false}"
OUTPUT_DIR="${4:?output directory required}"
DURATION_SECONDS="${DURATION_SECONDS:-300}"
DISPLAY_NUMBER="${DISPLAY:-:99}"
PULSE_SOURCE="${PULSE_SOURCE:-kenseiden.monitor}"

MESEN_BIN="$(realpath "$MESEN_BIN")"
ROM_PATH="$(realpath "$ROM_PATH")"

process_alive() {
  local state
  state="$(ps -o stat= -p "$1" 2>/dev/null | tr -d ' ' || true)"
  [[ -n "$state" && "$state" != Z* ]]
}

if [[ "$FM_ENABLED" != "true" && "$FM_ENABLED" != "false" ]]; then
  echo "FM_ENABLED must be true or false" >&2
  exit 2
fi
[[ -x "$MESEN_BIN" ]] || { echo "Mesen2 executable missing: $MESEN_BIN" >&2; exit 2; }
[[ -s "$ROM_PATH" ]] || { echo "ROM missing or empty: $ROM_PATH" >&2; exit 2; }

mkdir -p "$OUTPUT_DIR/frames"
LOG="$OUTPUT_DIR/mesen2.log"
VIDEO="$OUTPUT_DIR/kenseiden-fm-${FM_ENABLED}.mp4"

sha256sum "$ROM_PATH" > "$OUTPUT_DIR/rom.sha256"
sha256sum "$MESEN_BIN" > "$OUTPUT_DIR/mesen2.sha256"
printf 'fm_enabled=%s\nduration_seconds=%s\nrom=%s\n' \
  "$FM_ENABLED" "$DURATION_SECONDS" "$ROM_PATH" > "$OUTPUT_DIR/session.txt"

export DISPLAY="$DISPLAY_NUMBER"
export SDL_AUDIODRIVER=pulseaudio

"$MESEN_BIN" "$ROM_PATH" "--sms.enableFmAudio=$FM_ENABLED" \
  --doNotSaveSettings --enableStdout > "$LOG" 2>&1 &
MESEN_PID=$!

cleanup() {
  if process_alive "$MESEN_PID"; then
    kill "$MESEN_PID" 2>/dev/null || true
    wait "$MESEN_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

# Wait for the actual GUI window; this also catches startup/ROM-load failures.
WINDOW_ID=""
for _ in $(seq 1 30); do
  if ! process_alive "$MESEN_PID"; then
    echo "Mesen2 exited during startup" >&2
    cat "$LOG" >&2
    exit 1
  fi
  WINDOW_ID="$(xdotool search --onlyvisible --name 'Mesen' 2>/dev/null | head -n 1 || true)"
  if [[ -n "$WINDOW_ID" ]]; then
    break
  fi
  sleep 1
done
if [[ -z "$WINDOW_ID" ]]; then
  echo "Mesen2 GUI window did not appear" >&2
  cat "$LOG" >&2
  exit 1
fi

# Let the ROM leave startup/loading before beginning the five-minute capture.
sleep 5
process_alive "$MESEN_PID" || { echo "Mesen2 exited before capture" >&2; exit 1; }

ffmpeg -hide_banner -loglevel warning -y \
  -thread_queue_size 1024 -f x11grab -framerate 15 -video_size 1280x720 \
  -i "$DISPLAY.0" \
  -thread_queue_size 1024 -f pulse -i "$PULSE_SOURCE" \
  -t "$DURATION_SECONDS" \
  -c:v libx264 -preset ultrafast -crf 29 -pix_fmt yuv420p \
  -c:a aac -b:a 128k -movflags +faststart "$VIDEO" \
  > "$OUTPUT_DIR/ffmpeg.log" 2>&1 &
CAPTURE_PID=$!

while process_alive "$CAPTURE_PID"; do
  if ! process_alive "$MESEN_PID"; then
    echo "Mesen2 exited during the attract-mode capture" >&2
    kill "$CAPTURE_PID" 2>/dev/null || true
    wait "$CAPTURE_PID" 2>/dev/null || true
    cat "$LOG" >&2
    exit 1
  fi
  sleep 1
done
wait "$CAPTURE_PID"
process_alive "$MESEN_PID" || { echo "Mesen2 exited at end of capture" >&2; exit 1; }

# Close normally so the disposable FM instrumentation can emit its summary.
WINDOW_ID="$(xdotool search --onlyvisible --name 'Mesen' 2>/dev/null | head -n 1 || true)"
if [[ -n "$WINDOW_ID" ]]; then
  xdotool windowactivate --sync "$WINDOW_ID" 2>/dev/null || true
  xdotool key --clearmodifiers alt+F4 2>/dev/null || true
fi
for _ in $(seq 1 15); do
  if ! process_alive "$MESEN_PID"; then
    break
  fi
  sleep 1
done
if process_alive "$MESEN_PID"; then
  echo "Mesen2 did not close cleanly after Alt+F4" >&2
  exit 1
fi
wait "$MESEN_PID" || true
trap - EXIT

[[ -s "$VIDEO" ]] || { echo "Video/audio capture is empty" >&2; exit 1; }

# Save one visual sample every 30 seconds for quick review.
ffmpeg -hide_banner -loglevel error -y -i "$VIDEO" \
  -vf 'fps=1/30' "$OUTPUT_DIR/frames/frame-%03d.png"

# Confirm that the captured display changed during the unattended demo.
mapfile -t FRAME_FILES < <(find "$OUTPUT_DIR/frames" -maxdepth 1 -type f -name 'frame-*.png' | sort)
if [[ "${#FRAME_FILES[@]}" -lt 8 ]]; then
  echo "FAIL: expected >=8 sampled frames, found ${#FRAME_FILES[@]}" >&2
  exit 1
fi
UNIQUE_FRAMES="$(sha256sum "${FRAME_FILES[@]}" | awk '{print $1}' | sort -u | wc -l)"
if [[ "$UNIQUE_FRAMES" -lt 2 ]]; then
  echo "FAIL: sampled display did not visibly change" >&2
  exit 1
fi
echo "PASS: ${#FRAME_FILES[@]} sampled frames; $UNIQUE_FRAMES distinct images"

# Require a real audio stream with non-silent output.
ffmpeg -hide_banner -i "$VIDEO" -vn -af volumedetect -f null - \
  2> "$OUTPUT_DIR/audio-volumedetect.txt"
grep -Eq 'mean_volume: -?[0-9]+([.][0-9]+)? dB' "$OUTPUT_DIR/audio-volumedetect.txt" || {
  echo "FAIL: no measurable audio output" >&2
  cat "$OUTPUT_DIR/audio-volumedetect.txt" >&2
  exit 1
}

# Validate the core-side FM evidence emitted at clean shutdown.
python3 - "$LOG" "$FM_ENABLED" "$DURATION_SECONDS" <<'PY'
import pathlib
import re
import sys

log = pathlib.Path(sys.argv[1]).read_text(errors="replace")
expected = sys.argv[2]
matches = re.findall(
    r"SUN_KENSEIDEN_FM_SUMMARY fm_option=(\d+) fm_enabled=(\d+) "
    r"fm_writes=(\d+) fm_generated_samples=(\d+) audio_control=(\d+)",
    log,
)
if not matches:
    raise SystemExit("FAIL: missing Mesen2 FM telemetry summary")
option, enabled, writes, samples, audio_control = map(int, matches[-1])
if option != (1 if expected == "true" else 0):
    raise SystemExit(f"FAIL: requested FM={expected}, core reports fm_option={option}")
if expected == "true":
    if writes == 0:
        raise SystemExit("FAIL: Kenseiden attract mode produced no YM2413 register writes")
    if enabled != 1 or samples == 0 or audio_control not in (1, 3):
        raise SystemExit(
            "FAIL: FM was requested but the core did not produce audible FM state "
            f"(enabled={enabled}, samples={samples}, audio_control={audio_control})"
        )
else:
    if samples != 0:
        raise SystemExit(f"FAIL: FM disabled but core generated {samples} OPLL samples")
print(
    "PASS: FM telemetry "
    f"option={option} writes={writes} generated_samples={samples} "
    f"audio_control={audio_control}"
)
frames = re.findall(r"SUN_KENSEIDEN_FRAME_SUMMARY frames=(\d+)", log)
if not frames:
    raise SystemExit("FAIL: missing Mesen2 SMS frame-count summary")
frame_count = int(frames[-1])
minimum_frames = int(float(sys.argv[3]) * 59.9227434 + 0.999999)
if frame_count < minimum_frames:
    raise SystemExit(
        f"FAIL: only {frame_count} SMS frames; need >= {minimum_frames} "
        "for the requested real-time interval"
    )
print(f"PASS: {frame_count} emulated SMS frames (minimum {minimum_frames})")
PY

ffprobe -v error -show_entries format=duration,size \
  -show_entries stream=codec_type,codec_name,sample_rate,channels,width,height \
  -of json "$VIDEO" > "$OUTPUT_DIR/media-info.json"

python3 - "$OUTPUT_DIR/media-info.json" "$DURATION_SECONDS" <<'PY'
import json
import pathlib
import sys

metadata = json.loads(pathlib.Path(sys.argv[1]).read_text())
minimum = float(sys.argv[2]) - 1.0
duration = float(metadata["format"]["duration"])
types = {stream["codec_type"] for stream in metadata.get("streams", [])}
if duration < minimum:
    raise SystemExit(f"FAIL: captured {duration:.3f}s, expected at least {minimum:.3f}s")
if not {"video", "audio"}.issubset(types):
    raise SystemExit(f"FAIL: missing audiovisual streams: {sorted(types)}")
print(f"PASS: audiovisual duration {duration:.3f}s; streams={sorted(types)}")
PY

echo "PASS: ${DURATION_SECONDS}s unattended Kenseiden session; FM=$FM_ENABLED"

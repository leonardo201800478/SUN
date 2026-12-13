#!/usr/bin/env python3
"""Apply disposable PSG-only PCM and bounded-frame instrumentation to pinned Genesis Plus GX."""
from __future__ import annotations

import argparse
import subprocess
from pathlib import Path

GPGX_COMMIT = "2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0"


def replace_once(path: Path, old: str, new: str) -> None:
    """Replace one exact anchor while preserving the upstream file's line endings."""
    raw = path.read_bytes()
    newline = b"\r\n" if b"\r\n" in raw else b"\n"
    source = raw.decode("utf-8").replace("\r\n", "\n")
    count = source.count(old)
    if count != 1:
        raise RuntimeError(f"{path}: expected exactly one anchor, found {count}: {old[:120]!r}")
    updated = source.replace(old, new, 1)
    path.write_bytes(updated.replace("\n", newline.decode("ascii")).encode("utf-8"))

def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True, type=Path)
    parser.add_argument("--expected-commit", default=GPGX_COMMIT)
    args = parser.parse_args()
    root = args.source.resolve()
    head = subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"], text=True).strip()
    if head != args.expected_commit:
        raise SystemExit(f"Unexpected Genesis Plus GX source commit: {head}")

    main_c = root / "sdl/sdl2/main.c"
    replace_once(
        main_c,
        '#include "SDL_thread.h"\n',
        '''#include "SDL_thread.h"\n#include <stdio.h>\n#include <stdlib.h>\n\n/* SDL 1.x keypad names retained by this pinned upstream frontend. */\n#ifndef SDLK_KP1\n#define SDLK_KP1 SDLK_KP_1\n#define SDLK_KP2 SDLK_KP_2\n#define SDLK_KP3 SDLK_KP_3\n#define SDLK_KP4 SDLK_KP_4\n#define SDLK_KP5 SDLK_KP_5\n#define SDLK_KP6 SDLK_KP_6\n#define SDLK_KP7 SDLK_KP_7\n#define SDLK_KP8 SDLK_KP_8\n#define SDLK_KP9 SDLK_KP_9\n#endif\n\n/* SDL 1.x keypad names retained by this pinned upstream frontend. */\n#ifndef SDLK_KP1\n#define SDLK_KP1 SDLK_KP_1\n#define SDLK_KP2 SDLK_KP_2\n#define SDLK_KP3 SDLK_KP_3\n#define SDLK_KP4 SDLK_KP_4\n#define SDLK_KP5 SDLK_KP_5\n#define SDLK_KP6 SDLK_KP_6\n#define SDLK_KP7 SDLK_KP_7\n#define SDLK_KP8 SDLK_KP_8\n#define SDLK_KP9 SDLK_KP_9\n#endif\n''',
    )
    replace_once(
        main_c,
        """static void sdl_sound_update(int enabled)
{
  int size = audio_update(soundframe) * 2;
""",
        """static void sdl_sound_update(int enabled)
{
  int size = audio_update(soundframe) * 2;

  // Research-only mono PCM tap after the native Blip output and before the SDL queue.
  static FILE* sunPsgPcm = NULL;
  static int sunPsgPcmInitialized = 0;
  static unsigned long long sunPsgPcmSamples = 0;
  static unsigned long long sunPsgPcmMaxSamples = 32000;
  if (!sunPsgPcmInitialized)
  {
    const char* path = getenv("SUN_GPGX_PCM_FILE");
    sunPsgPcmInitialized = 1;
    if (path && *path)
    {
      sunPsgPcm = fopen(path, "wb");
      if (!sunPsgPcm) abort();
      {
        const char magic[8] = {'S','U','N','P','C','M','1','\\0'};
        if (fwrite(magic, sizeof(magic), 1, sunPsgPcm) != 1) abort();
      }
      if (getenv("SUN_GPGX_PCM_MAX_SAMPLES"))
      {
        unsigned long long parsed = strtoull(getenv("SUN_GPGX_PCM_MAX_SAMPLES"), NULL, 10);
        if (parsed) sunPsgPcmMaxSamples = parsed;
      }
    }
  }
  if (sunPsgPcm && size > 0)
  {
    unsigned int count = (unsigned int)(size / 2);
    unsigned long long remaining = sunPsgPcmMaxSamples - sunPsgPcmSamples;
    if (count > remaining) count = (unsigned int)remaining;
    for (unsigned int i = 0; i < count; i++)
    {
      int mono = ((int)soundframe[i * 2] + (int)soundframe[i * 2 + 1]) / 2;
      short sample = (short)mono;
      if (fwrite(&sample, sizeof(sample), 1, sunPsgPcm) != 1) abort();
    }
    sunPsgPcmSamples += count;
    if (sunPsgPcmSamples >= sunPsgPcmMaxSamples)
    {
      fflush(sunPsgPcm);
      fclose(sunPsgPcm);
      sunPsgPcm = NULL;
    }
  }
""",
    )
    replace_once(
        main_c,
        """  /* emulation loop */
  while(running)
""",
        """  /* Bounded deterministic frame count for the disposable PSG capture harness. */
  unsigned int sunFrameLimit = 0;
  unsigned int sunFramesExecuted = 0;
  if (getenv("SUN_GPGX_MAX_FRAMES"))
  {
    unsigned int parsed = (unsigned int)strtoul(getenv("SUN_GPGX_MAX_FRAMES"), NULL, 10);
    if (parsed) sunFrameLimit = parsed;
  }

  /* emulation loop */
  while(running)
""",
    )
    replace_once(
        main_c,
        """    sdl_video_update();
    sdl_sound_update(use_sound);

    if(!turbo_mode && sdl_sync.sem_sync && sdl_video.frames_rendered % 3 == 0)
""",
        """    sdl_video_update();
    sdl_sound_update(use_sound);

    if (sunFrameLimit && ++sunFramesExecuted >= sunFrameLimit)
    {
      fprintf(stderr, "SUN_GPGX_FRAMES=%u\\n", sunFramesExecuted);
      fflush(stderr);
      running = 0;
    }

    if(!turbo_mode && sdl_sync.sem_sync && sdl_video.frames_rendered % 3 == 0)
""",
    )

    sound_c = root / "core/sound/sound.c"
    replace_once(
        sound_c,
        """void sound_init( void )
{
  /* Initialize FM chip */""",
        """void sound_init( void )
{
  /* SMS diagnostic captures are PSG-only; explicitly disable YM2413 in this disposable build. */
  if ((system_hw & SYSTEM_PBC) != SYSTEM_MD)
    config.ym2413 = 0;

  /* Initialize FM chip */""",
    )
    print("PASS: Genesis Plus GX PSG-only PCM and bounded-frame instrumentation")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

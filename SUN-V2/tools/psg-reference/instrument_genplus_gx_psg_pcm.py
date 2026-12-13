#!/usr/bin/env python3
"""Apply disposable PCM/frame-limit instrumentation to pinned Genesis Plus GX SDL2."""
from __future__ import annotations
import argparse
from pathlib import Path


def replace_once(path: Path, old: str, new: str) -> None:
    text = path.read_text(encoding="utf-8")
    count = text.count(old)
    if count != 1:
        raise RuntimeError(f"{path}: expected one exact anchor, found {count}")
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True, type=Path)
    parser.add_argument("--sample-rate", type=int, choices=(48000, 96000), default=48000)
    args = parser.parse_args()
    source = args.source.resolve()
    system = source / "core/system.c"
    main_c = source / "sdl/sdl2/main.c"

    replace_once(
        main_c,
        "#define SOUND_FREQUENCY 48000\n",
        f"#define SOUND_FREQUENCY {args.sample_rate}\n",
    )
    if args.sample_rate == 96000:
        replace_once(
            main_c,
            "#define SOUND_SAMPLES_SIZE  2048\\n",
            "#define SOUND_SAMPLES_SIZE  4096\\n",
        )
    replace_once(
        system,
        '#include "eq.h"\n',
        '#include "eq.h"\n#include <stdio.h>\n#include <stdlib.h>\n',
    )
    replace_once(
        system,
        """  /* Audio filtering */
  if (config.filter)
""",
        """  /* Disposable SUN capture: mono average of the native stereo Blip output,
   * before optional host low-pass/EQ and mono processing. */
  {
    static int initialized = 0;
    static FILE *pcm = NULL;
    static unsigned int written = 0;
    static unsigned int limit = 32000;
    if (!initialized)
    {
      const char *path = getenv("SUN_GPGX_PCM_FILE");
      initialized = 1;
      if (path && path[0])
      {
        const char magic[8] = {'S','U','N','P','C','M','1','\\0'};
        const char *limit_text = getenv("SUN_GPGX_PCM_MAX_SAMPLES");
        pcm = fopen(path, "wb");
        if (!pcm || fwrite(magic, sizeof(magic), 1, pcm) != 1) exit(2);
        if (limit_text && limit_text[0])
        {
          unsigned long parsed = strtoul(limit_text, NULL, 10);
          if (parsed > 0 && parsed <= 1000000) limit = (unsigned int)parsed;
        }
      }
    }
    if (pcm && written < limit)
    {
      unsigned int remaining = limit - written;
      unsigned int count = ((unsigned int)size < remaining) ? (unsigned int)size : remaining;
      int i;
      for (i = 0; i < (int)count; i++)
      {
        int32 mono = ((int32)buffer[i * 2] + (int32)buffer[i * 2 + 1]) / 2;
        int16 sample = (int16)mono;
        if (fwrite(&sample, sizeof(sample), 1, pcm) != 1) exit(2);
      }
      written += count;
      fflush(pcm);
      if (written >= limit)
      {
        fclose(pcm);
        pcm = NULL;
      }
    }
  }

  /* Audio filtering */
  if (config.filter)
""",
    )

    main_text = main_c.read_text(encoding="utf-8")
    if "#include <stdlib.h>" not in main_text:
        if '#include "shared.h"' not in main_text:
            raise RuntimeError(f"{main_c}: shared.h include anchor not found")
        main_text = main_text.replace(
            '#include "shared.h"',
            '#include "shared.h"\n#include <stdio.h>\n#include <stdlib.h>',
            1,
        )
        # The upstream SDL2 port indexes SDL_GetKeyboardState with obsolete SDLK_KPn names.
        for old_key, new_key in (
            ("SDLK_KP9", "SDL_SCANCODE_KP_9"),
            ("SDLK_KP8", "SDL_SCANCODE_KP_8"),
            ("SDLK_KP7", "SDL_SCANCODE_KP_7"),
            ("SDLK_KP6", "SDL_SCANCODE_KP_6"),
            ("SDLK_KP5", "SDL_SCANCODE_KP_5"),
            ("SDLK_KP4", "SDL_SCANCODE_KP_4"),
            ("SDLK_KP3", "SDL_SCANCODE_KP_3"),
            ("SDLK_KP2", "SDL_SCANCODE_KP_2"),
            ("SDLK_KP1", "SDL_SCANCODE_KP_1"),
            ("SDLK_KP0", "SDL_SCANCODE_KP_0"),
        ):
            main_text = main_text.replace(old_key, new_key)
        main_c.write_text(main_text, encoding="utf-8")
    replace_once(
        main_c,
        """  FILE *fp;
  int running = 1;
""",
        """  FILE *fp;
  int running = 1;
  int sun_max_frames = 0;
  int sun_frames = 0;
""",
    )
    replace_once(
        main_c,
        """  error_init();
  set_config_defaults();
""",
        """  error_init();
  set_config_defaults();
  /* PSG-only fixture: disable FM and all host-side audio processing. */
  config.ym2413 = 0;
  config.filter = 0;
  config.mono = 0;
  turbo_mode = 1;
  if (getenv("SUN_GPGX_MAX_FRAMES"))
    sun_max_frames = atoi(getenv("SUN_GPGX_MAX_FRAMES"));
  if (sun_max_frames < 1 || sun_max_frames > 10000)
    sun_max_frames = 18;
""",
    )
    replace_once(
        main_c,
        """    sdl_video_update();
    sdl_sound_update(use_sound);

    if(!turbo_mode""",
        """    sdl_video_update();
    sdl_sound_update(use_sound);
    sun_frames++;
    if (sun_frames >= sun_max_frames)
      running = 0;

    if(!turbo_mode""",
    )
    replace_once(
        main_c,
        """  audio_shutdown();
  error_shutdown();
""",
        """  fprintf(stderr, "SUN_GPGX_FRAMES=%d\\n", sun_frames);
  audio_shutdown();
  error_shutdown();
""",
    )
    print("PASS: pinned Genesis Plus GX disposable PSG PCM/frame instrumentation")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

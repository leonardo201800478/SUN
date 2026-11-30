# SUN V2 — asset manifest

**Manifest status:** inventory recorded; SHA-256 verification pending a release checkout.
**Scope:** source assets introduced or already present in the initial desktop identity package.
**No runtime integration is implied.**

## Original project assets

| Path | Role | Provenance | License |
|---|---|---|---|
| `assets/brand/sun-mark.svg` | Primary colored symbol | Original SUN artwork in this PR | Repository license; confirm before redistribution |
| `assets/brand/sun-mark-monochrome.svg` | Single-color symbol | Original SUN artwork in this PR | Repository license; confirm before redistribution |
| `assets/brand/sun-wordmark.svg` | Horizontal brand lockup | Original SUN artwork in this PR; system-font fallback | Repository license; confirm before redistribution |
| `assets/icons/windows/sun-app-icon.svg` | Windows application icon master | Original SUN artwork in this PR | Repository license; confirm before redistribution |
| `assets/icons/ui/library.svg` | Library navigation pictogram | Original SUN artwork in this PR | Repository license; confirm before redistribution |
| `assets/icons/ui/firmware.svg` | Firmware navigation pictogram | Original SUN artwork in this PR | Repository license; confirm before redistribution |
| `assets/icons/ui/audio.svg` | Audio navigation pictogram | Original SUN artwork in this PR | Repository license; confirm before redistribution |
| `assets/icons/ui/video.svg` | Video navigation pictogram | Original SUN artwork in this PR | Repository license; confirm before redistribution |
| `assets/icons/ui/controls.svg` | Controls navigation pictogram | Original SUN artwork in this PR | Repository license; confirm before redistribution |
| `assets/icons/ui/save-states.svg` | Save States navigation pictogram | Original SUN artwork in this PR | Repository license; confirm before redistribution |
| `assets/icons/ui/debugger.svg` | Debugger navigation pictogram | Original SUN artwork in this PR | Repository license; confirm before redistribution |
| `assets/icons/ui/about.svg` | About navigation pictogram | Original SUN artwork in this PR | Repository license; confirm before redistribution |

## Existing preview assets

| Path | Role | Provenance | Validation |
|---|---|---|---|
| `assets/audio/ui/sun-ui-sounds-preview.zip` | Four UI interaction sound previews | Existing package in this PR | Listening, loudness, accessibility and hash validation pending |

## Integrity

SHA-256 values are intentionally not populated until calculated from the exact committed bytes in a clean checkout. A release process must:
1. enumerate all files covered by this manifest;
2. calculate SHA-256 from their raw bytes;
3. compare the results with the committed manifest or a generated checksum file;
4. fail on missing, unexpected or changed files;
5. keep binary derivatives (PNG/ICO/WAV) separate from vector source hashes.

## Exclusions

- No ROM, BIOS, game artwork or third-party emulator assets.
- No generated Windows `.ico` binary yet; only an SVG master exists.
- No GUI implementation, Slint resource integration or runtime behavior is included.
- No decorative game covers or screenshots are authorized for the library screen.

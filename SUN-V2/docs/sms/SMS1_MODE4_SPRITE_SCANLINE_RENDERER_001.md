# SMS1 Mode 4 sprite scanline renderer 001

**Status:** IMPLEMENTED ON PR BRANCH — pure sprite-line evaluation and background/sprite composition; not a complete VDP timing model.

## Scope

Add a read-only SMS1 Mode 4 sprite layer and a scanline compositor:

- Reads the SMS1 SAT and sprite pattern data for one explicitly supplied 192-line scanline.
- Supports 8x8 and 8x16 sprites, including the documented SMS1 zoom quirk.
- Returns sprite palette indices, opacity, winning SAT index, collision and overflow observations.
- Composes the sprite layer with the background line produced by `render_background_scanline`.
- Returns palette indices and metadata, not RGB.
- Does not mutate VDP state or status. The caller may latch the returned collision/overflow observations through the existing VDP status-signal methods at its chosen scanline boundary.

## Implemented behavior

**OBSERVATION — documented SMS1 Mode 4 behavior:**

- R5 selects the SAT base; Y coordinates occupy the first 64 bytes and X/pattern entries are fetched from the second table region. R5 bit 0 masks the X/pattern table address bit on SMS1.
- Sprite Y is the stored coordinate plus one; `$D0` terminates the SAT list in 192-line mode. Values above `$D0` wrap to the top of the display.
- The line buffer accepts up to eight sprites in SAT order. A ninth intersecting sprite sets the overflow observation; off-screen X and transparent pattern data do not remove a sprite from line evaluation.
- R0 bit 3 shifts sprite X left by eight pixels. R0 bit 5 masks the leftmost eight output pixels, including sprite pixels.
- R1 bit 1 selects 8x16 sprites; the low pattern-index bit is ignored and the second tile follows the first.
- R1 bit 0 enables SMS1 zoom. All sprites are vertically doubled; only the first `N - 4` sprites on a line are horizontally doubled, where `N` is the number accepted into the eight-entry line buffer.
- R6 bit 2 selects the sprite pattern bank; R6 bits 1/0 mask pattern address bits 12/11.
- Sprite color 0 is transparent. Overlapping opaque sprite pixels set collision; the earlier SAT entry wins the output pixel.
- Background priority hides sprites only for nonzero background tile colors. Background color 0 and backdrop remain behind sprites.

The overlap-order sources are not perfectly consistent: the detailed SMS Power sprite documentation and the MiSTer FPGA implementation agree that earlier SAT entries win, while a sentence in the SMS Official Docs page says the opposite. This renderer follows the detailed sprite description plus the FPGA implementation. This is an **OBSERVATION**, not independent physical measurement.

References:
- [SMS Power — Sprites](https://www.smspower.org/Development/Sprites)
- [SMS Power — VDP Registers](https://www.smspower.org/Development/VDPRegisters)
- [SMS Power — Modes](https://www.smspower.org/Development/Modes)
- [SMS Power — SMS Official Docs](https://www.smspower.org/Development/SMSOfficialDocs)
- [MiSTer SMS VDP sprite RTL](https://github.com/MiSTer-devel/SMS_MiSTer/blob/master/rtl/vdp_sprites.vhd)
- [MiSTer SMS VDP compositor RTL](https://github.com/MiSTer-devel/SMS_MiSTer/blob/master/rtl/vdp_main.vhd)

## Fail-closed behavior and UNKNOWNs

- Only SMS1 Mode 4 at 192 visible lines is accepted. Other modes/heights return `BlockUnresolved`.
- The renderer evaluates a stable SAT/VRAM state for the requested line. Mid-line SAT/VRAM writes, sprite fetch phases, HCounter timing and pixel-clock behavior remain UNKNOWN.
- Collision/overflow are returned as line-local observations; the renderer does not mutate sticky VDP status. The caller must latch them at an explicitly chosen boundary.
- The lower status-register index field on overflow is not implemented or inferred.
- No frame scheduler, VDP clock ratio/phase, IRQ timing, RGB conversion, analog output or gameplay compatibility is claimed.

## Validation

Synthetic ROM-free tests cover:

- 8x8 and 8x16 sprite pattern decoding;
- sprite palette bank and color-0 transparency;
- earlier-SAT-entry priority and opaque-pixel collision;
- ninth-sprite overflow, including off-screen/transparent entries;
- `$D0` SAT terminator and wrapped Y coordinates;
- R0 X shift and left-column output mask;
- SMS1 R5 SAT-table mask and R6 pattern bank/address masks;
- SMS1 zoom rule for the first `N - 4` sprites;
- background priority versus nonzero tile pixels, color 0 and backdrop;
- composed-line output and VDP snapshot non-mutation.

## Gate impact

This extends the VDP-local pixel path. It does not enable VDP I/O, raster timing, frame publication or gameplay; it does not promote G1/G3 or any other gate. `BlockUnresolved` and UNKNOWNs remain intact.

# SMS1 Mode 4 background scanline renderer 001

**Status:** IMPLEMENTED ON PR BRANCH — pure background pixel calculation; not a complete VDP renderer or SMS runtime.

## Scope

Add a read-only, line-level renderer to the SMS1 VDP subsystem:

- Input: the current `SmsVdp` state, an explicit scanline index, an explicit `DisplayHeight`, and the vertical-scroll value already latched for the active display. The renderer does not infer when R9 becomes effective.
- Output: 256 CRAM palette indices, the per-pixel tile-priority bit and a backdrop mask.
- The output is palette indices, not RGB. CRAM conversion and WGPU/GUI presentation remain separate.
- The renderer does not mutate VDP registers, VRAM, CRAM, status flags, line counter or snapshot state.
- It does not advance CHRONOS, VDP clocks, H/V counters or interrupts.

The implementation is intentionally restricted to SMS1 Mode 4 at 192 visible lines. 224/240-line modes are blocked because they belong to later VDP variants and are not part of this SMS1 core contract.

## Implemented register/data behavior

**OBSERVATION — documented SMS1 Mode 4 behavior:**

- R0 enables Mode 4 and its required mode bit; R0 bits 7/6 inhibit vertical scroll in the rightmost eight columns and horizontal scroll in the top two rows; bit 5 blanks the leftmost eight pixels.
- R1 bit 6 controls display enable. A disabled display returns the R7 backdrop color from the sprite palette bank.
- R2 selects the name-table base. Its bit 0 masks the high bit of the row address on SMS1, reproducing the documented lower-row mirroring behavior.
- Name-table entries decode the 9-bit tile index, horizontal/vertical flips, palette select and priority bit.
- Pattern bytes are addressed as tile index, row and bitplane. SMS1 R3/R4 address-mask behavior is applied separately for planes 0/1 and 2/3.
- R8 supplies the per-line horizontal scroll; the source coordinate is `(x - R8) mod 256`. The leading fine-scroll pixels are backdrop when the R0 left-column mask is enabled. Without that mask, scrolling returns `BlockUnresolved` rather than inventing the invalid left-column fetch behavior. The caller supplies the vertical-scroll value latched for the active display; the renderer does not read live R9 as if it took effect immediately. The 192-line tilemap wraps vertically over 28 rows (224 pixels).

These are source-documented observations, not a claim of independent physical measurement. References: [SMS Power — VDP Registers](https://www.smspower.org/Development/VDPRegisters), [Tilemap](https://www.smspower.org/Development/Tilemap), [Modes](https://www.smspower.org/Development/Modes), [VRAM Memory Map](https://www.smspower.org/Development/VRAMMemoryMap), and [Sprites](https://www.smspower.org/Development/Sprites). The horizontal start-column/fine-scroll description and the active-display VScroll latch are cross-checked against the [EmulationResources SMS VDP technical note](https://github.com/franckverrot/EmulationResources/blob/master/consoles/sms-gg/Sega%20Master%20System%20VDP%20documentation.txt); its unresolved fine-scroll edge behavior is why the renderer blocks scroll when R0 left-column masking is disabled.

## Fail-closed behavior and UNKNOWNs

- Horizontal scrolling with the R0 left-column mask disabled returns `BlockUnresolved(HorizontalScrollArtifactUnresolved)`. The renderer does not invent the invalid left-column pixel/fetch behavior.
- 224/240-line display modes and non-Mode-4 register combinations return `BlockUnresolved`.
- The renderer samples one stable VDP state for the whole line. Mid-scanline register writes, CRAM writes, latches and pixel-fetch timing remain UNKNOWN.
- Sprite evaluation/composition, sprite limit, sprite collision/overflow, sprite zoom/shift and background/sprite arbitration are not implemented here.
- No HCounter/Vcounter timing, scanline scheduling, frame buffer publication, RGB conversion, analog output or gameplay compatibility is claimed.

## Validation

Synthetic ROM-free tests cover:

- planar bitplane decoding and palette-index output;
- palette and priority attributes;
- horizontal/vertical tile flips;
- backdrop and left-column blanking;
- horizontal scroll and top-row inhibit;
- vertical scroll and right-column inhibit;
- SMS1 R2 row masking;
- SMS1 R3/R4 pattern-address masks;
- unsupported modes/heights and invalid scanline rejection;
- non-mutation of the VDP snapshot during rendering.

## Gate impact

This is a VDP-local rendering increment. It does not close G3 or G1, does not enable production VDP I/O, and does not authorize VDP clock ratios, phase, epochs, physical edges or microtiming. `BlockUnresolved` and UNKNOWNs remain intact.

# sun-sms-machine

SMS composition root for SUN V2. The machine owns the Z80/CHRONOS bridge,
cartridge memory, VDP state and PSG state. CHRONOS is the only authority for
common virtual time; the host never advances device clocks.

## Serial execution

The supported CPU path advances one resumable Z80 T-state per CHRONOS grant.
The CPU exposes its next micro-operation, the machine prepares the corresponding
bus sample/effect, and the bridge grants or stops at the selected common-time
limit. WAIT observations are retained until the T-state that samples them is
actually granted. Memory effects commit at the existing transaction-completion
boundary.

run_sms_until is the current CPU/PSG serial path. PSG input-clock advancement
is coupled to elapsed Z80 clock cycles under the current documented 1:1
OBSERVATION. It is not an independent clock source.

## VDP line dispatch

run_until_vdp_line_boundary composes the CPU/PSG serial path with one
CHRONOS-owned VDP line boundary:

1. The caller supplies an SmsVdpLineBoundary with owner, identity, generation,
   common timestamp, frame index and scanline index.
2. The caller includes the same identity/timestamp as the external boundary in
   the CHRONOS advance constraints (the helper does this for the supplied
   boundary).
3. CPU/PSG execution advances only through CHRONOS grants and stops at the
   selected boundary.
4. The VDP line transition is applied only at the exact reached timestamp.
5. The raster cursor advances exactly once and rejects stale generations,
   duplicate/out-of-order lines and frame-index overflow.

The caller supplies the event stream. This code deliberately does not infer
VDP/Z80 phase, epoch, reset position, line period or HPos, and does not create a
VDP clock domain. A simultaneous autonomous deadline or causal limit blocks
dispatch until its relation to the VDP line event is resolved; insertion order
is never used as a tie-breaker.

## Current limitations

- Production SMS I/O remains BlockUnresolved unless an exact operation-local
  authorization exists.
- Mapper/cartridge writes remain BlockUnresolved in SmsMachine; SMS-MEM-002
  requires explicit mapper/profile evidence and an accepted effect/reversibility contract.
- VDP line events can update line/frame interrupt flags, but runtime CPU IRQ
  delivery is not implemented here.
- Raster timing generation, H/V counter live reads, mid-scanline writes,
  dot/fetch arbitration, frame publication and pixel output are not yet a
  complete runtime path.
- PSG Tone-2/noise policy remains fail-closed when the selected model is
  unresolved.
- No machine-wide snapshot/replay or commercial-ROM gameplay claim is made.

Tests use synthetic clocks, identities and device state. They validate serial
software contracts, not physical timing or game compatibility.

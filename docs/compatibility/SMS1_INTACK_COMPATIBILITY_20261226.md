# SMS1 INTACK software-compatibility disposition

**Profile:** `sms1-ntsc-japan` / `SMS1_NTSC_JAPAN`, revision 1, contract 1.
**Basis:** owner-authorized software-compatibility profile under ADR-0012; not physical hardware identity.
**Operation:** `sms1.vdp.interrupt-acknowledge`.
**Device:** SMS VDP in the admitted software model; physical family/revision remains unresolved.
**Effect disposition:** `NONE` — INTACK does not mutate VDP interrupt-pending state in this software model.
**Vector disposition:** `IGNORED_BY_IM1` — this profile's interrupt contract uses IM1; the Z80 ignores the external vector byte in IM1.
**Evidence class:** `OBSERVATION` / accepted software-compatibility contract, not silicon FACT.

## Basis

1. ADR-0012 explicitly authorizes SMS1 NTSC Japan software compatibility for IRQ, VDP, and I/O behavior, separate from physical identity.
2. ZiLOG UM008011-0816 describes M1+IORQ as the maskable interrupt acknowledge cycle and states that the device may place an 8-bit vector on the data bus. Its interrupt-mode description defines IM1 as a fixed restart response that does not consume the supplied vector.
3. SMS Official Docs identify IM1 as the supported SMS/Mk3 software mode and document VDP status-port read at `$BF` as the operation that clears the VDP interrupt request.
4. No source establishes that M1+IORQ alone performs the VDP status-read side effect. The software model therefore leaves the VDP pending state unchanged during INTACK; the external INT level remains owned by the VDP and is recalculated from VDP state/enable after the documented status read.

## Runtime authorization

The opaque authorization is scoped to this exact profile/model/device/operation and to the active Z80 owner + machine generation. It authorizes only:
- an INTACK bus cycle;
- vector disposition `IGNORED_BY_IM1`;
- device effect disposition `NONE`.

It does not authorize IM0/IM2 vector drive, daisy-chain in-service latches, any other peripheral, a physical board/ASIC identity, or a generic device-side COMMIT. Such cases remain `UNKNOWN/BLOCKED` until separately evidenced and registered.

The two automatic INTACK TW states are CPU timing, not a VDP commit or VDP WAIT claim. Physical WAIT and sub-T-state electrical edges remain `UNKNOWN`.

> **Atualização de pré-condição — 30/12/2026:** a máquina SMS executável e os caminhos de boot por perfil/BIOS existem na main; portanto, a ausência de runtime não é mais bloqueio. Este protocolo/diagnóstico específico permanece NOT RUN como evidência de ROM, salvo resultados explícitos no corpo. A existência de geradores de ROM sintética e probes aceitos em CI não equivale a gameplay de ROM comercial. Registrar ROM local autorizada, SHA, perfil, mapper, runtime SHA e artefatos antes de declarar PASS.

---

# First SMS ROM execution fixture

**Status:** executable diagnostic fixture through the composed SMS runtime; not a commercial-game boot or hardware-reset claim.

## Purpose

Prove that immutable ROM media can be composed into the existing SMS runtime and that real Z80 instructions are fetched from the cartridge image, executed serially through CHRONOS, and can commit a supported system-RAM write.

## Fixture

The test builds an 8 KiB source-authored ROM image in memory. Its program is:

| Address | Bytes | Z80 instruction |
|---|---|---|
| 0000 | `3E A5` | `LD A,$A5` |
| 0002 | `21 00 C0` | `LD HL,$C000` |
| 0005 | `77` | `LD (HL),A` |
| 0006 | `18 FE` | `JR -2` (loop, not reached by the 24-T-state assertion) |

The test executes the first three instructions, bounded at 24 synthetic machine-time ticks. It uses explicit test-only session state and a 1:1 synthetic clock. The fixture does not represent SMS power-on state, a physical clock ratio, or a hardware profile.

## Assertions

- The 8 KiB image is accepted without a TMR SEGA header; its SHA-256 identity is stable across independent loads.
- ROM bytes are fetched through the linear cartridge mapping.
- Z80 executes `LD A,n`, `LD HL,nn` and `LD (HL),A`.
- The write commits to enabled system RAM at `$C000`.
- CPU and CHRONOS stop at the explicit 24-tick horizon.
- One-shot execution and two 12-tick partitions produce identical CPU, bus-adapter and PSG snapshots.
- The fixture does not require production I/O, mapper-register writes, IRQ delivery, autonomous VDP raster timing or FM.

## Evidence classification

- **FACT:** the test exercises the actual `SmsRuntime`, `SmsMachine`, Z80/CHRONOS bridge and SMS memory implementation.
- **OBSERVATION:** the test's 1:1 clock and initial CPU/device state are explicit synthetic software inputs.
- **UNKNOWN:** physical SMS reset values, hardware clock phase, production I/O, mapper writes, IRQ and autonomous raster timing remain outside this fixture.
- **HYPOTHESIS:** none promoted.

## Boundary

Passing this fixture means the first source-authored ROM execution path is testable. It does not mean a commercial ROM boots or that gameplay compatibility is established. The next ROM tier requires an evidence-backed initial profile and the additional memory/I/O/interrupt/video contracts exercised by that ROM.

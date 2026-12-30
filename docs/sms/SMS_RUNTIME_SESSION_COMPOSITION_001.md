> **Risco de isolamento de perfil — 30/12/2026:** esta API recebe SmsSoftwareProfile e usa seus campos de VDP/region, mas o contexto ProfileIdentity/DeviceModelIdentity é hardcoded para SMS1_NTSC_JAPAN na construção de sessão. A clock ratio também usa SMS1_NTSC_TICKS_PER_TSTATE para todos os perfis. Não declarar isolamento de I/O por SMS2/região nem clock regional validado até a auditoria [SMS_SOFTWARE_PROFILE_CONTEXT_AND_CLOCK_AUDIT_20261230.md](../architecture/SMS_SOFTWARE_PROFILE_CONTEXT_AND_CLOCK_AUDIT_20261230.md) ser resolvida.

---

# SMS Runtime Session Composition 001

Status: implemented API; not a BIOS boot path or gameplay admission.

Date: 2026-12-24

## Purpose

Provide one explicit composition entry point from already-loaded SmsRuntimeMedia
to the existing SMS memory, machine and runtime components. This closes the
media-to-runtime construction seam without selecting hardware behavior from a
ROM header, filename, host locale, or guessed reset profile.

Entry point:

- SmsRuntime::from_media_with_explicit_state(media, config)

The call consumes the loaded media and a complete SmsRuntimeSessionConfig.
There is deliberately no Default implementation and no automatic mapper
selection.

## Required caller inputs

The configuration requires all of the following:

- Immutable SmsMachineContext, including the caller's profile, software model,
  hardware identity, owner and generation.
- Explicit ClockDomain.
- Z80Registers and the complete Z80ArchitecturalState.
- Explicit SmsCartridgeMapping:
  - Linear, or
  - SegaMapper with initial bank registers, control byte and mapper revision.
- Explicit initial memory-control port value and all system-RAM bytes.
- Complete SmsVdpInitialState.
- Complete SmsPsgSnapshotV1, including divider/counter phases and the explicit
  Tone2NoiseClockPolicy.
- Explicit SmsVdpRasterCursor.
- Explicit sprite-line policy.

No clock ratio, initial CPU state, RAM fill, VDP state, PSG phase, mapper,
mapper revision, memory-control value, region, display height, raster position,
BIOS, reset profile or physical hardware profile is inferred.

## Composition order

The builder:

1. Validates the caller-supplied VDP state with SmsVdp::new.
2. Validates the caller-supplied PSG state with SmsPsg::new.
3. Transfers the immutable image from SmsRuntimeMedia.
4. Creates the cartridge only through the explicitly selected linear or Sega
   mapper constructor.
5. Creates SmsMemory from the explicit cartridge, memory-control value and
   initial RAM.
6. Creates SmsMachine through new_with_architectural_state; it does not use
   the compatibility constructor that supplies synthetic extension state.
7. Creates SmsRuntime with the caller-supplied raster cursor and sprite policy.

A validation error returns no runtime. The builder does not execute CPU T-states,
advance CHRONOS, dispatch VDP lines, write device registers, or call the host
presenter/audio output.

## Preserved boundaries

- This is not BIOS execution, power-on, reset, or a claim that the ROM boots.
  The CPU and all device states are exactly those supplied by the caller.
- No mapper is selected from media metadata. The caller must choose the mapping
  explicitly. Sega mapper initial banks/control/revision are explicit inputs.
- The existing machine-level mapper-register write path remains fail-closed.
  Selecting an initial Sega mapper mapping does not admit CPU mapper writes.
- Production I/O reads/writes, memory-control I/O writes, controller reads and
  PSG writes through CPU I/O retain their current authorization gates.
- A context without an admitted structured SMS hardware profile remains
  fail-closed for production I/O. The builder does not create that profile.
- BlockUnresolved, UNKNOWNs, WAIT behavior and CHRONOS serial ownership are
  unchanged.
- Raster cursor identity remains a separate VDP temporal-owner identity; it is
  not inferred from or equated to the Z80 owner.

## Evidence classification

- FACT: the builder uses the existing linear or Sega mapper constructor selected
  by the caller and propagates its validation errors.
- FACT: VDP and PSG constructors validate the complete supplied device states.
- FACT: machine construction uses SmsMachine::new_with_architectural_state.
- FACT: runtime construction receives an explicit raster cursor and sprite-line
  policy.
- OBSERVATION: the existing machine still blocks production I/O and mapper
  register writes when their admission records are absent.
- UNKNOWN: physical power-on/reset contents, BIOS boot sequence, exact SMS
  hardware profile, autonomous raster timing and production I/O authorization.
- HYPOTHESIS: none promoted by this composition API.

## Validation boundary

Unit tests exercise explicit linear composition, explicit Sega mapper
composition, oversized linear-image rejection and the runtime's initial
caller-supplied time/raster position. These fixtures are synthetic test inputs;
they do not establish physical clock, reset, region or boot behavior.

This API is a reusable composition boundary. Gameplay remains unavailable until
the independent boot/reset, mapper-write, I/O, interrupt and autonomous timing
contracts are admitted and connected by subsequent production work.

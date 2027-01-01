# SMS YM2413 Cross-Region Software Compatibility Contract — 2027-01-01

## Status

Accepted software-compatibility contract for SUN V2. This document records the project owner's explicit compatibility decision. It is not physical-hardware evidence and does not identify or assert the presence of a YM2413 chip on any particular console board.

## Scope

The virtual YM2413/FM software interface is available for all seven declared SMS software profiles:

- SMS1 NTSC Japan
- SMS1 NTSC Export
- SMS1 PAL Europe
- SMS1 PAL-M Brazil
- SMS2 NTSC Export
- SMS2 PAL Europe
- SMS2 PAL-M Brazil

The console region and console generation do not gate software access to the virtual FM interface. The profile and software-model identities remain exact and distinct; no profile is canonicalized to SMS1 NTSC Japan.

## Runtime policy

- **Off:** FM is disabled by the explicit user setting.
- **Auto:** the virtual YM2413 interface is available regardless of region. FM use is confirmed only from the ROM's FM protocol behavior; a PSG-only ROM or an isolated incidental write must not be classified as using FM.
- **On:** the explicit user setting enables FM for compatible hacks and homebrew, independent of region.

The YM2413 address/data/control write operations use ports $F0/$F1/$F2, and the audio-control read uses $F2. Authorization is limited to these exact operations and the seven enumerated software profile/model identities.

## Identity and evidence boundary

The physical SMS identity remains unresolved (UNKNOWN). These records authorize a software-compatibility interface only. They do not populate the physical nine-field identity registry, establish a physical chip revision, or assert that every regional console contains the same FM silicon.

Unknown software profiles, mismatched profile/model identities, other ports, other operations, and unsupported physical identities remain blocked.

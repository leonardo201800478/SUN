# SMS1 PSG — pinned source audit of I/O dispatch and compatibility commit

**Date:** 2026-12-16
**Scope:** source-level reconciliation for the already accepted R4/N02 PSG volume-latch/DATA continuation fixture.
**Status:** source audit complete for the named files and pinned revisions; no new operation authorized; production registry remains empty.
**Classification:** source behavior is OBSERVATION about emulator implementations, not silicon FACT.

## 1. Decision summary

The three pinned implementations route SMS PSG writes through their CPU I/O-write dispatch paths. They do **not** expose a common physical 315-5124 latch edge.

- Gearsystem and Mesen2 advance/synchronize their PSG state to the current emulation time before applying the byte.
- ares dispatches the byte synchronously to the generic SN76489 register writer; its PSG audio generation runs on a separate thread synchronized with the CPU.
- The already accepted R4/N02 compatibility event remains the **completed I/O write operation**. The Z80 T3 grant is only the internal CPU/bridge rendezvous that delivers the operation receipt. It is not renamed to a PSG T3, WR deassertion, physical latch edge, or sub-T-state.
- The ares volume-DATA discrepancy is a register-protocol implementation difference, not evidence of a different physical write edge.

This closes the pinned source-dispatch question for the N02 scenario. It does not authorize general PSG writes, other PSG registers, untested aliases, Tone-2 noise behavior, audio clock mapping, or production registry entries.

## 2. Pinned source identities

| Reference | Revision | Source file | Blob |
|---|---|---|---|
| Gearsystem 3.9.27 | `7babc530c30b5bfd06f300a899e44074f8cadcbc` | `src/SmsIOPorts.h` | `89b4578642808afa330b9bbaaf440358c9b2021b` |
| Gearsystem 3.9.27 | same | `src/Audio.h` | `251808bb108def40da92aa36e01eca06077d52d9` |
| Gearsystem 3.9.27 | same | `src/audio/Sms_Apu.cpp` | `72f0ead3b40b3b1a6905127dc7ea132837bad811` |
| Mesen2 2.1.1 | `137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1` | `Core/SMS/SmsMemoryManager.cpp` | `e247da66ed9a0f4f0fc4c5267563a887b9b71e2c` |
| Mesen2 2.1.1 | same | `Core/SMS/SmsPsg.cpp` | `54014d9f9ee85ced57e25f9e7c141042de43af63` |
| ares v148 | `0aafd85789215e84e1e43415c07d4c88461b7899` | `ares/ms/cpu/memory.cpp` | `4175770a67d656af14843a736ac45e7245d799ea` |
| ares v148 | same | `ares/component/audio/sn76489/sn76489.cpp` | `f023c0979d4932ab77b3a4518207cb9cde98e153` |
| ares v148 | same | `ares/ms/psg/psg.cpp` | `2557b94164cf835f30333e34e6bcd79764c67466` |

The runtime observations and executable identities remain those recorded in `R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md`; this source audit does not replace or re-hash those artifacts.

## 3. Dispatch and state-update path

### 3.1 Gearsystem 3.9.27

1. `SmsIOPorts::DoOutput` routes writes in the `0x40 <= port < 0x80` region to `Audio::WriteAudioRegister(value)`.
2. `Audio::WriteAudioRegister` calls `m_pApu->write_data(m_ElapsedCycles, value)`.
3. `Sms_Apu::write_data(time, data)` first calls `run_until(time)`, then updates the selected latch/register state.
4. For a volume-selected register, the implementation updates volume from the low nibble on every byte, including DATA continuation bytes.

**Observation:** the audio core receives the current elapsed-cycle coordinate and catches up before applying the write. The call is made synchronously from the CPU I/O dispatch. This is not evidence that the physical integrated PSG accepts data on any particular Z80 edge.

### 3.2 Mesen2 2.1.1

1. `SmsMemoryManager::WritePort` records the port write through the emulator's memory-access hook, then dispatches to `WriteSmsPort`.
2. `WriteSmsPort` decodes `port & 0xC1`; cases `0x40` and `0x41` route to `_psg->Write(value)`.
3. `SmsPsg::Write` first calls `Run()`. `Run()` advances the PSG to the console's current master-clock coordinate in its internal 16-clock stepping loop.
4. After catch-up, `Write` updates the selected register. If the selected register is volume, the low nibble is applied for both latch and subsequent DATA bytes.

**Observation:** state catch-up precedes register mutation. The source does not label this as a physical latch edge or expose a sub-T-state timestamp for it.

### 3.3 ares v148

1. `CPU::out(address, data)` routes SMS writes for which `(address & 0xC0) == 0x40` to `psg.write(data)`.
2. `SN76489::write` updates latch/register state synchronously. Its generic implementation applies a DATA byte only when `!latch.type`; after a volume latch (`latch.type == 1`), the following DATA byte is ignored.
3. The Master System `PSG::main` advances the SN76489 on its own thread; `PSG::step` calls `Thread::synchronize(cpu)`. The CPU OUT dispatch itself contains no explicit `PSG::step` or timestamped PSG write call.

**Observation:** this is a different software scheduling arrangement from Gearsystem/Mesen2. It does not establish a different silicon edge. The generic register writer's volume-DATA behavior explains the already observed six DATA-byte mismatches in the N02 fixture.

## 4. Decode cross-check — only within the tested low-byte scope

The pinned source paths implement compatible PSG write selection over the low-byte class `0x40–0x7F`:
- Gearsystem uses the explicit range branch.
- Mesen2 uses `port & 0xC1` with cases `0x40/0x41`.
- ares uses `address & 0xC0 == 0x40`.

The R4/N02 diagnostic specifically exercised low-byte variants `0x7E` and `0x7F`. This audit does not extend the accepted runtime claim to every possible high-byte combination or every board/profile merely because source decoders mask additional address bits. The wider mirror model remains classified in `SMS_IO_DECODE_EVIDENCE.md`.

## 5. Reconciliation with R4/N02

The diagnostic ROM SHA-256 is `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`. It performs six consecutive `OUT (C),r` operations per low-byte port variant (`0x7E`, `0x7F`), with 12 Z80 T-states between OUT starts. The tested byte sequence is `9F,00,9F,05,9F,0A`; expected Tone-0 volume states are `15,0,15,5,15,10`.

The exact pinned runtime outcomes remain:
- Gearsystem 3.9.27: 12/12 expected states.
- Mesen2 2.1.1: 12/12 expected states.
- ares v148: 6/12; all latch bytes pass, all DATA continuations after a volume latch leave volume at 15.

The source explains the ares result: the generic SN76489 writer's DATA branch is conditional on a tone/noise latch, while Gearsystem and Mesen2 retain volume selection and apply the DATA low nibble. This is an implementation divergence against the documented SMS software protocol for the tested case, not a timing-edge vote.

The project owner's R4/N02 decision accepted the bounded software-visible behavior with explicit limitations. This document records the code path behind that decision; it does not broaden the accepted scope.

## 6. Compatibility event and temporal boundary

The implementation contract for the tested operation is:

- **Operation:** the N02-bounded SMS1 PSG Tone-0 volume latch/DATA behavior.
- **Compatibility event:** completion of the individual software-visible I/O write operation, under the accepted sequence/scenario.
- **CPU/bridge rendezvous:** `CpuBridgeCompletion`, used only to hand the COMMIT receipt to the Z80 continuation.
- **Physical PSG latch edge:** **UNKNOWN**.
- **Physical `/WR` edge, setup/hold, pulse width, sub-T-state phase:** **UNKNOWN**.
- **No imported timing:** no TI discrete SN76489AN 32-clock READY/WE interval; no Game Gear immediate-latch assumption; no T3/WR-deassertion claim.

Gearsystem and Mesen2 both perform audio catch-up before applying register state. ares uses a separate audio thread and synchronous register mutation. The source does not provide enough common detail to equate their internal scheduler timestamps. The accepted operation-level abstraction is therefore the narrowest defensible common contract.

## 7. Implementation constraints

1. Keep the production `IoCommitAuthorization` registry empty until an exact profile/device/operation/evidence/owner resolver is available and reviewed.
2. Do not authorize every PSG write or every alias based on this one fixture.
3. Do not infer the N02 12T cadence as a universal minimum interval or as a device clock ratio.
4. Preserve the exact accepted volume-latch/DATA scenario; all other PSG register classes and sequences remain `BlockUnresolved` unless separately evidenced.
5. Keep `SmsPsg::write_data` as a device-state operation invoked only by the machine owner after the authorized operation commit. The PSG must not create a clock or call back into the CPU.
6. Preserve exactly-once ledger/receipt semantics. Any post-COMMIT CPU/bridge failure is terminal; do not automatically replay a device effect.
7. Keep reversibility, pending-device snapshot/restore, and real cancellation guarantees UNKNOWN unless separately established.
8. No VDP write, PSG clock mapping, PCM/audio output, FM, controller, or gameplay claim is added by this audit.

## 8. Current machine integration gate — 2026-12-16

The former test-harness limitation below is superseded by PRs #1788 and #1789:

- PR #1788 implements the seven documented Z80 encodings `ED 41/49/51/59/61/69/79` (`OUT (C),B/C/D/E/H/L/A`) with two M1 fetches, R increment per fetch, full BC port address, captured source byte, resumable I/O cycle, WAIT extension and snapshot/restore.
- PR #1789 replaces the synthetic `OUT (n),A` test with the exact N02 fast-burst instruction sequence: `LD BC,$9F7E/$9F7F`, `LD DE,$009F`, `LD HL,$059F`, `LD A,$0A`, followed by `OUT (C),B/D/E/H/L/A`.
- Both selected low-byte aliases are exercised with high byte `$9F`; the six bytes are `9F,00,9F,05,9F,0A`, producing Tone-0 attenuation `15,0,15,5,15,10`. The synthetic 1:1 test clock confirms 12 CPU T-states between OUT starts; this is not a physical clock-ratio or latch-edge claim.
- Each write requires a one-use test fixture token bound to active profile/device/owner/operation/exact port. Missing/mismatched token, data without a volume latch and read-only stepping block before grant. PSG state changes only at the accepted completed-I/O-write operation; the receipt is handed to Z80 through `CpuBridgeCompletion`. Effect reversibility remains UNKNOWN.
- The test reproduces the instruction subsequence, not the diagnostic ROM binary, complete machine boot, gameplay or hardware timing. ROM/BIOS remains unversioned.

**Production gate remains closed.** The path is under `cfg(test)`; BUS-A07 production registry remains empty; production `IoRead`/`IoWrite` remain `BlockUnresolved`. No general PSG write, other register class, mirror/high-byte expansion, PSG clock mapping, PCM/audio output, FM, physical latch edge, `/WR` edge, setup/hold or phase is authorized.

The next gate is a separately reviewed production-context resolver and device-specific temporal contract. It must bind profile/device/operation/port/evidence/owner in the active machine context without forgeable tokens or broadening this N02 scenario. Do not advance PSG clocks or infer a ratio/phase/edge from the 12T software sequence.
## 9. References

- [R4/N02 software compatibility disposition](../temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md)
- [PSG SMS1 write acceptance evidence](PSG_SMS1_WRITE_ACCEPTANCE_001.md)
- [SMS I/O decode evidence](SMS_IO_DECODE_EVIDENCE.md)
- Gearsystem: `src/SmsIOPorts.h`, `src/Audio.h`, `src/audio/Sms_Apu.cpp` at the pinned revision above.
- Mesen2: `Core/SMS/SmsMemoryManager.cpp`, `Core/SMS/SmsPsg.cpp` at the pinned revision above.
- ares: `ares/ms/cpu/memory.cpp`, `ares/component/audio/sn76489/sn76489.cpp`, `ares/ms/psg/psg.cpp` at the pinned revision above.

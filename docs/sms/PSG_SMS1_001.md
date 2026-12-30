> **Atualização de estado — 30/12/2026:** a sessão de áudio PSG, DSP/resampling e saída WASAPI foram integradas no desktop pela PR #2244. O limite de escrita PSG em produção `$7F` permanece bloqueado por `PsgWriteOrderingUnresolved`; portanto, a integração host não prova que software de jogo possa programar o PSG no runtime. O caminho N02 e a fase de write continuam sob seus contratos específicos. O estado operacional geral está em [OPERATIONAL_STATE_20261230.md](../../OPERATIONAL_STATE_20261230.md).

---

# SMS1 PSG — digital-core contract and evidence ledger

**Date:** 2026-12-03
**Status:** EVIDENCE LEDGER — digital PSG core, CHRONOS T-state advancement/capture and SMS1 software-compatibility PSG write path integrated; physical I/O admission and hardware timing remain UNKNOWN.
**Related issue:** [#1509](https://github.com/leonardo201800478/SUN/issues/1509)
**Capture protocols:** [write acceptance](PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md), [Tone-2 noise phase](PSG_SMS1_NOISE_PHASE_PROTOCOL_001.md)

> **Atualização vigente — 16/12/2026:** R5 foi aprovado/publicado pela PR #1711. R4/N02 concluiu a differential do volume-latch/DATA 12T (Gearsystem 12/12, Mesen2 12/12, ares 6/12). PR #1788 implementou `ED OUT (C),r`; PR #1789 integrou em `cfg(test)` a sequência N02 de seis writes, ambos os aliases e tokens fixture de uso único. `CpuBridgeCompletion` é apenas rendezvous interno. Edge física, clock ratio e fase continuam UNKNOWN. O registry de hardware físico BUS-A07 permanece vazio; há um registry separado de software-compatibility que admite writes PSG `$40-$7F` somente no perfil `SMS1_NTSC_JAPAN`. Isso não preenche identidade física nem libera outros perfis.
**Scope:** SMS1 integrated PSG in the Sega 315-5124 VDP. SMS2/315-5246, SG-1000 discrete PSG and PAL-M board clocks are not implicitly covered.

## 1. Purpose and evidence policy

Maintain the evidence boundary and compatibility contract for the V2 digital PSG core without importing the V1 implementation or treating a proposed analog model as measured hardware.

Classifications:

- **FACT:** directly documented software-visible behavior or a clock value in an identified primary service manual.
- **OBSERVATION:** reverse-engineering documentation, community hardware reports, or behavior implemented by V1. Useful for test design, not standalone proof of silicon behavior.
- **HYPOTHESIS:** a plausible model that has not been independently established.
- **UNKNOWN:** insufficient evidence. Production code must not silently choose a value or phase.

The user-supplied document *Especificação Técnica de Áudio do Master System (PSG e DSP em Rust)* is treated as a design proposal. It is not a primary hardware source. Its proposed DSP constants and some signal-level claims are not promoted to FACT.

## 2. FACT — software-visible PSG interface

Sega's SMS official software documentation describes four PSG channels: three tone generators and one noise generator. Software writes PSG data through I/O port `$7F`.

The documented register protocol is an eight-register interface:

- Three 10-bit tone-period registers.
- Four 4-bit attenuation registers.
- One 3-bit noise-control register.

The write stream uses latch/data bytes:

| Byte | Meaning |
|---|---|
| `1 CC T DDDD` | Select register using `CC:T`, write the low four data bits, and retain the selected register |
| `0 X DDDDDD` | Write the high six bits when the selected register is a tone period; otherwise update the selected 4-bit attenuation or 3-bit noise register |

The register selection is equivalent to register index `(channel << 1) | type`, where the low register bit selects attenuation versus tone/noise. The selected register remains latched across subsequent data bytes.

**Direction boundary:** the software manual identifies writes to `$7F`. The wider SMS I/O mirror model is recorded separately in [SMS_IO_DECODE_EVIDENCE.md](SMS_IO_DECODE_EVIDENCE.md) as OBSERVATION. This document does not authorize a production decoder or a PSG bus connection.

Sources: Sega SMS official documentation, PSG section; [SMS Power — SMS Official Docs](https://www.smspower.org/Development/SMSOfficialDocs).

## 3. OBSERVATION — digital generator behavior

The following behavior is reported by SMS Power's SN76489 reverse-engineering documentation and is consistent with portions of the V1 reference implementation. It is not a Sega chip-level specification.

### 3.1 Input divider and tone channels

- The integrated SMS PSG input is described as divided by 16 before the internal tone/noise counter domain.
- Each tone channel has a 10-bit period and a countdown state. For ordinary periods greater than one, the output toggles when the counter expires and the counter reloads from the programmed period.
- SMS Power describes periods 0 and 1 as producing a constant logic-high output rather than the normal square-wave toggle.

**Period 0/1 conflict in the supplied proposal:** the proposal describes period 0 as either an approximately 111.86 kHz carrier or an effectively stuck-high output, and later sample code reloads the counter with 1 and toggles it. The ultrasonic-toggle interpretation conflicts with the current SMS Power description and with V1's `period <= 1` constant-high behavior. The current evidence ledger therefore retains constant-high as the working OBSERVATION; no ultrasonic carrier is implemented. Period 0 and period 1 still require separate discriminating vectors.

The formula for ordinary tone periods is commonly expressed as:

`f_tone = f_input / (32 × N)`

It does not apply to the special period-0/1 behavior.

### 3.2 Noise generator

SMS Power describes the Sega-integrated noise generator as using a 16-bit LFSR, unlike several discrete SN76489-family variants. The reverse-engineering notes describe:

- Periodic noise using feedback from bit 0.
- White noise using Sega-specific taps at bits 0 and 3 (equivalent to a feedback expression based on mask `0x0009`, subject to shift/output convention).
- A noise-control write reinitializing the LFSR.
- Three fixed noise-rate selections and a fourth selection driven by Tone channel 2.

V1's SMS profile uses seed `0x8000`, a 16-bit state, and taps 0/3 for white noise. These are useful comparison observations, not independent hardware proof.

**OBSERVATION — candidate Tone 2 noise model:** SMS Power's SN76489 reverse-engineering page describes a dedicated noise counter whose reload is selected as `0x10`, `0x20`, `0x40`, or the Tone 2 period. That counter output toggles at expiry; the LFSR shifts on its rising transition. This supports an independent noise-counter model whose *period* is sourced from Tone 2, rather than proving that the Tone 2 output pin directly clocks the LFSR. The Sega SMS Official Docs separately describes Tone Generator #3 as the selectable noise-clock source. Sources: [SMS Power — SN76489, Noise channel](https://www.smspower.org/Development/SN76489), [SMS Power — SMS Official Docs, Noise Generator Control](https://www.smspower.org/Development/SMSOfficialDocs).

**BLOCKED detail — Tone 2 phase:** neither source defines whether a Tone 2 period write changes an already-running noise countdown, whether the noise divider synchronizes to Tone 2 output phase, or how the divider behaves when the noise-control register is rewritten. The V1 A1 audit likewise identifies phase behavior across writes and divider boundaries as unproven. V2 therefore retains `IndependentCounterObservation` as an explicit non-default comparison model and `BlockUnresolved` as the default policy. Do not promote the candidate model to the SMS1 profile without a discriminating sequence run against pinned independent emulator references; an existing real-hardware recording is optional corroboration, not a prerequisite.

**UNKNOWN:** whether a noise-control write resets only the LFSR or also changes/reset the divider phase on every supported SMS1 board revision. Preserve these as separate state questions.

### 3.3 Register write visibility and noise clock discrepancy

SMS Power states that tone registers update immediately on each byte write: a latch byte changes the low four period bits while retaining the old high six bits; the following data byte changes the high six bits. The intermediate mixed 10-bit value is therefore part of the documented software model. The source history records that clarification on 6 June 2002. Data bytes also update the currently latched attenuation/noise register using the low relevant bits, and the latch remains selected.

This is software-visible behavior in the reverse-engineering documentation. It does not establish the physical acceptance edge inside the integrated VDP PSG or a Z80 T-state/M-cycle phase.

**Clock-source discrepancy:** the Sega Mark III Software Reference Manual describes noise sources as Clock/2, Clock/4, Clock/8, or Tone Generator #3, and calls Clock a crystal-controlled oscillator connected to the PSG. SMS Power's counter model instead describes reloads 0x10/0x20/0x40 in a /16 internal domain and an LFSR shift on each rising transition of the noise-counter output. Those counter assumptions derive input-clock/512, /1024 and /2048 shift rates. The manual's Clock/2,/4,/8 labels do not map directly to those derived rates if Clock means the external PSG input. The manual does not define the named node/divider in enough detail to reconcile them.

Classification: the manual wording is FACT about the document; the SMS Power counter model is OBSERVATION; equivalence of the rate labels and physical clock nodes is UNKNOWN. Do not hard-code a V2 noise-rate table until the node convention is established.

A reproducible, algorithm-derived LFSR state/output fixture is recorded in [PSG_SMS1_REFERENCE_VECTORS.md](PSG_SMS1_REFERENCE_VECTORS.md). It uses the published SMS Power transition convention and seed 0x8000; it is not a raw physical capture or independent hardware golden vector.

### 3.4 Attenuation and digital output

The software interface exposes four 4-bit attenuation controls. SMS Power describes nominal 2 dB steps and level 15 as silence.

**UNKNOWN:** the exact voltage transfer function, absolute gain, output polarity, and whether the integrated Sega PSG should be represented as a unipolar or bipolar digital mix at the V2 chip boundary. The supplied proposal specifies unipolar positive-only channel contributions; V1's mixer is bipolar. Neither is treated as a primary electrical measurement.

V2 must initially expose channel logic/attenuation state without committing to an unsupported voltage model.

## 4. FACT / OBSERVATION — clocks and regional profiles

The Sega service manual documents the NTSC VDP reference clock and Z80 clock. The PSG input clock is described by SMS Power as nominally matching the Z80 clock, with an internal divider of 16.

| Profile | PSG input clock | Classification | Boundary |
|---|---:|---|---|
| SMS1 NTSC | 3.579545 MHz | FACT for Z80 clock from service manual; PSG equality and /16 are OBSERVATION | Absolute reset phase remains UNKNOWN |
| European PAL | 3.546893 / 3.546895 MHz candidates | OBSERVATION / source discrepancy | Do not collapse the two values |
| Brazilian PAL-M / TecToy | 3.575611 MHz candidate (MAME: 10.726833 MHz / 3); V1 uses 3.579545 MHz | OBSERVATION candidate / UNKNOWN for target board | Separate regional profile question; compare pinned emulator clock models and any pre-existing trustworthy recordings. No new physical measurement is required. PAL-M does not block the initial SMS1 NTSC profile |

The exact source distinctions and derivations are maintained in [AUDIO_CLOCK_RESEARCH.md](../temporal-core/AUDIO_CLOCK_RESEARCH.md) and [CLOCK_DOMAIN_RESEARCH.md](../temporal-core/CLOCK_DOMAIN_RESEARCH.md). The 2016 TecToy PAL-M thread reports one XTAL marking of 10.746168 MHz and a community-suggested nominal 10.726834 MHz; neither post supplies a calibrated clock measurement. Do not select the PSG input from the color-burst frequency alone. A V2 profile must select an explicitly evidenced input clock and preserve integer divider remainder/phase. It must not derive PSG time from host sample rate.

## 5. UNKNOWN — reset, phase and write acceptance

The following are not closed by the available evidence:

1. Power-on state versus software reset state for every integrated VDP revision.
2. Initial phase of the /16 divider, tone counters, tone outputs and noise divider.
3. Whether writing a tone period reloads or preserves the active countdown in every relevant case.
4. Exact ordering when a Tone 2 or noise register write coincides with a divider expiry.
5. Tone 2-derived noise phase and LFSR shift edge.
6. Exact PSG register-latch acceptance edge within the Z80 I/O write cycle.
7. Whether SMS1 and SMS2 integrated PSG behavior is identical for every item above.

The Z80-IO-001 adapter requires a peripheral-owned `DeviceSpecific` compatibility commit plan. R4/N02 accepts the completed I/O write operation as the bounded software-visible event for the volume-latch/DATA 12T sequence; `CpuBridgeCompletion` is only the internal receipt rendezvous, not T3 or a physical latch edge. Do not generalize this acceptance to other registers or profiles. The physical edge, clock ratio and divider phase remain UNKNOWN.

## 6. Analog output and DSP are separate, deferred work

The service manual's audio troubleshooting/test information and board schematics establish that there is an external audio path and list service-level bandwidth/level checks. They do not, by themselves, establish a universal transfer function for every SMS board revision, cable and display input.

The supplied proposal suggests:

- a 35 Hz DC-block/high-pass corner;
- 12 kHz or 7.5 kHz low-pass profiles;
- a unipolar DAC amplitude table and fixed headroom;
- oversampling/decimation and `tanh` soft clipping.

These are **HYPOTHESES / implementation choices**, not measured SMS1 analog response. Component values, board revision, load impedance, cable and TV input must be identified before deriving filter coefficients. A service bandwidth test range is not a measured -3 dB corner or a transfer function.

V2 separation:

1. **Digital PSG core:** registers, counters, LFSR, divider phase and digital channel states.
2. **Electrical VDP output:** only after supported signal polarity/drive behavior is known.
3. **Board analog stage:** profile-specific circuit model, deferred until schematic/component evidence supports it.
4. **Reconstruction DSP:** host-rate conversion and anti-alias filtering; must not advance virtual chip time.
5. **Host sink:** CPAL and OS audio remain outside the emulated-time authority.

No FIR/IIR, PCM queue, sample rate, `f32`/ `f64` math, CPAL or analog filter belongs in the initial digital PSG device-state core.

## 7. V2 implementation contract — current baseline and remaining requirements

The initial device-local `sun-sms-psg` digital core is already integrated. Its implemented subset and limits are recorded in `WORK_STATE.md` (SMS-PSG-003) and `PSG_SMS1_CORE_001.md`. The following constraints continue to govern future core increments and machine integration; they do not authorize an I/O commit boundary or imply that unresolved behavior is implemented.

- Pure Rust and `#![forbid(unsafe_code)]`.
- Fixed-size state for all registers, counters, divider phase, LFSR, output bits and latch state.
- No heap allocation, locks, floating point, host clock or audio callback in the tick hot path.
- Explicit advancement in input-clock ticks or internal PSG ticks, with exact remainder/phase preservation.
- Deterministic chunk invariance: advancing `A+B` clocks in one call must equal advancing `A` then `B`.
- State export/restore must preserve every implemented phase and pending latch state; do not claim a machine snapshot until CPU, bus adapter and CHRONOS are composed.
- Digital output should initially expose four channel logic levels and attenuation values. Do not bake in unverified polarity, analog gain or board response.
- The machine/CHRONOS owner supplies elapsed time. The PSG must not create a second clock or schedule host-time callbacks.
- The I/O owner supplies an evidenced write-acceptance boundary; the PSG core itself does not choose T-state/M-cycle timing.

This proposed contract does not authorize production implementation until the issue's evidence questions and adversarial review are addressed.

## 8. Discriminating validation plan

1. Latch each of the eight registers, then send multiple data bytes to verify latch persistence.
2. Verify low/high tone-period writes and preservation of untouched bits.
3. Test period 0 and period 1 independently; assert the selected constant-high observation without claiming physical proof.
4. Test periods 2, 3 and 0x3FF for counter reload/toggle sequence.
5. Capture a full SMS LFSR sequence for periodic and white-noise modes; compare against an independently derived golden vector, not only V1.
6. Write noise control at multiple divider phases and verify exactly which phase components reset.
7. Sweep Tone 2 writes while noise rate 3 is active; record counter and LFSR edge traces to expose phase differences.
8. Advance the same input-clock total using varied chunk sizes, including boundaries around /16; compare the complete state byte-for-byte.
9. Snapshot/restore at every implemented phase and verify identical future traces.
10. Keep PCM/analog tests separate and deferred until a board-specific transfer model is evidenced.

## 9. References

### Software-visible and reverse-engineering references

- [SMS1 PSG derived reference vectors and clock discrepancy](PSG_SMS1_REFERENCE_VECTORS.md)
- Sega, SMS Official Documentation — PSG section and port `$7F`: https://www.smspower.org/Development/SMSOfficialDocs
- SMS Power — SN76489: https://www.smspower.org/Development/SN76489
- Texas Instruments, SN76489AN datasheet: https://computers.baffa.tec.br/pages/datasheet/76489.pdf

### SUN project evidence

- [Audio clock research](../temporal-core/AUDIO_CLOCK_RESEARCH.md)
- [Clock-domain research](../temporal-core/CLOCK_DOMAIN_RESEARCH.md)
- [SMS I/O decode evidence](SMS_IO_DECODE_EVIDENCE.md)
- V1 comparison audit: `docs/audio/psg-sn76489-a1-audit.md` (audit baseline and SHA are recorded in that document)
- User-supplied proposal: *Especificação Técnica de Áudio do Master System (PSG e DSP em Rust)* (uploaded 2026-12-03)

## 10. Acceptance boundary

This document defines a provisional digital-core contract and evidence ledger. A **device-local digital PSG core is implemented** in `SUN-V2/crates/sms-psg` (package `sun-sms-psg`); its implemented subset and limitations are recorded in [PSG_SMS1_CORE_001.md](PSG_SMS1_CORE_001.md) and `WORK_STATE.md` (SMS-PSG-003).

The existing core and bounded test-only path do **not** establish the complete SMS1 PSG contract or production machine integration. PR #1789 exercises only the accepted six-write N02 instruction subsequence under `cfg(test)`; it does not prove electrical output polarity, close Tone 2 noise phase, define a universal reset state, establish the physical PSG I/O write-acceptance edge, calibrate an analog stage, integrate CPAL, or validate SMS gameplay. The presence of a device-local core and test-only replay is not evidence of a production connection to the SMS I/O decoder, bus lifecycle or CHRONOS authority. Issue #1509 remains OPEN: the production-context resolver and production registry are still absent. R5 is APPROVED/PUBLISHED by PR #1711. No production registry entry or general PSG write is authorized by this evidence.


## Atualização — fonte pinada e sincronização (16/12/2026)

R5 foi aprovado pelo responsável e publicado pela PR #1711; qualquer anotação abaixo que diga “R5 IN PROGRESS / NOT APPROVED” é snapshot histórico, não estado vigente.

A auditoria de Gearsystem 3.9.27 (7babc530c30b5bfd06f300a899e44074f8cadcbc), ares v148 (0aafd85789215e84e1e43415c07d4c88461b7899) e Mesen2 2.1.1 (137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1) está em [SMS_IO_PINNED_SOURCE_AUDIT_20261216.md](SMS_IO_PINNED_SOURCE_AUDIT_20261216.md).

O source audit pinado está em [SMS_IO_PINNED_SOURCE_AUDIT_20261216.md](SMS_IO_PINNED_SOURCE_AUDIT_20261216.md). O diferencial de runtime N02 já foi concluído: Gearsystem 12/12, Mesen2 12/12 e ares 6/12 para a sequência Tone-0 volume-latch/DATA de 12T nas variantes low-byte 7E/7F. O source explica a divergência do ares: o writer genérico ignora DATA continuation após volume latch; Gearsystem/Mesen2 aplicam o low nibble. Isso é divergência de parser/software, não edge física.

Gearsystem e Mesen2 fazem catch-up do PSG antes da mutação; o método de escrita do ares não explicita catch-up timestamped, embora a thread de áudio sincronize com CPU. Essa diferença não estabelece clock ratio, fase interna ou edge física. R4 aceitou somente o evento software-visible de conclusão da operação para o cenário N02. Não repetir o diferencial sem nova pergunta discriminante; não ampliar a autorização para outros registradores/aliases. A integração de produção continua bloqueada até resolver o token BUS-A07 no contexto ativo e implementar o efeito específico com testes exactly-once.


## Atualização — replay N02 no SMS machine (16/12/2026)

PR #1788 implementa os sete encodings ED OUT (C),r. PR #1789 executa em teste o trecho fast-burst N02: preloads BC/DE/HL/A, seis OUTs B/D/E/H/L/A, ambos os aliases 7E/7F, payload 9F/00/9F/05/9F/0A e 12 T-states sintéticos entre inícios. Os testes confirmam ausência de mutação antes do completed-I/O-write, token de uso único, exactly-once, receipt e reversibilidade UNKNOWN.

Isso fecha apenas a integração test-only da sequência aceita. Não fecha o resolver BUS-A07, decode de produção, clock PSG sob CHRONOS, edge física, outros registradores, Tone-2/noise, PCM/analógico ou gameplay. Manter `IoRead`/`IoWrite` de produção `BlockUnresolved`.


---

## Addendum de disposição — 2026-12-22

### Desempenho do núcleo digital

O microbenchmark Release foi repetido em [workflow #51034060259](https://github.com/leonardo201800478/SUN/actions/runs/51034060259), job `157565209741`, no SHA `75697f3b983c435a48fe22f9f622a0229f95baab`. Windows Server 2025 x64 / AMD EPYC 7763 / Rust 1.100.1. Três processos independentes, 40 amostras por cenário/processo. As medianas agregadas foram 1,611–1,757× realtime em bulk, 1,324–1,429× com chunks de 256 clocks e 401–410× com chunks de 16 clocks. Checksums permaneceram iguais entre granularidades por cenário. A chamada de 16 clocks custa aproximadamente 4.0–4.4× mais que bulk; não se deve alterar CHRONOS safe horizons para otimizar essa medição isolada.

### Gearsystem — evidência comportamental, não benchmark de throughput

Gearsystem 3.9.27 passou os probes comportamentais GEAR-001..004; GEAR-003 cobriu 2.048 offsets × duas cargas limpas (4.096 pares; 4.094 discriminantes). A sequência N02 12T passou 12/12 no Gearsystem e Mesen2, contra 6/12 no ares v148. GEAR-006 expôs divergência entre Gearsystem e ares sobre o avanço do LFSR em mute. Os workflows Gearsystem consultados executam smoke/probes de estado e sequência; não publicam uma medição de throughput PSG comparável ao microbenchmark do SUN. Portanto, não há base para afirmar que o PSG do SUN é mais rápido/lento que o Gearsystem a partir desses dados.

### Disposição

- **PASS WITH LIMITATIONS:** núcleo digital device-local `sun-sms-psg`, seus testes de estado/snapshot/chunk invariance e benchmark de desempenho do próprio núcleo.
- **PARTIAL / BLOCKED:** PSG da máquina SMS. A evidência Gearsystem não resolve por si só a fase Tone-2/noise, o comportamento do divisor em writes/reset, fase universal de power-on, diferenças regionais nem o admission resolver BUS-A07.
- `Tone2NoiseClockPolicy::BlockUnresolved` permanece default. `IndependentCounterObservation` continua exclusivamente experimental.
- `IoWrite` de produção continua `BlockUnresolved`; N02 só aceita a fronteira software-visible completed-I/O-write para o fixture de volume-latch/DATA 12T, sem generalização para outros registradores/aliases/profiles.
- Não há PCM, mixer, DSP/analógico, CPAL ou gameplay audio validado nesta disposição.

Esta disposição fecha a avaliação de desempenho device-local do núcleo digital, não a issue #1509 nem a integração completa do PSG.

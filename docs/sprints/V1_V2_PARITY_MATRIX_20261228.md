> **MATRIZ HISTÓRICA — não representa o estado atual.** Esta matriz foi levantada sobre main SHA `74c2f96c29eb504459d53e7acfcc5cf1b54b4f38` em 28/12. PRs #2240, #2243 e #2244 integraram mudanças posteriores em compatibilidade SMS1, VDP/regiões/mappers/SMS2 e áudio host/DSP. As classificações abaixo devem ser reavaliadas antes de orientar trabalho atual. Não copiar arquitetura de `legacy/v1/`; consultar [estado operacional](../../OPERATIONAL_STATE_20261230.md).

---

# Matriz inicial de paridade comportamental V1 → V2

**Sprint:** SUN-V1-PARITY-01
**Baseline V1:** `207ccc4cebbc4f8c0aed45c68262eae963491689`
**Main V2:** `74c2f96c29eb504459d53e7acfcc5cf1b54b4f38`
**Atualização:** 28/12/2026 — PR #2189/#2188 integradas; classificador mapper em implementação
**Nota:** estados são avaliação estática inicial. MATCH exige teste comportamental integrado; existência de módulo ou teste unitário não basta.

## Legenda

- **MATCH:** comportamento equivalente demonstrado por teste discriminante no V2.
- **DIVERGENT:** diferença conhecida em comportamento ou contrato.
- **MISSING:** comportamento necessário sem implementação V2.
- **UNTESTED:** código existe, mas o comportamento end-to-end não foi provado.
- **UNKNOWN:** evidência insuficiente; manter fail-closed.

## Matriz

| Caminho | Referência V1 (baseline) | V2 atual | Estado | Próxima prova necessária |
|---|---|---|---|---|
| CPU Z80 semântica | `native/z80_cpu` e `native/sms_core/src/temporal_machine.rs` | `crates/z80-core` + bridge | UNTESTED | executar trace de boot e comparar PC/opcodes/flags/estado |
| Z80 retomável | `Z80MicroSequencer` consumido por `SmsTemporalMachine` | `z80-core` actions + `z80-bus-adapter` + `z80-chronos-bridge` | DIVERGENT / UNTESTED | comparar sequência de M1, memória, I/O e ciclos internos na ROM |
| Barramento | `native/sms_core/src/temporal_bus.rs` | `bus-core`, `sms-machine`, bridge CHRONOS | UNTESTED | validar identidade, WAIT, sample/commit, reset e exactly-once na mesma execução |
| Mapper Sega | `native/sms_core/src/memory.rs` | `sms-memory/mapper_detection.rs`, `sms-runtime/media.rs`, `sms-runtime/session.rs` | PARTIAL / VALIDATION PENDING | Classificador V1 portado; Sega Standard admitido; Codemasters/Sega Extended detectados e rejeitados; execução completa dos dois mappers ainda ausente |
| RAM / SRAM | memória SMS V1 + testes de integração | `sms-memory` e snapshot | DIVERGENT / FAIL-CLOSED VALIDATED | RAM espelhada existe; SRAM selecionada permanece `Unmapped` e Z80 read/write bloqueiam antes do grant; backing SRAM não implementado |
| I/O control | `native/sms_core/src/io.rs` e `temporal_bus.rs` | `sms-machine/src/io_decode.rs` e contratos | DIVERGENT | comparar todas as portas usadas no boot; não generalizar no-op |
| PSG ports | `SmsTemporalBus::write_port` + `native/sn76489` | `sms-machine` + `sms-psg` | UNTESTED | provar writes da ROM, estado de registradores e eventos timestamped |
| FM ports sem FM | V1 roteia F0-F2 ao YM2413 somente se instância opcional existe; sem instância, sem efeito | novo contrato V2 para F0-F2 sem YM2413 | MATCH (ESCOPO RESTRITO) / VALIDATED | PR #2189 merged; CI PR #52198599252 e pós-merge #52200797797 SUCCESS; contrato não se aplica quando FM for ativado |
| VDP ports | `native/sms_core/src/temporal_bus.rs` + `native/video_core/src/sms/vdp.rs` | `sms-machine/io_decode.rs` + `sms-vdp` | UNTESTED | reproduzir writes de R0-R10, VRAM/CRAM e read-ahead da ROM |
| VDP raster/frame | V1 scanline/subline seletivo + integração temporal | `sms-machine/raster_dispatch.rs`, `sms-runtime`, `sms-presenter` | UNTESTED | ROM deve completar frame não vazio e publicar frame atomicamente |
| Sprites | V1 `SmsVdp` e compositor SMS | `sms-vdp/render/sprites.rs` | UNTESTED | comparação de sprite overflow/priority/flip/zoom e frame de jogo real |
| PSG core | `native/sn76489/src/psg.rs` | `crates/sms-psg/src/lib.rs` | UNTESTED | vetores V1→V2 para latch/data, divisor, fase, noise/LFSR e snapshot |
| Audio DSP/session | `native/audio_runtime/src/session.rs`, `native/audio_runtime/src/psg.rs` | `sms-audio-dsp`, `sms-audio-session`, `sms-audio-host` | UNTESTED | fluxo PSG→DSP→resampler→sink com contadores de ponta a ponta |
| Runtime lifecycle | `rust/runtime/sms-runtime` e `native/sega_desktop` | `crates/sms-runtime` + `apps/desktop` | UNTESTED | ROM load/start/reset/stop e sessão ativa confirmada pelo worker |
| Input | `native/sms_core/src/io.rs`, runtime V1 | input desktop + portas $DC/$DD | PARTIAL / UNTESTED | gameplay com direcional, botões e liberação de teclas |
| PAUSE físico | input/NMI V1 e wiring temporal | evento dedicado → NMI | IMPLEMENTED / UNTESTED | validar jogo que usa PAUSE do console, sem confundir pausa de host |

## Primeiro caso de paridade implementado

### $F0-$F2 na sessão SMS1 PSG-only sem YM2413

- **V1 FACT:** `SmsTemporalBus::write_port` roteia $F0-$F2 ao YM2413 somente quando `self.ym2413.is_some()`; sem a instância opcional, a escrita segue o caminho comum e não produz efeito de dispositivo.
- **V2:** novo target `FmPortNoEffectWithoutYm2413`, com autorização de software-compatibility individual para cada porta $F0/$F1/$F2, commit no boundary `IoWriteOperationCompletion` e nenhum efeito sobre VDP/PSG/memory-control.
- **Limites:** $E0-$EF e $F3-$FF permanecem UNKNOWN/fail-closed; a faixa antiga $C0-$DF mantém seu próprio contrato. Se YM2413 for selecionado no futuro, o target no-effect deverá ser desativado.
- **Estado:** MATCH RESTRITO / VALIDATED. PR #2189 MERGED; CI PR #52198599252 e pós-merge #52200797797 SUCCESS. Commit CHRONOS exactly-once; efeito nulo apenas sem YM2413.

## Regras para atualizar esta matriz

1. Nunca marcar MATCH apenas porque os dois lados têm funções de nome semelhante.
2. Toda linha alterada deve apontar para um teste V2 e evidência V1 ou referência independente.
3. Divergência com comportamento V1 não significa automaticamente comportamento físico correto.
4. Para perfil SMS1 NTSC Japão, operações aprovadas devem ser implementadas; operações fora do perfil permanecem fail-closed.
5. Atualizar esta matriz a cada etapa concluída e incluir SHA do HEAD validado.


## Regressão fail-closed de mapper/memória — PR #2188

- **HEAD validado:** `d292fa70b1cf497ff5b6ae258357cc0dfc10cd7e`.
- **CI:** #52201040472 SUCCESS.
- **PASS:** workspace format/Clippy/testes, SMS components format/Clippy/testes, Release, A08-5, change-impact, source package R3 e documentação.
- **SKIPPED:** jobs condicionais sem escopo; não contados como PASS.
- Testes Z80 provam que slot 2 com SRAM selecionada bloqueia leitura e escrita antes do grant/avanço CHRONOS; bit 7 não torna a ROM gravável; valores não admitidos de `$FFFC` preservam CPU/adapter/mapper.
- Snapshot/restore mantém o estado SRAM-selecionado como `Unmapped`. Isso valida o bloqueio, não implementação de SRAM.
- **Próxima divergência:** V1 faz classificação automática de Sega Standard, Sega Extended e Codemasters; V2 seleciona Sega Standard diretamente e não tem classificador equivalente. Próxima PR deve recuperar a classificação de software sem inferir identidade física, e recusar mappers ainda não implementados.


## Classificador de mapper V1 — etapa em implementação

- **Baseline:** V1 `detect_mapper` em `native/sms_core/src/memory.rs`.
- **Ordem:** assinatura Codemasters estrita → Sega Extended (>1 MiB, múltiplo de 16 KiB, TMR SEGA) → fallback Sega Standard.
- **V2:** classificador em `sms-memory/mapper_detection.rs`; resultado preservado em `SmsRuntimeMedia`.
- **Admissão:** somente Sega Standard é executado; Codemasters e Sega Extended retornam `UnsupportedMapper` antes da criação da máquina/avanço CHRONOS.
- **Limite:** classificação de software OBSERVATION, sem inferência de identidade física; execução Codemasters/Extended e SRAM permanecem não implementadas.
- **Estado de validação:** implementação publicada na branch `feat/sms-mapper-detection-v1-parity-20261228`; CI NOT RUN até abertura da PR.

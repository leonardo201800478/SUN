# Matriz inicial de paridade comportamental V1 → V2

**Sprint:** SUN-V1-PARITY-01  
**Baseline V1:** `207ccc4cebbc4f8c0aed45c68262eae963491689`  
**Main V2:** `13e300946f7bf11fec486923eada1ed2b133f637`  
**Atualização:** 28/12/2026  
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
| Mapper Sega | `native/sms_core/src/memory.rs` | `crates/sms-memory` + commits em `sms-machine` | UNTESTED | trace das escritas FFFD-FFFF, slots e leituras pós-bank-switch da ROM |
| RAM / SRAM | memória SMS V1 + testes de integração | `sms-memory` e snapshot | UNTESTED | testar RAM espelhada, habilitação SRAM e retenção no fluxo real |
| I/O control | `native/sms_core/src/io.rs` e `temporal_bus.rs` | `sms-machine/src/io_decode.rs` e contratos | DIVERGENT | comparar todas as portas usadas no boot; não generalizar no-op |
| PSG ports | `SmsTemporalBus::write_port` + `native/sn76489` | `sms-machine` + `sms-psg` | UNTESTED | provar writes da ROM, estado de registradores e eventos timestamped |
| FM ports sem FM | V1 roteia F0-F2 ao YM2413 somente se instância opcional existe; sem instância, sem efeito | novo contrato V2 para F0-F2 sem YM2413 | IMPLEMENTED / VALIDATION PENDING | confirmar gates, commit e que contrato não se aplica quando FM for ativado |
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
- **Estado:** implementação candidata. Testes e CI aguardando resultado no SHA exato da PR #2189.

## Regras para atualizar esta matriz

1. Nunca marcar MATCH apenas porque os dois lados têm funções de nome semelhante.
2. Toda linha alterada deve apontar para um teste V2 e evidência V1 ou referência independente.
3. Divergência com comportamento V1 não significa automaticamente comportamento físico correto.
4. Para perfil SMS1 NTSC Japão, operações aprovadas devem ser implementadas; operações fora do perfil permanecem fail-closed.
5. Atualizar esta matriz a cada etapa concluída e incluir SHA do HEAD validado.

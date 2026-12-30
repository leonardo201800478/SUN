> **Atualização de estado — 30/12/2026:** este audit preserva a análise de fontes e os resultados de comparação de 16/12. A conclusão de que não havia decoder/registry SMS ativo foi supersedida para o perfil SMS1_NTSC_JAPAN: a main agora tem registries separados de software-compatibility para writes PSG/VDP, memory/controller control e reads delimitadas. O registry físico continua vazio e a análise de edge elétrica/drive por bit permanece UNKNOWN. Consulte SMS_IO_DECODE_EVIDENCE.md para a disposição atual.

---

# SMS V2 — auditoria de fontes pinadas para I/O, VDP e PSG

**Data:** 2026-12-16
**Status:** source audit concluída; differential N02 de runtime já executado e aceito dentro do escopo descrito.
**Escopo:** somente comportamento software-visible dos três emuladores pinados abaixo. Não é prova de hardware, esquema elétrico, edge física ou compatibilidade ampla.

## 1. Baseline reproduzível

| Referência | Release/tag | Commit exato | Arquivos inspecionados |
|---|---|---|---|
| Gearsystem | 3.9.27 | `7babc530c30b5bfd06f300a899e44074f8cadcbc` | `src/SmsIOPorts.h`, `src/Video.cpp`, `src/audio/Sms_Apu.cpp` |
| ares | v148 | `0aafd85789215e84e1e43415c07d4c88461b7899` | `ares/ms/cpu/memory.cpp`, `ares/ms/vdp/io.cpp`, `ares/ms/psg/psg.cpp`, `ares/component/audio/sn76489/sn76489.cpp` |
| Mesen2 | 2.1.1 | `137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1` | `Core/SMS/SmsMemoryManager.cpp`, `Core/SMS/SmsVdp.cpp`, `Core/SMS/SmsPsg.cpp` |

Os commits acima foram resolvidos a partir das tags/releases, não de branches móveis. As observações a seguir descrevem cada implementação de software; não são votação nem prova independente de comportamento elétrico.

## 2. Decode dos ports selecionados

**OBSERVATION — convergência nos ports N02, não na matriz completa.**

- Gearsystem: `SmsIOPorts::DoInput/DoOutput` separa leitura e escrita por faixas. Leituras em 40–7F retornam V/H counter; escritas nessa faixa chegam ao PSG. Leituras em 80–BF selecionam VDP data/status por bit 0; escritas selecionam VDP data/control.
- ares: `CPU::in/out` usa `address & 0xC1` para counters/VDP reads e `address & 0xC0` / `0xC1` para PSG e VDP writes.
- Mesen2: `ReadSmsPort/WriteSmsPort` usa `port & 0xC1`; 40/41 são counters em leitura e PSG em escrita; 80/81 são VDP data/control.

Os três caminhos classificam os endereços selecionados N02 — 7E/7F e BE/BF — de modo compatível. Isso é OBSERVATION de software. Não fecha os espelhos de todas as portas, o drive mask, a direção de todos os bits ou os overrides por perfil. Em particular, leitura e escrita em 7E/7F não são a mesma operação. O caminho Gearsystem injeta 32 T-states após PSG write somente quando o cartridge está identificado como SG-1000; isso não é comportamento SMS e não deve ser transportado para a primeira fatia SMS.

## 3. VDP — divergência de aceitação/commit

**OBSERVATION — não existe um evento interno único demonstrado pelas três fontes.**

- Gearsystem `Video::WriteData` atualiza VRAM/CRAM e incrementa o endereço durante a chamada; `WriteControl` processa o par de bytes e, no código de leitura, carrega o buffer imediatamente.
- ares `VDP::data/control` também atualiza VRAM/CRAM, buffer/endereço e comandos de controle dentro da chamada.
- Mesen2 `SmsVdp::WritePort` guarda o byte no buffer e marca `_writePending`; `ProcessVramAccess` aplica a escrita em um CPU slot VDP posterior. Para o comando de leitura, `_readPending` também é resolvido em `ProcessVramAccess`.

Portanto, a implementação Mesen2 separa a conclusão do write I/O da mutação efetiva de VRAM, enquanto Gearsystem e ares aplicam a mutação no método de port. Não escolher uma implementação por maioria. A evidência N02 dos cinco fixtures demonstra somente os resultados/limites cobertos por eles; não identifica uma edge física nem resolve toda a diferença de agendamento.

Os cinco fixtures continuam sendo exatamente: `write-then-read`, `write-status-write-readback`, `one-byte-control-read-address`, `one-byte-control-write-address` e `vram-back-to-back-readback`. O caso de status não comprova clearing de flags ativas em todas as combinações.

## 4. VDP reads e bus drive

**OBSERVATION — reads têm efeitos laterais.**

As três fontes retornam o conteúdo do buffer de dados e atualizam buffer/endereço para a leitura seguinte. A leitura de status limpa/acknowledge estado de controle/IRQ/flags. Os bits inferiores não têm representação uniforme: Gearsystem compõe bits baixos fixos para SMS, ares usa campos de status do modelo e Mesen2 pode combinar bits baixos com open bus em Mode 4.

Isso não estabelece um drive mask elétrico. O valor dos bits não dirigidos, keeper/pull-up e ownership por bit permanecem UNKNOWN. `IoRead` continua `BlockUnresolved`; não substituir bits desconhecidos por `0xFF` ou por uma constante observada em uma única implementação.

## 5. PSG — divergência de parser e caminhos de sincronização

**OBSERVATION — o parser não é idêntico entre as três fontes. A divergência N02 do ares já foi reproduzida e explicada.**

- Gearsystem: `SmsIOPorts::DoOutput` encaminha `0x40–0x7F` para `Audio::WriteAudioRegister`; `Audio::WriteAudioRegister` chama `Sms_Apu::write_data(m_ElapsedCycles, value)`. `Sms_Apu::write_data` executa `run_until(time)` antes de atualizar o registrador. Quando o registrador selecionado é volume, cada byte atualiza volume e `volume_reg` pelo low nibble, inclusive DATA continuation.
- Mesen2: `SmsMemoryManager::WriteSmsPort` roteia `port & 0xC1` 0x40/0x41 para `SmsPsg::Write`. `SmsPsg::Write` chama `Run()` antes da mutação; com volume selecionado, cada byte atualiza volume pelo low nibble, inclusive DATA continuation.
- ares: `CPU::out` roteia `address & 0xC0 == 0x40` para `psg.write(data)`. O writer genérico `SN76489::write` atualiza volume no latch byte, mas o caminho DATA só executa quando `!latch.type`; após volume latch (`latch.type == 1`), DATA continuation é ignorado. `PSG::step` sincroniza a thread de áudio com CPU, mas `SN76489::write` não explicita catch-up timestamped antes da mutação.

**Diferencial N02 existente:** ROM SHA-256 `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`; seis OUTs consecutivos por variante low-byte `0x7E` e `0x7F`, 12 Z80 T-states entre OUT starts, bytes `9F,00,9F,05,9F,0A`, estados esperados de volume Tone-0 `15,0,15,5,15,10`.
- Gearsystem 3.9.27: 12/12 estados esperados; run [#49196280138](https://github.com/leonardo201800478/SUN/actions/runs/49196280138).
- Mesen2 2.1.1: 12/12; run [#49210458053](https://github.com/leonardo201800478/SUN/actions/runs/49210458053).
- ares v148: 6/12; os seis latch bytes passam e os seis DATA continuation bytes deixam volume em 15; run [#49196280195](https://github.com/leonardo201800478/SUN/actions/runs/49196280195). O source pinned `SN76489::write` explica exatamente o desvio.

A documentação SMS Power descreve o DATA byte atualizando o volume selecionado. A divergência do ares é um desvio de implementação do writer genérico para esse protocolo SMS1, não evidência de edge física diferente. R4 aceitou o comportamento software-visible somente para esse cenário; não é majority vote.

Gearsystem e Mesen2 fazem catch-up do PSG antes da mutação; ares usa writer síncrono com geração de áudio em thread sincronizada. Essa diferença de organização temporal não fornece clock ratio, fase interna ou edge física comum. Os 12 T-states são a cadência do estímulo N02, não um intervalo mínimo universal nem um divisor de clock.

## 6. Disposição

| Tema | Classificação | Disposição |
|---|---|---|
| Decode dos ports N02 7E/7F e BE/BF nas direções testadas | OBSERVATION | Compatível somente no escopo selecionado |
| Decode completo/mirrors A7/A6/A0 e bus drive | UNKNOWN / OBSERVATION parcial | Issue #1506 continua aberta |
| Cinco fixtures VDP N02 | OBSERVATION com differential runtime PASS | Resultado software-visible aceito; scheduling interno ainda diverge |
| VDP status flags ativas/read-ahead exaustivo | UNKNOWN | IoRead bloqueado |
| PSG Tone-0 volume latch/DATA 12T | OBSERVATION com differential runtime PASS WITH ACCEPTED LIMITATION | Gearsystem/Mesen 12/12; ares 6/12 explicado no source |
| Outros registradores/aliases PSG e Tone-2 noise | UNKNOWN | BlockUnresolved |
| PSG catch-up/clock phase e latch edge física | UNKNOWN | Sem inferência de ratio/fase/edge |
| VDP/PSG physical acceptance edges | UNKNOWN | Não inferir T3, WR edge ou sub-T-state |

**Decisão:** R4/N02 já aceitou o evento software-visible operation completion para os cenários exatos acima, com limitações. Isso não adiciona autorização BUS-A07 nem integra I/O na máquina. A máquina SMS continua mantendo IoRead/IoWrite `BlockUnresolved` enquanto não houver resolução de token vinculada ao contexto ativo e integração de efeito específico. Nenhuma entrada de produção deve ser adicionada por esta auditoria.

## 7. Status after N02 differential and machine test integration — 2026-12-16

The N02 runtime differentials referenced by the source audit are complete; do not repeat them without a new discriminating question:
- PSG Tone-0 volume-latch/DATA 12T: Gearsystem 3.9.27 12/12, Mesen2 2.1.1 12/12, ares v148 6/12. The ares mismatch is the pinned generic-writer DATA-continuation behavior described in `PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md`.
- VDP: five accepted fixtures, three cold starts per reference, 30/30 expected software-visible results across ares v148 and Mesen2 2.1.1, as recorded by the R4/N02 disposition.

PR #1788 adds the seven Z80 `ED OUT (C),r` encodings. PR #1789 replaces the synthetic PSG machine harness with the six-write N02 fast-burst instruction subsequence, both low-byte aliases `$7E/$7F` at high byte `$9F`, one-use test-fixture tokens and 12 synthetic CPU T-states between OUT starts. This is instruction-level test coverage, not execution of the diagnostic ROM binary or gameplay.

**Production remains blocked:** the test-only path is `cfg(test)`; BUS-A07 production registry remains empty; production `IoRead` and `IoWrite` remain `BlockUnresolved`. The accepted completed-I/O-write event is limited to the exact N02 scenarios. `CpuBridgeCompletion` is a receipt rendezvous, not a physical latch edge. VDP internal slot scheduling, PSG latch edge, `/WR`, setup/hold, bus-drive mask, clock ratios and phases remain UNKNOWN.

**Next gate:** separately review a production-context authorization resolver and the device-specific temporal contract before enabling any production I/O. Do not generalize the N02 port aliases, data sequence, 12T spacing or event boundary to other ports/registers/profiles. Keep VDP reads blocked until destructive read effects and per-bit bus drive are specified. Do not infer physical edges or microtiming; do not version ROM/BIOS.

## 8. Referências pinadas

- [Gearsystem SmsIOPorts.h](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/SmsIOPorts.h#L133-L205)
- [Gearsystem Video.cpp](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/Video.cpp#L698-L810)
- [Gearsystem Sms_Apu.cpp](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/audio/Sms_Apu.cpp#L382-L420)
- [ares CPU I/O](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/cpu/memory.cpp#L28-L270)
- [ares VDP I/O](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/vdp/io.cpp#L35-L105)
- [ares SN76489 write](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/component/audio/sn76489/sn76489.cpp#L39-L70)
- [Mesen2 SMS port map](https://github.com/SourMesen/Mesen2/blob/137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1/Core/SMS/SmsMemoryManager.cpp#L320-L440)
- [Mesen2 VDP slots and writes](https://github.com/SourMesen/Mesen2/blob/137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1/Core/SMS/SmsVdp.cpp#L322-L345)
- [Mesen2 VDP port handlers](https://github.com/SourMesen/Mesen2/blob/137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1/Core/SMS/SmsVdp.cpp#L1241-L1360)
- [Mesen2 PSG write](https://github.com/SourMesen/Mesen2/blob/137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1/Core/SMS/SmsPsg.cpp#L125-L178)

**Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 sem máquina SMS executável; G4–G7 NOT RUN. SG-1000 permanece posterior à estabilização SMS.

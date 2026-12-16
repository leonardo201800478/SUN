# SMS V2 — auditoria de fontes pinadas para I/O, VDP e PSG

**Data:** 2026-12-16
**Status:** auditoria de código-fonte concluída; differential de runtime ainda pendente.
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

## 5. PSG — protocolo e sincronização

**OBSERVATION — parser latch/data compatível; evento temporal ainda não fechado.**

- Gearsystem `Sms_Apu::write_data` avança o APU até o timestamp recebido antes de atualizar latch/registrador.
- Mesen2 `SmsPsg::Write` chama `Run()` antes de processar o byte.
- ares encaminha a escrita para `SN76489::write`, que atualiza latch/canal/volume/period; o thread PSG avança e sincroniza com CPU em `PSG::step`, mas o método herdado `SN76489::write` não explicita um catch-up síncrono antes da mutação.

O protocolo de latch/data é compatível no escopo observado. A sincronização anterior à escrita não está demonstrada de forma idêntica nas três implementações. A fixture N02 de 12T volume-latch/DATA não determina clock ratio, fase interna ou edge física. O core `sun-sms-psg` continua device-local; sem clock-domain mapping aprovado, não integrar a escrita à máquina.

## 6. Disposição

| Tema | Classificação | Disposição |
|---|---|---|
| Decode 7E/7F e BE/BF nos três softwares | OBSERVATION | Compatível apenas para os ports/escopos selecionados |
| Decode completo/mirrors A7/A6/A0 | UNKNOWN / OBSERVATION parcial | Issue #1506 continua aberta |
| VDP data/control state update | OBSERVATION divergente | Sem boundary de commit selecionado |
| VDP status read drive mask | UNKNOWN | IoRead bloqueado |
| PSG latch/data parser | OBSERVATION | Não habilita write por si só |
| PSG write synchronization / 12T internal phase | UNKNOWN | Sem integração até diferencial e clock mapping |
| VDP physical acceptance edge | UNKNOWN | Não inferir T3, subphase ou WR edge |

**Decisão:** manter `IoRead` e `IoWrite` `BlockUnresolved` na máquina SMS. Não adicionar entradas ao registry BUS-A07. Não integrar VDP/PSG write, não avançar seus clocks e não inferir ratios/fases/epochs.

## 7. Próximo trabalho permitido

1. Executar os cinco fixtures VDP e a sequência PSG N02 de 12T contra os três executáveis pinados, ou construir harnesses reproduzíveis para as versões exatas.
2. Registrar SHA-256 de cada executável e artefato de teste gerado, entradas, boundary de trace, estado antes/depois, output e repetibilidade.
3. Comparar resultados por fixture, sem majority vote. Se a diferença de VDP write scheduling continuar sem discriminação, manter o efeito/edge UNKNOWN.
4. Só depois selecionar um evento software-visible limitado para cada operação, com token tipado, profile/device/owner e efeito específico. A edge física pode continuar UNKNOWN.
5. Manter ROM/BIOS fora do repositório; fixtures diagnósticas podem ser geradas em CI e publicadas como artefatos temporários.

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

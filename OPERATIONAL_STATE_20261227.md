# SUN V2 — Operational State — 27/12/2026

**Main atual na reconciliação:** `11722b870cd5c721c870297c59213e13783cdaed` (PR #2186). O SHA histórico abaixo descreve o estado no momento da primeira redação.
**PR #2164:** MERGED — firmware catalogado validado integrado ao boot SMS1.
**CI pós-merge #2164:** #52159910663 — SUCCESS no merge SHA exato.
**PR #2163:** MERGED — teclado/controles `$DC/$DD`.
**PR #2157:** MERGED; PR HEAD `b8075a0afd6544f82362430846c3ca7a2a8adc9a`.
**CI pós-merge #2157:** #52134070611 — SUCCESS no merge SHA exato.

## Z80 — estado reconciliado

| Espaço | Encodings implementados | Estado adicional |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | 256 implementados |
| ED | 78 | 178 undefined/reserved = EXPECTED_UNSUPPORTED |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | 256 implementados; workload probes PENDING |
| FDCB | 256 | 256 implementados; workload probes PENDING |

A matriz combinada contém **92/92 sequências VALIDATED**. `opcode_matrix_inventory.rs` exige 92 sequências classificadas e zero PENDING. As 12 regressões combinadas da PR #2157 estão integradas. A matriz de opcodes contém 1.792 linhas (256 por espaço); os 178 ED reservados permanecem fail-closed. BASE registra 253 probes PASS e 3 FAIL correspondentes especificamente aos bytes de prefixo DD/ED/FD, conforme esperado pelo inventário. DDCB/FDCB têm implementação classificada, mas as 512 probes diferenciais ainda estão PENDING.

**E7:** CLOSED somente para `SMS1_NTSC_JAPAN`; isso não equivale a conformance integral ou gameplay.
**E8:** harness ZEXDOC/ZEXALL v0.21 IMPLEMENTED/MERGED; execução externa NOT RUN até ROMs locais e SHA-1 conferido. Não versionar ROMs.

## Runtime SMS — estado real

- PR #2088 integrou a composição desktop do runtime, worker, avanço serial CPU/PSG até fronteiras VDP, captura de frame/PSG, DSP/PCM, host WASAPI e presenter Slint/WGPU.
- PR #2161 corrigiu readiness; PR #2162 encaminha PAUSE dedicado como NMI ao Z80; PR #2163 integra teclado e reads Z80 de `$DC/$DD`, com estado ativo-baixo e snapshots V2.
- PR #2164 integra firmware catalogado validado ao boot do runtime SMS1 NTSC Japão, revalidando tamanho/SHA-256 no worker e no Reset. Bypass direto permanece apenas como escolha explícita. Classificação: software-compatibility boot / OBSERVATION; identidade física permanece UNKNOWN e boot evidence não é promovida a verificada.
- PR #2165 adiciona mapeamento persistente das seis ações do teclado P1, prevenção de duplicatas, atualização do worker sem avanço CHRONOS e liberação de teclas. Gamepad/hotplug ainda pendentes.
- A linha INT combinada do VDP é propagada ao latch INT do Z80 no despacho de fronteira de scanline. A leitura de status `$BF` e leituras de contadores H/V permanecem bloqueadas/não admitidas; não declarar a cadeia completa de acknowledge/clear validada.
- A PR #2159 implementa decode/authorization PSG de `$40-$7F`, incluindo `$7E/$7F`, com commit CHRONOS; o N02 físico permanece separado. Noise rate 3 (clock Tone 2) continua `BlockUnresolved` até admissão da relação de fase; rates 0-2 e demais writes PSG seguem operacionais.
- O host de áudio atualmente integrado é WASAPI. CPAL 0.18.2 ainda precisa ser reconciliado com a arquitetura-alvo antes do aceite final.
- Não há demonstração documentada de gameplay com ROM comercial/homebrew local. A sessão aberta pela GUI e a janela renderizada, isoladamente, não são critério de aceite.

## Snapshot e gates

`SmsMachineSnapshotV2` e `SmsRuntimeSnapshotV2` são process-local/in-memory. Não incluem codec persistente, rewind, ledger global CHRONOS, filas externas, PCM/host, WGPU/Slint ou estado do SO. **G5 PARTIAL/OPEN**.

## Unidade de produção em andamento — reconciliação 27/12/2026

- PR #2165 — teclado configurável P1: MERGED em `1b748d4130144241ecafdc0c7c3e44519367fda9`.
- PR #2182 — WAIT de leituras `$DC/$DD`: MERGED em `7fd23104ae1e89c19ff9304f3278428dcea1e8f6`.
- PR #2184 — latch de R9 por frame: MERGED em `ea1bc1b89de8e94922b3f1bcb86a57ce1e6cffe4`; CI PR e pós-merge SUCCESS.
- PR #2185 — propagação de sprite collision/overflow: MERGED em `a01c075d206aca853bb3def112cfb07c49d132b2`; CI PR e pós-merge SUCCESS.
- PR #2186 — `$3E/$3F`: MERGED em `11722b870cd5c721c870297c59213e13783cdaed`; CI da PR #52187961632 SUCCESS; pós-merge #52188301759 SUCCESS. Implementa espelhamentos, RAM/I/O enable, TR/TH, readback japonês, snapshot e testes Z80; `$BF` e H/V counters permanecem bloqueados. O HEAD atual inclui OUT/$3F + snapshot/restore + IN/$DC, correção de formatação e classificação do default como software-profile assumption. TR/TH corrigido após auditoria; não declarar concluído antes dos gates.

## Próximas unidades

1. Concluir CI e revisão da PR #2186; validar mirrors, RAM/I/O enable, TR/TH, snapshot e determinismo.
2. Auditar `$BF`: status lógico bits 7–5 e efeitos destrutivos estão no VDP core, mas a leitura de produção segue bloqueada porque `known_mask=0xE0` não prova drive mask elétrica de bits 4–0.
3. Integrar VCounter `$7E` somente na fronteira de linha compatível com o modelo; o mapeamento atual é puro e não constitui leitura de porta ao vivo.
4. HCounter `$7F` depende de latch por transição TH/lightgun; a entrada TH externa e a fase de latch não estão modeladas. Não inventar contador livre.
5. Validar gamepad físico/hotplug/desconexão e PAUSE→NMI; reconciliar CPAL 0.18.2 com o host WASAPI atual.
6. Completar testes end-to-end VDP/IRQ, frame atômico, presenter e saída de áudio; depois executar teste manual somente com ROM/BIOS locais autorizados.
## Restrições

CHRONOS é autoridade temporal única; execução serial/determinística. Sem JIT, frame skipping, timing hacks, clocks independentes ou floats no núcleo temporal. Backend Rust contém toda a emulação; GUI apenas input/apresentação/SO. Perfil de software separado da identidade física; UNKNOWN e BlockUnresolved seletivos. PR #2050 HOLD. Não versionar ROMs/BIOS. SKIPPED nunca é PASS.


## Reconciliation addendum — 27/12/2026

### VDP e interrupções

- O caminho lógico VDP IRQ → Z80 está implementado em crates/sms-machine/src/raster_dispatch.rs: após um boundary de linha selecionado por CHRONOS, refresh_vdp_interrupt_line() publica vdp.irq_line_asserted() no latch INT do bridge, preservando o nível NMI. Isso é integração de software; não equivale a validação de fase elétrica nem de serviço de jogo real.
- PR #2184 integrou o latch de R9 por frame ao worker desktop; PR #2185 integrou as flags sticky de colisão/overflow do avaliador Mode 4 ao estado do VDP. Ambas têm CI pós-merge SUCCESS.
- O software raster driver para SMS1_NTSC_JAPAN publica boundaries inteiros de 228 T-states × 3 ticks comuns por linha. É um contrato de compatibilidade de software, não medição da fase de silício, reset epoch ou HPos.
- $BF read permanece bloqueado. O manual Mark III declara bits 4–0 “no significance”; VdpStatusRead.known_mask=0xE0 expressa somente flags logicamente definidas e não identifica quais bits o 315-5124 dirige eletricamente. A leitura também tem acknowledgement destrutivo; não retornar 0xE0 como byte completo sem contrato do barramento.
- VCounter possui apenas função pura de sequência; decode_sms_io_read ainda não expõe $7E. HCounter não é livre: a documentação descreve latch por transição TH, e a fase/sinal externo ainda não está integrado. $7F permanece bloqueado.

### Estado de aceitação

Nenhuma das PRs acima demonstra gameplay real. Não há evidência de ROM comercial executando continuamente com imagem na GUI e áudio físico. F2/G5 permanecem abertos; o estado de boot e runtime ready não é aceitação funcional.


### Auditoria de memória/cartridge — resultado parcial 27/12/2026

- System RAM é 8 KiB, espelhada em `$C000-$FFFF` por `address & 0x1FFF`, e condicionada ao bit 4 de Memory Control. Escritas em `$FFFC-$FFFF` podem produzir simultaneamente o efeito do registrador do Sega Mapper e a escrita no espelho de System RAM quando habilitado. Quando RAM está desabilitada, leituras retornam `Unmapped` e a integração não concede WAIT sample; o comportamento de data-bus aberto/floating nesse caso não está modelado e permanece fail-closed, não sendo substituído por `0xFF` inventado.
- Os três slots ROM do Sega Mapper continuam mapeados por bancos; ROM é imutável. O bit 3 do registrador de controle do mapper seleciona cartridge RAM em Slot 2, mas não existe backing SRAM no `sms-memory` atual: leituras tornam-se `Unmapped` e o machine WAIT policy não concede amostra para escritas fora das operações admitidas. A integração permanece fail-closed; não declarar suporte a SRAM/battery saves.
- O `SmsMemory::write()` de baixo nível retorna `WriteOutcome` sem mutação para targets não implementados; a camada integrada deve continuar impedindo que um ciclo Z80 não autorizado chegue ao commit. A cobertura de regressão específica para seleção SRAM + write-cycle ainda deve ser adicionada na etapa S3.
- Isso é uma limitação conhecida para jogos que dependem de cartridge RAM; não se infere que Kenseiden a utilize nem que a sessão de gameplay esteja validada. Phantasy Star/save support não está aceito por esta auditoria.


### Auditoria do pipeline de apresentação — finding confirmado 27/12/2026

- `apps/desktop/src/backend.rs`: canal de frames usa `sync_channel(1)` e o worker publica com `try_send`. Quando o canal está cheio, o frame completo é descartado e `dropped_frames` incrementa. Isso é frame drop na apresentação e conflita com a diretriz de não pular frames. A correção deve aplicar backpressure sem avançar CHRONOS enquanto aguarda, preservando comandos de pause/stop e a ordem de frames.
- `apps/desktop/src/main.rs`: erro de `present_sms_frame()` incrementa `presenter_dropped` e continua o loop; a falha não interrompe a sessão nem é promovida a erro visível/fatal. Se upload WGPU falhar, a GUI pode permanecer sem imagem enquanto o runtime continua.
- O worker pode produzir `frame: None` quando o VDP permanece `Unconfigured`; isso não é um frame preto válido nem prova de imagem. `Runtime Ready` ocorre antes de aceitação de frame visível e não pode ser usado como critério de sucesso.
- Próxima unidade S5: substituir descarte por backpressure/pending-frame; tornar erro do presenter observável e interromper a sessão de forma controlada; adicionar teste de fila cheia/ordem de frames e teste de falha de upload. Host pacing 60 Hz continua separado do avanço CHRONOS e não é throughput headless.


### Auditoria de decode VDP ports — PR #2187 em Draft 27/12/2026

- `decode_sms_io_read()` e `decode_sms_io_write()` reconhecem atualmente apenas `$BE/$BF` canônicos para VDP Data/Control. A documentação VDP consultada define A7/A6/A0 como linhas de decode: `$80-$BE` pares = Data; `$81-$BF` ímpares = Control (write)/Status (read). Portanto `$BD` e os demais mirrors VDP não estão atualmente conectados ao target correto.
- A mesma documentação define `$40-$7E` pares como VCounter read/PSG write e `$41-$7F` ímpares como HCounter read/PSG write. A escrita PSG já usa a janela A7:A6=01; o read path desses ports ainda não está conectado.
- PR #2187 (`feat/sms-vdp-mirrors-vcounter-20261227`) aberta em Draft, HEAD `082affb92482570ce5ec016ceffdeca4be5a472b`, CI #52190576698 PENDING. CI #52189788696 expôs campos `port`/`contract` fora do selector; CI #52190236984 expôs uso inválido de `TemporalIdentity::new`, imports de teste ausentes e arm duplicado. Corrigido no HEAD atual; o cursor valida owner/generation e mantém identidade estrangeira fail-closed. Reusa `sms-vdp::decode_vdp_port()` para VDP Data/Control A7/A6/A0 mirrors e conecta VCounter `$40-$7E` line-level; HCounter `$41-$7F` e Status read `$81-$BF` continuam `BlockUnresolved`.
- Fonte primária de referência para esse mapeamento: Sega Master System VDP documentation (EmulationResources/SMS Power), seção “VDP ports”; corroborada pelo mapa de I/O SMS em msemu docs. O comportamento de `$BF` lower bits permanece UNKNOWN.

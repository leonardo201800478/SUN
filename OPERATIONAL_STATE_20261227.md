# SUN V2 — Operational State — 27/12/2026

**Main:** `d4d9b86f2d4b86cf79154fe560b80d1011be8ba6`.
**PR #2157:** MERGED; PR HEAD `b8075a0afd6544f82362430846c3ca7a2a8adc9a`.
**CI pós-merge:** #52134070611 — SUCCESS no merge SHA exato.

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
- O runtime usa explicitamente `SMS1_NTSC_JAPAN` e o caminho de boot `ExplicitCompatibilityFirmwareBypass`; a seleção de firmware da GUI ainda não é consumida pela composição da sessão.
- A linha INT combinada do VDP é propagada ao latch INT do Z80 no despacho de fronteira de scanline. A leitura de status `$BF` e leituras de contadores H/V permanecem bloqueadas/não admitidas; não declarar a cadeia completa de acknowledge/clear validada.
- A GUI recebe eventos de teclado e atualiza o indicador visual, mas o snapshot de teclado ainda não é enviado à máquina. Leituras de controles `$DC/$DD` não estão implementadas.
- A PR #2159 implementa o decode/authorization PSG de `$40-$7F`, incluindo `$7E/$7F`, com commit CHRONOS; o N02 físico permanece separado. Noise rate 3 (clock Tone 2) continua `BlockUnresolved` até admissão da relação de fase; rates 0-2 e demais writes PSG seguem operacionais.
- O host de áudio atualmente integrado é WASAPI. CPAL 0.18.2 ainda precisa ser reconciliado com a arquitetura-alvo antes do aceite final.
- Não há ainda demonstração documentada de gameplay com ROM comercial. A sessão aberta pela GUI e a janela renderizada, isoladamente, não são critério de aceite.

## Snapshot e gates

`SmsMachineSnapshotV1` e `SmsRuntimeSnapshotV1` são process-local/in-memory. Não incluem codec persistente, rewind, ledger global CHRONOS, filas externas, PCM/host, WGPU/Slint ou estado do SO. **G5 PARTIAL/OPEN**.

## Unidade de produção em andamento

PR #2159 OPEN — branch: `feat/sms1-psg-software-io-compat-20261227`.
Escopo: admissão software-profile do PSG SN76489 na janela de escrita SMS1, roteamento pela transação existente e testes de decode, autorização, WAIT, CHRONOS e chunk invariance.
Estado antes do CI: IMPLEMENTED candidate; VALIDATED NOT RUN; MERGED NOT RUN.

## Próximas unidades

1. Validar/merge a unidade PSG acima e confirmar CI pós-merge.
2. Conectar teclado/controles ao backend; implementar reads $DC/$DD e estado ativo-baixo no snapshot.
3. Integrar firmware selecionado e resolver CPAL 0.18.2 como host de áudio-alvo.
4. Completar testes de integração de VDP/IRQ, frame atômico, presenter e saída de áudio. Manter $BF e H/V counters fail-closed até contrato/evidência próprios.
5. Executar teste manual somente quando ROM/BIOS locais autorizados estiverem disponíveis.

## Restrições

CHRONOS é autoridade temporal única; execução serial/determinística. Sem JIT, frame skipping, timing hacks, clocks independentes ou floats no núcleo temporal. Backend Rust contém toda a emulação; GUI apenas input/apresentação/SO. Perfil de software separado da identidade física; UNKNOWN e BlockUnresolved seletivos. PR #2050 HOLD. Não versionar ROMs/BIOS. SKIPPED nunca é PASS.

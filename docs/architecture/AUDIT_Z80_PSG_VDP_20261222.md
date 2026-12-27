> **Status:** AUDITORIA HISTÓRICA / SUPERSEDED como retrato de estado atual. Foi baseada na main de 22/12/2026 e seus números Z80/PSG/VDP não representam o estado atual. Para Z80, use `docs/z80/Z80_COMPLETION_TRACKING_PLAN_20261226.md`, `Z80_OPCODE_MATRIX_20261225.tsv` e `OPERATIONAL_STATE_20261227.md`. As seções de PSG/VDP permanecem evidência histórica do baseline auditado; revalidar antes de reutilizar qualquer status.

# SUN V2 — Auditoria Z80 / PSG / VDP — 22/12/2026

> **Objeto:** conteúdo de `main` em `de0a94ace0adb89992556eac99528e441ac26a54`, inspecionado no checkout da branch `audit/sun-v2-lacunas-20261222` (HEAD `7d756bfc1` + correções documentais; nenhum arquivo de `crates/z80-core`, `crates/sms-psg` ou `crates/sms-vdp` difere da base). A frente de I/O do usuário (PR #1985, `crates/host-io`: CPAL 0.18.2 + WGPU 30.0.2 + SDL3 0.23) **não está nesta árvore**; foi lida via `origin/feat/host-io-wgpu-cpal-sdl3-foundation-20261222` apenas para inventariar a interface esperada.
> **Método:** inspeção estática de código, testes e documentos de evidência. Sem `cargo test`/`clippy` nesta rodada (verdes já registrados no SHA-base pela auditoria anterior). FACT = evidência direta; INFERENCE = priorização proposta.
>
> **Atualização P0.1 — 22/12/2026:** o item P0 “workload executável + fixture smoke sintética” e o item P1 “matriz de cobertura Z80” desta auditoria foram executados pela PR #1987 (`crates/z80-core/tests/workload_fixture.rs` + `docs/sms/Z80_COVERAGE_MATRIX_20261222.md`): workload sintético SMS-like de 59 instruções concluídas e sonda de 256 bytes base + 256 segundos bytes ED com **212/44/0** (Implemented/UnsupportedOpcode/OtherError) na base e **7/249/0** no ED (somente `OUT (C),r`). Nenhum código de produção foi alterado; CB/DD/FD e HALT seguem `UnsupportedOpcode` explícito. Isso **não** mede cobertura de jogos reais nem aprova semântica/timing — apenas substitui a estimativa INFERENCE de ~40–47% por inventário executado. Ver seção 1.

## Resumo executivo

Os três núcleos são **device-local e deliberadamente parciais**, com fault/bloqueio explícito em vez de comportamento inventado — postura correta pelas instruções permanentes. O estado real é: **Z80** temporalmente explícito (M-cycles/T-states/snapshot por fase) com inventário executado de **212/256 opcodes base concluindo no fixture** e **7/256 segundos bytes ED** (`OUT (C),r`), **sem CB/DD/FD, sem bloco ED restante, sem interrupções operacionais** (estado existe, comportamento não); **PSG** digital validado com limitações, **sem PCM e sem write de produção** (porta 0x7F bloqueada fora de fixture); **VDP** Mode 4 192 linhas com portas/flags/IRQs lógicas implementadas, mas **sem I/O de produção, sem entrega de INT ao Z80 e sem raster autônomo** (fronteiras fornecidas pelo chamador). As três lacunas P0 convergem no mesmo ponto: **a integração de produção via CHRONOS (I/O + IRQ + raster/áudio)**, que é exatamente a frente de I/O iniciada pelo usuário. Nenhum dos três subsistemas sustenta gameplay ponta a ponta hoje — não por defeito de núcleo, mas por integração bloqueada por evidência (G2/G3).

---

## 1. Z80 (`crates/z80-core`)

### O que existe (FACT)

- **Modelo temporal por T-state:** uma ação persistente por fase, avançada por T-state concedido pelo CHRONOS; M1 com T1/T2/WAIT/T3/T4, opcode amostrado em T3, PC/R comitados em T4 (`lib.rs:1204-1355`). Refresh: endereço `(I:R')` preparado e R incrementado nos 7 bits baixos preservando o bit 7 (`lib.rs:1187-1199`); prefixo ED gera segundo M1 com novo refresh (`lib.rs:1333-1355`).
- **Completers separados** para M1, leitura/escrita de memória, leitura/escrita de I/O e ciclo interno (`lib.rs:1255, 2706, 2819, 2929, 3168`), com estados de execução suspensíveis (RelativeJump, Djnz, PushPreWrite etc., `lib.rs:1061-1076`). WAIT é observação do chamador validada por identidade/fase — TW automático, WAIT externo e WAIT de fixture permanecem distintos nos testes.
- **Instruções implementadas:** LD r↔r (exceto `(HL)`/HALT), `LD r,n`, `LD rr,nn`, `LD r,(HL)`/`LD (HL),r`, `LD A,(BC/DE/HL)`, `LD (BC/DE),A`, absolutas `(nn)`; ALU 8-bit completa (ADD/ADC/SUB/SBC/AND/XOR/OR/CP em registrador, `(HL)` e imediato, `lib.rs:4253-4300`); INC/DEC registrador, par 16-bit e `(HL)` RMW; `ADD HL,rr`; `JP nn/cc/(HL)`, `JR/DJNZ`, `CALL/RET`, `PUSH/POP` (4 pares); `IN A,(n)`, `OUT (n),A`, `ED OUT (C),r` (7 subopcodes); NOP com M1/refresh/boundary. **DJNZ/JR/CALL/RET/PUSH/POP/ALU A,n/INC-DEC 16-bit já existem** — não são lacuna.
- **Snapshot/restore versionado** com estado arquitetural completo + execução pendente; rejeita versões anterior/desconhecida; round-trips mid-M1, mid-WAIT, mid-CALL/RET e mid-RMW testados (`lib.rs:3366-3410`, testes `8597-9883`). WZ/Q são `Option` (None = UNKNOWN), preservados no snapshot.
- **82 testes** no `lib.rs` (suíte verde no SHA-base), incluindo bordas: wrap de PC/SP, exaustão de transaction-id antes de iniciar instrução, snapshot adulterado rejeitado.
- **Fixture de workload + matriz (PR #1987):** `crates/z80-core/tests/workload_fixture.rs` dirige o núcleo público T-state a T-state sobre RAM sintética; workload SMS-like conclui 59 instruções e a sonda classifica base **212 Implemented / 44 UnsupportedOpcode / 0 OtherError** e ED **7 / 249 / 0**. Matriz completa em `docs/sms/Z80_COVERAGE_MATRIX_20261222.md`. “Implemented” significa apenas conclusão neste harness (operandos `0x00`, flags zerados, sem WAIT externo/IRQ), não correção semântica completa nem timing de SMS.

### O que falta produzir (priorizado)

| Pri | Item | Evidência | Impacto / artefato concreto |
|---|---|---|---|
| **P0 ✅** | **Workload executável + fixture smoke sintética** — **CONCLUÍDO na PR #1987** | `crates/z80-core/tests/workload_fixture.rs`; matriz em `docs/sms/Z80_COVERAGE_MATRIX_20261222.md` (base 212/44/0; ED 7/249/0; workload 59 instruções) | Fixture sintética e matriz entregues. **Não** mede uso por jogos reais: trace de ROM/boot real continua pendente e só ele decide quais lacunas são P0 de gameplay. Não rodar ZEXDOC/ZEXALL antes dos pré-requisitos. |
| **P0** | **Interrupções operacionais:** INT maskable, EI (atraso de 1 instrução), DI, HALT/wake, acknowledge, RETI/RETN, IM0/1/2 | Estado existe (`architectural_state.rs:62-85`: IFF1/IFF2, IM, halted, ei_delay, linhas INT/NMI), mas `begin_instruction` inicia M1 direto (`lib.rs:1153-1201`) e ED só cobre `OUT (C),r` (`lib.rs:1358-1390`) | Jogos/rotinas com IRQ (VDP INT!) param ou rodam errado. Produzir: caminho de aceitação com ponto exato de amostragem + ack, fixtures de EI-delay/IFF/HALT-wake, snapshots antes/depois. Depende da entrega de INT do VDP (ver §3). |
| **P0** | **Restantes da base usados por jogos:** HALT, RST, EX/EXX, DAA, SCF/CCF e LD/ALU/saltos condicionais faltantes | Fora do dispatch (`lib.rs:1245-1255`); fault testado em `lib.rs:6350-6373` | RST é vetor de interrupção/chamadas comuns; EX/EXX aparecem em rotinas. Ordenar pelo trace do P0-workload, 1 instrução + testes discriminantes por vez. |
| **P0*** | **Bloco ED (LDIR/LDDR/CPIR/CPDR…) e indexados DD/FD `(IX/IY+d)`** — *condicional ao workload* | ED falha tudo exceto `OUT (C),r` (`lib.rs:1358-1390`); transição M1 só Base+ED (`lib.rs:1333-1355`); IX/IY existem no estado mas dispatch não usa; sem IXH/IYH | LDIR é cópia clássica de inicialização; indexação é comum em código de jogo. *Prioridade sobe para P0 se o trace mostrar uso. Produzir: implementação + fixture de loop/cópia/índice com flags/M-cycles/snapshot. Sem fallback silencioso para HL. |
| P1 | **Suíte de flags discriminante** por operação (S/Z/H/PV/N/C/F3/F5, CP, ADC/SBC, paridade × overflow, half-carry) | Cobertura seletiva (`lib.rs:8706-8780`); ALU em `alu8.rs` | Branch condicional errado sem falha óbvia. Produzir: tabelas que distingam cada flag; documentar dependência de Q/WZ como UNKNOWN. |
| P1 | **Exactly-once ponta a ponta** (bridge+adapter+ledger+dispositivo) sob retry/WAIT/restore | Core modela receipt/commit (`lib.rs:2929`); coordenação está em `z80-bus-adapter`/`z80-chronos-bridge` | Escrita duplicada/perdida em cartucho/periférico. Produzir: fixtures de commit com restore/retry; não inventar borda física de VDP/PSG. |
| P1 ✅ | **Matriz de cobertura Z80** — **CONCLUÍDA na PR #1987** (base + ED) | `docs/sms/Z80_COVERAGE_MATRIX_20261222.md`, gerada da sonda executável | Matriz base/ED entregue e reproduzível por `cargo test -p sun-z80-core --test workload_fixture`. CB/DD/FD constam como não suportados (prefixos base `CB/DD/FD` = `UnsupportedOpcode`). Reconciliação com o roadmap legado E4C–E9 segue como leitura histórica, sem transplante cego. |
| P2 | CB completo (BIT/RES/SET, shifts/rotates), ED restante, IM como instrução | CB/DD/FD = 0; ED = 7 subopcodes | Completude/diagnóstico, guiada por workload. |
| P2 | ZEXDOC/ZEXALL **depois** dos pré-requisitos semânticos | Instruções do projeto | Rodar agora = FAIL ruidoso sem diagnóstico. |
| P2 | Snapshot composto CPU+bridge/ledger+memória+VDP/PSG+IRQ (save-state SMS) | Snapshot local do core existe (`lib.rs:3366-3410`) | Replay determinístico completo (G2 BUS-A06). |

**Estimativa substituída por inventário (OBSERVATION, PR #1987):** 212 dos 256 opcodes base concluem no fixture (44 `UnsupportedOpcode` explícitos, 0 `OtherError`); CB/DD/FD zerados como prefixos; ED com 7 subopcodes (`OUT (C),r`). A estimativa anterior de ~40–47% está superseded. Contagem pouco importa — o que importa é o trace de jogos reais, ainda pendente.

---

## 2. PSG (`crates/sms-psg`)

### O que existe (FACT)

- **Core digital device-local** (`lib.rs:3-6`): 3 tons + ruído, latch/dado SN76489, `INPUT_CLOCK_DIVIDER=16`, snapshot V1 completo (períodos, contadores, atenuações, latch, fase do divisor, LFSR, 4 políticas) com validação pré-restore. `advance_input_clocks` preserva resto de fase e garante igualdade bulk × chunks em teste; `PsgAdvanceReport` expõe contagens (sem consumidor externo hoje).
- **Políticas explícitas e testadas nos dois ramos:** `ToneCounterWritePolicy` (default `PreserveCurrentCounter`), `NoiseDividerWritePolicy` (default `PreserveCurrentPhase`), `Tone2NoiseClockPolicy` (default **`BlockUnresolved`**; alternativa experimental não-default). `NoiseClockModel` tem variante única (observação SMS Power). Status consolidado: **PASS WITH LIMITATIONS** no core; máquina SMS parcial/bloqueada.
- **Integração:** `SmsMachine` avança o PSG por T-state via candidato confirmado pelo CHRONOS (1 clock/T-state no caminho integrado); erro de Tone-2 bloqueia antes do grant, sem mutação. **19 testes** na crate; workflows de benchmark/captura existentes.

### O que falta produzir (priorizado)

| Pri | Item | Evidência | Impacto / artefato concreto |
|---|---|---|---|
| **P0** | **Write de produção pela porta 0x7F + write admission** | `IoRead` → `IoReadDecodeUnresolved`; write PSG só em `#[cfg(test)]` com autorização de fixture; modo integrado bloqueia com `PsgWriteOrderingUnresolved` (`sms-machine/src/lib.rs:869-899`; `SMS_PSG_CHRONOS_TSTATE_INTEGRATION_001.md`) | Jogo não programa som em produção. Produzir: resolver de ordenação write-vs-clock por perfil + contrato de commit, com evidência. Manter `BlockUnresolved` até lá — é proteção, não bug. |
| **P0** | **Produtor de áudio/PCM + contrato com host-io** | Core expõe só níveis lógicos (`lib.rs:229-252`); sem formato/taxa/mixer/resampling; PR #1985 (CPAL) não tem quem alimente o ring buffer | Sem amostras, não há som de PSG. Produzir: contrato executável (forma/taxa/cadência/conversão p/ taxa CPAL, níveis/mixer) entre runtime e `host-io` — desenho é do projeto, aqui só a lacuna. |
| P1 | **Fechar UNKNOWNs de fase com evidência discriminante** | `PSG_SMS1_NOISE_PHASE_PROTOCOL_001.md` prescreve campanha (resultados UNKNOWN/NOT RUN); GEAR-005/006: ares × Gearsystem divergem (ex.: LFSR durante mute) | Pitch/timbre/onset e ruído podem divergir audivelmente. Produzir: execução dos casos do protocolo (fase Tone-2↔noise, divider em write/reset, período 0/1 no modo 3, avanço durante mute, edge por classe de registrador). |
| P1 | **Capturas PCM de referência** (PSG-PCM-001, planejado e não executado) | `GEAR005_006...md`: “Neither artifact contains captured PCM” | Sem PCM dourado, onset/polaridade/volume não são validáveis. Produzir: capturas com ROM/identidade/taxa/formato/alinhamento registrados. |
| P1 | **Perfil regional PAL/PAL-M** (clock absoluto) | PSG recebe clocks do chamador; PAL tem candidatos divergentes; PAL-M UNKNOWN p/ board alvo (`PSG_SMS1_001.md:107-114`) | Pitch/velocidade errados fora do NTSC. Não bloqueia NTSC inicial. |
| P2 | Vetores de referência como harness automatizado; separar benchmark (throughput) de correção funcional | `PSG_SMS1_REFERENCE_VECTORS.md` é documental; workflow atual mede só microbenchmark | Regressão silenciosa de pitch/noise. |

---

## 3. VDP (`crates/sms-vdp`)

### O que existe (FACT)

- **Core local completo no escopo device-local:** 11 registradores, VRAM 16KB/CRAM 32B, decode de portas (`0xBE/0xBF`, máscara `0xC0`), latch de controle em 2 bytes, read-ahead com buffer, incremento com wrap 14-bit, status destrutivo (limpa flags+latch), VCounter puro por região/altura (NTSC 192/224; PAL 192/224/240).
- **Sinais lógicos:** `on_scanline_boundary` decrementa/recarrega contador de linha (R10), sinaliza frame em `height+1`; IRQ lógica = (line pending ∧ R0.4) ∨ (frame pending ∧ R1.5); sprite overflow/collision calculados por linha e “colados” via `latch_sprite_scanline_status` (API separada, sem chamador automático no runtime).
- **Renderer Mode 4 (256×192):** name table, planos 4bpp com flips/bancos, scroll H/V, prioridade, backdrop; sprites 8×8/8×16 (limite 8/linha, terminação `$D0`, máscara de coluna, colisão por pixel opaco); paleta CRAM 2-bit → RGB8 (`00/55/AA/FF`, sem modelo DAC); tile-row cache + planar LUT validados contra renderer de referência. **74 testes.**
- **Integração:** `SmsRuntimeFrameAssembler` monta 192 linhas após boundaries CHRONOS fornecidos pelo chamador, em ordem/identidade validadas. Sem geração autônoma de raster, sem HPos/fase física (UNKNOWN declarado), sem pacing/publicação de host.

### O que falta produzir (priorizado)

| Pri | Item | Evidência | Impacto / artefato concreto |
|---|---|---|---|
| **P0** | **I/O de produção 0xBE/0xBF + entrega VDP INT → Z80** | Core local existe (`lib.rs:436-452`), mas `VDP_SMS1_001.md:70-86` declara produção e entrega INT não implementadas/bloqueadas | Jogos que usam portas ou esperam VINT/HINT não funcionam integrados. Produzir: rota de produção decode→operação→status/ack→linha INT→aceitação na CPU, com teste de máquina completa. **É o mesmo elo das interrupções do Z80 (§1-P0).** |
| **P0** | **Raster autônomo:** epoch de linha, razão de clocks, ordenação sub-linha (HPos) | `raster_dispatch.rs:181-269` exige boundary externo exato do chamador; `VDP_SMS1_001.md:55-68` | Sem produtor temporal, não há frame pacing real (16,67ms) nem splits. Produzir: evidência de perfil SMS1 escolhido + produtor CHRONOS + fixture ROM/diferencial ponta a ponta — sem importar HPos não validado. |
| **P0** | **Validação HINT/VINT ponta a ponta** (decremento R10, enable/disable, clear por leitura de status, sequência observável pela CPU) | Flags lógicas em `lib.rs:429-434, 549-609`; `VDP_OBSERVABLE_BOUNDARIES.md` classifica como prioridade alta | HINT é usado por jogos p/ splits/efeitos. Produzir: casos full-machine/ROM + doc classificada FACT/OBSERVATION/UNKNOWN. |
| P1 | **Latch automático de sprite status** no fluxo de runtime | `latch_sprite_scanline_status` sem chamador (`lib.rs:626-636`; `sprites.rs:1-5`) | Collision/overflow lidos pelo jogo podem nunca chegar ao status. Produzir: integração + teste de persistência sticky e leitura `$BF`. |
| P1 | **Alturas 224/240 e modos SG-1000 (0–3)** no renderer | Renderer só aceita Mode 4/192 (`render.rs:86-129`), embora VCounter suporte as alturas | Títulos nesses modos não renderizam. Produzir por perfil ASIC/modo, com casos diferenciais. (SG-1000 segue após estabilizar SMS, pelas instruções.) |
| P1 | **Efeitos intra-scanline** (writes no meio da linha: scroll/paleta/VRAM) | Renderer amostra estado estável pós-boundary (`render.rs:94-100`) | Raster effects/split scroll incorretos. Produzir: evidência ROM do primeiro boundary divergente antes de modelar por segmento. |
| P1 | **Sprite zoom horizontal** (hoje fail-closed: sprite intersectando bloqueia a linha) | `sprites.rs:78-81, 176-179` | Linha inteira some com zoom ligado. Produzir: regra por ROM/referência confiável + teste diferencial; manter BLOCKED até resolver. |
| P1 | **Contrato RGB→RGBA8/host-io** (canal/alpha/stride/ownership; buffer reutilizável em vez de alocação por frame) | `frame_rgb.rs:61-70` aloca `Vec`+`Box` por chamada; PR #1985 espera RGBA8 | Cópia/alocação por frame no caminho de apresentação. Produzir: integração + teste de contrato no checkout com `host-io`. |
| P2 | DAC analógico/overscan/borda; HCounter/leitura live de contadores | Paleta linear 2-bit declarada não-analógica (`palette.rs`) | Só com evidência/requisito próprio; não alegar saída analógica. |

---

## 4. Convergência: o elo que falta é um só

As três auditorias apontam para o mesmo gargalo — **integração de produção CHRONOS**: (i) decode/commit de I/O (Z80↔VDP 0xBE/0xBF, Z80→PSG 0x7F) hoje `BlockUnresolved`; (ii) entrega VDP INT → aceitação Z80 (com EI/HALT/RETI); (iii) produtor de raster e produtor de amostras de áudio alimentando `host-io`. A frente de I/O iniciada pelo usuário (PR #1985) ataca o lado host; o lado device (admission/ordenação/IRQ/raster) é o complemento necessário. Ordem sugerida de produção, por dependência:

1. ~~**Z80 workload/trace + matriz de cobertura**~~ — **fixture sintética + matriz concluídos na PR #1987**; trace de jogo/ROM real continua pendente (decide o que é P0 real nas instruções).
2. **Cadeia de interrupção ponta a ponta** (VDP INT → Z80 accept/ack/RETI + EI/HALT) com fixtures.
3. **I/O de produção** (0xBE/0xBF e 0x7F) com admission por evidência.
4. **Raster autônomo CHRONOS** + validação HINT/VINT.
5. **Contratos de saída** PSG→PCM→host-io e VDP RGB→RGBA→host-io.
6. UNKNOWNs de fase (PSG/VDP) e completude (CB/DD/FD/ED-bloco) guiados por evidência/jogos.

Nenhum item acima autoriza remover `BlockUnresolved` sem a evidência correspondente.


## Atualização de estado posterior — 2026-12-24

Esta auditoria é um retrato histórico do SHA e da árvore explicitados no
cabeçalho de 22/12/2026. Os itens abaixo atualizam somente o estado posterior
do PSG; não reescrevem as observações históricas nem promovem UNKNOWNs.

- **FACT:** `sun-sms-psg` contém atualmente 26 testes unitários (não 19 ou 21).
  O core digital e seu avanço algébrico permanecem device-local; o resultado
  dos testes comprova consistência do modelo implementado, não validação
  física independente.
- **FACT:** `sun-sms-machine`/`sun-sms-runtime` passaram a expor captura
  digital PSG limitada e alinhada às bordas de clock já comprometidas pelo
  CHRONOS, com timestamps virtuais. A captura não é PCM e não autoriza avanço
  temporal pelo host.
- **FACT:** `sun-sms-audio-dsp` fornece transferência digital→mono, mixer
  linear, resampler FIR racional e estágio opcional de condicionamento. O
  caminho de PCM continua dependente de parâmetros explicitamente fornecidos;
  não há perfil final de filtros/coefs ou equivalência PCM com Ares fechada.
- **FACT:** `sun-host-wasapi` e `sun-sms-audio-host` fornecem worker e
  adaptador WASAPI independentes. O desktop ainda não instancia uma sessão
  SMS/worker de áudio e `BackendCapabilities::audio_output` permanece
  `false`; portanto, não há áudio de gameplay ponta a ponta.
- **FACT:** a escrita de produção na porta PSG `$7F` permanece bloqueada
  por `PsgWriteOrderingUnresolved`. A existência de captura/DSP/host não
  remove esse bloqueio nem resolve a ordenação de I/O.
- **UNKNOWN preservados:** fase do ruído derivado de Tone 2, fase de divisor
  em escrita/reset, power-on universal, divergência GEAR-006 e PCM dourado.
  Os vetores de `PSG_SMS1_REFERENCE_VECTORS.md` continuam sendo vetores de
  modelo derivados, não capturas PCM físicas.

A atualização do DSP de 24/12 também introduz kernels staged de passagem única
para o pipeline PSG: cópias transacionais do resampler/filtro processam em
scratch privado, com commit somente após sucesso. As APIs públicas sem scratch
mantêm preflight para preservar sua garantia de não mutação parcial. A nova
API de mixer com scratch permite uma única passada aritmética e cópia final;
o mixer antigo sem scratch permanece como caminho atômico de conveniência.
Benchmarks seguem suspensos.

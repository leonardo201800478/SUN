> **SNAPSHOT HISTÓRICO — 20261220.** Este arquivo registra o estado da main no corte indicado. Foi supersedido pelo [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md); preservar os registros e SHAs abaixo como evidência histórica, não como status atual.

---

# SUN V2 — Estado operacional consolidado

**Atualizado em:** 2026-12-20
**Baseline de `main` para este addendum (após PR #1908):** `7a05f94b06dff795d879dba30ae98d2ec8f65ddb`
**Baseline de código integrado pela PR #1898:** `46320d7b106accf15fd7f473ea8d6eac4d09d730`
**Modelo:** R5 aprovado — Modelo F, execução serial, CHRONOS como autoridade temporal única.

## 1. Merges e validação

### PR #1897 — reconciliação pós-merge
- Merge SHA: `6a9f1151ceaa30b0f3a45187a85fbd47a38ccdc8`.
- CI pós-merge #15253 / run `50584688299`: SUCCESS no merge SHA.
- Atualizou `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md` e `WORK_STATE.md` para refletir PRs #1894–#1896.

### PR #1898 — Z80-T1: caminhos de dados absolutos
- HEAD final validado: `fe376465d254187fd12ce747f4c679512e06dc25`.
- Merge por squash: `46320d7b106accf15fd7f473ea8d6eac4d09d730`.
- CI pré-merge #15256 / run `50585129905`: SUCCESS no HEAD exato.
- R4 bus adversarial probes #300 / run `50585129897`: SUCCESS.
- CI pós-merge #15257 / run `50585281383`: SUCCESS no merge SHA exato.
- Jobs aplicáveis PASS: V2 change-impact classification; Windows Rust workspace (fmt, Clippy, testes e Release); Linux A08-5; documentação; R3 exact-source; quality aggregate. Jobs condicionais SKIPPED não foram contados como PASS.

### PR #1899 — reconciliação dos cabeçalhos operacionais
- Merge SHA: `79df4b2811dac77ab87744ab68b69e3617cfa53e`.
- CI pós-merge #15260 / run `50585757792`: SUCCESS no merge SHA.
- Alteração exclusivamente documental; não mudou o baseline de código da PR #1898.

### PR #1901 — avanço digital PSG/CHRONOS (MERGED)
- PR HEAD: `22ccd7c46eae11f0fc60e2e9ccd22f8f07c966da`; squash merge SHA: `5d2d117a0ad731d398630fc547b7587e92e61b3e`.
- CI pré-merge #50629725074 SUCCESS no HEAD exato; CI pós-merge #50629978561 SUCCESS no merge SHA exato.
- Windows Rust workspace: fmt, Clippy `-D warnings`, 481 testes e Release PASS. Linux A08-5, R3 exact-source, higiene documental, change-impact e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS.
- `SmsMachine::step_sms_tstate` e `run_sms_until` avançam o PSG um input clock por ciclo Z80 efetivamente transcorrido sob CHRONOS, incluindo uma borda alcançada com grant da CPU retido por endpoint. A fase inicial permanece explícita.
- Isso é avanço digital parcial, não runtime SMS completo. VDP, production I/O, PCM, frame, mapper, IRQ runtime, gameplay e snapshot/replay composto permanecem fora de escopo. Nenhum gate foi promovido.

### PR #1903 — SMS1 Mode 4 background scanline renderer (MERGED)
- PR HEAD: `f04afec5bed5992e5c6b04fb9a9aab42438217de`; squash merge SHA: `a80212e7540c6bcd86ee596c33898b92b3590d3a`.
- CI pré-merge #50632526431 SUCCESS no HEAD exato; CI pós-merge #50632787558 SUCCESS no merge SHA exato.
- Windows Rust workspace: fmt, Clippy `-D warnings`, 495 testes e Release PASS. Linux A08-5, V2 change-impact, `git diff --check`, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS.
- Adiciona renderer puro de background SMS1 Mode 4 para 192 linhas: 256 pixels, tilemap/bitplanes, palette, flips, prioridade, R2 row mask, R3/R4 address masks, scroll e locks.
- VScroll já latched é fornecido explicitamente; o renderer não avança clocks nem modifica VDP/snapshot/status. Output é CRAM index, não RGB.
- Sprites, composição, raster timing, writes mid-scanline, H/V counters, frame publication e gameplay permanecem fora desta PR. Nenhum gate foi promovido.

### PR #1904 — SMS1 Mode 4 sprite scanline renderer (MERGED)
- PR HEAD: `d9c127186a41f698b3433429c4c17f8c4017fa09`; squash merge SHA: `4f3ef234c05038fcb9df8c52fe6295b6f4e27a06`.
- CI pré-merge #15305 / run `50636803215` SUCCESS no HEAD exato; CI pós-merge #15306 / run `50637002665` SUCCESS no merge SHA exato.
- fmt, Clippy `-D warnings`, testes workspace, Release, Linux A08-5, V2 change-impact, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS.
- Adiciona renderer puro de sprites SMS1 Mode 4/192 linhas e compositor com o background; 16 testes sintéticos cobrem 8x8/8x16, transparência, prioridade SAT, collision/overflow, terminador/wrap Y, shift/mask, R5/R6, zoom e composição.
- Retorna flags collision/overflow e palette indices sem mutar status, snapshot ou tempo. Não implementa avaliação temporal do próximo scanline, fetch phases, H/V timing, writes mid-scanline, frame, RGB, I/O ou gameplay.
- Nenhum gate foi promovido. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN.

### PR #1907 — BUS-A08 A08-6: atomic watermark ledger (MERGED)
- PR HEAD final revisado: `1005c50f0b2b30c1557871e49ca6c54cad05fab4`; squash merge SHA: `87151b528b5c1d4e366e75a8755384535a832557`.
- CI pré-merge #15330 / run `50640644532` SUCCESS no HEAD exato; CI pós-merge #15331 / run `50640814898` SUCCESS no merge SHA.
- Windows x64 fmt, Clippy `-D warnings`, testes workspace e Release; Linux A08-5 canonical byte/digest; V2 change-impact, documentation patch hygiene, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS.
- A08-6 exige `VerifiedAdmissionProfile` com profile key, timeline e conjunto exato de participantes compatíveis com o candidate; valida conversões de timeline; reexecuta o preflight A08-4 em toda publicação; recalcula o digest A08-5; aplica monotonicidade e só então faz uma atribuição final no ledger.
- Reutiliza o `VerifiedWatermark` existente; o digest A08-5 fica vinculado ao campo de provenance. 14 testes sintéticos cobrem W ausente, publicação válida, bloqueios, idempotência, refresh em target igual, regressão, precedência, avanço e mismatches.
- O issuer de closure e o admission registry de produção continuam vazios. Nenhum W de produção é publicado/consumido; nenhum dispositivo ou operação é desbloqueado. Não há dispatcher global nem integração SMS.
- A08-1..A08-6 integrados. A08-7 permanece DEFERRED até BUS-A06/G5; snapshot/replay composto não é reivindicado. G2 continua PARTIAL/OPEN; G3 IN PROGRESS; nenhum gate promovido.

### Clock profile evidence addendum — 20/12/2026
- O service manual citado no audit registra VDP input em 10.738635 MHz ±100 Hz e Z80 em 3.579545 MHz ±30 Hz; a relação nominal VDP-input/Z80 é 3:1 somente para aquele perfil/revisão.
- A discussão de medição de hardware do SMS Power reporta pixel clock do VDP em metade do input, 342 pixels/linha, 684 ciclos do clock mestre/linha e 228 Z80 T-states/linha. A relação pixel/Z80 resultante é 3:2. Classificação: OBSERVATION, não medição da unidade MK-2000 candidata.
- SMS Power documenta PSG input nominal igual ao Z80 e divisor interno /16. O código atual `SmsMachine::run_sms_until`/`step_sms_tstate` avança um PSG input clock por Z80 edge concedida; `SmsPsg` mantém o remainder /16. Isso é o modelo de software atual, não prova de fase/reset física.
- `SmsMachine` não avança VDP; `SmsVdp::on_scanline_boundary` continua caller-owned e lógico. Não há VDP raster clock, H-counter sampling phase ou tie-order contract instalado.
- Fase VDP/Z80, pixel phase, line-start epoch, reset alignment, clock específico da placa MK-2000, revisão interna de silício e PAL/PAL-M continuam UNKNOWN. Não alterar runtime nem criar default de fase.
- **Decisão:** próximo incremento temporal depende de evidência específica do profile para phase/epoch/reset e ordenação causal; sem isso, VDP stepping permanece bloqueado. Nenhum gate promovido.

### PR #1910 — pure VCounter sequence mapping (MERGED)
- PR HEAD validado: `572d6b8e4b088f45d1fc38255b9067d27c1274e5`; squash merge SHA: `5b5d6de74d80343622f59eaf61bdd8f5c0639943`.
- CI #15340 / run `50643284230` SUCCESS no HEAD exato: Windows x64 fmt, Clippy `-D warnings`, workspace tests e Release; V2 change-impact, documentation patch hygiene, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED permanecem não executados.
- Adicionado `VdpRegion::{Ntsc, Pal}` e `v_counter_value_for_scanline(region, display_height, display_line_index)`, função pura baseada na tabela SMS Power Scanline Counter.
- Cobertura: NTSC 192/224 e PAL 192/224/240; NTSC 240 retorna UnsupportedRegionMode; PAL-M não é representado; índices fora de 262/313 linhas são rejeitados. Quatro novos testes.
- Não adiciona scanline/frame state, live VCounter port read, HCounter/TH latch, clock, raster stepping ou integração com `SmsMachine`/CHRONOS. A linha atual e o instante de leitura permanecem UNKNOWN.
- Classificação da sequência: OBSERVATION. Nenhum gate promovido; `BlockUnresolved` preservado.

## 2. Z80-T1 — cobertura integrada

**FACT:** os quatro opcodes abaixo já existiam no `z80-core`; esta fatia não alterou decoder nem semântica:
- `LD (nn),HL` (0x22)
- `LD HL,(nn)` (0x2A)
- `LD A,(nn)` (0x3A)
- `LD (nn),A` (0x32)

**OBSERVATION:** a PR #1898 adicionou:
- `swl_10_absolute_data_path_runs_through_chronos`: sequência sintética `LD HL,nn` + os quatro opcodes absolutos, endereços C000–C002 na RAM de sistema SMS habilitada, ordem little-endian, estado CPU/memória, adapter sem request pendente e snapshots VDP/PSG inalterados. Total de 68 T-states no clock sintético 1:1.
- `swl_10_absolute_word_store_wait_resumes_same_write_once`: WAIT na escrita baixa de `LD (nn),HL`; identidade de transação preservada, memória sem alteração antes da liberação, uma fronteira de commit para C000 e estado final CPU/RAM/terminal igual ao caminho sem WAIT (17T contra 16T).
- `absolute_data_transfer_requests_round_trip_snapshots`: round-trip de snapshots CPU-local em cada request absoluto pendente para as quatro instruções.
- Matriz SWL-10 e registros de WORK_STATE/ROADMAP atualizados.

**Limites da evidência:** são testes sintéticos de software. Não representam timing físico, clock profile, microtiming, compatibilidade de ROM comercial, gameplay nem snapshot/replay composto SmsMachine+adapter. Nenhuma ROM/BIOS foi adicionada.

## 3. Estado técnico vigente

### Execução e memória
- CHRONOS permanece a autoridade temporal única; execução serial.
- `SmsMachine::step_instruction` e `run_cpu_until` compartilham continuação e retenção de WAIT já integradas.
- O caminho CPU/CHRONOS pode usar a memória SMS explicitamente habilitada, conforme os testes por workload.
- Não declarar runtime SMS executável ou gameplay compatibility com base na cobertura sintética.

### I/O, mapper e identidade de hardware
- Production `IoRead`/`IoWrite` permanecem `BlockUnresolved`.
- Registries BUS-A07 de produção permanecem vazios.
- Nove dimensões de `SmsHardwareProfileIdentity` são obrigatórias; máscara de sete dimensões rejeitada.
- N02 mantém apenas o contrato software-visible aceito; `CompletedIoWriteOperation` não é edge física.

### VDP, PSG e snapshot
- O VDP possui renderers puros de background e sprites SMS1 Mode 4/192 linhas, com compositor por scanline, sem avanço de clocks sob CHRONOS; avaliação temporal do próximo scanline, raster timing, H/V counters e writes mid-scanline permanecem UNKNOWN/não implementados.
- O PSG possui avanço digital parcial somente pelo caminho explícito `step_sms_tstate`/`run_sms_until`, um input clock por ciclo Z80 efetivamente transcorrido. A relação 1:1 é OBSERVATION; frequência regional, reset físico e fase inicial não são inferidos.
- `step_tstate`/`run_cpu_until` permanecem drivers CPU-only; o caminho PSG integrado não habilita writes de produção.
- `BlockUnresolved` permanece para Tone-2-derived noise e para production IoRead/IoWrite; a ordem write-versus-PSG-clock continua UNKNOWN.
- Snapshot VDP é device-local; não equivale a snapshot/replay composto da máquina.
- Não há PCM, mixer, frame publication, mapper, IRQ runtime ou gameplay.

## 4. Gates

| Gate | Estado | Nota |
|---|---|---|
| G0 | PASS | Governança/arquitetura aprovada. |
| G1 | DEFERRED | Aguarda runtime SMS executável. |
| G2 | PARTIAL / OPEN | Cobertura e integração ainda parciais. |
| G3 | IN PROGRESS | Ainda não há runtime SMS integrado e executável. |
| G4–G7 | NOT RUN | Não promover por compilação ou testes sintéticos. |

Nenhuma das PRs #1897–#1903 promoveu gate.

## 5. Próxima seleção

**Nenhuma próxima família Z80 está selecionada.** SWL-10 conclui a integração dos caminhos absolutos que já existiam; não é evidência de demanda real por outra família. A matriz SWL é um instrumento de regressão, não um perfil representativo de jogos. A seleção seguinte exige:
1. workload de software permitido ou trace aceito demonstrando demanda real;
2. contrato completo de semântica, flags, M-cycles/T-states, operandos, bus actions, WAIT e snapshot;
3. classificação FACT/OBSERVATION/HYPOTHESIS/UNKNOWN dos boundaries;
4. integração possível sem I/O, mapper, IRQ ou clocks de dispositivos ainda bloqueados;
5. slice isolada com testes por subsistema e negativos;
6. PR serial, checks aplicáveis PASS no HEAD, revisão técnica e CI pós-merge SUCCESS no merge SHA antes da PR seguinte.

ADC/SBC HL,ss permanece sem autorização para retomada. Não selecionar CALL cc/RET cc, RST, HALT, EI/DI, IRQ/NMI ou indexed forms por conveniência. Se faltar qualquer critério, manter NOT SELECTED / BLOCKED.

## 6. Próximos limites de hardware

A evidência física do candidato MK-2000 continua insuficiente: zero dos nove campos de identidade foram aceitos para uma unidade física; silicon revision, clock profile e active BIOS state permanecem UNKNOWN. Não criar `SMS-TIME-001` nem integrar clocks VDP/PSG com parâmetros presumidos. SG-1000 somente após estabilização SMS.

## 7. Vocabulário de evidência

- **FACT:** estado do repositório e contratos documentados dos quatro opcodes já existentes.
- **OBSERVATION:** resultados dos testes SWL-10 e do avanço digital parcial PSG/CHRONOS na PR #1901; não demonstram timing físico nem compatibilidade de jogos.
- **HYPOTHESIS:** qualquer extrapolação dos fixtures para distribuição de opcodes em jogos — não aceita como demanda.
- **UNKNOWN:** timing físico, perfil de clock, edge/fase/epoch e compatibilidade geral ainda não demonstrados.

Preservar UNKNOWNs e `BlockUnresolved`; nunca versionar ROMs ou BIOS.

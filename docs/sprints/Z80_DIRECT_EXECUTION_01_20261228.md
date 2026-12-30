> **ARQUIVO DE SPRINT — histórico de execução.** Este documento reúne checkpoints de branches/HEADs de 28–30/12 e vários estados “PENDING” que foram superados. A PR #2223 fechou F1 limitada com composição real SMS/CHRONOS/Bus; F2 permanece trabalho distinto. Não usar os checkpoints de branch abaixo como status atual da main. Consulte [estado operacional](../../OPERATIONAL_STATE_20261230.md) e [rastreamento Z80](../z80/Z80_COMPLETION_TRACKING_PLAN_20261226.md).

---

## Checkpoint operacional — 30/12/2026 (F2 DD/FD half-register direct dispatch — validação pendente)

- Base confirmada: `main` SHA `48a51db4ee8cc7e27c0a3b04a774584943a2c3b1`; branch `feat/z80-indexed-half-register-direct-dispatch-01` criada a partir dessa base.
- Nova unidade: `execute/index.rs` passa a possuir o dispatch CPU-local de transferências entre registradores de 8 bits com substituição IXH/IXL ou IYH/IYL, ALU A,r com operandos indexados e INC/DEC de metade de IX/IY.
- O caminho normal chama o executor depois do M1 T4 SAMPLE. O módulo valida prefixo DD/FD, opcode amostrado, fase, PC e identidades transacionais; aplica efeitos CPU-local e publica a fronteira prefixada.
- As operações indexadas com memória, deslocamento, WAIT, SAMPLE/COMMIT, PUSH/POP, EX (SP), IX/IY, LD IX/IY,nn, ADD IX/IY,rr e temporização permanecem no caminho tipado existente. Nenhum timing, transação ou fase física foi alterado.
- Testes novos cobrem IX e IY, transferências, ALU, INC/DEC e rejeição atômica de contexto inválido. A validação local e CI deste HEAD ainda estão PENDING; esta unidade não fecha F2.
- HEAD candidato inicial após implementação: `785a72066bdef8efe4f45a673f116a93defadf11`.

---

## Checkpoint operacional — 29/12/2026 (PR #2218 integrada; BASE direct executor em implementação)

- `main` confirmado após PR #2218: `dbc73d9d94cbdc762a8aa2037ff090617740d133`; PR #2218 MERGED por squash a partir do HEAD validado `4df59886caa77227675d6760962f47c11c7a482a`.
- CI da PR #2218: SUCCESS no HEAD exato. Rustfmt, Clippy workspace/Z80, testes workspace/Z80, SMS targeted, Release, A08-5, R3 exact-source, R4 adversarial, change-impact e higiene documental = PASS. A primeira execução teve Rustfmt e unused-import FAIL; ambas corrigidas no mesmo branch e revalidadas. Jobs condicionais SKIPPED não são PASS.
- CI pós-merge #2218: workflow #52517671740 foi iniciado no SHA `dbc73d9d94cbdc762a8aa2037ff090617740d133`; conclusão ainda PENDING nesta atualização.
- PR #2218 transferiu ED `IN r,(C)`/`OUT (C),r` e aliases 0x70/0x71 para `execute/ed.rs`, preparando estados tipados reais `IoRead`/`IoWrite`; WAIT, SAMPLE/COMMIT, receipts, snapshots e bus adapter permanecem no caminho existente.
- Próxima unidade em `feat/z80-base-register-direct-dispatch-01`: introduzir `execute::base::dispatch_m1_t4` com propriedade de despacho para JR/JR cc, LD r,r', INC/DEC r e ALU A,r. O módulo executa efeitos CPU-local e prepara o displacement read tipado para branches; operações com memória continuam no sequenciador/bus existente.
- Testes novos cobrem LD B,C, INC B, ADD A,C, preparação de JR NZ, rejeição de operandos memory e rejeição atômica de contexto M1 inválido. O fluxo normal chama o executor BASE; os blocos inline correspondentes foram removidos.
- F1 permanece IN PROGRESS: a fatia agora inclui BASE, CB, ED aritmético/NEG e ED register I/O. Ainda falta consolidar cursor/horizonte, demonstrar composição causal real com CHRONOS/Bus e fechar os critérios de aceite da Fase 1. Sem alegação de gameplay ou ganho de desempenho.
- E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

## Checkpoint operacional — 29/12/2026 (PR #2217 integrada; ED register I/O em implementação)

- `main` confirmado após PR #2217: `2525e3554a8669d9142e6827d0051c1788ea771c`; PR #2217 MERGED por squash a partir do HEAD validado `f78b01b82c9714192ae0e422e641bafe8b8a24e0`.
- CI da PR #2217: SUCCESS no HEAD exato. Rustfmt, Clippy workspace, testes workspace, Z80 direcionado, SMS, Release, A08-5, R3 exact-source, change-impact e documentação = PASS; R4 bus adversarial probes = SUCCESS. Jobs condicionais SKIPPED não são PASS. CI pós-merge ainda não foi publicado na última consulta.
- PR #2217 transferiu os oito aliases ED NEG para `execute/ed.rs`; a ALU existente calcula A/F e o executor publica o estado na fronteira já existente após M1. Sem T-state, transação ou clock adicional.
- Próxima unidade em `feat/z80-ed-io-register-direct-dispatch-01`: transferir ED `IN r,(C)` e `OUT (C),r`, incluindo aliases `IN (C)`/`OUT (C),0`, para o dispatcher ED especializado.
- O novo dispatcher valida o subopcode amostrado, contexto M1, PC e transaction IDs; captura o endereço BC e o dado de saída; prepara os estados tipados reais `IoRead`/`IoWrite`. A execução física/temporal da operação permanece nos ciclos I/O existentes, com WAIT, SAMPLE/COMMIT, receipt, snapshot e replay inalterados.
- Testes novos verificam as sete codificações de IN, sete de OUT, aliases 0x70/0x71, contexto Q/WZ/flags, endereço/dados e rejeição atômica de opcode/contexto inválidos. Testes integrados preexistentes cobrem doze T-states, WAIT automático/externo, SAMPLE/COMMIT, snapshots e retomada.
- HEAD candidato desta branch: validação pendente; F1 permanece IN PROGRESS. A fatia direta já inclui BASE, CB, ED aritmético/NEG e agora a preparação tipada de I/O; ainda falta fechar a cobertura mínima de cursor/horizonte e provar a composição com o caminho real CHRONOS/Bus no aceite F1.
- Sem alegação de gameplay ou ganho de desempenho. E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

## Checkpoint operacional — 29/12/2026 (PR #2216 integrada; ED NEG em implementação)

- `main` confirmado: `9b3e152216456a7c0066a700d765703252ca00f3`; PR #2216 MERGED por squash a partir do HEAD validado `5c31a771e3daeb0517eaf3892a769211cdcea806`.
- CI pós-merge #52513069993: SUCCESS no SHA `9b3e152216456a7c0066a700d765703252ca00f3`. Windows workspace regression, Windows Release build, Rust quality/unit regression, SMS targeted regression, A08-5, R3 exact-source, documentation hygiene e change-impact = PASS. Jobs condicionais SKIPPED permanecem distintos de PASS.
- PR #2216 transferiu ED `ADC HL,rr`/`SBC HL,rr` para `execute/ed.rs`: dispatcher validado após M1 SAMPLE, cursor `InternalTState` retomável, commit HL/flags/WZ no T11; sete T-states e transações existentes preservados.
- Próxima unidade em `feat/z80-ed-neg-direct-dispatch-01`: transferir os oito aliases ED NEG (`44,4C,54,5C,64,6C,74,7C`) do bloco inline de `complete_m1_t4` para o executor ED. A operação permanece CPU-local, sem introduzir novo T-state nem alterar os dois M1s já existentes.
- O executor ED valida prefixo/fase/opcode/PC/identidade transacional, aplica a operação ALU e publica A/flags/PC/R na fronteira já existente. Testes novos cobrem todos os oito aliases × 256 valores de A, flags independentes, IFF preservados, fronteira, opcode fora da família e rejeição atômica de contexto inválido. Testes integrados existentes cobrem WAIT M1, R, snapshots e execução particionada.
- HEAD candidato desta branch: `489f6dda0862f8e197cf237bdfc5cea01bde19ea`; CI ainda PENDING. F1 permanece IN PROGRESS: cursor geral e integração de famílias/fluxo normal ainda não concluídos.
- Sem alegação de gameplay ou ganho de desempenho. E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

## Checkpoint operacional — 29/12/2026 (PR #2215 integrada; unidade ED em implementação)

- `main` confirmado após PR #2215: `7eda7b39dfa6124de3d0d9ac33325f0b30508eb3`; PR #2215 MERGED por squash a partir do HEAD validado `93b3ac27be64f9347974a56ccbfc31f89fd75279`.
- CI pós-merge #52510928305: SUCCESS no merge SHA `7eda7b39dfa6124de3d0d9ac33325f0b30508eb3`. Windows Rust workspace regression, Windows Release build, SMS Z80 package, Linux A08-5, R3 exact-source, Rust quality/unit regression, documentation patch hygiene e change-impact = PASS. Jobs condicionais reportados SKIPPED não são contabilizados como PASS.
- Próxima unidade em `feat/z80-ed-adc-sbc-direct-dispatch-01`: transferir a família ED `ADC HL,rr`/`SBC HL,rr` (oito encodings) do bloco inline de `complete_m1_t4` para `execute/ed.rs`.
- O dispatcher recebe somente o subopcode ED já amostrado em M1 T4, valida prefixo/fase/identidade da transação e prepara a continuação `InternalTState`. O módulo `execute/ed.rs` também avança a continuação específica e realiza o commit de HL/flags/WZ exatamente em T11; `complete_internal_tstate` permanece a interface de concessão/consumo de T-state e delega esta família ao executor ED. WAIT do M1 e identidade das transações permanecem preservados; não há mudança temporal ou de barramento.
- Testes novos no módulo cobrem os oito encodings/pairs, cursor retomável com snapshot/restore, opcode fora da família sem mutação e rejeição atômica de identidade transacional divergente. O teste integrado preexistente percorre os sete T-states, compara vetores independentes, verifica publicação somente em T11 e restaura snapshots em todas as fases. Validação desta branch ainda PENDING.
- F1 permanece IN PROGRESS: esta é uma transferência real de responsabilidade de dispatch de família, não a conclusão do executor direto, do cursor geral, nem da migração do fluxo normal.
- Sem alegação de gameplay ou ganho de desempenho. E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

# Checkpoint operacional — 29/12/2026 (após PR #2214)

- Main confirmado: `6c7f3297009cb8345e7af2401fd5031366219e5e`; PR #2214 integrada por squash.
- PR #2214: dispatch BASE para `LD HL,(nn)` (0x2A) e `LD (nn),HL` (0x22), com captura do valor HL para store. CI no HEAD `059451685f07838bda2fb1aa89cd7726735a068b`: Rustfmt, Clippy, workspace tests, Z80 tests, SMS regression, Release, A08-5, R3, R4, hygiene e benchmark PASS. CI pós-merge: NOT RUN.
- PR #2215 em preparação: dispatch BASE da decisão de fluxo relativo `JR e` (0x18) e `JR cc,e` (0x20/0x28/0x30/0x38). O dispatcher classifica condição a partir do opcode e flags amostrados, sem mutação.
- O sequenciador permanece responsável pelo fetch do displacement, transação, WAIT, SAMPLE/COMMIT, PC/R, cálculo e commit no ciclo interno, fronteira e snapshot. A PR não altera timing nem reivindica fase física não documentada.
- F1 segue IN PROGRESS: ainda faltam executor direto real, cursor geral retomável, integração de famílias e equivalência diferencial ampla. Extrações de dispatch não são critério suficiente para concluir F1.
- Nenhum benchmark de protótipo é evidência de throughput do executor de produção ou gameplay.

---

## Checkpoint operacional — 29/12/2026

- Main confirmado após PR #2213: `ef09fafafc0ad68b0c02c1a6bd2a9bce9ee65c43`.
- PRs #2210–#2213 integradas; #2213 moveu `LD A,(nn)`/`LD (nn),A` para dispatch BASE. CI da PR PASS no HEAD `5c4aa26b10385cc67367857012cbbb4bff502edb`; CI pós-merge: NOT RUN.
- F1 permanece IN PROGRESS: dispatch BASE incremental não é o executor direto completo; cursor geral retomável e migração do fluxo normal ainda pendentes.
- Próxima fatia em implementação: dispatch CPU-local de `LD HL,(nn)` e `LD (nn),HL`, preservando no sequenciador os fetches, transações reais, WAIT, SAMPLE/COMMIT, PC/R, timestamps e snapshot.
- CI da PR #2213: workspace Rust, componentes SMS, Release e A08-5 PASS; R4 PASS; R3 e higiene documental SKIPPED por não aplicabilidade. Pós-merge NOT RUN.
- Nenhum ganho de desempenho, equivalência integral ou gameplay é declarado.

# SUN-Z80-DIRECT-01 — Execução direta por instrução e recuperação funcional do SMS

## Histórico do checkpoint anterior à integração das PRs #2212–#2213

O checkpoint que segue foi supersedido pelas integrações #2212 e #2213. O estado atual está registrado no checkpoint operacional no início deste arquivo.


**Substitui integralmente:** SMS-FUNCTIONAL-01 (plano anterior em `SMS_FUNCTIONAL_01_20261227.md`).
**Data da revisão:** 2026-12-28
**PR tracker:** #2198 — acompanhamento e governança.
**Escopo de produção:** Z80 V2 → CHRONOS/Bus → máquina SMS1 NTSC Japão → VDP/PSG → áudio/vídeo → gameplay real.
**Estado inicial:** arquitetura nova especificada; implementação de produção ainda NÃO iniciada por este plano.
**Regra:** IMPLEMENTED, VALIDATED, MERGED e GAMEPLAY-VALIDATED são estados distintos.

## 1. Objetivo final

Substituir o caminho de execução atual do Z80 por um executor direto por instrução, integrado aos contratos reais de CHRONOS e Bus, e conduzir essa implementação até uma sessão SMS funcional com software real: boot, configuração do VDP, frames completos apresentados, áudio PSG audível e contínuo, controles responsivos e execução determinística.

O executor final pertence ao crate existente `crates/z80-core`. Não criar um segundo crate Z80 de produção nem manter duas arquiteturas concorrentes. O protótipo isolado `benchmarks/sms-runtime/src/batch_prototype.rs` é exclusivamente benchmark exploratório e não é código de produção, não substitui o core, não prova equivalência e não pode ser promovido por copiar seu resultado.

## 2. Regras arquiteturais obrigatórias

### 2.1 Autoridade e limites

- CHRONOS é a única autoridade do tempo virtual; execução serial e determinística.
- Backend Rust contém CPU, ALU, registradores, memória, barramento, mapper, VDP, PSG/FM, IRQ/NMI, snapshots, replay e tempo virtual.
- GUI Slint 1.18.x / WGPU 30.x (Vulkan no Windows x64) cuida apenas de interface, input, apresentação e integração com SO. Nunca executa instruções, avança ciclos ou agenda eventos de hardware.
- Host de áudio entrega PCM; não define clocks ou timestamps virtuais.
- Sem JIT, frame skipping, timing hacks, floats no núcleo temporal, clocks independentes ou atalhos que removam eventos observáveis.
- Não inventar M-cycles, fases físicas, WAIT interno ou causalidade sem evidência documental/diferencial.
- V1 em `legacy/v1/` é somente referência comportamental, vetores e comparação. Nunca importar, compilar, testar como arquitetura ativa ou criar dependência de produção a partir dela.

### 2.2 Perfil de compatibilidade e fail-closed seletivo

- O perfil de software admitido continua separado da identidade física de nove campos.
- No perfil autorizado, implementar e executar as operações admitidas; não manter bloqueios artificiais.
- Preservar `BlockUnresolved` e UNKNOWNs para hardware/perfis não admitidos, bits/revisões sem contrato, operações realmente não suportadas e chamadas sem autorização.
- No-Intro DAT é auxiliar de identificação/metadados e seleção regional preferencial; nunca whitelist, bloqueio de ROM ou autorização de execução.
- ROM desconhecida, hack, tradução e homebrew continuam elegíveis quando mapper/hardware forem tecnicamente suportados.
- Nunca versionar ROMs, BIOS ou dumps protegidos.

## 3. Arquitetura de destino do Z80

O trabalho ocorre dentro de `crates/z80-core`, reorganizando os módulos atuais de forma incremental e preservando contratos públicos quando possível. A estrutura abaixo é o destino lógico; criar módulos somente quando receberem implementação/testes reais, sem arquivos vazios ou stubs mortos.

```text
crates/z80-core/
├── Cargo.toml
├── README.md
├── src/
│   ├── lib.rs
│   ├── state/
│   │   ├── mod.rs
│   │   ├── registers.rs
│   │   ├── flags.rs
│   │   ├── alternate.rs
│   │   ├── index.rs
│   │   ├── interrupt.rs
│   │   └── snapshot.rs
│   ├── decode/
│   │   ├── mod.rs
│   │   ├── prefix.rs
│   │   ├── base.rs
│   │   ├── cb.rs
│   │   ├── ed.rs
│   │   ├── dd.rs
│   │   ├── fd.rs
│   │   ├── ddcb.rs
│   │   └── fdcb.rs
│   ├── execute/
│   │   ├── mod.rs
│   │   ├── engine.rs
│   │   ├── dispatch.rs
│   │   ├── base.rs
│   │   ├── cb.rs
│   │   ├── ed.rs
│   │   ├── indexed.rs
│   │   ├── indexed_cb.rs
│   │   ├── alu.rs
│   │   ├── bit.rs
│   │   ├── block.rs
│   │   └── control.rs
│   ├── bus/
│   │   ├── mod.rs
│   │   ├── memory.rs
│   │   ├── io.rs
│   │   ├── transaction.rs
│   │   ├── wait.rs
│   │   └── acknowledge.rs
│   ├── timing/
│   │   ├── mod.rs
│   │   ├── instruction_timing.rs
│   │   ├── mcycle.rs
│   │   ├── tstate.rs
│   │   ├── horizon.rs
│   │   └── continuation.rs
│   ├── interrupt/
│   │   ├── mod.rs
│   │   ├── irq.rs
│   │   ├── nmi.rs
│   │   ├── ei_delay.rs
│   │   └── modes.rs
│   └── validation/
│       ├── mod.rs
│       ├── differential.rs
│       ├── instruction_matrix.rs
│       └── trace.rs
└── tests/
    ├── instruction_families.rs
    ├── prefix_sequences.rs
    ├── timing_equivalence.rs
    ├── horizon_crossing.rs
    ├── bus_transactions.rs
    ├── wait_resume.rs
    ├── interrupt_sampling.rs
    └── snapshot_replay.rs
```

### 3.1 Execução direta

- Fluxo central: instruction boundary → fetch → prefix decode → dispatch estático `match opcode` → execução especializada → resultado temporal/bus → sincronização CHRONOS quando exigida → próxima instrução.
- Preferir estado compacto e acesso direto aos registradores; evitar alocação, trait object, boxing, coleção dinâmica ou indireção por instrução no hot path.
- Decodificação pode classificar opcode/prefixo, mas não deve construir uma árvore dinâmica de micro-operações por instrução.
- Famílias de instruções devem permanecer separadas por espaço/operação para legibilidade e especialização do compilador.
- O caminho de produção usa bus/memory/I/O reais e contratos existentes; nunca portas fictícias do benchmark.
- Não descartar semântica do core atual antes de haver implementação equivalente e testes diferenciais suficientes.

### 3.2 Cursor de instrução e fronteiras temporais

Toda instrução precisa ter execução retomável quando houver uma fronteira temporal/causal observável. O cursor deve preservar, sem alocação por instrução sempre que possível:

- PC/opcode/prefixo e fase de execução;
- T-states/M-cycles já consumidos e restante;
- operação de barramento atual e sua identidade;
- timestamps de SAMPLE/COMMIT;
- WAIT source/observation e estado de retomada;
- efeitos já committed, para exactly-once;
- estado suficiente para snapshot/restore/replay.

Instruções podem atravessar um horizonte CHRONOS. Não rejeitar instrução inteira por ultrapassar o horizonte, não arredondar o tempo e não deslocar efeitos para o fim da instrução. Preservar o timestamp exato de cada operação e o excedente temporal; suspender e retomar no ponto semanticamente correto. A fronteira de sincronização deve ocorrer antes da próxima operação que dependa de eventos/dispositivos anteriores, conforme contrato causal. Não sincronizar cegamente a cada T-state quando não há observabilidade que exija isso.

A política precisa distinguir:
- consumo de tempo da CPU;
- transações de memória/I/O;
- WAIT externo;
- TW automático do Z80;
- WAIT de fixture;
- deadlines de dispositivos;
- efeitos já amostrados/committed.

### 3.3 Barramento e efeitos

- Memória e I/O usam os contratos tipados de `sun-bus-core` e adapters concretos da máquina.
- Preservar SAMPLE/COMMIT, WAIT, owner/generation, receipts, identidade estável, atomicidade e exactly-once.
- Nenhuma escrita pode produzir efeito antes do ponto temporal autorizado.
- Operação bloqueada não avança CHRONOS nem altera estado de dispositivo.
- Não contornar autorização para obter benchmark melhor.
- IRQ acknowledge, NMI e ciclos de I/O seguem os pontos de observação contratados.

### 3.4 Interrupções, estado e replay

- IRQ/NMI são amostradas nos pontos documentados; preservar HALT, EI delay, IM0/IM1/IM2 genérico e restrição SMS1 IM1-only.
- Preservar semântica de reset, flags, WZ/MEMPTR, R register, prefixos repetidos, aliases e comportamento documentado.
- Snapshot/restore preserva cursor de instrução, transações pendentes, WAIT sample/cursor, owner/generation, deadlines/eventos e estado arquitetural.
- Replay e execução particionada devem produzir resultado/digest idênticos ao processamento contínuo.
- Rejeição de snapshot incompatível deve ser atômica.

## 4. Cobertura e validação do Z80

Cobrir e testar os sete espaços: BASE 253 probes PASS (2 PREFIX_PENDING DD/FD; ED prefix EXPECTED_UNSUPPORTED), CB 256, ED 78 implementados e 178 reserved/undefined fail-closed, DD/FD 253 cada, DDCB/FDCB 256 cada; 92/92 prefix sequences VALIDATED. As 512 probes DDCB/FDCB foram fechadas pela PR #2200 com referência test-only independente. Isso valida o sequenciador atual, não o executor direto futuro.

- IMPLEMENTED ≠ VALIDATED ≠ MERGED ≠ compatibilidade de gameplay.
- Todo opcode suportado precisa de teste discriminante de estado, flags, PC, R, WZ quando aplicável, T-states, M-cycles, transações e interrupções.
- Prefixos combinados, aliases e reserved/undefined devem ser explícitos.
- Diferencial contra implementação independente/oráculo temporário; V1 pode orientar comportamento, nunca ser compilada/importada.
- E7 permanece fechado somente no perfil SMS1 NTSC Japão e dentro do escopo comprovado.
- E8/ZEXDOC/ZEXALL só pode executar após pré-requisitos E7 e ROMs locais externas verificadas por hash; não versionar ROMs. Harness implementado não equivale à execução.
- Usar manual ZiLOG como autoridade para instruções documentadas; classificar evidências FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.

## 5. Estrutura da máquina e integração

Manter os crates especializados existentes. Não fundir dispositivos dentro do Z80:

| Crate | Responsabilidade |
|---|---|
| `chronos-time` / `chronos-coordinator` | tempo virtual, grants, causalidade, deadlines |
| `z80-core` | estado e execução de instruções |
| `bus-core` / `device-contracts` | transações e contratos de acesso |
| `sms-memory` | ROM, RAM, mapper e cartridge memory admitida |
| `sms-machine` | composição, decode de I/O e adapters |
| `sms-vdp` | portas, registradores, raster, sprites, IRQ e framebuffer |
| `sms-psg` | SN76489 digital e timestamps |
| `sms-audio-dsp` / `sms-audio-session` | captura, DSP, mixer, resampling e PCM |
| `sms-audio-host` / host de áudio ativo | entrega PCM ao SO |
| `sms-presenter` / `host-wgpu` | upload e apresentação |
| `apps/desktop` | GUI, input, configuração, logs e lifecycle |

A integração deve preservar uma única timeline CHRONOS para CPU, VDP e PSG. VDP/PSG podem sincronizar sob demanda somente quando seus contratos e deadlines permitirem; não criar clocks independentes ou omitir eventos.

## 6. Plano de execução substituto

### Fase 0 — Contrato, baseline e ADR-0011
- [ ] Confirmar origin/main, HEAD da PR, PRs abertas e ausência de PR de produção conflitante.
- [ ] Revalidar README, PROJECT_INSTRUCTIONS, ROADMAP, OPERATIONAL_STATE vigente, AGENTS, ADRs e gates no baseline atual.
- [x] Criar ADR-0011: `docs/adr/ADR-0011-z80-direct-instruction-execution.md` (revisada contra R1 v0.3.22, R5 Model F e os contratos reais do Bus/bridge; integração e gates desta PR ainda pendentes).
- [ ] Especificar instruction boundary, cursor, T-states/M-cycles, instruções que cruzam horizonte, excedente, timestamps, SAMPLE/COMMIT, WAIT, IRQ/NMI, EI delay, snapshot/replay e causalidade.
- [ ] Registrar contratos existentes que serão reutilizados e decisões explicitamente deferred/UNKNOWN.
- [ ] Definir benchmarks representativos e baseline de produção, separando CPU, bus, CHRONOS, VDP, PSG, áudio e GUI.
- **Aceite:** ADR coerente com R5/CHRONOS/Bus, sem inventar microtiming; plano de migração e matriz de testes aprovados.

### Fase 1 — Engine direto no crate existente
- [ ] Implementar engine/dispatch estático por instrução dentro de `crates/z80-core`.
- [x] Primeira fatia: cursor/token de lote para T-states `InternalTState` consecutivos, com preview/commit sem alocação por instrução; não inclui `NmiInternalTState`.
- [ ] Reorganizar state/decode/execute/bus/timing/interrupt em módulos com código real, sem stubs.
- [ ] Implementar cursor compacto e retomável para operações que cruzam horizontes.
- [ ] Preservar bus transactions, WAIT e exactly-once.
- [ ] Não integrar benchmark fixture como caminho de produção.
- [x] Testes discriminantes de `INC BC`, corte/retomada de horizonte, invariância por partição, rejeição de ação `MemoryRead` e token stale.
- [x] Integração `sms-machine`: lote interno avança PSG e preserva timestamp de captura.
- [ ] Adicionar testes adicionais de instruções simples, multi-cycle, memory read/write, I/O e horizonte.
- **Aceite:** subset real executado pelo novo engine usando contratos reais, com estado/tempo/bus equivalentes e sem regressões do core anterior.

### Fase 2 — Cobertura completa e equivalência Z80
- [ ] Portar/implementar BASE, CB, ED, DD, FD, DDCB e FDCB no engine direto.
- [ ] Fechar todas as lacunas suportadas do inventário; reserved/undefined permanecem explicitamente fail-closed.
- [x] Validar 92 prefix sequences e probes de workload DDCB/FDCB (512/512 PASS na PR #2200); manter E8/ZEXDOC/ZEXALL NOT RUN até ROMs locais autorizadas e hash confirmado.
- [ ] Diferencial por opcode e por sequências reais, flags, WZ, R, PC, T-states, M-cycles e bus trace.
- [ ] Validar WAIT/resume, IRQ/NMI, HALT, EI delay, reset, snapshots e replay.
- [ ] Fechar E7 somente no escopo autorizado; depois habilitar gate E8/ZEXDOC/ZEXALL com ROMs locais verificadas.
- **Aceite:** cobertura declarada com inventário exato, zero lacunas não classificadas, testes diferenciais PASS e nenhum atalho temporal.

### Fase 3 — Integração real SMS: CPU, bus, memória e mapper
- [ ] Conectar novo engine ao bus adapter real e SmsMachine.
- [ ] Validar RAM, ROM, mirrors, Sega Standard mapper e operações autorizadas do perfil.
- [ ] Manter Codemasters/Sega Extended e SRAM não implementados em fail-closed até suporte completo.
- [ ] No-Intro DAT apenas identificação/metadados/região preferencial, nunca whitelist.
- [ ] Testar load/reset/mapper bank changes/snapshot e transações pendentes.
- **Aceite:** CPU executa software real através de memória e mapper reais, sem fixture de portas.

### Fase 4 — Integração VDP e PSG em CHRONOS
- [ ] Conectar operações reais de VDP, raster e IRQ ao cursor/temporal coordinator.
- [ ] Resolver status read/ack somente com contrato de software compatibility e drive disposition devidamente separado; não inferir drive mask física a partir de known_mask.
- [ ] Completar H/V counters apenas quando fase/latch e evidência estiverem definidos.
- [ ] Validar PSG latch, Tone, Noise, divisores, atenuação e reset; Noise Rate 3 continua bloqueado até evidência/contrato, não silenciar artificialmente.
- [ ] Garantir que CPU/VDP/PSG compartilhem timeline e partições equivalentes.
- **Aceite:** execução real produz estado VDP/PSG coerente, IRQ correta e rastros temporais reproduzíveis.

### Fase 5 — Runtime audiovisual e GUI
- [ ] Produzir frame Mode 4 completo e atômico através do runtime.
- [ ] Validar upload WGPU 30/Vulkan real, readback/captura e apresentação de frame runtime; não aceitar tela preta como validação suficiente.
- [ ] Erros de presenter devem ser visíveis e interromper/invalidar a sessão conforme contrato; não descartar silenciosamente.
- [ ] Não usar `try_send` com perda silenciosa de frame; aplicar backpressure sem avançar CHRONOS indevidamente e sem bloquear comandos de lifecycle.
- [ ] Reconciliar host WASAPI/CPAL com o host realmente ativo e documentar o caminho usado; medir queued, rendered, underruns e latência.
- [ ] Provar áudio PSG audível/contínuo; contadores de captura ou enqueue não equivalem a renderização física.
- [ ] Validar teclado, remapeamento, gamepad/hotplug quando integrado e PAUSE físico → NMI.
- [ ] Logs estruturados e rate-limited no host para startup/profile/ROM hash, bloqueios com PC/operação/porta/timestamp, primeiro frame, presenter e áudio; nunca log por T-state nem I/O no hot path.
- **Aceite:** imagem real apresentada e áudio audível em sessão real; input e lifecycle funcionais.

### Fase 6 — Gameplay e desempenho
- [ ] Executar software local autorizado e identificado por hash, sem versionar ROM/BIOS.
- [ ] Validar pelo menos Kenseiden Japan e Alex Kidd in Miracle World Japan; ampliar para outras ROMs compatíveis/hacks/homebrew.
- [ ] Confirmar gameplay contínuo, boot, controles, áudio, IRQ, reset e estabilidade.
- [ ] Medir no Ryzen 7 5700X em Release, sem VSync/host wait contaminando o tempo de emulação; separar métricas do host.
- [ ] Meta de aceitação inicial: runtime completo P99 ≤ 2 ms/frame; objetivo de otimização P99 ≤ 1 ms/frame. 60 FPS é piso de apresentação, não meta de throughput.
- [ ] Medir P50/P95/P99, mean, throughput, CPU, bus, CHRONOS, VDP, PSG e áudio, com workload e SHA de código identificados.
- [ ] Rejeitar benchmarks com ROM sintética/portas fictícias como prova de runtime completo.
- **Aceite final:** gameplay real reproduzível, frame e áudio efetivamente entregues, input funcional, desempenho medido e sem hacks.

### Fase 7 — Remoção do caminho anterior
- [ ] Após equivalência completa, migrar consumidores e APIs para o novo engine.
- [ ] Remover o executor anterior de produção somente quando não for mais necessário.
- [ ] Manter fixtures/diferenciais independentes úteis, sem duplicar arquitetura de produção.
- [ ] Remover flags experimentais e caminhos mortos.
- [ ] Atualizar documentação operacional e roadmap com evidências.
- **Aceite:** um único executor Z80 de produção, totalmente validado e integrado.

## 7. Benchmarks: interpretação obrigatória

PR #2197 integrou um protótipo CPU-only, com ROM/portas sintéticas e subset limitado. O resultado CI de ~29,3 µs P50 / ~33 µs P95 é evidência apenas do fixture e runner CI; não representa o Z80 completo, runtime SMS, VDP/PSG reais ou Ryzen 7 5700X. Não alegar 30k FPS de emulação SMS nem extrapolar para gameplay. A medição local do responsável no 5700X é necessária para baseline de hardware; depois comparar com o caminho de produção real.

Cada benchmark deve declarar: SHA, CPU/ambiente, perfil, workload, ROM/hash quando aplicável, instruções, T-states, operações de bus, dispositivos ativos, warmup/amostras, estatísticas e limites do que mede.

## 8. Governança, Git e gates

- Uma PR de produção por vez; nunca commit direto em `main`.
- Confirmar `origin/main` e PR conflitante antes de abrir trabalho de produção; criar branch `feat/...` ou `perf/...`.
- PR #2198 é tracker/documentação; não deve conter implementação de produção.
- Pequenas unidades completas, testes discriminantes e atualização deste tracker na mesma unidade documental.
- Gates no SHA exato: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo test --workspace --all-targets --locked`; `cargo build --release --workspace --locked`; `git diff --check`.
- Classificar PASS/FAIL/BLOCKED/NOT RUN; SKIPPED nunca é PASS.
- Squash merge somente com gates aplicáveis PASS e confirmação de CI pós-merge no SHA resultante.
- Não exigir aprovação humana externa. Auditoria pontual por outra IA é apoio opcional, nunca bloqueio burocrático.
- PR #2050 permanece HOLD; preservar demais restrições vigentes até fechamento explícito.
- Não iniciar teste manual com ROM/BIOS local antes do marco autorizado nas instruções do projeto.

## 9. Registro de execução

| Fase | Estado | Evidência/critério para fechar |
|---|---|---|
| F0 — ADR e baseline | PASS | ADR-0011 integrada na PR #2198; CI aplicável PASS; workflow pós-merge documental NOT RUN |
| F1 — engine direto (primeira fatia) | PASS (incremento 1); IN PROGRESS (migração) | PR #2199 MERGED; squash SHA `ed8beb0e0900265663c3ddf2c7a06b402217dce6`; CI PR #52371119220 e pós-merge #52372057433 SUCCESS. Lote interno CHRONOS/SMS/PSG integrado. Branch `feat/z80-cb-dispatch-module-02` extrai a família CB; ainda não é executor completo. |
| F2 — cobertura Z80 | IN PROGRESS | PR #2200 MERGED; squash SHA `2b718d1291eda38d10a45f7ddcce94108a75cc7b`; CI PR #52375570342 e pós-merge #52376311951 SUCCESS. 512/512 probes DDCB/FDCB PASS; 92/92 prefix sequences VALIDATED. Port das sete famílias para o executor direto e equivalência completa ainda pendentes; E8 aguarda ROMs locais. |
| F3 — bus/memória/mapper | NOT STARTED | execução real sem portas fictícias |
| F4 — VDP/PSG | NOT STARTED | timeline CHRONOS, IRQ, áudio digital e testes |
| F5 — GUI/áudio host | NOT STARTED | frame apresentado e PCM efetivamente renderizado |
| F6 — gameplay/performance | NOT RUN | ROM local/hash, gameplay reproduzível e P99 medido |
| F7 — remoção legado interno | NOT STARTED | um único executor de produção |

Atualizar esta tabela apenas com evidência do SHA e do ambiente correspondentes. Não retroagir status nem converter observação em fato.


## Baseline reconciliado — 28/12/2026

- **Main confirmado antes da reconciliação documental:** `b2302debdb121a9b7368a514b983ef5e7bf79cbd` (commit `perf(bench): prototype instruction-batch Z80 execution`).
- **Main atual:** `ae779ea8ec6c8901e5409eacbad95a29c9a7fa9d`; PR #2199 e #2200 integradas. CI pós-merge #52372057433 (SHA `ed8beb0e0900265663c3ddf2c7a06b402217dce6`) e #52376311951 (SHA `2b718d1291eda38d10a45f7ddcce94108a75cc7b`) SUCCESS.
- **CI do baseline:** workflow `SUN V2 CI` run `52359380634` = SUCCESS; status `Rust quality and unit regression` = SUCCESS. Isso valida somente os checks reportados para esse commit, não gameplay.
- **PR #2197:** protótipo CPU-only já integrado em main. Continua benchmark-only: workload ROM sintética, portas determinísticas e subset limitado; não usa o bus de produção, WAIT, IRQ/NMI, VDP/PSG reais, renderer ou PCM.
- **PR #2191 / diagnósticos externos:** a validação de ROMs sintéticas e externas permanece ferramenta de diagnóstico. Harness e artefatos não substituem validação de gameplay sustentado.
- **Estado funcional:** o README e o Operational State são atualizados nesta reconciliação; nenhum aceite de gameplay, áudio físico ou frame visível é promovido por este baseline.
- **Histórico:** a PR #2171 estava baseada em `2eaae5a20a6582a0e0c512f93735fa66d7ef5151`, ancestral de main, mas seu diff documental conflita com atualizações posteriores em documentos SMS. Esta versão reaplica somente o plano substituto e a atualização de fontes de verdade sobre o main atual, sem sobrescrever evidências posteriores.

O registro acima é uma reconciliação documental do baseline. O primeiro lote F1 está integrado; a migração continua pela extração de famílias de opcode. Não confundir essas fatias com a conclusão do executor. As fases F0–F7 permanecem nos estados explicitados na tabela de execução até que existam evidências novas no SHA exato.

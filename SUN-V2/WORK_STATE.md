# SUN V2 — estado de trabalho e continuidade

**Documento operacional canônico:** este arquivo registra o ponto exato do trabalho ativo e permite retomar em outro chat sem depender de memória conversacional.
**Última atualização:** 2026-12-01
**Branch desta atualização documental:** `feat/sun-v2-time-rep-002-bounds`
**Baseline consultada:** `main` em `f38846033eda9fa5fe7228f68f3e63f77ec9b5c5`
**Regra:** o estado deste documento nunca substitui contratos, ADRs, closeouts, código ou evidências vinculadas a SHA. Em caso de conflito, prevalecem os documentos normativos e o código efetivamente publicado.

---

## 1. Estado executivo

**Fase ativa:** primeira fatia vertical SMS — integração incremental CHRONOS/Z80/barramento.
**Subetapa atual:** provar a codificação temporal candidata e ampliar a integração CHRONOS/Z80 sem congelar tipos ou agenda antes das evidências exigidas.
**Estado da subetapa:** `IN PROGRESS` — bridge Z80/CHRONOS publicada pela PR #1377 (merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`). Testes bounded e nove vetores u128/u64 de fronteira foram publicados pelas PRs #1382 e #1387 (merge SHAs `a0506fa99730e0a372fdb992e78f5c125706c1be` e `9d15b4494e8e73a27612fd6f69e8ee285e353db9`). CI #46579877617 SUCCESS no commit de integração `29ffb6357c421d54fe163035f482b6ebda4b81c6`: R2 261/261 Linux/Windows, mutation PASS, Rust fmt/Clippy/tests/release Linux/Windows PASS. O benchmark TIME-BENCH-001 foi executado em Linux/Windows pela PR #1389 (MERGED); permanece `PARTIAL`: não define política de capacidade/OOM e não seleciona representação ou agenda. TIME-REP-002 está ativo na PR #1390; horizonte u128 foi provado condicionalmente para razões 3/1 e para o candidato PAL 10,640,684/3,546,893, incluindo fase inicial máxima. Ainda faltam A/B u64-vs-u128, agenda com chave RationalInstant, evidência física de fase/perfis e política de capacidade/OOM. F2 permanece NOT RUN/BLOCKED.
**Gate F2:** `NOT RUN / BLOCKED`. Não declarar máquina SMS integrada até CPU, barramento/memória/cartucho, VDP SMS e PSG SN76489 estarem conectados sob CHRONOS e validados em conjunto.

### Resumo do que existe

| Área | Estado | Limite explícito |
|---|---|---|
| R0–R5 | `CLOSED` conforme closeouts | R4/R5 têm limitações aceitas; consultar documentos normativos |
| CHRONOS exact-time | `PASS` na fatia publicada | Representação concreta ainda sujeita a prova/testes |
| CHRONOS coordinator | `PASS` na fundação/cross-check delimitado | Sem agenda, dispatch, lifecycle de deadlines ou orquestração de participantes |
| Z80 core | `PASS` na fatia mínima | M1, NOP, LD A,n e LD (HL),A; não é CPU completa |
| Bus ledger/adapter | `PASS` como primitiva transacional | Sem mapa/decode SMS, dispositivos ou integração operacional completa |
| Integração CHRONOS + Z80 + adapter | `IN PROGRESS` | Bridge `sun-z80-chronos-bridge` publicada pela PR #1377; CI #46577212418 SUCCESS no HEAD `8d731114812ad2aef27920e2b1ce7da41b504a03`; sem agenda/deadline dispatch, fronteiras externas, mapa SMS ou máquina integrada |
| Mapa/memória/cartucho SMS | `NOT STARTED` | Sem decode, RAM/cartucho integrados |
| Snapshot composto | `NOT STARTED` | CPU, adapter e coordenador ainda não compõem uma máquina restaurável |
| VDP SMS1 / PSG SN76489 | `NOT STARTED` na máquina V2 integrada | Não confundir com subsistemas V1 |
| ZEXDOC / ZEXALL | `NOT RUN` | Não iniciar campanha completa antes dos pré-requisitos semânticos |
| ROMs diagnósticas SMS | `NOT RUN` | ROMs locais; não versionar binários |

---

## 2. Registro de marcos

Os estados são deliberadamente estritos:

- `NOT STARTED`: ainda não iniciado.
- `IN PROGRESS`: trabalho em andamento, sem critérios de saída satisfeitos.
- `PASS`: todos os critérios de aceitação foram verificados e a evidência está registrada no SHA indicado.
- `FAIL`: teste/critério executado e falhou; registrar reprodução e impacto.
- `BLOCKED`: não pode avançar por dependência ou evidência ausente; nomear o bloqueador.
- `NOT RUN`: execução não realizada. Nunca converter em PASS.
- `DEFERRED`: decisão explícita de adiar; registrar justificativa e condição de retomada.

| ID | Marco | Estado | Evidência / condição |
|---|---|---|---|
| `ARCH-R5` | Autorização arquitetural | `PASS` | ADR-0004/0005 e closeout R5; PR #1364 |
| `TIME-001` | Primitivas CHRONOS exact-time | `PASS` | Publicadas pela PR #1368; ver crate `sun-chronos-time` |
| `COORD-001` | Fundação do coordenador | `PASS` delimitado | PRs #1371–#1373; cross-check R2 limitado, sem agenda/dispatch |
| `Z80-001` | Fatia mínima de CPU + M1 | `PASS` delimitado | PR #1368; NOP, LD A,n, LD (HL),A e testes de integração |
| `BUS-001` | Ledger e adapter transacional | `PASS` como primitiva | PR #1368; WAIT tipado, sample, commit exactly-once e snapshots locais |
| `Z80-INT-001` | Integrar concessões CHRONOS ao Z80/adapter | `IN PROGRESS` | Bridge parcial publicada pela PR #1377; merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`; ainda faltam obrigações causais/deadlines e integração à máquina SMS |
| `TIME-REP-001` | Oráculo bounded para conversão exata, chunk invariance, restore e bordas racionais | `PASS` delimitado | PR #1382; merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`; CI #46578541352 SUCCESS no HEAD `cacae00298dfc0614362e86147b32b82298215d7`; domínio pequeno, não prova overflow global nem congela representação |
| `TIME-REP-002` | Prova de limites/overflow e equivalência diferencial da codificação temporal candidata | `IN PROGRESS` | PR #1387 merge SHA `9d15b4494e8e73a27612fd6f69e8ee285e353db9`; CI #46579877617 SUCCESS; nove vetores de fronteira e 261 testes R2. O benchmark foi publicado pela PR #1389; ainda faltam intervalo de sessão e mapeamento de perfis |
| `TIME-BENCH-001` | Benchmark Rust de aritmética temporal e candidatos de agenda | `PARTIAL` | PR #1389 HEAD `d729ed484b24ef264a5688c2ae09e8a64bd09f86`; CI #46582515168 e benchmark #46582515139 SUCCESS; três processos por OS, 43/43 digests idênticos Linux/Windows. Resultados em `docs/temporal-core/TIME_BENCH_001_RESULTS_2026-12-01.md`. Sem escolha de agenda; capacidade/OOM não modelados |
| `SMS-MEM-001` | Mapa/decode, RAM e cartucho SMS | `NOT STARTED` | Depende dos contratos e da integração transacional |
| `SNAP-001` | Snapshot/restore/replay composto | `NOT STARTED` | Deve preservar estado e transações pendentes sem reexecutar efeitos |
| `VDP-SMS1-001` | VDP SMS1 mínimo integrado | `NOT STARTED` | Sob a mesma autoridade temporal |
| `PSG-001` | PSG SN76489 mínimo integrado | `NOT STARTED` | Sob a mesma autoridade temporal |
| `F2-SMS-001` | Primeira máquina SMS vertical validada | `BLOCKED` | Só avaliar após CPU, barramento/memória/cartucho, VDP e PSG integrados |

Os estados PASS acima qualificam apenas o escopo explicitamente descrito. Não implicam compatibilidade geral, precisão elétrica, performance ou conclusão de F2.

---

## 3. Evidência de baseline

### Publicações relevantes

- **R5:** PR #1364, merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`.
- **Primeira fatia CHRONOS/Z80:** PR #1368, merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`.
- **Fundação do coordenador:** PR #1371; cross-check e correções delimitadas nas PRs #1372 e #1373.
- **Bridge Z80/CHRONOS:** PR #1377, merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`.
- **Oráculo bounded de tempo exato:** PR #1382, merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`.
- **Baseline main consultada nesta atualização:** `a0506fa99730e0a372fdb992e78f5c125706c1be`.

### Arquivos de referência do estado atual

- `crates/z80-core/README.md`
- `crates/z80-core/src/lib.rs`
- `crates/bus-core/src/lib.rs`
- `crates/z80-bus-adapter/README.md`
- `crates/z80-bus-adapter/src/lib.rs`
- `crates/z80-bus-adapter/tests/z80_integration.rs`
- `crates/chronos-coordinator/README.md`
- `docs/z80/Z80_CHRONOS_INTEGRATION_CONTRACT.md`
- `docs/z80/Z80_BUS_ADAPTER_CONTRACT.md`
- `docs/z80/Z80_M1_NOP_SLICE.md`
- `docs/temporal-core/CHRONOS_COORDINATOR_FOUNDATION.md`
- `ROADMAP.md`

### Validação conhecida

A PR #1368 registrou três testes de integração da CPU com adapter: NOP via M1, LD A,n via leitura e LD (HL),A com commit exactly-once. Também registrou 96 vetores diferenciais para a fatia CHRONOS/R2. A CI pré-merge indicada na PR teve os jobs aplicáveis PASS; jobs de VDP, PSG, YM2413, R3, frame pacing, desktop e Z80 focused legado ficaram SKIPPED. A CI pós-merge #46561137759 foi registrada como SUCCESS nos jobs aplicáveis. Não extrapolar esses resultados para validação de hardware ou da máquina SMS.

A execução de CI da main consultada em 2026-12-01 (`46568647117`, SHA `7910c9c...`) teve workspace Rust, qualidade, Windows, isolamento V1, tooling e higiene aplicáveis PASS. Jobs R2/R3 condicionais ficaram SKIPPED. A CI da PR de ROMs diagnósticas #1375 não é evidência de execução das ROMs.

---

## 4. Resultado de TIME-BENCH-001 e próxima tarefa

**Estado:** `PARTIAL` — harness e comparação de candidatos executados e reproduzidos em Linux/Windows; sem decisão arquitetural. `TIME-REP-002` permanece `IN PROGRESS` porque ainda faltam limites máximos de sessão e razões de clock fundamentadas por perfil.

### Evidência publicada

- PR #1382: oráculo bounded para conversão, chunk invariance, snapshot/restore e bordas racionais; merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`.
- PR #1387: nove vetores de fronteira gerados pelo R2 Fraction model; merge SHA `9d15b4494e8e73a27612fd6f69e8ee285e353db9`; CI #46579877617 SUCCESS; 261/261 testes R2 Linux/Windows e mutation PASS.
- PR #1389: harness descartável em `SUN-V2/benchmarks/temporal`; HEAD medido `d729ed484b24ef264a5688c2ae09e8a64bd09f86`; Rust/Cargo 1.99.1; três aquecimentos e 101 amostras por processo; três processos independentes por OS.
- CPU reportada nos runners Linux/Windows: AMD EPYC 9V45 96-Core Processor.
- CI principal #46582515168 SUCCESS: fmt, Clippy, testes e release Linux/Windows; PowerShell, workflow validation, docs hygiene e isolamento V1 PASS. Jobs R2/R3 condicionais ficaram SKIPPED.
- Benchmark #46582515139 SUCCESS em Linux/Windows. Artifacts SHA-256 e análise completa estão em `docs/temporal-core/TIME_BENCH_001_RESULTS_2026-12-01.md`.
- Os 43 digests foram estáveis nos três processos e idênticos entre Linux/Windows. Isso prova somente a equivalência observável dos workloads testados.

### Resultados e interpretação

- Não há vencedor universal: BinaryHeap favorece burst/replacement; BTreeMap favorece dense ties; SortedVec favorece snapshot-heavy e near-u128-limit, além de sparse no Windows.
- SortedVec apresentou menor volume de alocações e menor pico de bytes vivos em todos os workloads medidos.
- BinaryHeap retém entradas obsoletas sob cancelamento lazy; pico de 316 no workload replacement-heavy.
- O custo de `edge_time_after` para a razão sintética `u64::MAX/(u64::MAX-1)` foi um outlier consistente (p50 mediano 41.68 ns Linux, 45.90 ns Windows). Causa interna `UNKNOWN`; não otimizar sem profiling e benchmark A/B.
- Operações temporais medidas não fizeram alocações.
- Nenhuma estrutura foi escolhida ou promovida a produção.

### Lacunas que mantêm TIME-BENCH-001 em PARTIAL

1. Não foi definido limite lógico máximo da agenda nem política de capacidade/OOM.
2. Não foi modelada falha de alocação, reserva antecipada, limite de crescimento ou política de compactação de entradas obsoletas.
3. A estimativa de nós BTreeMap é aproximada; não equivale a medição exata de memória interna.
4. Workloads são sintéticos e não representam distribuição medida de eventos de jogos SMS.
5. Microbench não demonstra frame pacing, 60 FPS, input-to-photon ou compatibilidade de ROM.

### TIME-REP-002 — progresso e próxima tarefa

**Progresso em 2026-12-01:**
- Novo documento `docs/temporal-core/TIME_REP_002_BOUNDS_AND_EDGE_GRID_2026-12-01.md` registra o limite condicional u128 e a análise das grades de 6/15/30 ticks por T-state.
- Novo teste em `sun-chronos-time` prova que, para razão 3/1 e fase zero, o horizonte exato é `u128::MAX / 3`: avanço no limite, snapshot/restore, erro atômico no tick seguinte e mapeamento da última borda.
- Benchmark TIME-BENCH foi estendido com razões 2/1 (observação de meio ciclo) e 3/1 (candidato VDP), e a comparação racional usa instantes distintos.
- A conclusão é condicional: 15 ticks/T-state não representa o meio-T-state como inteiro (7,5 ticks), mas continua válido como unidade com timestamp racional. Seis ticks alinham os intervalos matemáticos conhecidos sob fase alinhada; 30 é uma grade mais fina. Nenhuma foi selecionada.
- NTSC e modelos PAL/PAL-M MAME mantêm razão nominal 3/1. O PAL service-reference candidate 10,640,684/3,546,893 é 3.000001409684476… e produz horizonte u128 um tick menor para fase inicial máxima do que para fase zero. Isso é aritmética sobre candidatos documentados, não prova de razão/fase física universal. PAL mantém discrepância; PAL-M físico permanece UNKNOWN.
- Alterações deste passo são testes, benchmark e documentação; nenhum runtime de produção foi alterado. PR #1390 adiciona teste de horizonte PAL para fase zero e fase máxima, e benchmark dedicado da razão PAL candidate.
- PR #1390, commit medido `89534a033daefa9ae563c1771ae7dbd4b5202f12`: CI principal #46584353469 SUCCESS em Linux/Windows; benchmark #46584353378 SUCCESS nos dois OS.
- Benchmark follow-up: 53 casos únicos, 3 processos/OS, 101 amostras e 3 warm-ups por caso; 53/53 digests estáveis e 159/159 comparações Linux/Windows iguais; zero alocações nos caminhos temporais.
- Razões novas 2/1 e 3/1: advance p50 8.21/11.11 ns Linux/Windows; preview 18.21/17.98 ns; future edge 11.52/14.61 ns (2/1) e 13.17/15.98 ns (3/1); snapshot/restore 7.46/11.73 ns (2/1) e 7.47/11.68 ns (3/1); rational compare 1.18/1.19 ns (2/1) e 1.80/1.91 ns (3/1).
- O outlier de `u64_edge_ratio` variou entre execuções de workflow; permanece OBSERVATION e exige profiling isolado antes de qualquer otimização.
- O teste PAL agora cobre fase inicial zero e fase máxima legal. Para a razão PAL candidate, o horizonte seguro de fase máxima é `113427402341363411364250564294314787172`; o próximo tick falha atomicamente. A fase física real continua UNKNOWN.
- Follow-up PAL benchmark medido no HEAD `2739ae91db04a6b76627a474d9c89c27a151bb0d`: CI #46585119943 SUCCESS; benchmark #46585119912 SUCCESS Linux/Windows. Rust quality, fmt/Clippy/testes/release Linux/Windows, PowerShell, V1 isolation e docs hygiene PASS. Workflow validation e R2/R3 condicionais SKIPPED.
- O benchmark atualizado contém 58 casos, 3 processos/OS, 101 amostras e 3 warm-ups; 58/58 digests idênticos em todos os seis processos (348 registros), sem divergências; zero alocações nos caminhos temporais.
- Ambiente desse follow-up: Linux Intel Xeon Platinum 8370C @ 2.80 GHz; Windows AMD EPYC 9V74 80-Core; Rust 1.99.1. Artifacts SHA-256: Linux `e9bec935a076febeb85788555660783e01b340f3bb8864a046b3c9b260f181dd`; Windows `f06c234524361fbaeabcf602c9c1efa8cb77a2edba29a2ddaa946a50f1adc937`.
- PAL candidate p50 ns/op Linux/Windows: advance 11.28/11.11; preview 15.61/17.73; future_edge 74.34/51.78; snapshot/restore 11.34/11.72; rational compare 2.64/1.91. No caminho `future_edge`, o PAL candidate foi ~3.83× o 3/1 no Linux e ~3.21× no Windows, comparado no mesmo workflow/runner. OBSERVATION, sem causa confirmada; profiling isolado necessário antes de qualquer otimização.
- A/B u64/u128 concluído como kernel aritmético mínimo no HEAD medido `c120eba66130632da72989beb074863ab7dd8a33`: CI #46586186105 SUCCESS; benchmark #46586186103 SUCCESS Linux/Windows. Foram medidos 5 operações × 5 razões × 2 larguras, além das 58 linhas anteriores: 108 casos únicos, 3 processos/OS, 101 amostras e 3 warm-ups; 108/108 digests idênticos nos seis processos (648 registros), sem divergências. Os digests das duas larguras também coincidiram com `ClockDomain`. Zero alocações.
- Layouts candidatos: `WidthSnapshot<u64>` 40 B vs `WidthSnapshot<u128>` 64 B; `WidthRationalInstant<u64>` 24 B vs `WidthRationalInstant<u128>` 32 B. O snapshot é mínimo e não representa o snapshot completo de produção.
- p50 mediano agregado entre as cinco razões (u64/u128 ns/op): Linux advance 3.39/5.36, preview 4.28/4.65, future edge 9.25/9.61, snapshot copy 0.62/0.62, rational compare 1.86/2.47. Windows: advance 3.39/8.03, preview 4.25/6.24, future edge 9.38/10.28, snapshot copy 0.62/0.62, rational compare 1.85/2.48. O caso snapshot mede somente cópia/restauração do estado mínimo, sem validação de `ClockDomain::restore`.
- Ambiente A/B: AMD EPYC 7763 64-Core em ambos os runners, Rust 1.99.1. Artifact SHA-256: Linux `95e4402024f66dc42a1d8478f28436aeafa1f31ec42aa629a71508b2bf3916db`; Windows `a06caa51132d8e5138b1c699759bc7ed9f7e6f4b2f9deccf50c11ed4f446199e`.
- A/B indica menor custo e layout menor para u64 nos kernels testados, mas não seleciona largura: ainda faltam requisito numérico de sessão, snapshot completo, agenda racional, capacidade/OOM e perfil/fase física.
- Revisão Codex solicitada para a PR #1390 no HEAD `3a392c0cc5ab4bb408ca7083c97fabf4c3ed051c`, mas o serviço retornou limite de uso; nenhuma revisão de código foi concluída. PR permanece OPEN e sem merge; revisão humana/Codex futura pendente.

**Próximos critérios para fechar TIME-REP-002:**

1. `PASS` delimitado: A/B u64/u128 dos kernels aritméticos mínimos para 1/1, 2/1, 3/1, 3/2 e PAL service candidate, com comparação de digests contra `ClockDomain`, `size_of`, alocações e p50/p95/p99. Não cobre snapshot completo nem autoriza selecionar largura.
2. Comparar `RationalInstant` como chave real de deadline nas três agendas; os benchmarks atuais usam deadlines inteiros.
3. Fundamentar razões e fase de reset por perfil SMS com fontes primárias; PAL e PAL-M permanecem separados e UNKNOWNs não podem ser promovidos por modelos de emulador.
4. Delimitar capacidade da agenda e semântica de OOM/cancelamento/compactação antes de selecionar estrutura.
5. Investigar o outlier de `edge_time_after` somente com profiling isolado e benchmark A/B, sem alterar produção por hipótese.

Depois de fechar TIME-REP-002, retomar Z80-INT-001 para obrigações de fronteira causal/deadlines e integração incremental à máquina SMS. A bridge atual não possui agenda/dispatch, fronteira externa ou snapshot composto. F2 permanece NOT RUN/BLOCKED.

---

## 5. Protocolo obrigatório por tarefa

Cada unidade de trabalho deve ter um ID estável e conter:

1. **Objetivo:** resultado observável, sem formulação vaga.
2. **Pré-condições:** contratos, marcos e dependências que precisam estar aprovados.
3. **Escopo / não escopo:** o que será e o que não será alterado.
4. **Arquivos previstos:** paths que podem mudar.
5. **Critérios de aceitação:** condições verificáveis para PASS.
6. **Plano de testes:** testes positivos, negativos, regressão e evidência independente aplicável.
7. **Riscos e UNKNOWNs:** hipóteses explicitamente separadas de fatos.
8. **Resultado:** PASS/FAIL/BLOCKED/NOT RUN/DEFERRED, nunca apenas “feito”.
9. **Proveniência:** branch, PR, commit SHA, CI run, comandos, resultados e limitações.

Uma tarefa não pode ser marcada PASS porque compilou, porque um teste foi pulado ou porque outro emulador apresenta o mesmo comportamento.

### Granularidade

- Preferir tarefas pequenas que caibam em uma revisão e tenham um resultado reproduzível.
- Não misturar mudanças de arquitetura, CPU, VDP, PSG e host em uma única tarefa.
- Uma tarefa pode gerar subtarefas; cada uma recebe ID e estado próprio.
- Mudança de escopo exige atualizar critérios antes de continuar.
- Reabrir um marco PASS somente com defeito, regressão ou evidência nova reproduzível; preservar o resultado anterior no histórico.

---

## 6. Protocolo de fechamento de cada sessão/chat

Ao terminar qualquer sessão de trabalho, atualizar este documento na mesma branch/PR ou em uma PR documental própria, registrando:

- **Última sessão:** data, objetivo e tarefa(s) tocada(s).
- **Estado antes/depois:** o que mudou e o que não mudou.
- **Arquivos alterados:** paths e razão.
- **Comandos/testes:** comandos executados e status individual.
- **SHA exato:** commit testado; nunca atribuir resultado a SHA diferente.
- **PR/CI:** links e estados atuais; SKIPPED separado de PASS.
- **Decisões:** decisão tomada e documento/ADR correspondente.
- **Bloqueios/UNKNOWNs:** o que impede avançar e qual evidência falta.
- **Próxima ação única:** ID da tarefa, primeiro passo concreto e pré-condições.

Se nenhuma implementação ocorreu, registrar explicitamente `NO CODE CHANGE`; não deixar a sessão parecer concluída por inferência.

### Modelo de handoff para copiar no fim da sessão

```text
SUN V2 — HANDOFF
Data:
Baseline main SHA:
Branch / PR:
Tarefa(s):
Estado anterior:
Estado final:
Arquivos alterados:
Testes/comandos e resultados:
CI (run + SHA):
Decisões/documentos:
UNKNOWNs/bloqueios:
Próxima tarefa (ID):
Primeiro passo:
Não fazer / fora de escopo:
```

---

## 7. Histórico de sessões

| Data | Tarefa | Resultado | SHA / PR | Próxima ação |
|---|---|---|---|---|
| 2026-12-01 | `TRACK-001` — criar método de continuidade e registrar baseline | `IN PROGRESS` até merge desta atualização documental | Branch `docs/sun-v2-work-continuity-refresh`; base `a0506fa...` | Revisar/mergear PR documental |
| 2026-12-01 | `Z80-INT-001A` — reconstrução de interfaces e plano de integração | `IN PROGRESS`; plano documental | Branch `feat/sun-v2-z80-chronos-bridge`; plano `Z80_INT_001_INTEGRATION_PLAN.md` | Implementar composição CHRONOS/Z80 |
| 2026-12-01 | `Z80-INT-001B/C/D` — bridge T-state, leitura/escrita e WAIT inicial | `IN PROGRESS`; bridge parcial publicada | PR #1377; HEAD `8d731114812ad2aef27920e2b1ce7da41b504a03`; merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`; CI #46577212418 SUCCESS | Completar fronteiras causais/deadlines e integração SMS |

| 2026-12-01 | `TIME-REP-001` — oráculo bounded para aritmética exata | `PASS` delimitado; sem congelar representação | PR #1382; HEAD `cacae00298dfc0614362e86147b32b82298215d7`; merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`; CI #46578541352 SUCCESS | Executar `TIME-REP-002`: limites, overflow, R2 diferencial e perfis |
| 2026-12-01 | `TIME-REP-002` — nove vetores de fronteira R2 e verificação u128/u64 | `IN PROGRESS`; evidência de limites publicada, sem fechar perfil/sessão | PR #1387; HEAD `29ffb6357c421d54fe163035f482b6ebda4b81c6`; merge SHA `9d15b4494e8e73a27612fd6f69e8ee285e353db9`; CI #46579877617 SUCCESS; R2 261/261 Linux/Windows, mutation PASS | Definir limites de sessão e razões por perfil |
| 2026-12-01 | `TIME-BENCH-001` — benchmark Rust de aritmética temporal e agendas | `PARTIAL`; três processos Linux/Windows, 43/43 digests idênticos; sem decisão arquitetural; capacidade/OOM não modelados | PR #1389; HEAD `d729ed484b24ef264a5688c2ae09e8a64bd09f86`; CI #46582515168 SUCCESS; benchmark #46582515139 SUCCESS; relatório `TIME_BENCH_001_RESULTS_2026-12-01.md` | Fechar TIME-REP-002; definir política de capacidade/OOM antes de congelar tipos ou agenda |
| 2026-12-01 | `TIME-REP-002` — horizonte u128, PAL/fase e A/B u64/u128 | `IN PROGRESS`; horizonte 3/1 e PAL testado fase zero/máxima; 108/108 digests estáveis em seis processos; A/B delimitado concluído, sem seleção de largura | PR #1390; HEAD medido `c120eba66130632da72989beb074863ab7dd8a33`; CI #46586186105 SUCCESS; benchmark #46586186103 SUCCESS; relatório `TIME_REP_002_BOUNDS_AND_EDGE_GRID_2026-12-01.md` | Agenda com RationalInstant, snapshot completo, perfil/fase física e capacidade/OOM permanecem abertos |

> Ao atualizar este histórico, não apagar entradas anteriores. Corrigir erros por nova entrada de retificação, preservando a trilha de auditoria.

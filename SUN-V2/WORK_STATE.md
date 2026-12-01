# SUN V2 — estado de trabalho e continuidade

**Documento operacional canônico:** este arquivo registra o ponto exato do trabalho ativo e permite retomar em outro chat sem depender de memória conversacional.
**Última atualização:** 2026-12-01
**Branch desta atualização documental:** `docs/time-rep-002-capacity-failpoints-closeout-20261201`
**Baseline consultada:** `main` em `4156cfa88e36886f06544028c1cde59f63fd6697`
**Regra:** o estado deste documento nunca substitui contratos, ADRs, closeouts, código ou evidências vinculadas a SHA. Em caso de conflito, prevalecem os documentos normativos e o código efetivamente publicado.

---

## 1. Estado executivo

**Fase ativa:** primeira fatia vertical SMS — integração incremental CHRONOS/Z80/barramento.
**Subetapa atual:** provar a codificação temporal candidata e ampliar a integração CHRONOS/Z80 sem congelar tipos ou agenda antes das evidências exigidas.
**Estado da subetapa:** `IN PROGRESS` — bridge Z80/CHRONOS publicada pela PR #1377 (merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`); testes bounded e nove vetores u128/u64 de fronteira pelas PRs #1382 e #1387. CI #46579877617 e resultados Linux associados são evidência histórica; pela política atual, somente Windows x64 é validação executável autoritativa. TIME-REP-002 avançou pelas PRs #1394, #1396, #1397 e #1398 (merge SHAs `895979a20137cc868ce36326ce87c3aaa8a86a85`, `bb0fe282bfa10d92af837dd4f84ec2f25e1839c1`, `f147053a9b6f26084e212a71d86d39c03a219c61` e `4156cfa88e36886f06544028c1cde59f63fd6697`): limites u128/PAL e A/B mínimo u64/u128; três agendas candidate-local com `RationalInstant` e equivalência 54/54; contrato candidate-local de capacidade/OOM; modelo de failpoints para sorted vector e heap+HashMap. CI Windows x64 #46594761301 e benchmark temporal #46594761366 SUCCESS; 13/13 testes do crate temporal, incluindo sete testes de capacidade/failpoints. Nenhuma largura, grade, fase ou agenda foi selecionada e nenhum runtime CHRONOS foi alterado. Script de benchmark local está na main, mas execução em hardware representativo permanece `NOT RUN`. Permanecem abertos: medição local, decisão explícita de política OOM, limites de capacidade derivados de workload SMS, snapshots completos/replay e evidência física PAL/PAL-M/fases. Próxima tarefa: executar benchmark local e fechar contrato candidate-local sem promover código de produção.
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

### Próxima tarefa: TIME-REP-002

1. Fundamentar clocks/razões por perfil SMS com fontes primárias; emuladores servem apenas para comparação, não como prova isolada.
2. Definir horizonte máximo de sessão e provar que a representação exata cobre o intervalo sem wrap, saturação ou perda de fase.
3. Validar conversão, bordas, snapshot/restore e overflow nos limites derivados do perfil e da sessão.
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

> Ao atualizar este histórico, não apagar entradas anteriores. Corrigir erros por nova entrada de retificação, preservando a trilha de auditoria.


---

## Addendum de continuidade — política Windows x64 e avaliação JIT (2026-12-01)

**Branch:** `governance/windows-x64-only-jit-policy-20261201`
**Base main consultada:** `2a931a1aa241b1e37ea0a63c8fc46ad5513f73d3`
**Estado:** documentação e CI em preparação para revisão; nenhuma alteração de runtime.

### Decisões do responsável

- Windows x64/MSVC passa a ser a única plataforma de testes de runtime, regressão, compatibilidade, benchmarks executáveis e aceitação.
- Testes Linux foram removidos da matriz futura desta CI. Resultados Linux já publicados permanecem apenas como histórico.
- Jobs Linux puramente auxiliares (classificação de paths, higiene documental e lint estático) não representam validação de runtime.
- O interpretador Rust otimizado permanece baseline e fallback.
- JIT somente será adotado conforme `SUN-V2/docs/performance/JIT_ADOPTION_POLICY.md`: >30% pode justificar esforço moderado; até 10% pode prosseguir se simples/rápido/baixo risco; 10–30% exige decisão de custo-benefício.
- Adoção por padrão exige equivalência funcional/temporal, fallback, side exits, invalidação, testes diferenciais e ausência de regressão.
- O protótipo LLVM ORC C++ legado permanece apenas evidência. PR #51 teve falha de configuração CMake em Windows (LLVMConfig.cmake ausente; build/smoke SKIPPED). A PR #71 tem tradutor limitado, mas não há execução Windows aprovada ou benchmark confirmado recuperado nesta auditoria.
- Não existe ainda workload de máquina SMS integrada apto a demonstrar ganho global do JIT. Nenhum código JIT V2 foi iniciado.

### Arquivos preparados

- `.github/workflows/ci.yml`: removidos jobs de teste Rust/R2/R3 Linux e equivalência corpus Linux/Windows; Windows x64 permanece como matriz de runtime.
- `SUN-V2/PROJECT_INSTRUCTIONS.md`: política de plataforma e critérios de adoção JIT.
- `SUN-V2/docs/performance/JIT_ADOPTION_POLICY.md`: critérios, gates, sequência e estado inicial da avaliação.

### Validação

- `NO CODE CHANGE` em runtime.
- CI da branch ainda pendente de execução/revisão após abertura da PR.
- Não declarar aprovação de CI, testes ou desempenho antes de logs vinculados ao SHA desta branch.

### Próxima ação única

Validar a alteração do workflow no Windows x64, revisar dependências e gates condicionais, corrigir qualquer falha de CI e somente então integrar a política. A tarefa técnica do runtime continua `TIME-REP-002`, seguida da ampliação da bridge Z80/CHRONOS. O JIT permanece DEFERRED até existir baseline representativa.


### Resultado de CI da política (2026-12-01)

- PR: #1391 — `governance/windows-x64-only-jit-policy-20261201`.
- CI run #46589356629 executada no snapshot de integração da PR após a correção de whitespace: workflow lint PASS; Windows PowerShell tooling PASS; Windows x64 Rust workspace PASS (fmt, Clippy, testes e build Release); isolamento V1 no Windows PASS; documentação patch hygiene PASS; quality gate PASS.
- R2 e R3 Windows ficaram `SKIPPED` por não haver alteração em seus paths de impacto; não contam como PASS.
- A última revisão da política JIT (commit `42a81d0b608b6ccd3d6bad32061bfc7cce7dfd01`) apenas esclareceu que uma otimização simples de metadados pré-decodificados pode ser avaliada antes do JIT se o profiling identificar decode/dispatch como gargalo. Essa nota não introduz código nem altera o workflow; a validação documental final deve permanecer vinculada ao HEAD definitivo da PR.
- A primeira execução #46589250513 falhou somente em `git diff --check` por whitespace no README/WORK_STATE/política; o whitespace foi removido e a execução subsequente passou.


---

## Retificação de continuidade — política Windows/JIT integrada (2026-12-01)

A PR #1391 foi integrada à `main`.

- **PR:** #1391 — https://github.com/leonardo201800478/SUN/pull/1391
- **Merge SHA:** `db4dbf1dde7f91b377ed8ccd3c6db24ad23c5fed`
- **HEAD da PR validado:** `a528bd2ffa7601a127f71a4a0108d286bbcfb8a0`
- **CI final:** run #46589771667; merge ref validado `0382122c0b745e06f21f38e82c68b5f9e3aaea56`.
- Windows x64 Rust workspace: **PASS** — fmt, Clippy, testes e build Release.
- Windows PowerShell tooling: **PASS**.
- Isolamento V1 no Windows x64: **PASS**.
- Documentation patch hygiene: **PASS**.
- GitHub Actions workflow validation: **PASS**.
- Quality gate: **PASS**.
- R2 e R3 Windows: **SKIPPED** por ausência de alterações nos respectivos paths; não contar como PASS.
- Nenhum teste de runtime ou benchmark Linux foi executado nesta validação.
- Nenhum código de runtime/JIT foi alterado. O JIT V2 permanece **DEFERRED** até profiling de uma máquina SMS representativa e avaliação da baseline interpretada.

**Estado vigente:** política Windows x64-only para testes executáveis e política de adoção JIT estão publicadas na main. A próxima tarefa de runtime continua `TIME-REP-002`, seguida pela ampliação da integração Z80/CHRONOS. A avaliação de JIT só será retomada quando houver baseline suficiente para medir ganho líquido e acurácia.


---

## TIME-REP-002 — consolidação da evidência u128/PAL e A/B u64/u128 (2026-12-01)

**Branch consolidada:** `research/time-rep-002-consolidated-windows-20261201`
**Baseline main:** `7f113e768a8b0c60a2ef51e035514dda94a9335b`
**PR de origem:** #1390 (`feat/sun-v2-time-rep-002-bounds`), ainda aberta e baseada em main anterior; seu conteúdo foi transplantado para esta branch a partir dos arquivos efetivamente revisados. A PR #1393, criada nesta sessão como duplicata, foi fechada sem merge.

### Evidência técnica já produzida na frente #1390

- Teste do horizonte u128 para razão 3/1: avanço até `floor(u128::MAX / 3)`, contador local exatamente `u128::MAX`, snapshot/restore, erro atômico no tick seguinte e cálculo da última borda.
- Teste do candidato PAL service-reference `10,640,684 / 3,546,893` com fase inicial zero e fase máxima legal. O horizonte máximo de fase máxima é `113427402341363411364250564294314787172`; o tick seguinte falha sem mutação parcial.
- Grade de tempo: 15 ticks/T-state não representa meio-T-state como inteiro (7,5); `RationalInstant` pode representá-lo sem selecionar uma grade inteira. A grade de 6 ticks/T-state alinha as relações matemáticas testadas sob fase alinhada; 30 é alternativa mais fina. Nenhuma grade foi selecionada porque fase física/reset permanece UNKNOWN.
- A/B de kernels aritméticos mínimos u64/u128 em cinco razões (1/1, 2/1, 3/1, 3/2 e PAL service candidate), cinco operações e verificação de digest contra o `ClockDomain` de produção. HEAD medido `c120eba66130632da72989beb074863ab7dd8a33`; CI #46586186105 SUCCESS; benchmark #46586186103 SUCCESS em ambos os sistemas históricos.
- 108/108 digests idênticos nos seis processos (648 registros), sem divergências e sem alocações. Layouts: snapshot mínimo 40 B (u64) vs 64 B (u128); RationalInstant mínimo 24 B vs 32 B.
- p50 agregado u64/u128 (ns/op): Linux advance 3.39/5.36, preview 4.28/4.65, future edge 9.25/9.61, snapshot copy 0.62/0.62, rational compare 1.86/2.47. Windows: 3.39/8.03, 4.25/6.24, 9.38/10.28, 0.62/0.62, 1.85/2.48.
- Limite da evidência: kernels mínimos, não cópia integral do `ClockDomain`; snapshot não inclui validação completa de restore nem estado composto da máquina. Os resultados favorecem u64 nesses kernels, mas não selecionam a largura de produção.
- O PAL service candidate é uma razão matemática derivada de fontes discrepantes; não prova frequência/fase física universal. PAL-M TecToy CPU/PSG e fases de reset continuam UNKNOWN.

### Consolidação e política de plataforma

- A PR #1390 tinha base anterior à integração da política Windows x64/JIT (#1391/#1392). Seu conteúdo foi transplantado para esta branch baseada na main atual, preservando os arquivos de benchmark, testes e análise sem sobrescrever os addenda de política já publicados.
- A auditoria encontrou que `.github/workflows/sun-v2-temporal-benchmarks.yml` ainda tinha matriz Linux/Windows. A matriz foi removida nesta branch; o benchmark executável fica somente em `windows-latest`.
- Os resultados Linux anteriores são históricos e não serão usados como validação ou critério de aceitação. A validação desta branch será Windows x64.
- Nenhuma implementação de runtime CHRONOS foi alterada; mudanças em `chronos-time/src/lib.rs` são testes de fronteira, e o A/B permanece código de benchmark descartável.

### Lacunas que mantêm TIME-REP-002 em IN PROGRESS

1. Comparar `RationalInstant` como chave real de deadline nas três agendas; os benchmarks atuais ainda usam deadlines inteiros.
2. Definir horizonte operacional de sessão com decisão explícita, relacionando-o a snapshot completo/replay. Não inferir um limite de produto a partir de um teste matemático.
3. Delimitar capacidade, reserva, falha de alocação/OOM, atomicidade, cancelamento e compactação antes de selecionar agenda.
4. Fundamentar perfil/fase física por revisão de hardware; PAL/PAL-M e reset phase continuam com UNKNOWNs.
5. Investigar o outlier PAL em `edge_time_after` por profiling isolado e A/B antes de otimizar.

**Próxima ação:** validar esta branch consolidada em Windows x64, depois implementar benchmark de agendas com chave `RationalInstant` e contrato candidate-local de capacidade/OOM, sem escolher estrutura ou largura por antecipação.

---

## Retificação operacional — PR #1394 integrada à main (2026-12-01)

- **PR:** #1394 — [consolidate TIME-REP-002 bounds and width evidence](https://github.com/leonardo201800478/SUN/pull/1394).
- **Branch:** `research/time-rep-002-consolidated-windows-20261201`.
- **HEAD validado:** `55be12d59e91d0f1cd99b8dc3666e8376c5f6fda`.
- **Merge SHA / main atual:** `895979a20137cc868ce36326ce87c3aaa8a86a85`.
- **CI Windows x64:** run #46591288395 SUCCESS — workspace fmt/Clippy/tests/release, PowerShell tooling, V1 isolation, docs hygiene, workflow validation e change classification PASS.
- **Benchmark temporal Windows x64:** run #46591288406 SUCCESS.
- **R2/R3:** SKIPPED por path filter; não contabilizados como PASS.
- **Política:** `.github/workflows/sun-v2-temporal-benchmarks.yml` agora executa o benchmark somente em Windows x64. Resultados Linux de PR #1390 permanecem históricos, não aceitação.
- **Escopo:** nenhuma lógica de runtime CHRONOS foi alterada; foram integrados testes de fronteira, harness A/B, documentação e workflow.
- **A/B:** resultados históricos Windows dos kernels mínimos favorecem u64, mas não selecionam largura de produção; falta snapshot completo/replay e teste com chave racional real.
- **PR #1390:** fechada como supersedida por #1394. PR #1393: fechada como duplicata; nenhum conteúdo duplicado foi integrado.
- **Estado TIME-REP-002:** IN PROGRESS, não fechado.

**Próxima unidade de trabalho:** implementar no harness descartável três agendas equivalentes com chave `RationalInstant` real, verificando equivalência de digest, simultaneidade, cancelamento/geração e custo p50/p95/p99. Em paralelo, definir contrato candidate-local de capacidade e falha de alocação/OOM; não selecionar agenda de produção nem alterar CHRONOS runtime.

---

## TIME-REP-002 — protótipo de agendas com chave RationalInstant (2026-12-01)

**Branch:** `bench/time-rep-002-rational-agenda-20261201`.
**Baseline main:** `7bf5ee48f280c74e5c342b09c40942e4141f987b`.
**Estado:** `IN PROGRESS`; CI Windows x64 PASS; execução em hardware local NOT RUN.

- `benchmarks/temporal/src/lib.rs` adiciona três candidatos descartáveis com `RationalInstant` real como chave: sorted vector, binary heap com remoção lazy por geração e BTreeMap indexado.
- Workloads incluem sparse, dense ties, simultaneous burst, generation replacement, snapshot-heavy e coordenadas próximas do limite u128.
- Cenários de razão incluem NTSC nominal 3:1 com fase zero, pixel/Z80 3:2 com fase candidata e PAL service-reference com fase aritmética máxima legal. Isso não atribui fase física/reset phase.
- Os três candidatos comparam digest de traço, pending/stale e simultaneidade; os testes também verificam que instantes fracionários distintos não são agrupados como iguais e que eventos simultâneos são agrupados independentemente da ordem de inserção.
- `benchmarks/temporal/src/main.rs` mede p50/p95/p99, alocações e estimativa de armazenamento dos três candidatos. `README.md` documenta escopo e limitações.
- Nenhum código de produção CHRONOS foi alterado. Capacidade limitada, `try_reserve`, OOM, atomicidade sob falha e política de compactação continuam fora deste protótipo e não foram resolvidos.
- Não selecionar agenda, largura temporal ou semântica física com base neste benchmark.

**Próximo passo imediato:** obter medição no hardware Windows local e abrir uma unidade separada para contrato de capacidade/OOM, sem incorporar estrutura de produção.

### Retificação — benchmark RationalInstant executado em Windows x64 (2026-12-01)

- **PR:** #1396 (branch `bench/time-rep-002-rational-agenda-20261201`); HEAD medido `a3c05158ca019401665eb9f2616b2bf2e5454f9b`.
- **CI Windows x64:** run #46592864922 SUCCESS — fmt, Clippy, workspace tests, Release build, PowerShell parse/audit, V1 isolation, docs hygiene e quality/unit regression PASS. R2/R3 e workflow lint SKIPPED por path filter.
- **Benchmark Windows x64:** run #46592864923 SUCCESS; artefato SHA-256 `5abf7fe10dea69739d93a7f66b72db2f757845857dc4061e233a3fcd4dc1acc1`.
- **Equivalência:** 54/54 grupos de digest idênticos (18 workloads × 3 processos), três agendas por grupo, 162 linhas CSV; nenhuma divergência.
- **Médias p50 por algoritmo (ns/op):** sorted vector 461,50; binary heap 401,02; BTreeMap 371,37. Não há vencedor universal por workload.
- **Memória estimada média:** sorted vector 33.109 B; heap 98.153 B (pico stale 301); BTreeMap 120.493 B. Storage BTreeMap é estimativa aproximada; alocações incluem snapshots/saídas do workload.
- **Ambiente do runner:** Windows Server 2025 x64, AMD EPYC 7763, rustc 1.99.1. Resultado é comparação relativa de runner hospedado, não seleção de produção.
- **Script local:** `benchmarks/temporal/run_windows_benchmark.ps1` gera três processos Release, 3 warmups/101 amostras e ZIP com metadados. Parse/audit PowerShell PASS; execução em hardware local ainda NOT RUN.
- **Decisão:** manter os três candidatos descartáveis; nenhuma agenda, largura, grade ou fase foi selecionada. Capacidade/OOM, atomicidade sob falha, compactação, snapshot completo e replay permanecem abertos.

**Próxima ação:** executar o script no hardware Windows local para obter comparação representativa; depois especificar contrato candidate-local de capacidade/reserva/OOM/atomicidade e compactação antes de avaliar qualquer estrutura para produção.

### Retificação final — HEAD validado e artefato final (2026-12-01)

Os resultados provisórios da retificação anterior (#46592864922/#46592864923) foram substituídos pela execução no HEAD final da PR #1396:

- **HEAD:** `794233cda42aa13c723fc44212e9fd244b15dd8c`.
- **CI Windows x64:** run #46593144586 SUCCESS — fmt, Clippy, workspace tests, Release build, PowerShell parse/audit, V1 isolation, docs hygiene e quality/unit regression PASS. R2/R3 e workflow validation SKIPPED.
- **Benchmark Windows x64:** run #46593144570 SUCCESS; artefato SHA-256 `f3d99aaeede6cc2b34a6d646684143997772adec8435d3547860ce233840beec`.
- **Digest:** 54/54 grupos equivalentes, 162 linhas CSV, zero divergências.
- **p50 médio (ns/op):** sorted vector 461,72; binary heap 402,80; BTreeMap 370,20.
- **Storage estimado médio:** sorted vector 33.109 B; heap 98.149 B (pico stale 301); BTreeMap 120.498 B.
- **Ambiente:** Windows Server 2025 x64, AMD EPYC 7763, rustc 1.99.1. É runner hospedado, não hardware local representativo.
- **Script local:** parse/audit PowerShell PASS no run #46593144586; execução local permanece NOT RUN.

A interpretação e as tabelas finais estão em `docs/temporal-core/TIME_REP_002_RATIONAL_AGENDA_BENCHMARK_2026-12-01.md`. Nenhuma agenda foi selecionada.

---

## Retificação — PR #1396 integrada à main e capacidade/OOM em análise (2026-12-01)

- **PR #1396:** [compare RationalInstant agenda candidates](https://github.com/leonardo201800478/SUN/pull/1396), branch `bench/time-rep-002-rational-agenda-20261201`.
- **HEAD validado:** `5a1864ec925b7e3247da9608eb725e111c97f558`.
- **Merge SHA / main atual:** `bb0fe282bfa10d92af837dd4f84ec2f25e1839c1`.
- **CI Windows x64:** run #46593428061 SUCCESS — fmt, Clippy, workspace tests, Release build, PowerShell parse/audit, V1 isolation, docs hygiene e quality/unit regression PASS. R2/R3 e workflow validation SKIPPED.
- **Benchmark temporal Windows x64:** run #46593428055 SUCCESS. A análise de resultado/artefato está em `docs/temporal-core/TIME_REP_002_RATIONAL_AGENDA_BENCHMARK_2026-12-01.md`.
- **Resultado:** 54/54 grupos de digest equivalentes, zero divergências; nenhum candidato vence todos os workloads. Sorted vector tem menor storage estimado, heap vence bursts/replacement e BTreeMap tem melhor média de p50 mas maior storage/alocações.
- **Script local:** `SUN-V2/benchmarks/temporal/run_windows_benchmark.ps1` está na main. Parse/audit PowerShell PASS; execução em hardware local NOT RUN.
- **Semântica:** nenhuma agenda, largura, grade ou fase foi selecionada. Nenhum runtime CHRONOS foi alterado.
- **Capacidade/OOM:** novo documento candidate-local `docs/temporal-core/AGENDA_CAPACITY_OOM_CONTRACT_CANDIDATE.md` nesta branch. A documentação Rust 1.99.1 confirma `try_reserve` estável em Vec/BinaryHeap/HashMap; BTreeMap std não lista reserva fallible estável. Isso é evidência de API, não seleção final de estrutura.

**Próximo passo:** revisar e publicar o contrato candidate-local de capacidade/OOM; executar o script local no Windows representativo; depois definir limites a partir de workloads SMS e orçamento de memória. Não escolher max_pending, max_stale ou agenda sem essa evidência.

---

## TIME-REP-002 — failpoints de capacidade em harness descartável (2026-12-01)

- **PR #1397:** [candidate capacity/OOM contract](https://github.com/leonardo201800478/SUN/pull/1397), merge SHA `f147053a9b6f26084e212a71d86d39c03a219c61`; documento candidate-local integrado, não ADR aprovado.
- **Branch atual:** `bench/time-rep-002-capacity-failpoints-20261201`.
- **Escopo:** módulo somente de teste `benchmarks/temporal/src/capacity_model.rs`; nenhuma estrutura de runtime CHRONOS.
- **Candidatos modelados:** sorted vector e binary heap + índice HashMap, com `max_pending`, `max_heap_entries`, `max_stale`, `try_reserve` e failpoints determinísticos.
- **Falhas cobertas no protótipo:** reserva do vetor, heap, índice ativo, compactação, buffer de dispatch e buffer de snapshot; asserts preservam o conjunto lógico anterior. Também cobre limite de capacidade, substituição por geração e cancelamento exato.
- **OOM real:** NOT RUN (intencional). Falhas são injetadas antes das chamadas de reserva; não exaurir memória no processo de teste.
- **BTreeMap:** permanece candidato de desempenho; não implementado no modelo recoverable-OOM devido à ausência de `try_reserve` estável em BTreeMap std.
- **Estado:** aguardando fmt/Clippy/testes Windows x64. Nenhuma capacidade numérica nem agenda selecionada.
- **Medição local:** script `run_windows_benchmark.ps1` disponível na main; execução em hardware local ainda NOT RUN.

**Próximo passo:** validar o modelo de failpoints no Windows x64; depois pedir execução local do benchmark para comparar as agendas no hardware-alvo e, com workloads SMS, definir se a política de OOM será recuperável ou fatal.

---

## Retificação — PR #1398 integrada à main (2026-12-01)

- **PR #1398:** [fallible agenda capacity atomicity tests](https://github.com/leonardo201800478/SUN/pull/1398).
- **HEAD validado:** `75e0b6fbd2b27d367936ad9bbd62e531e39ef6c9`.
- **Merge SHA / main atual:** `4156cfa88e36886f06544028c1cde59f63fd6697`.
- **CI Windows x64:** run #46594761301 SUCCESS — fmt, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, docs hygiene e quality/unit regression PASS. R2/R3 e workflow validation SKIPPED por path filter.
- **Benchmark temporal:** run #46594761366 SUCCESS.
- **Testes do crate temporal:** 13/13 PASS, incluindo os sete testes novos de capacidade/failpoints.
- **Modelo testado:** falha simulada antes de reservas de sorted vector, heap, índice ativo, compactação, buffer de dispatch e snapshot; os testes verificam preservação do conjunto lógico, limites, geração e cancelamento. OOM real não foi provocado.
- **Produção:** nenhuma alteração em runtime CHRONOS; nenhum limite numérico ou agenda selecionada.
- **Próxima dependência externa:** executar na máquina Windows local `.\SUN-V2\benchmarks\temporal\run_windows_benchmark.ps1` e fornecer o ZIP gerado em `%TEMP%` para análise A/B representativa.


---

## Continuidade — 2026-12-01: handshake Z80/CHRONOS e regressão Road Rash

**Baseline main:** `d8c04c72c7852821600f4d7d3e63f203dfc4c25f` (após PR #1400). R0–R5 permanecem aprovados conforme os closeouts; a primeira fatia vertical SMS segue incompleta.

### Evidências/PRs recentes

- **#1400 merged:** catálogo de ROMs diagnósticas SMS e política de ROMs locais; merge SHA `d8c04c72c7852821600f4d7d3e63f203dfc4c25f`; CI aplicável SUCCESS. Nenhuma ROM versionada/executada.
- **#1402 open, CI SUCCESS:** benchmark temporal e validação Windows local documentados no HEAD `c14c9285121053cc64a4a21484e87a1b73819eeb`. Evidência não seleciona largura ou agenda.
- **#1403 open, CI SUCCESS:** auditoria Z80-INT-002A. Coordenador ainda não tem lifecycle de deadlines, watermark, participantes ou dispatch; bridge só recebe horizonte seguro. Snapshot composto, IRQ/NMI e I/O permanecem ausentes.
- **#1404 open, CI SUCCESS:** modelo Python independente para handshake na próxima borda Z80; separa alcance da coordenada temporal de grant do T-state. Empates preservados, retomada sem double-advance e borda fracionária rejeitada. É modelo de verificação, não código de produção.
- **#1405 open, CI SUCCESS após correção de higiene:** guarda documental Road Rash SMS. Retificação: PR #336 é registro histórico do sintoma; PR #913 foi encerrada após confirmação do usuário, em 2026-11-16, de que Road Rash funcionava corretamente em teste físico no V1. O SHA exato da build e a PR/commit de código associados à correção ainda não foram localizados. O patch MAME MT09493 é evidência comparativa VDP, não prova de defeito NMI nem verdade física para HPos 12. Cenários V2 RR-SMS-01/02/03 seguem BLOCKED / NOT RUN até a máquina SMS integrada.

### Trabalho ativo — PR #1406

- **PR:** [#1406 — preserve Z80 T-state at constrained endpoints](https://github.com/leonardo201800478/SUN/pull/1406).
- **Branch:** `feat/z80-chronos-endpoint-handshake-20261201`.
- **HEAD inicial da PR:** `ca52bbfe955fc828c9024721e86a3f090ab52dd3`; SHA de código/testes validado: `f19ab1a60908dfac0ffe5579f2e33bab18052e97`.
- **Estado:** OPEN, não merged. CI #46632368714 SUCCESS no SHA de código/testes: Rustfmt, Clippy, testes do workspace Windows x64, Release build, isolamento V1, tooling PowerShell e higiene documental PASS. R2, R3 e workflow validation = SKIPPED, não PASS. Duas execuções anteriores falharam somente por formatação; os diffs indicados pelo rustfmt foram corrigidos antes do run verde.
- **Mudança:** bridge recebe `AdvanceConstraints` completo por API nova, mantendo `grant_next_tstate(safe_horizon)` como wrapper. Uma obrigação empatada com a próxima borda faz a bridge alcançar a coordenada sem grant CPU nem admissão de transação; mantém o edge pendente e libera o mesmo edge depois da resolução, sem novo avanço. Fronteiras anteriores à borda param sem consumir ciclo local.
- **Testes adicionados:** deadline no endpoint, repetição sem double-advance, liberação do mesmo edge, empate de deadline/fronteira externa/limite causal e fronteira externa anterior à borda.
- **Limites:** sem agenda/lifecycle de deadlines, watermark/admission, resolução de fase, microsteps, IRQ/NMI, I/O, snapshot composto ou máquina SMS. O chamador deve fornecer constraints atualizadas após processar a obrigação. R1/R2 normativos não foram alterados.

### Próxima sequência após #1406

1. Aguardar CI Windows x64 e corrigir somente findings demonstrados; não fazer merge sem autorização.
2. Revisar a composição coordenador→bridge contra o modelo independente #1404 e documentar exatamente o contrato de atualização/resolução de constraints.
3. Só então planejar a próxima fatia: lifecycle owner-managed de deadlines e admission/watermark, cada uma com semântica R1/R2 e testes próprios, sem escolher agenda antes de benchmark Rust com workload SMS.
4. Depois avançar para transações de I/O/TW, HALT e interrupções/acknowledge; manter snapshot composto como pré-requisito para replay integrado.
5. Não declarar F2 nem compatibilidade SMS até Z80 + barramento/memória/cartucho + VDP SMS1 + PSG SN76489 estarem conectados e validados sob CHRONOS.


---

## Continuidade — 2026-12-01: lifecycle owner-managed de deadlines

**Baseline:** `main` SHA `d8c04c72c7852821600f4d7d3e63f203dfc4c25f`. Gates R0–R5 permanecem aprovados conforme closeouts; não foram reabertos. A branch desta fatia parte do HEAD não integrado da PR #1406.

### PRs e proveniência

- **#1406:** OPEN, não merged; branch `feat/z80-chronos-endpoint-handshake-20261201`; HEAD validado `734874c70633cef1ad1b610403e1ad5f6d0525cd`; CI #46632588733 SUCCESS. Rustfmt, Clippy, workspace tests, Release build, isolamento V1, PowerShell, documentação e quality gate PASS; R2/R3/workflow validation SKIPPED.
- **#1407:** OPEN / DRAFT, dependente da #1406; branch `feat/chronos-owner-deadline-lifecycle-20261201`; base `main` no SHA `d8c04c72c7852821600f4d7d3e63f203dfc4c25f`. Não fazer merge antes da integração da #1406 e da validação desta fatia.
- A branch #1407 contém os commits da #1406 como ancestral porque foi criada a partir do HEAD `734874c70633cef1ad1b610403e1ad5f6d0525cd`; a PR é cumulativa enquanto #1406 continuar aberta.

### Auditoria documental/código

- R1 v0.3.18 consultado no blob `aa37cb8239f37b9f2a8765b3090a2e40bb37f252`, incluindo §§5–7, §16 e regras de deadline/cancelamento/snapshot.
- R2 consultado no blob `43a707a1acafdcaebd2707091a92f5a5c7044709`; referência independente `deadline_reference.py` SHA `1b9e5e3b80425aadf8c5d98a38a93133fc1ea986`; `test_deadlines.py` possui 78 métodos no arquivo diretamente consultado. A matriz R3 FUP-01 posterior registra 80 métodos em outra revisão; manter a diferença de versões explícita.
- PR #1403 confirmou: planner existe; lifecycle, A(E), watermark e registro de participantes ausentes na baseline.
- PR #1404 confirmou o modelo independente do handshake, com 16 testes auxiliares e sem alterar o oráculo R2.
- `chronos-coordinator` tinha apenas `TemporalIdentity`, `OwnedDeadline`, `OwnedBoundary`, `AdvanceConstraints`, `plan_advance` e `validate_outcome`; a bridge #1406 agora encaminha constraints e protege o endpoint T-state.

### Implementação inicial em #1407

Novo módulo `crates/chronos-coordinator/src/deadline.rs`, exportado pelo crate:

- `DeadlineBook` com identidade owner/ID/generation, instante, microstep, comutatividade e status.
- Publicação exige geração crescente e bloqueia sucessor enquanto predecessor está ativo.
- Cancelamento admitido por token opaco, transição `Scheduled -> CancelPending -> Cancelled` após arbitragem.
- Substituição predecessor/sucessor atômica, com validação do sucessor e reserva antes da mutação.
- Claim de timestamp exato somente com `ClaimPermit` opaco, antes do fechamento de W; não escolhe agenda nem o próximo timestamp.
- Grupo simultâneo comutativo é reivindicado como conjunto; empate não comutativo sem base causal retorna indeterminação sem mutação.
- `Claimed -> Dispatched -> Completed`, retries idempotentes e geração cancelada/obsoleta ignorada.
- Estado `Failed` terminal preserva código de falha, sem alegar rollback ou recuperação de efeitos parciais.
- Snapshot/restore com validação integral prévia, cancelamentos pendentes e capacidade explícita; `try_reserve` antes de mutações.

**Testes adicionados no módulo:** 18 casos discriminantes para geração, substituição atômica, cancelamento, C=D/microstep, C>D, empates, stale dispatch, exactly-once, snapshot/restore, snapshot inválido, view ativa estável e capacidade.

### Limites deliberados — ainda NÃO implementados

- A(E), registro/conjunto completo de participantes e progresso P_d.
- Fechamento global de watermark e arbitragem global de eventos.
- Comparação de phase-evidence estruturada; empates não comutativos permanecem conservadoramente UNKNOWN.
- Emissão/execução de microstep child events.
- Agenda/dispatcher global, seleção de timestamp ou estrutura de produção.
- Compactação/reclaim de registros terminais; capacidade finita retorna erro explícito.
- Snapshot composto da bridge/Z80/barramento e replay.

Os tokens de cancelamento admitido e `ClaimPermit` são privados ao crate e preparados para serem emitidos pela camada de admission seguinte. `ClaimPermit` não afirma que W já foi fechado: o claim lógico precede o fechamento de W. A API atual é uma fatia de lifecycle, não equivalência completa R2-T06 nem conclusão de CHRONOS.

### Validação atual

- Alterações de código e testes publicadas na branch remota.
- Clone local e execução Rust local: NOT RUN (o ambiente desta sessão não conseguiu resolver `github.com` para clonar o repositório).
- CI de #1407: aguardando execução/visibilidade no GitHub; não marcar PASS até resultado vinculado ao HEAD final.
- PR #1407 permanece DRAFT. Não declarar o lifecycle validado ou integrado.

### Próxima ação

1. Obter CI Windows x64 da #1407 e corrigir findings concretos.
2. Revisar os testes contra os casos R1/R2 aplicáveis, sem declarar equivalência de A(E)/watermark ainda ausentes.
3. Após validação, avançar para registro de participantes, A(E), admission e watermark usando os tokens opacos já definidos.
4. Depois, coordenar participantes e ligar os constraints atuais à bridge; transações suspensíveis/retomáveis permanecem na sequência posterior.

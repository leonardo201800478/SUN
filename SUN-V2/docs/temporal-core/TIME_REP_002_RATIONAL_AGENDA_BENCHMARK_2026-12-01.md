# TIME-REP-002 — benchmark de agendas com RationalInstant

**Estado:** evidência de protótipo; nenhuma agenda selecionada.
**Commit do benchmark medido:** `794233cda42aa13c723fc44212e9fd244b15dd8c`.
**Workflow:** [Windows temporal benchmark #46593144570](https://github.com/leonardo201800478/SUN/actions/runs/46592864923).
**Artefato:** `sun-v2-temporal-bench-Windows`, SHA-256 `f3d99aaeede6cc2b34a6d646684143997772adec8435d3547860ce233840beec`.

## 1. Método

Três implementações descartáveis ordenam diretamente por `RationalInstant`, sem converter/quantizar o timestamp:
- sorted vector;
- binary heap com remoção lazy por geração e índice de eventos ativos;
- BTreeMap indexado por identidade.

Foram executados 3 processos independentes; cada processo executou 3 warmups e 101 amostras por caso. Há 18 combinações cenário/workload, três agendas e 162 linhas CSV no total. Os três cenários foram:
- NTSC nominal VDP/Z80 3:1, fase aritmética zero;
- NTSC pixel/Z80 3:2, fase aritmética 1;
- PAL service-reference candidate 10.640.684/3.546.893, fase aritmética máxima legal.

A fase usada é fixture matemática para cobertura da representação, não uma afirmação de fase física ou reset phase.

Workloads: sparse, dense ties, simultaneous burst, replacement-heavy, snapshot-heavy e near-u128-limit. Antes de cronometrar, o harness compara digest de traço, pending e equivalência semântica entre as três agendas. Instantes exatamente iguais são agrupados como simultâneos; identidade ordenada dentro do lote serve apenas à comparação determinística, sem precedência física.

## 2. Ambiente

- Runner: GitHub Actions Windows x64, Windows Server 2025 image.
- CPU reportada: AMD EPYC 7763 64-Core Processor.
- Rust: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`.
- Arquitetura: x86_64.
- 3 processos, 3 warmups, 101 amostras por caso.

**Limite:** é um runner hospedado, não hardware Windows representativo do usuário. Os resultados são comparação relativa dentro do mesmo ambiente; não servem para selecionar a agenda de produção.

## 3. Equivalência

**PASS — 54/54 grupos de digest equivalentes** (18 workloads × 3 processos). Cada grupo contém os três candidatos; nenhuma divergência de digest foi observada. As três execuções produziram 162 linhas de resultado.

Os testes Rust também passaram para:
- equivalência de digest das três agendas nos cenários fracionários;
- agrupamento de eventos simultâneos em exatamente o mesmo `RationalInstant`;
- distinção entre duas bordas racionais fracionárias diferentes;
- substituição por geração maior e cancelamento apenas da geração exata;
- drenagem final sem eventos pendentes ou stale remanescentes.

## 4. Latência p50 por workload

Valores em ns/op; mediana dos três processos, agregada sobre os três cenários de clock.

| Workload | Sorted vector | Binary heap | BTreeMap |
|---|---:|---:|---:|
| Sparse | 284,40 | 327,40 | 354,64 |
| Dense ties | 681,51 | 844,69 | 487,93 |
| Simultaneous burst | 691,81 | 291,91 | 375,34 |
| Replacement-heavy | 558,71 | 344,21 | 348,95 |
| Snapshot-heavy | 157,32 | 273,76 | 283,56 |
| Near u128 limit | 392,22 | 327,30 | 364,44 |

## 5. Agregados e memória

Médias dos 18 casos; cada valor por caso é a mediana dos três processos. p50/p95/p99 em ns/op. As alocações/bytes contabilizam o workload completo (incluindo snapshots e vetores de saída), não apenas os nós internos da agenda.

| Agenda | p50 médio | p95 médio | p99 médio | Alocações médias | Bytes alocados médios | Storage estimado médio | Pico stale |
|---|---:|---:|---:|---:|---:|---:|---:|
| Sorted vector | 461,72 | 511,45 | 565,65 | 673,67 | 406.688 | 33.109 B | 0 |
| Binary heap | 402,80 | 502,26 | 550,07 | 735,67 | 724.272 | 98.149 B | 301 |
| BTreeMap | 370,20 | 457,22 | 516,31 | 865,17 | 743.557 | 120.498 B | 0 |

A estimativa de storage do BTreeMap é aproximada: a biblioteca padrão não expõe capacidade dos nós.

## 6. Interpretação

- **Não há vencedor universal.** BTreeMap tem a menor média de p50 e vence dense ties, mas tem maior storage estimado e maior volume de alocações/bytes.
- **Binary heap** vence bursts, near-limit e replacement-heavy; replacement-heavy alcança 301 entradas stale, exigindo política de compactação se esse candidato for mantido.
- **Sorted vector** vence sparse e snapshot-heavy e tem menor storage estimado/bytes alocados; perde em workloads com inserção densa e bursts de simultaneidade.
- As diferenças são sensíveis à distribuição e ao tamanho do conjunto. Os resultados não provam que qualquer candidato será melhor na máquina SMS integrada.
- Não há comparação isolada de custo de comparação racional versus inteiro: o harness mede as operações completas das agendas e seus workloads.
- O harness ainda não modela limite de capacidade, reserva fallible, OOM, atomicidade de publicação, snapshot completo ou custo de restore de produção.

## 7. Decisão

**TIME-REP-002 permanece IN PROGRESS.** Não selecionar sorted vector, heap ou BTreeMap. Não selecionar largura u64/u128, grade de tempo ou fase física a partir deste benchmark.

Próximas evidências:
1. **Concluída posteriormente:** execução local em hardware Windows x64 com `run_windows_benchmark.ps1`, registrada na seção 8 (01/12/2026). O rótulo NOT RUN desta linha descrevia apenas o estado anterior à execução local.
2. definir contrato candidate-local de capacidade, reserva, erro de capacidade, OOM/falha de alocação, atomicidade, cancelamento e compactação;
3. incluir snapshots completos/replay antes de qualquer decisão de agenda;
4. manter PAL/PAL-M e reset phase UNKNOWN até haver fonte física rastreável.


**Governance note (2026-12-03):** this is a dated comparative benchmark record. R3 remains CLOSED — NO CANDIDATE SELECTED and R5 is approved; the measurements do not select a production agenda or promote a gate. Use current `PROJECT_INSTRUCTIONS.md`, ADRs and closeouts as gate authority.

## 8. Execução local em hardware Windows x64 (2026-12-01)

**SHA testado:** `d8c04c72c7852821600f4d7d3e63f203dfc4c25f`.
**Ambiente:** Windows 11 Pro build 26300, AMD Ryzen 5 5600 (6C/12T), 32 GiB RAM, rustc/cargo 1.99.1, PowerShell 7.6.10, plano Equilibrado.
**Artefato:** `sun-v2-temporal-bench-20261201-072850.zip`; SHA-256 `e9fa11bba18791b7d01a82c163e2f0b483a698390a18e4a9a934fb49081e4edb`.
**Método:** três processos independentes, três warmups e 101 amostras por caso; 162 linhas `rational_agenda` (18 workloads × 3 candidatos × 3 processos).

### Resultados agregados

| Agenda | p50 mediano | p95 mediano | p99 mediano | Alocações medianas | Bytes alocados medianos | Storage estimado mediano | Pico stale |
|---|---:|---:|---:|---:|---:|---:|---:|
| Sorted vector | 391,96 ns | 459,84 ns | 523,16 ns | 691,5 | 390.624 B | 32.768 B | 0 |
| Binary heap lazy | 250,90 ns | 342,66 ns | 361,38 ns | 748,5 | 755.396 B | 84.952 B | 301 |
| BTreeMap indexed | 271,46 ns | 367,27 ns | 404,64 ns | 836,5 | 844.356 B | 90.120 B | 0 |

Os valores são medianas das métricas por caso agregadas entre cenários e processos; alocações/bytes incluem o workload completo, snapshots e buffers de saída. Storage de BTreeMap é estimativa, não medição interna exata.

### Equivalência

- 54/54 grupos (18 workloads × 3 processos) tiveram o mesmo digest entre sorted vector, binary heap e BTreeMap.
- Digests permaneceram estáveis entre os três processos.
- Instantes fracionários distintos permaneceram distintos; simultaneidade foi agrupada por igualdade racional exata.
- Nenhuma divergência foi observada.

### Interpretação limitada

Nesta máquina, binary heap apresentou menor p50 agregado, mas teve maior storage estimado que SortedVec e retenção stale (pico 301). SortedVec teve menor storage estimado e menos alocações/bytes que os outros candidatos, mas maior latência em dense ties, burst e replacement-heavy. BTreeMap teve p50 intermediário e maior custo de memória/alocação. A distribuição do workload altera o resultado; **não há decisão de agenda**.

Esta execução complementa o runner hospedado, mas não representa workload de jogo SMS nem frame pacing. A fase PAL usada continua sendo fixture aritmética, não fase física medida. Nenhuma agenda foi promovida a produção.

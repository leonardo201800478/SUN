# TIME-BENCH-001 — Resultados do benchmark temporal

**Data:** 2026-12-01
**Estado:** `PARTIAL` — medições reproduzíveis concluídas; sem decisão arquitetural
**PR:** [#1389 — benchmark de aritmética temporal e candidatos de agenda](https://github.com/leonardo201800478/SUN/pull/1389)
**HEAD medido:** `d729ed484b24ef264a5688c2ae09e8a64bd09f86`
**CI principal:** [#46582515168 — SUCCESS](https://github.com/leonardo201800478/SUN/actions/runs/46582515168)
**Workflow de benchmark:** [#46582515139 — SUCCESS](https://github.com/leonardo201800478/SUN/actions/runs/46582515139)

## 1. Escopo e método

O harness é um protótipo descartável, isolado em `SUN-V2/benchmarks/temporal`. Não implementa nem substitui o scheduler de produção. Foram medidos:

- `ClockDomain`: advance, preview, `edge_time_after`, snapshot/restore e comparação de instantes racionais.
- Razões 1/1, 3/2, 1/3, razão de fronteira `u64::MAX/(u64::MAX-1)` e coordenadas próximas de `u128::MAX`.
- Três agendas com semântica comum de identidade/geração: vetor ordenado, `BinaryHeap` com remoção lazy de gerações obsoletas e `BTreeMap` com índice de identidade.
- Workloads determinísticos: sparse, dense/ties, simultaneous burst, replacement-heavy, snapshot-heavy e near-`u128`-limit.

Cada caso executa três aquecimentos não medidos e 101 amostras medidas por processo. O workflow executou três processos independentes em cada plataforma. Os valores das tabelas abaixo são a mediana dos percentis calculados em cada processo; a faixa entre processos foi preservada para detectar instabilidade. O p99 de cada processo é um nearest-rank estimate de 101 observações, portanto é indicativo, não um limite de cauda de alta confiança.

### Ambiente

| Campo | Linux | Windows |
|---|---|---|
| Runner | GitHub-hosted x64 | GitHub-hosted x64 |
| CPU reportada | AMD EPYC 9V45 96-Core Processor | AMD EPYC 9V45 96-Core Processor |
| Rust | rustc 1.99.1 | rustc 1.99.1 |
| Cargo | cargo 1.99.1 | cargo 1.99.1 |
| Amostras por processo/caso | 101 | 101 |
| Aquecimentos por processo/caso | 3 | 3 |
| Processos independentes | 3 | 3 |

Os runners reportaram o mesmo modelo de CPU, mas são máquinas/VMs distintas. Não interpretar a diferença absoluta Linux/Windows como diferença intrínseca dos sistemas operacionais.

## 2. Aritmética temporal — p50 (ns/op)

### Linux

| Razão / coordenada | advance | preview | future_edge | snapshot_restore | rational_compare |
|---|---:|---:|---:|---:|---:|
| 1/1 | 6.35 | 14.68 | 6.67 | 5.98 | 1.28 |
| 3/2 | 6.35 | 14.68 | 10.16 | 5.98 | 1.28 |
| 1/3 | 6.35 | 14.67 | 6.67 | 5.98 | 0.89 |
| u64 edge ratio | 6.46 | 14.63 | 41.68 | 5.99 | 1.28 |
| near u128::MAX | 6.36 | 14.68 | 6.67 | 5.99 | 1.28 |

### Windows

| Razão / coordenada | advance | preview | future_edge | snapshot_restore | rational_compare |
|---|---:|---:|---:|---:|---:|
| 1/1 | 8.63 | 12.41 | 10.23 | 8.83 | 1.30 |
| 3/2 | 8.87 | 12.39 | 12.93 | 8.58 | 1.27 |
| 1/3 | 8.65 | 12.20 | 10.30 | 8.93 | 0.77 |
| u64 edge ratio | 9.08 | 12.59 | 45.90 | 8.69 | 1.29 |
| near u128::MAX | 8.65 | 12.13 | 9.91 | 8.76 | 1.29 |

**Observação relevante:** `edge_time_after` com a razão `u64::MAX/(u64::MAX-1)` foi um outlier consistente: p50 mediano de 41.68 ns no Linux (faixa 41.35–41.69) e 45.90 ns no Windows (45.10–47.31), contra 6.67 ns e 10.23 ns, respectivamente, na razão 1/1. Isso identifica um caminho que merece profiling isolado. A causa interna ainda é **UNKNOWN**; não se presume que seja divisão 128/64 nem se autoriza otimização sem inspeção e benchmark A/B.

As operações temporais reportaram zero alocações no harness. As tabelas completas, incluindo p95/p99 e faixa por processo, permanecem nos CSVs dos artifacts.

## 3. Agendas — p50 mediano (ns/op)

### Linux

| Workload | SortedVec | BinaryHeap lazy | BTreeMap indexed |
|---|---:|---:|---:|
| sparse | 163.24 | **157.71** | 174.24 |
| dense_ties | 356.80 | 434.50 | **256.72** |
| simultaneous_burst | 264.48 | **124.67** | 157.11 |
| replacement_heavy | 256.18 | **166.90** | 174.22 |
| snapshot_heavy | **74.28** | 128.52 | 130.29 |
| near_u128_limit | **81.37** | 129.29 | 145.31 |

### Windows

| Workload | SortedVec | BinaryHeap lazy | BTreeMap indexed |
|---|---:|---:|---:|
| sparse | **185.16** | 244.94 | 284.74 |
| dense_ties | 434.38 | 457.60 | **296.03** |
| simultaneous_burst | 354.19 | **140.55** | 189.57 |
| replacement_heavy | 341.96 | **193.92** | 206.70 |
| snapshot_heavy | **115.61** | 170.30 | 173.34 |
| near_u128_limit | 184.44 | 181.75 | 236.19 |

A diferença near-`u128` entre SortedVec e BinaryHeap no Windows não é conclusiva: SortedVec variou de 138.73–236.83 ns/op e BinaryHeap de 181.59–272.38 ns/op; as faixas se sobrepõem amplamente. No Windows também houve variação maior em burst/replacement/snapshot do que no Linux. Não selecionar um vencedor com base nesses casos.

## 4. Alocações e custo de memória

Alocações e bytes requisitados por execução do workload (mediana dos três processos por candidato; contagens/bytes podem variar ligeiramente entre processos):

| Workload | SortedVec (allocs; bytes) | BinaryHeap lazy (allocs; bytes) | BTreeMap indexed (allocs; bytes) |
|---|---:|---:|---:|
| sparse | 1,047; 291,168 | 1,112; 554,636 | 1,279; 615,772 |
| dense_ties | 615; 601,632 | 691; 1,071,308 | 788; 833,372 |
| simultaneous_burst | 22; 294,768 | 40; 609,868 | 197; 691,820 |
| replacement_heavy | 996; 345,072 | 1,102; 620,588 | 1,304; 676,108 |
| snapshot_heavy | 742; 134,256 | 810; 161,692 | 875; 232,204 |
| near_u128_limit | 702; 108,576 | 790; 153,180 | 859; 227,228 |

### Pico de bytes vivos medido (whole workload)

| Workload | SortedVec | BinaryHeap lazy | BTreeMap indexed |
|---|---:|---:|---:|
| sparse | 97,536 | 189,072 | 180,160 |
| dense_ties | 58,656 | 92,720 | 97,376 |
| simultaneous_burst | 147,648 | 280,784 | 361,456 |
| replacement_heavy | 43,680 | 112,784 | 96,208 |
| snapshot_heavy | 3,936 | 6,032 | 6,464 |
| near_u128_limit | 5,280 | 15,584 | 21,184 |

O SortedVec teve o menor volume de alocações e menor pico de bytes vivos em todos os workloads. O BinaryHeap apresentou entradas obsoletas por cancelamento lazy: pico de 72 (sparse), 87 (dense), 316 (replacement-heavy), 2 (snapshot-heavy) e 6 (near-limit). O BTreeMap tem estimativa de armazenamento de nós aproximada; a biblioteca padrão não expõe capacidade dos nós.

## 5. Interpretação

1. **Não existe vencedor universal.** BinaryHeap é competitivo em simultaneous burst e replacement-heavy; BTreeMap vence dense ties; SortedVec vence snapshot-heavy e near-limit, além de sparse no Windows. Sparse no Linux favorece BinaryHeap por margem pequena.
2. **Custo de memória importa.** SortedVec alocou menos bytes em todos os cenários. O heap troca velocidade em alguns workloads por mais memória e retenção de entradas obsoletas.
3. **BTreeMap é sensível à distribuição.** Seu resultado em dense ties é claramente melhor, mas apresenta maior volume de alocações do que SortedVec.
4. **A razão u64 de fronteira merece profiling.** O custo de `future_edge` cresce significativamente; ainda não há explicação causal confirmada.
5. **Os digests são determinísticos.** Os 43 registros tiveram digest estável nos três processos por plataforma e igualdade Linux/Windows: 0 divergências em 43 linhas. Isso valida a equivalência observável dos workloads testados, não a equivalência de hardware físico nem de scheduler de produção.

## 6. Limites, lacunas e decisão

- Os workloads são sintéticos e não representam perfil medido de jogos SMS, Z80 ou execução de máquina integrada.
- As agendas são dinâmicas (`Vec`, `BinaryHeap`, `BTreeMap`). Não existe limite lógico fixo de capacidade neste protótipo; falha de alocação/OOM e política de capacidade máxima não foram modeladas. Portanto, o critério de capacidade explícita permanece aberto.
- A campanha não prova o intervalo máximo de sessão nem o mapeamento de razões de clock por perfil SMS/SG-1000. Isso permanece em `TIME-REP-002`.
- Não mede frame pacing, throughput de emulação integrado, áudio, vídeo, input-to-photon ou compatibilidade de ROM.
- Não seleciona representação temporal nem estrutura de agenda. Nenhum resultado autoriza migrar tipos, substituir estruturas de produção ou otimizar CHRONOS com base apenas nestes microbenchmarks.

**Resultado:** medições e comparação de candidatos concluídas; `TIME-BENCH-001` permanece **PARTIAL** até a lacuna de capacidade ser explicitamente delimitada e as evidências serem consideradas na revisão arquitetural. `TIME-REP-002` permanece **IN PROGRESS**. Nenhum código de runtime/produção foi alterado.

## 7. Proveniência dos artifacts

- Commit exato: `d729ed484b24ef264a5688c2ae09e8a64bd09f86`.
- CI principal: run `46582515168` — PASS para classificação, Rust Linux/Windows, PowerShell, isolamento V1, workflow validation, documentação e quality/unit regression. Jobs R2/R3 condicionais foram **SKIPPED**, não PASS.
- Benchmark: run `46582515139` — Linux e Windows SUCCESS.
- Linux artifact SHA-256: `cd8540c079d79e4b84091253b7c42d941d8b43ffe1a4af7568518365631f4a84`.
- Windows artifact SHA-256: `283e6746c9d59848e12ee89e128680e7b021fc5aab78999b2e088e3ceb6c990d`.

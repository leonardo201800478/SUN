# Benchmark sintético do serviço serial YM2413 — 2026-12-26

Este registro documenta uma observação local do serviço serial em modo Release. O resultado compara duas rotas de software sob uma trace sintética; não mede gameplay nem o runtime SMS integrado.

## Proveniência e método

- **Branch:** `feat/sms-ym2413-v2-port-20261226`
- **SHA do código medido:** `7521c46487eefe305888f14f4d2ce6adca7a5522`
- **Ambiente:** Rust/Cargo 1.100.1; `aarch64-unknown-linux-gnu`; ARM Neoverse-N1; Linux 6.18.38.
- **Execução:** build Release em cópia isolada do crate com manifest standalone, para evitar resolução do workspace principal.
- **Amostragem:** 2.000 rotações de aquecimento; sete amostras de 25.000 rotações.
- **Trace:** nove canais, três escritas sintéticas por canal; comparação entre a rota transacional e a rota in-place. O harness verifica igualdade do estado final entre as rotas.
- **Unidade de trabalho:** 18 slots por rotação, quatro clocks explícitos por slot e 72 clocks de entrada por rotação no modelo de software.

## Resultados observados

| Rota | Mediana por rotação | Throughput derivado | p95 do tempo de amostra (25.000 rotações) |
|---|---:|---:|---:|
| Transacional | 6.775 ns | 147.593 rotações/s | 169.533.394 ns |
| In-place | 6.728 ns | 148.614 rotações/s | 168.633.250 ns |

As medianas ficaram próximas neste workload e neste ambiente. A medição não estabelece que a rota in-place melhore o desempenho em runtime.

## Classificação e limites

**OBSERVATION:** os tempos foram observados no ambiente acima, com a trace sintética declarada e o código do SHA indicado. As métricas de throughput são derivadas do tempo mediano por rotação.

O ensaio não inclui temporização YM2413↔`MachineTime`, sincronização com CHRONOS, portas SMS, Z80, memória/barramento de produção, VDP, PSG, DAC/PCM, mixer, host ou jogo. O benchmark não representa clock ou fase física, não compara com uma baseline V1 medida e não demonstra 60 FPS, compatibilidade de gameplay ou fidelidade física.

A diferença entre as rotas não satisfaz os critérios de aceitação de desempenho integrado da ADR YM2413. A integração e qualquer alegação de ganho permanecem pendentes de contrato temporal aceito, workload integrado reproduzível e profiling apropriado.

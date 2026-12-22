# SUN V2 — estado operacional — 22/12/2026

**Main HEAD:** `823dbf104531502e39fb8dc4a435a22415f09400` (após PR #1966, migração do SUN V2 para a raiz).  
**Escopo deste snapshot:** reconciliação documental e disposição de desempenho PSG. Não altera gates, runtime ou contratos de hardware.

## PSG — disposição consolidada

- **PASS WITH LIMITATIONS:** `sun-sms-psg` device-local digital core, seus 19 testes unitários conhecidos, avanço digital parcial explícito, snapshot/restore, chunk invariance e microbenchmark Release.
- **Benchmark atual:** workflow [#51034060259](https://github.com/leonardo201800478/SUN/actions/runs/51034060259), job `157565209741`, SHA `75697f3b983c435a48fe22f9f622a0229f95baab`; Windows Server 2025 x64, AMD EPYC 7763, Rust 1.100.1, 3 processos independentes. Medianas por família: fixed periodic 1,755× bulk / 1,338× chunks 256 / 407× chunks 16; fixed white 1,611× / 1,324× / 401×; Tone-2 periodic experimental 1,744× / 1,399× / 410×; Tone-2 white experimental 1,757× / 1,429× / 401×. Checksums iguais entre granularidades para cada cenário.
- **Interpretação:** avanço em chunks de 16 clocks tem custo de chamada aproximadamente 4× maior que bulk; não autoriza alterar CHRONOS safe horizons nem semântica temporal. O core device-local não é um gargalo standalone evidente com avanço em bloco.
- **Gearsystem 3.9.27:** evidência funcional GEAR-001..004; GEAR-003 4,096/4,096 pares passam (4,094 discriminantes); N02 12T 12/12, assim como Mesen2, enquanto ares v148 6/12. GEAR-006 documenta divergência Gearsystem/ares sobre LFSR durante mute. Não foi localizado benchmark Gearsystem de throughput PSG equivalente; não há comparação numérica de velocidade válida.
- **Limites:** Tone-2/noise phase, noise-divider reset/write phase, period 0/1 em Tone-2 mode, power-on/reset universal, perfil regional PAL/PAL-M e write admission de produção continuam UNKNOWN/BLOCKED. `BlockUnresolved` permanece default; `IndependentCounterObservation` é experimental. PCM/mixer/DSP/CPAL e gameplay audio não estão implementados/validados por esta evidência.
- **Decisão:** encerrar somente o benchmark de desempenho do núcleo digital PSG; manter issue #1509 aberta e integração PSG completa como PARTIAL/BLOCKED.

## Evidência e classificação

| Classificação | Afirmação |
|---|---|
| FACT | Workflow SUN #51034060259 concluiu PASS no SHA listado e publicou três repetições CSV; os valores da tabela acima são medianas calculadas dos logs do job. |
| OBSERVATION | Gearsystem 3.9.27 e Mesen2 2.1.1 concordam no fixture N02 12T; Gearsystem GEAR-003 passou o sweep instrumentado. Isso é evidência de comportamento de emuladores, não de silício. |
| HYPOTHESIS | O custo relativo de chamadas de 16 clocks reflete overhead de API no core isolado; a composição real do SMS pode alterar o perfil de custo. |
| UNKNOWN | Fase física Tone-2/noise, reset/divider, clock regional, borda física de escrita e modelo elétrico/analógico. |

## Estado de integração SMS e PRs

- PR #1967 (SMS Runtime) e PR #1969 (Slint/media host) permanecem Draft/open no momento da inspeção; não houve merge nesta alteração documental.
- O CI principal de #1969, run [#51034060199](https://github.com/leonardo201800478/SUN/actions/runs/51034060199), ainda estava `in_progress` na última consulta; o PSG microbenchmark separado passou. Não confundir esses estados.
- SMS continua prioritário sobre SG-1000; CHRONOS é a única autoridade temporal; não inventar microtiming, não copiar V1, preservar `BlockUnresolved`/UNKNOWN e não versionar ROM/BIOS.

## Fontes principais

- [PSG microbenchmark report](docs/performance/PSG_MICROBENCH_001.md)
- [SMS1 PSG evidence ledger](docs/sms/PSG_SMS1_001.md)
- [Gearsystem runtime workflow](.github/workflows/psg-gearsystem-runtime.yml)
- [GEAR-006 workflow](.github/workflows/psg-gearsystem-gear006.yml)
- [Issue #1509](https://github.com/leonardo201800478/SUN/issues/1509)
- [Issue #1525](https://github.com/leonardo201800478/SUN/issues/1525)

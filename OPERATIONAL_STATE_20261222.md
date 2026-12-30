> **SNAPSHOT HISTÓRICO — 20261222.** Este arquivo registra o estado da main no corte indicado. Foi supersedido pelo [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md); preservar os registros e SHAs abaixo como evidência histórica, não como status atual.

---

> **Registro P0.1 Z80 — 22/12/2026 (PR #1987):** fixture de workload sintético SMS-like (`crates/z80-core/tests/workload_fixture.rs`) e matriz de cobertura (`docs/sms/Z80_COVERAGE_MATRIX_20261222.md`) integrados. HEAD validado `4ea7378ce6451dfaed6557aa7e5ad7fca1b26f09`; resultado observado: workload de 59 instruções concluídas; sonda base **212 Implemented / 44 UnsupportedOpcode / 0 OtherError** e ED **7 / 249 / 0** (somente `OUT (C),r`). Nenhum código de produção alterado; CB/DD/FD/HALT seguem falha explícita. Isso não mede cobertura de jogos reais nem aprova semântica/timing SMS. Auditoria atualizada em `docs/architecture/AUDIT_Z80_PSG_VDP_20261222.md` §1. Nenhum gate promovido; `BlockUnresolved`/UNKNOWNs preservados.
>
> **Reconciliação pós-#1983 — auditoria SUN V2 de 22/12/2026:** o bloco de continuidade abaixo cita `51e81b7e4597d9051d7f79f4486dade27c59b086` como HEAD da main, mas o commit posterior `de0a94ace0adb89992556eac99528e441ac26a54` ("docs: reconcile current mainline and open PR audit", PR #1983) já está na main auditada. Permanecem abertas somente as PRs #1981 (Desktop) e #1982 (benchmark VDP isolado), ambas Draft/hold sem autorização de merge. Esta reconciliação não promove gate nem altera contratos; ver `docs/architecture/AUDIT_SUN_V2_20261222.md`.

> **Atualização de continuidade — 22/12/2026 (main HEAD confirmado: `51e81b7e4597d9051d7f79f4486dade27c59b086`):** após o snapshot `b72d3002a53f9e60de25e51920567a4c93f0f89c`, foram integrados #1977 (tile-row fetch cache), #1978 (planar row LUT e A/B de renderer) e #1980 (matriz documental SMS-MEM-002). O HEAD atual da main é o merge de #1980. Na auditoria inicial de 22/12, #1981 e #1982 eram as PRs abertas encontradas; esta própria PR #1983 foi criada depois para reconciliar a documentação. As três têm base no HEAD indicado e permanecem Draft/hold, sem reviews formais registradas. #1981 (Desktop) tem CI PASS no HEAD `202cf891c24898ba486dbfcc88612f67b9a1bf4c`, mas UI-5 físico Windows permanece pendente. #1982 (benchmark VDP isolado) tem CI e benchmark dedicado PASS no HEAD `0c17fbfde7eb26f17d02adc79f5050c2bc9ea5ec`, mas aguarda revisão independente. Em ambas, VDP mainline A/B está SKIPPED e não conta como PASS. PRs antigas #1917 e #1929 foram fechadas como supersedidas pelas portagens #1981 e #1982. Nenhuma das duas PRs está autorizada para merge; não alterar main diretamente. Preserve CHRONOS como autoridade temporal, execução serial, `BlockUnresolved`, UNKNOWNs e a proibição de versionar ROM/BIOS. Nenhum gate foi promovido.
>
# SUN V2 — estado operacional — 22/12/2026

**Main code baseline:** `b72d3002a53f9e60de25e51920567a4c93f0f89c` (após PRs #1972, #1968, #1973, #1974 e #1975).
**Escopo deste snapshot:** estado operacional após integração do shell runtime SMS e host desktop Slint. Não altera gates, contratos de hardware, reset ou timing físico.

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
| FACT | PR #1972 e #1968 foram integradas nos SHAs registrados; os checks pré-merge aplicáveis passaram nos HEADs exatos. CI pós-merge #1972 passou; CI pós-merge #1968 estava em execução no snapshot. |
| OBSERVATION | A montagem de 192 scanlines e o carregamento imutável de mídia são cobertos por testes de software; as fronteiras são sintéticas e não provam raster timing físico, boot ou gameplay. |
| UNKNOWN | Fase física Tone-2/noise, reset/divider, clock regional, borda física de escrita, phase/epoch raster, mapper/BIOS, IRQ e modelo elétrico/analógico. |

## Estado de integração SMS e PRs

- **PR #1972 — MERGED:** squash SHA `a80c4f3b2a64b93adde41cdc7120c8e3aa08da41`; PR HEAD validado `2b954caed7cdfc900855b3965a63054d081b0034`. CI pré-merge #51112070463 e pós-merge #51114807772 SUCCESS nos SHAs exatos. Adiciona o shell headless `SmsRuntime`, dispatch de fronteiras VDP fornecidas pelo chamador e montagem incremental de frame de 192 linhas ativas.
- **PR #1968 — MERGED:** squash SHA / code baseline `15099d43e25b151c6d131e892f554bfe7c672ea2`; PR HEAD validado `a477a0ce807bf544b760211f64d931c1d5cd0d80`. CI pré-merge #51115821492 SUCCESS; PSG benchmark #51115821256 e temporal benchmark #51115821294 SUCCESS. CI pós-merge #51117156140 concluiu SUCCESS no merge SHA `15099d43e25b151c6d131e892f554bfe7c672ea2`. Workspace fmt, Clippy, testes, Release, regressão direcionada Z80/VDP/PSG, A08-5, isolamento V1, validação de workflows, R3 exact-source, higiene documental e required quality status passaram. FM, SMS memory/firmware/integration e jobs condicionais ficaram SKIPPED e não foram contados como PASS; PSG benchmark pós-merge #51117156032 também passou. Integra host Slint e carregamento de mídia imutável via `SmsRuntimeMedia`.
- **PRs supersedidas:** #1967 foi fechada em favor de #1972; #1969 foi fechada em favor de #1968. A implementação antiga de runtime não deve ser reintegrada.
- **PRs ainda abertas, todas Draft/hold:** #1958 (base em benchmark branch, A/B somente nessa cadeia); #1961 (DI/EI sem workload/trace autorizado conforme matriz Z80); #1932 (base em branch de tile cache e A/B SKIPPED); #1929 (benchmark em branch de sprite-row-fetch, A/B SKIPPED); #1917 (alternativa SDL3 concorrente, ainda não reconciliada com a linha Slint atual). Nenhuma está apta a merge no estado auditado.
- SMS continua prioritário sobre SG-1000; CHRONOS é a única autoridade temporal; não inventar microtiming, não copiar V1, preservar `BlockUnresolved`/UNKNOWN e não versionar ROM/BIOS.

## SMS Runtime e host desktop — capacidade e limites

- `SmsRuntime` executa serialmente a máquina até uma fronteira CHRONOS explícita fornecida pelo chamador. O runtime não inventa período de linha, HPos, fase raster ou clock físico.
- `SmsRuntimeFrameAssembler` aceita 192 scanlines ativas em ordem e produz um frame em memória. Os testes usam fronteiras sintéticas (8 ticks por linha); isso é OBSERVATION de software, não temporização de hardware nem gameplay.
- `SmsRuntimeMedia` lê a mídia para buffer imutável e registra identidade de conteúdo. Não seleciona mapper, não mapeia BIOS, não constrói uma máquina executável e não realiza boot.
- A GUI Slint carrega e mantém a mídia, mas `session-ready` permanece falso. Não cria `SmsMachine`, não chama APIs de T-state e não agenda ciclos.
- SMS-MEM-002, SMS-IO-001, SMS-IRQ-001 e SMS-TIME-001 permanecem nos estados previamente registrados. Mapper/cartridge writes e I/O de produção permanecem `BlockUnresolved`; BIOS/boot, IRQ, PCM, frame timing físico e gameplay não estão habilitados.
- **Gates sem alteração:** G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. Nenhuma das duas PRs promoveu gate.

## Fontes principais

- [PR #1972 — SMS runtime headless](https://github.com/leonardo201800478/SUN/pull/1972)
- [PR #1968 — Slint desktop host e media](https://github.com/leonardo201800478/SUN/pull/1968)
- [Post-merge CI #1972](https://github.com/leonardo201800478/SUN/actions/runs/51114807772)
- [PR CI #1968](https://github.com/leonardo201800478/SUN/actions/runs/51115821492)
- [PSG microbenchmark report](docs/performance/PSG_MICROBENCH_001.md)
- [SMS1 PSG evidence ledger](docs/sms/PSG_SMS1_001.md)
- [Gearsystem runtime workflow](.github/workflows/psg-gearsystem-runtime.yml)
- [GEAR-006 workflow](.github/workflows/psg-gearsystem-gear006.yml)
- [Issue #1509](https://github.com/leonardo201800478/SUN/issues/1509)
- [Issue #1525](https://github.com/leonardo201800478/SUN/issues/1525)


## Verificação pós-merge documental — 22/12/2026

- **PR #1973 — MERGED:** merge SHA e novo HEAD de `main`: `25493940544702245876fe39a22a8c853cab2a04`.
- **CI pós-merge:** workflow run #51118975675 concluiu SUCCESS nesse HEAD. V2 change-impact, R3 exact-source package, documentation patch hygiene e required `Rust quality and unit regression` passaram. Os jobs de compilação/testes de código ficaram SKIPPED pelo classificador docs-only e não foram contados como PASS.
- **CI pós-merge da PR #1968:** run #51117156140 concluiu SUCCESS no merge SHA `15099d43e25b151c6d131e892f554bfe7c672ea2`; verificação detalhada registrada no cabeçalho operacional.
- **Main HEAD confirmado por `refs/heads/main` após PR #1975:** `b72d3002a53f9e60de25e51920567a4c93f0f89c`.


## PR #1975 — matriz de regressão Sega Mapper (22/12/2026)

- **Escopo:** somente teste em `crates/sms-memory/src/lib.rs`; cobre os quatro valores de `FFFC[1:0]` e os três registradores `FFFD–FFFF`, com ROM sintética de 512 KiB, leitura dos bancos selecionados e RAM mirror.
- **PR HEAD validado:** `ca2960c994faa608eacdc3dbb65445fd762c17cf`; **merge SHA / main HEAD:** `b72d3002a53f9e60de25e51920567a4c93f0f89c`.
- **CI PR #51122469727:** SUCCESS. **CI pós-merge #51123017639:** SUCCESS no merge SHA.
- **Checks aplicáveis:** change-impact, `git diff --check`, Windows Z80/VDP/PSG/SMS memory/SMS machine — fmt, Clippy `-D warnings` e testes — PASS; required `Rust quality and unit regression` SUCCESS. Workspace completo, Release, FM, firmware, R2/R3/R4, V1 isolation e outros jobs não aplicáveis ficaram SKIPPED e não foram contados como PASS.
- **Limite:** nenhum código de produção foi alterado; mapper/cartridge writes continuam `BlockUnresolved` em `SmsMachine`. A PR não fecha SMS-MEM-002, não habilita SRAM/ROM-write/BIOS mapping e não promove gates.
- **Correção de CI:** o primeiro candidato `4b58d7c1aebe468c1cdb0a0b67b77a2aae26ae7d` falhou somente no `cargo fmt --check`; a disposição da constante foi corrigida no HEAD validado acima. O run inicial não foi contado como PASS.

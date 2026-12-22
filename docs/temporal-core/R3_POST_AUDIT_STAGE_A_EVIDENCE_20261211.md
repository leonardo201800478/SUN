# SUN V2 — evidências da Etapa A pós-auditoria (R3)

**Data:** 11/12/2026
**Baseline inspecionada:** `main` SHA `c84ef531c662de903978ff80e6bd83248cc7e8be`
**PR de trabalho:** [#1646](https://github.com/leonardo201800478/SUN/pull/1646)
**Classificação:** documentação e rastreabilidade; não é aprovação de gate.

## 1. Resultado executivo

A Etapa A avançou a rastreabilidade do baseline Rust, a leitura dos testes `schedule_microstep`, a distinção das arestas de comparação P-A/P-D/R2, a identificação dos relógios C16 e o inventário de riscos de overflow.

| Item | Resultado nesta revisão | Limite |
|---|---|---|
| V1 — delta documental | **PASS (paths, evidência anterior preservada)** | O compare anterior permanece limitado a paths; não é auditoria de conteúdo/semântica. |
| V2 — isolamento | **PASS (paths, evidência anterior preservada)** | Não transfere validação CI para SHA posterior. |
| V3 — `schedule_microstep` | **PARTIAL (global)** | R2→P-A e P-A→P-D diretos nos casos declarados; P-D→R2 é transitivo, não uma terceira comparação independente. |
| V4 — `ResourceExhausted` | **PASS — MUTATION CLASS EXERCISED** | Mutante persistente de `watermark_common` morto em #48864924040; controle restaurado 538/538 PASS em #48865472824. Escopo não cobre todas as mutações possíveis. |
| V5 — FUP-01/aceitação | **RATIFICADO COM RESSALVAS** | FUP-01 permanece PARTIAL; o responsável ratificou os limites e gatilhos F-08 no SHA congelado `992581ced068d0f243355013aba553c20d12d46d`. A ratificação não aprova R3. |
| V6 — baseline Rust | **PASS — INVENTÁRIO E DISPOSIÇÃO DOCUMENTAL** | Todos os 11 membros do workspace foram listados. Revalidação técnica futura permanece pendente; não há seleção de arquitetura. |

**Disposição de gate:** R3 continua HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED. Nenhuma alteração de código Rust, oracle R2 ou contrato R1 foi feita.

## 2. F-01 — inventário e disposição dos crates Rust

### 2.1 Método e autoridade

O workspace `SUN-V2/Cargo.toml` na baseline consultada declara 10 crates em `crates/` e um pacote de benchmark em `benchmarks/temporal`. Foram conferidos os manifests de cada membro e os registros de origem/escopo nas PRs históricas indicadas abaixo.

A PR #1555 registra que a autorização R5 anterior (#1364) foi supersedida pelo reset de governança de 04/12/2026. O reset preserva código, PRs e aprovações históricas, mas não concede autorização atual. Portanto, a presença de um crate na `main` e o PASS histórico do seu escopo não significam aprovação sob os gates atuais.

### 2.2 Matriz de disposição

| Crate/pacote | Origem principal | Escopo documentado | Disposição atual | Revalidação necessária antes de eventual reutilização |
|---|---|---|---|---|
| `sun-chronos-time` (`crates/chronos-time`) | #1366; integração #1368 | `MachineTime`, razões racionais, conversão exata, fase/resto, preview/commit e restore | **KEEP AS HISTORICAL BASELINE; REVALIDATE**. Não é decisão atual por u128 nem autorização de produção. | R1 v0.3.22/R2 vigentes; overflow em cada operação pública; limites/horizonte por perfil e fase; preservação de resto/fase; atomicidade de erro; snapshots. |
| `sun-chronos-coordinator` (`crates/chronos-coordinator`) | #1371–#1373 | Seleção do limite conservador e representação de empates/identidades | **KEEP AS HISTORICAL BASELINE; REVALIDATE**. Não equivale a scheduler/dispatcher completo. | Contratos R1/R2; horizonte seguro; avanço limitado; eventos/deadlines; causalidade; cancelamento/gerações; erros e snapshot de pendências. |
| `sun-z80-core` (`crates/z80-core`) | #1368 | Fatia Z80 inicial com instruções/integração limitadas | **KEEP AS HISTORICAL BASELINE; REVALIDATE**. Não declarar CPU SMS completa. | Semântica Z80 guiada por jogos/testes discriminantes; M-cycles/T-states; flags/prefixos; IRQ/NMI/acknowledge; integração temporal somente após R5. |
| `sun-bus-core` (`crates/bus-core`) | #1368 | Primitivas comuns de barramento | **KEEP AS HISTORICAL BASELINE; REVALIDATE**. | Ownership, amostragem/commit, causalidade, transações suspensíveis/retomáveis e isolamento da GUI/host. |
| `sun-z80-bus-adapter` (`crates/z80-bus-adapter`) | #1368; extensão de I/O #1504 | Adapter transacional e limites de acesso do Z80 | **KEEP AS HISTORICAL BASELINE; REVALIDATE**. | Exactly-once, WAIT externo versus TW automático versus WAIT de fixture, I/O M-cycles e retry/retomada; não inferir comportamento não coberto. |
| `sun-z80-chronos-bridge` (`crates/z80-chronos-bridge`) | #1377 | Grants de T-state, identidade, horizonte e composição com adapter | **KEEP AS HISTORICAL BASELINE; REVALIDATE**. O registro operacional classifica a integração como parcial. | Obrigações causais/deadlines, WAIT/TW, sample/commit, falhas pós-grant, retomada e integração com máquina SMS; confrontar com R1/R2 vigentes. |
| `sun-observability` (`crates/observability`) | #1413 | Ring de diagnóstico RAM-first, capacidade fixa e captura sem alocação | **KEEP AS INFRAESTRUTURA AUXILIAR; REVALIDATE**. Não tem autoridade temporal. | Limites de capacidade, overwrite/drop, consentimento/host, ausência de alocação no caminho de captura e não interferência no determinismo. |
| `sun-sms-memory` (`crates/sms-memory`) | #1500 (linhagem #1496–#1499) | Memória SMS, RAM e mapper Sega dentro dos limites documentados | **KEEP AS HISTORICAL DEVICE SLICE; REVALIDATE**. PASS histórico é restrito ao SMS-MEM-001. | Perfis/revisões de mapper, bancos e limites de ROM, I/O/bridge, comportamento UNKNOWN e integração à máquina; não inferir compatibilidade geral. |
| `sun-sms-vdp` (`crates/sms-vdp`) | #1502 | Device-state core: portas, comando, VRAM/CRAM, registradores e flags parciais | **KEEP AS HISTORICAL DEVICE SLICE; REVALIDATE**. Sem clock, renderer, bridge de I/O ou fase sub-scanline. | Limites observáveis VDP, edge de escrita ainda UNKNOWN, IRQ, status parcialmente dirigido, perfil e integração temporal. |
| `sun-sms-psg` (`crates/sms-psg`) | #1515; revisão/seguimentos #1517, #1519 e #1530 | Núcleo digital device-local SN76489, com avanço de clock fornecido pelo chamador | **KEEP AS HISTORICAL DEVICE SLICE; REVALIDATE**. Não significa PSG integrado à máquina nem autoriza YM2413. | Contrato de áudio/perfil, divisor/fase, escrita/latch, ruído e políticas UNKNOWN; integração só depois dos gates atuais e da estabilização exigida. |
| `sun-chronos-bench` (`benchmarks/temporal`) | #1389 | Benchmark Rust de aritmética temporal/alternativas de agenda | **KEEP AS RESEARCH-ONLY**. Não é runtime nem prova de desempenho do emulador integrado. | Reutilizar apenas com hipótese e workload explícitos; atualizar ambiente/runner/SHAs; não converter microbenchmark em decisão arquitetural isolada. |

### 2.3 Disposição consolidada

- **Manter no repositório:** os 11 membros, como artefatos históricos identificados e rastreáveis.
- **Revalidar antes de reutilizar:** todos os crates que participem de uma futura fatia de produção, contra os contratos e gates então vigentes.
- **Substituir:** nenhum componente foi autorizado a ser substituído nesta etapa.
- **Descartar/remover:** nenhum componente foi autorizado a ser descartado nesta etapa.
- **Adoção arquitetural:** nenhum crate, conjunto de crates ou candidato P-A/P-D/P-E é selecionado por esta matriz.
- **Relação com P-A/P-D/P-E:** os protótipos comparados em R3 são modelos Python descartáveis. Não constituem comparação diferencial direta de todos estes crates Rust. O baseline Rust deve ser avaliado separadamente no processo R4 autorizado, não presumido equivalente por coexistência na workspace.

O registro operacional já existente na `WORK_STATE.md` contém marcos TIME-001, COORD-001, Z80-001, BUS-001, Z80-INT-001, TIME-REP-001/002, TIME-BENCH-001, SMS-MEM-001, VDP-SMS1-001 e Z80-IO-001. A presente matriz complementa esse quadro com a cobertura explícita dos membros `observability`, `sms-psg` e `benchmarks/temporal`, e separa o núcleo digital PSG do marco de integração PSG completa (`PSG-001`, ainda NOT STARTED no quadro operacional).

## 3. V3/F-02 — grafo real de comparação de `schedule_microstep`

A leitura de FUP-01 §§15–17 e dos testes confirma três níveis distintos:

1. **R2→P-A (direto):** `test_schedule_microstep_chain_zero_one_two_then_rejects_over_limit_matches_r2`.
2. **P-A→P-D (direto):** `test_p_d_w05_schedule_microstep_chains_zero_one_two_then_rejects_over_limit_atomically`.
3. **P-D→R2 (somente transitivo):** inferido apenas pela composição das duas arestas anteriores nos casos/descritores cobertos. Não existe uma terceira execução independente P-D versus R2.

Nos testes, o limite é 2; as chamadas aceitas avançam 0→1 e 1→2; a terceira solicitação retorna exatamente `ResourceExhausted`. O teste P-A compara código, claimed e projeção canônica; a projeção inclui deadlines, cancelamentos pendentes, watermark e max_microsteps. As verificações de identidade exigem que o objeto de livro retornado na rejeição seja o mesmo objeto de entrada. O teste P-D/P-A também compara projeção normalizada e identidade do estado retornado.

**Classificação mantida: PARTIAL global.** A relação é direta apenas para as operações/fixtures declaradas. A operação permanece fora do corpus W05 lifecycle de sete testes e fora do benchmark C16. W06 físico UNKNOWN e W07 físico UNKNOWN/BLOCKED permanecem inalterados.

## 4. V4/F-03 — atomicidade de `ResourceExhausted`

**FACT:** os testes existentes verificam `ResourceExhausted`, preservação do livro/estado em relação ao oracle/comparador, igualdade da projeção canônica e identidade do objeto de entrada no retorno de erro.

**Resultado executado:** no commit mutante `77b8e4a044424ca1f03cbf7fcdab4cc4259115c1`, a branch `schedule_microstep` alterou deliberadamente `ADeadlineBook.watermark_common` antes de retornar `ResourceExhausted`. CI [#48864924040](https://github.com/leonardo201800478/SUN/actions/runs/48864924040), Windows Server 2025 x64 / Python 3.14.10, executou a suíte R3 completa: 2 falhas, 0 erros. A falha primária foi `test_schedule_microstep_chain_zero_one_two_then_rejects_over_limit_matches_r2`, em `canonical_book`: P-A retornou `watermark_common = Fraction(10, 1)` e R2 manteve `None`. O teste P-D/P-A também detectou a projeção P-A alterada; não é uma segunda comparação independente contra R2. Artefato #16564299790, SHA-256 `b4ff7a022ef4de434dbb8b6ba69248b77643650fc141e7a57aab38a3bd1862b8`.

O código original foi restaurado no commit `a68525924df2e6cdb89c3b126e61b6de36c500ee`; o blob da fonte restaurada (`557636dedf8e1836bb5fbf7e50daeb7630311a22`) coincide byte a byte com a fonte de `main`. CI de controle [#48865472824](https://github.com/leonardo201800478/SUN/actions/runs/48865472824), no SHA restaurado `2b603b4b9af3dca4b3cd590682efa31219d59d3e`, concluiu o passo `complete_r3_unittest_suite = PASS`: 538 testes, 0 falhas, 0 erros. Artefato #16562959572, SHA-256 `14b9bb8e16f75918974a00750fed2cf0516ad96c49f8a70c1c926947c414ff92`. O relatório registra `exact_checkout_identity = PASS`, `r1_r2_protected_content_unchanged = PASS` e `worktree_clean_before_and_after = PASS`; R2 independente e produção permaneceram NOT RUN por escopo.

**Disposição:** **F-03 DISPOSTO PARA A CLASSE DE MUTAÇÃO EXECUTADA**: o teste mata a mutação persistente de `watermark_common` e o controle no código restaurado passou (538/538). Não generalizar o resultado para todas as mutações possíveis nem para semântica física/produção.

## 5. F-06 — APIs de relógio C16

Inspeção de `bench_p_a.py`, `bench_p_d_p_e.py` e `benchmark_statistics.py` confirmou:

| Finalidade | API | Unidade | Política |
|---|---|---|---|
| Wall-time | `time.perf_counter_ns()` | nanossegundos | Usado para duração dos samples. |
| CPU-time da thread corrente | `time.thread_time_ns()` | nanossegundos | Usado somente se a resolução observada for utilizável. |
| Estimativa de resolução CPU | Diferença entre leituras sucessivas de `thread_time_ns()` durante janela limitada por `perf_counter_ns()` | nanossegundos | Retorna a primeira diferença positiva observada durante a janela de até 100 ms. |
| Limiar de aceitação CPU | `MAX_CPU_CLOCK_RESOLUTION_NS = 10_000` | nanossegundos (10 µs) | `cpu_clock_is_usable` aceita somente resolução positiva ≤ 10.000 ns. |

Na campanha C16 de referência, ambiente documentado: Windows Server 2025 x64, Python 3.14.10; resolução observada de `thread_time_ns` = **15.625.000 ns**, acima do limiar. Resultado correto: **CPU-time SKIPPED_COARSE_RESOLUTION; somente wall-time foi retido**. O relatório não fornece uma medição empírica separada da resolução de `perf_counter_ns`; portanto, não atribuir a ele um valor numérico de resolução não documentado. Outliers de wall-time podem incluir scheduler do host.

Esta constatação fecha a identificação das APIs e da regra de descarte (F-06), não transforma CPU-time em métrica válida e não amplia o escopo sintético de C16.

## 6. F-07 — obrigações de overflow/horizonte para R4/R5

**FACT de implementação inspecionada:** `MachineTime` usa `u128`; `ClockRatio` armazena numerador/denominador positivos reduzidos em `u64`. O crate `sun-chronos-time` usa `checked_add`, `checked_sub`, `checked_mul` e conversões checked em operações temporais relevantes; falhas são reportadas como `ClockError::ArithmeticOverflow`. A comparação fracionária de `RationalInstant` usa produto de dois valores `u64` em `u128`, cujo limite matemático cabe em `u128`.

**Evidência documental existente:** `TIME_REP_002_BOUNDS_AND_EDGE_GRID_2026-12-01.md` descreve limites condicionais, incluindo razões 3:1 e candidato PAL, fase zero/máxima, horizonte e falha atômica. A própria documentação classifica as premissas de clock/perfil/phase como condicionais ou UNKNOWN; não é licença para transformar valores nominais em fase física comprovada.

**Risco/obrigação futura (não é finding de defeito):**

- demonstrar ausência de overflow em cada intermediário, não apenas no resultado final;
- testar limites imediatamente abaixo/no/acima do horizonte para cada razão/perfil aceito;
- provar erro explícito e falha atômica em avanço, conversão, edge futuro, comparação e restore;
- demonstrar conservação exata de resto/fase em avanço particionado e contínuo;
- validar snapshots/restores próximos aos limites;
- documentar limites de sessão e horizonte comum/local;
- não usar saturação como substituto silencioso de overflow; qualquer saturação exigiria contrato explícito;
- manter ponto flutuante fora da verdade temporal.

**Disposição:** manter como risco/critério de entrada de R4/R5. Não escolher u64/u128, não alterar política de overflow e não modificar o código nesta etapa.

## 7. Proveniência e limites remanescentes

- Baseline documental da revisão: `main` SHA `c84ef531c662de903978ff80e6bd83248cc7e8be`.
- SHA executável/código-testes R3 de referência: `982d322be9c0295d6c69130481ae7c0e0c4e10d4`, CI #48562742052 SUCCESS, Windows x64; 234 testes R3 e W05 com sete testes/87 fixtures/116 cortes. Jobs R2 full-suite, Rust, PowerShell, PSG, V1 isolation e workflow validation foram SKIPPED.
- SHA documental integrado usado na proveniência anterior: `78ed831ec106ae82044d3827d6912755362a845a`, CI #48563541894 SUCCESS. Esse resultado é distinto da execução de código/testes.
- Esta atualização é documental e está na PR #1646; ainda não foi integrada à main. A CI aplicável deve ser lida no HEAD final da PR. Nenhum PASS de SHA anterior é transferido.
- **Snapshot histórico pré-ratificação:** a aceitação de limites em 09/12 era decisão de escopo, não aprovação R3; naquele momento, ainda não havia ratificação no SHA final.
- FUP-01 permanece PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; C16 SYNTHETIC_EXPERIMENT; NO CANDIDATE SELECTED.

## 8. Estado da Etapa A

| Finding | Resultado | Próxima condição |
|---|---|---|
| F-01 | **DISPOSTO — inventário completo** | Revalidação técnica somente em fase autorizada; não implica adoção. |
| F-02 | **DISPOSTO COM LIMITE — PARTIAL** | Preservar grafo direto/transitivo e não alegar paridade global. |
| F-03 | **DISPOSTO — MUTANTE ESPECÍFICO KILLED + CONTROLE PASS** | Resultado limitado à mutação persistente de `watermark_common` executada; não generalizar a outras mutações. |
| F-04 | **PASS — PROVENIÊNCIA DOCUMENTAL RASTREADA** | HEADs e CIs exatos das PRs #1646, #1648, #1649, #1650, #1651 e #1652 registrados em `WORK_STATE.md`; SHA de referência congelado da ratificação `992581ced068d0f243355013aba553c20d12d46d`; SHA de preflight `1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4`. Checks não aplicáveis permanecem SKIPPED, não PASS. |
| F-05 | **PASS — PUBLICAÇÃO NA MAIN** | Publicação documental pelas PRs #1646, #1648, #1649, #1650 e #1651; gerador do pacote exato pela PR #1652. Preflight no SHA de `main` `1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4`, CI #48893665651. |
| F-06 | **DISPOSTO** | CPU-time permanece SKIPPED; wall-time é a única métrica temporal utilizável da campanha descrita. |
| F-07 | **REGISTRADO COMO RISCO** | Revalidar no R4/R5; sem decisão de representação/overflow nesta etapa. |
| F-08 | **RATIFICADO COM RESSALVAS** | Ratificação explícita da matriz de limites/gatilhos no SHA congelado `992581ced068d0f243355013aba553c20d12d`; não aprova R3. |

**Registro histórico da revisão inicial:** naquele momento, F-08 e publicação integral ainda estavam pendentes. O addendum §11 registra a ratificação e o preflight subsequentes; nenhuma dessas ações promove o gate R3.


## 9. Publicação e F-08 — proposta de ratificação (11/12/2026; estado pré-ratificação)

- PR #1646 integrada: merge SHA `01e9f70ae45d4c5e2eb820830a616cfbf65df2b9`; CI #48866098223 SUCCESS no HEAD documental exato, com change-impact, hygiene e quality/unit supervisor PASS; testes funcionais R2/R3/Rust e verificações específicas não aplicáveis SKIPPED.
- PR #1648 integrada: merge SHA `e2ffc9c12f1266a4710172c54a8ab0eb7abcbaaf`; CI #48866646447 SUCCESS no HEAD documental exato, com change-impact, hygiene e quality/unit supervisor PASS; R2/R3/Rust e verificações específicas não aplicáveis SKIPPED.
- F-03 permanece disposto somente para a mutação persistente de `watermark_common` exercitada: mutante morto em #48864924040 e controle restaurado 538/538 em #48865472824. Não é cobertura universal.
- F-05: publicação documental na main concluída pelas PRs #1646/#1648. F-04: proveniência dos dois HEADs e CIs acima registrada separadamente.
- F-08: proposta de limites e gatilhos de reabertura publicada no addendum de [R3_CLOSEOUT.md](R3_CLOSEOUT.md). A aceitação histórica de 09/12 é preservada em `R3_OWNER_ACCEPTANCE_LIMITS_20261209.md`; a ratificação no SHA de fechamento continua pendente de confirmação explícita do responsável.

**Estado histórico da Etapa A:** PARCIAL naquele estágio; publicação e proveniência documental concluídas, mas F-08 ainda não ratificado naquele momento. O estado atualizado está no §11; R3 continua HOLD / NÃO APROVADO.


## 10. Proveniência da publicação da proposta F-08 (11/12/2026; estado pré-ratificação)

- PR #1649 integrada por squash merge, SHA `27175847b288d95e3f7fd73879acf263b2fb5173`; HEAD validado `5a8d85f7a34c4c56e1e7e9d958f55340652ab722`; CI #48892227068 SUCCESS.
- Change-impact, documentation patch hygiene e Windows x64 quality/unit regression PASS. Workflow validation, R3 disposable prototypes, V1 isolation, R2 reference, PSG, Rust workspace e PowerShell SKIPPED; não contabilizar como PASS.
- F-05: proposta F-08, limites e gatilhos de reabertura publicados na `main`. F-08 continua aguardando ratificação explícita do responsável no SHA de fechamento.

**Estado histórico da Etapa A:** PARCIAL naquele estágio; preflight integral e ratificação F-08 pendentes naquele momento. O estado atualizado está no §11; R3 continua HOLD / NÃO APROVADO.


## 11. Ratificação F-08 e preflight de acessibilidade (11/12/2026; estado pré-pacote)

- **F-08:** ratificado explicitamente pelo responsável para a matriz de limites e gatilhos publicada em `R3_CLOSEOUT.md`, tendo como SHA congelado de referência `992581ced068d0f243355013aba553c20d12d46d`.
- **V5:** FUP-01 continua PARTIAL; a aceitação dos limites não transforma relações transitivas em comparação direta, não elimina UNKNOWN/BLOCKED e não seleciona candidato.
- **Preflight:** a árvore Git completa do SHA congelado continha 1.311 entradas (`truncated=false`). A inspeção de links Markdown nos documentos operacionais encontrou três referências locais incorretas (duas em WORK_STATE, uma em ROADMAP); os caminhos corretos foram identificados e estão corrigidos nesta PR. Os links dos outros documentos operacionais examinados resolveram.
- O preflight final será repetido após a publicação do pacote-fonte exato pela CI, conforme registrado no §12.

**Gate preservado:** R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED. Nenhum código de produção CHRONOS/V2 autorizado.


## 12. Preflight final do pacote e conclusão da Etapa A (11/12/2026)

- SHA de `main`: `1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4`.
- CI #48893665651 SUCCESS: change-impact, isolamento V1, workflow validation, source package e quality gate PASS; jobs R2/R3/Rust/PowerShell/PSG/docs-format SKIPPED por não aplicabilidade.
- Artifact ID `16577857915`, nome `sun-v2-r3-source-1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4`, retenção até 10/01/2027. ZIP fonte interno: 6.274.483 bytes; SHA-256 `9f78ba9a5e739e994e0f7a51014ecff57f153bf7dcbb1d705756a8b8cefff607`. Artifact externo: SHA-256 `1f623a394b0005a695b98611d32da234503b8e407a980e26be4bf29cd6f8ef8b`.
- `SOURCE_PROVENANCE.txt` confere repositório, SHA, `event=push` e `ref=refs/heads/main`; checksum confere; `unzip -t` sem erros; 1.101 arquivos no ZIP = 1.101 blobs na árvore Git (1.311 entradas, `truncated=false`).
- Pacote contém 87 arquivos `benchmarks/r3`, 10 workflows e 16 documentos R3/temporais relevantes. Conteúdos-chave de P-A/P-D, W05/W06/W07/W09, FUP-01/FUP-02/FUP-03, C16, corpus e runners foram acessados; todos os links Markdown locais dos sete documentos operacionais auditados resolvem.

**Etapa A pós-auditoria: CONCLUÍDA. Preflight: READY FOR EXTERNAL AUDIT.** A prontidão não aprova R3. R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED.

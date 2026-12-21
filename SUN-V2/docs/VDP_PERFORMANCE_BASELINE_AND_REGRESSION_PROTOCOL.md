# SUN V2 — SMS1 VDP: baseline de desempenho e protocolo de regressão

**Status:** baseline experimental de referência; não certifica a completude funcional do VDP nem autoriza promover gates.
**Escopo:** renderer estático SMS1 Mode 4, 256 × 192, sem áudio, scheduler, Z80, GUI, apresentação host ou pacing.
**Regra central:** nenhum ganho de desempenho compensa regressão de acurácia, determinismo ou comportamento já validado.

## 1. Objetivo

Registrar uma referência reproduzível de desempenho do VDP e estabelecer como comparar futuras implementações — registradores, modos gráficos, atributos de tile, sprites, composição, conversão de cor e, quando houver contrato temporal comprovado, recursos raster.

A finalidade é identificar se uma nova funcionalidade ou caminho de instrução introduz custo desproporcional, regressão de throughput, aumento de latência de cauda ou alocação/trabalho repetido. O benchmark não deve induzir a omissão de comportamento de hardware para preservar FPS.

## 2. O que o benchmark mede

O benchmark está em `SUN-V2/benchmarks/vdp` e mede três caminhos independentes:

- **sprites:** avaliação SAT e composição da camada de sprites para 192 scanlines; não compõe o background nem cria um frame composto completo.
- **indexed:** renderização estática Mode 4 com background e avaliação/composição de sprites, produzindo scanlines indexadas por paleta.
- **rgb8:** o caminho indexed acrescido da conversão de CRAM para RGB8.

Carga sintética determinística documentada:

- saída de 256 × 192;
- 64 sprites 8 × 8 configurados em oito grupos; até oito sprites visíveis por scanline nas bandas ativas;
- padrões de tiles e paleta CRAM não uniformes;
- entrada de vertical scroll fixa (zero nas 192 linhas);
- três lotes de warm-up e 101 amostras medidas por caminho;
- 16 frames por amostra;
- digest calculado sobre pixels e metadados de sprites, estável entre amostras.

Não são carregados ROMs ou BIOS. O benchmark não depende de PSG, YM2413, mixer, CPAL, Slint, WGPU, Scheduler ou Z80.

## 3. Baseline A/B registrado

### 3.1 Otimização de fetch de tile-row — PR #1930

Comparação A/B executada no mesmo runner Windows x64, com três repetições por configuração:

- baseline: `c7821fb5690ccbc2b776b0e8a4271d9be74c3b72`;
- candidato: `d2bc9e424f1b1493f540ab4ac68102ff09387c00`;
- CPU: AMD EPYC 9V45 96-Core Processor;
- Windows Server 2025 Datacenter; rustc 1.100.1.

Medianas de throughput equivalente ao p95 da latência por frame:

| Caminho | Build | Baseline | Candidato | Variação |
|---|---|---:|---:|---:|
| Indexed | Portable | 2.321,53 FPS | 3.121,28 FPS | +34,4% |
| Indexed | Native CPU | 2.722,11 FPS | 5.150,99 FPS | +89,2% |
| RGB8 | Portable | 2.648,26 FPS | 4.051,86 FPS | +53,0% |
| RGB8 | Native CPU | 2.928,95 FPS | 4.740,32 FPS | +61,8% |

O tempo p95 por frame caiu entre 25,6% e 47,2%, conforme a configuração. Digests de sprites, indexed e RGB8 foram idênticos nas seis comparações.

A mudança reutiliza name-table word e quatro bytes de pattern por tile-row, com chave que inclui source_y e coluna. A chave inclui source_y para não reutilizar dados incorretamente quando vertical-scroll lock altera a origem em x=192. O cache é local à scanline.

### 3.2 LUT de expansão planar — PR #1958 (substitui a PR experimental #1931)

A candidata foi reapresentada sobre a baseline de tile-row fetch já integrada, evitando uma cadeia de branches divergente. A comparação válida para a nova PR usa:

- baseline: `41d75589136832ccc7b211f412615dec540648af`;
- candidato: `de53495b6fd40c7215b8a455ea8c47a61332ba77`;
- workflow A/B intercalado: `50863777015`;
- throughput Release: `50863776980`;
- CPU: AMD EPYC 9V45 96-Core Processor;
- Windows Server 2025 Datacenter; rustc 1.100.1.

Variação das medianas (três pares baseline/candidato):

| Caminho | FPS mediano | Tempo p95 por frame |
|---|---:|---:|
| Portable Indexed | +21,1% | −13,4% |
| Portable RGB8 | +18,5% | −16,2% |
| Native Indexed | +21,2% | −14,2% |
| Native RGB8 | +17,5% | −13,5% |
| Portable Sprites | −0,3% | +1,7% |
| Native Sprites | −0,3% | +22,2% |

Os seis digests permaneceram idênticos nos três pares. O caminho Sprites mede apenas `render_sprites_scanline`, não executa a LUT e manteve FPS mediano praticamente inalterado; a variação de cauda Native fica registrada como OBSERVATION de baixa magnitude absoluta, sem ser omitida. Os tempos p95 de todos os caminhos permanecem muito abaixo do limite isolado de 800 FPS. A melhoria relevante está nos caminhos Indexed/RGB8, que executam a LUT.

**Verificação funcional:** teste exaustivo das quatro tabelas (256 valores por plano e oito posições MSB-first) e teste diferencial pixel-a-pixel com VRAM determinística, múltiplos scanlines/scrolls, vertical-scroll lock, flips, masks R3/R4, palette indices, priority e backdrop.

**CI:** A/B #50863777015 e throughput Release #50863776980 concluíram SUCCESS. CI SUN V2 #50863777070 está associado ao HEAD `de53495b6fd40c7215b8a455ea8c47a61332ba77`; os checks finais devem ser confirmados nesse SHA antes de promover a PR. Jobs condicionais SKIPPED não são PASS. A otimização permanece limitada ao renderer estático SMS1 Mode 4 e não promove gates de runtime, raster, IRQ ou gameplay.
## 4. Como interpretar os números

1. Os valores são throughput de um microbenchmark sintético, em runner hospedado. Não são FPS de gameplay, medição do computador do usuário, taxa de apresentação nem prova de temporização raster.
2. O throughput baseado no p95 é calculado a partir da latência p95 por frame; não deve ser confundido com FPS médio ou mediano.
3. Portable e Native CPU são configurações distintas e devem permanecer separadas. Native usa `target-cpu=native` e não representa build portátil.
4. Comparações válidas exigem mesmo runner/classe de CPU, sistema operacional, toolchain, workload, flags e método de amostragem, com SHA exato do baseline e candidato registrados.
5. Digests iguais detectam divergências no conteúdo coberto pelo digest, mas não demonstram por si só equivalência de registradores, eventos temporais, efeitos colaterais ou casos-limite não exercitados.

## 5. Protocolo obrigatório para futuras implementações

Para cada nova implementação que possa afetar o VDP:

### A. Antes da alteração

- Registrar SHA de base, versão do benchmark, runner, toolchain e flags.
- Executar os três caminhos existentes e arquivar todas as repetições, não apenas a melhor.
- Registrar p50, p95 e p99 de latência, throughput correspondente, média, dispersão e digest.
- Identificar qual caminho deve ser afetado pela mudança. Se a alteração for localizada, adicionar microbenchmark específico sem substituir o benchmark de frame completo.

### B. Implementar e provar acurácia primeiro

- Criar testes funcionais/diferenciais antes de avaliar o ganho.
- Comparar saída pixel-a-pixel e metadados relevantes contra uma referência independente ou caminho de referência preservado.
- Cobrir casos-limite pertinentes: limites de tile e scanline, scroll e vertical-scroll lock, flip H/V, masks, seleção de paleta, prioridade, backdrop, clipping, limite de sprites, colisão e overflow.
- Para registradores, validar leitura/escrita, latch, máscaras, efeitos e estado observável aplicáveis.
- Para recursos temporais/raster, não usar este benchmark estático como prova: exigir contrato temporal, ordenação causal e testes CHRONOS específicos. UNKNOWNs permanecem UNKNOWN; não inventar microtiming.
- Preservar determinismo, atomicidade, snapshots e comportamento fail-closed/BlockUnresolved onde aplicável.

### C. Medir o impacto

- Rodar baseline e candidato no mesmo runner e em condições equivalentes; preferir worktree/checkout dos dois SHAs exatos no mesmo job.
- Fazer no mínimo três repetições independentes por configuração e comparar medianas de p50/p95/p99, além de todas as amostras brutas.
- Comparar sprites, indexed e RGB8 separadamente. Não inferir ganho global a partir de um único caminho.
- Se uma funcionalidade acrescentar trabalho obrigatório, registrar o custo incremental esperado e medir também o caminho não afetado para detectar regressões colaterais.
- Investigar qualquer regressão de p95/p99, mesmo quando FPS mediano aumenta. Não esconder regressão de cauda em média agregada.
- Manter digest e testes diferenciais como critérios de correção, nunca como substitutos um do outro.

### D. Critérios de decisão

- **Aceitar:** testes diferenciais relevantes passam; nenhuma divergência de acurácia/determinismo; checks aplicáveis PASS no HEAD exato; impacto de desempenho medido e explicado.
- **Investigar:** digest estável, mas cobertura insuficiente; dispersão alta; regressão de p95/p99; resultado inconsistente entre portable e native.
- **Rejeitar/corrigir:** qualquer divergência funcional, regressão de acurácia, mudança temporal não autorizada ou evidência inconclusiva.
- **Não promover:** qualquer check aplicável falho ou pendente. SKIPPED não equivale a PASS.

Um ganho em FPS não autoriza remover verificações, atalhos sem equivalência demonstrada ou comportamento obrigatório do hardware.

## 6. Matriz de regressão por área

| Área alterada | Caminho de benchmark esperado | Verificação funcional adicional |
|---|---|---|
| Fetch/decodificação de planos | Indexed e RGB8 | Comparação pixel-a-pixel exaustiva/diferencial de padrões |
| Background, scroll e name table | Indexed e RGB8 | Scroll, locks, masks, flip, prioridade e backdrop |
| SAT/sprites e clipping | Sprites, indexed e RGB8 | Limite por linha, clipping, colisão, overflow e ordem |
| CRAM/paleta/conversão | RGB8; indexed se seleção mudar | Todas as entradas/combinações, ordem e canais |
| Composição de camadas | Indexed e RGB8 | Prioridade, transparência, backdrop e sobreposição |
| Registradores/ports/latches | Benchmark afetado após integração | Contratos de leitura/escrita, latch, máscaras e estado |
| Raster, IRQ e writes mid-frame | Não coberto pelo benchmark atual | Novo benchmark temporal + testes CHRONOS; só com evidência de clock/ordenação |

## 7. Comandos de execução

A partir da raiz do repositório:

```powershell
cargo run --manifest-path SUN-V2/Cargo.toml --release --locked -p sun-vdp-bench --bin vdp-bench
.\SUN-V2\benchmarks\vdp\run_windows_benchmark.ps1
```

Para build Native CPU:

```powershell
.\SUN-V2\benchmarks\vdp\run_windows_benchmark.ps1 -NativeCpu
```

Consultar também `SUN-V2/benchmarks/vdp/README.md` para a definição operacional do workload e do runner.

## 8. Estado e limites

Este documento registra evidência de desempenho de renderização estática SMS1 Mode 4. Não declara o VDP completo, não declara compatibilidade com jogos, não habilita raster stepping, não altera CHRONOS e não promove gate. A implementação deve continuar avançando por fatias verificáveis, mantendo a separação entre FACT, OBSERVATION, HYPOTHESIS e UNKNOWN.

**Regra de continuidade:** todo PR futuro que altere o VDP deve citar este documento, registrar baseline/candidato por SHA e anexar resultados funcionais e A/B pertinentes. Se o benchmark existente não representar a nova funcionalidade, deve ser criado um benchmark específico em vez de extrapolar os resultados atuais.

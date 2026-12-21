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

### 3.2 LUT de expansão planar — PR #1931

Comparação A/B contra o baseline #1930, executada no mesmo runner Windows x64, com três repetições independentes por configuração:

- baseline: `d2bc9e424f1b1493f540ab4ac68102ff09387c00`;
- candidato: `0c6e72cb575a04f4eb874b5d170f9058369967f6`;
- CPU: AMD EPYC 9V45 96-Core Processor;
- Windows Server 2025 Datacenter; rustc 1.100.1;
- workflow A/B run `50845268088`; throughput Release run `50845268212`.

Variação das medianas de FPS:

| Caminho | Portable | Native CPU |
|---|---:|---:|
| Sprites | +1,6% | −0,8% |
| Indexed | +21,4% | +19,3% |
| RGB8 | +19,7% | +18,9% |

Variação da mediana do tempo p95 por frame (valor negativo indica menor latência):

- Portable: sprites −8,1%; indexed −36,9%; RGB8 −40,5%.
- Native: sprites −1,6%; indexed −30,6%; RGB8 −17,4%.

Os digests de sprites, indexed e RGB8 permaneceram idênticos entre baseline e candidato nas seis comparações. O throughput baseado no p95 permaneceu acima da meta isolada de 800 FPS nos três caminhos e nas três repetições. Esses resultados caracterizam somente o workload VDP-only e o runner informado; não são medição de hardware local nem prova de desempenho de gameplay.

**Verificação funcional:** o candidato inclui teste exaustivo das quatro tabelas (256 valores por plano e oito posições MSB-first) e teste diferencial pixel-a-pixel contra o renderer de referência, com VRAM determinística, múltiplos scanlines/scrolls, vertical-scroll lock, flips, masks R3/R4, palette indices, priority e backdrop.

**Disposição:** a LUT passou pela revisão funcional e pelos checks aplicáveis no HEAD `0c6e72cb575a04f4eb874b5d170f9058369967f6`. CI SUN V2 run `50845267903` concluiu SUCCESS, incluindo Windows fmt, Clippy, testes do workspace e build Release; change-impact, R3 exact-source, isolamento V1, workflow validation, Linux A08-5 e quality/unit aggregate também SUCCESS. A/B e throughput Release concluíram SUCCESS. Jobs condicionais SKIPPED não foram tratados como PASS. A otimização fica limitada ao renderer estático SMS1 Mode 4 e não promove gates de runtime, raster, IRQ ou gameplay.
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

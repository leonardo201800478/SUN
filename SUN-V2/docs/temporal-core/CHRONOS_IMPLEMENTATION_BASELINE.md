# CHRONOS — baseline de implementação proposta

**Data:** 2026-12-05
**Estado:** DECISÃO TÉCNICA PROPOSTA PARA R5 — não é aprovação de gate nem autorização de código de produção

> **Nota de governança vigente — 14/12/2026:** R5 está IN PROGRESS — NOT APPROVED; F foi aceito como arquitetura semântica; tipos concretos e estrutura de agenda permanecem adiados. Este documento é um conjunto de propostas para avaliação, não uma baseline ratificada. `MachineTime(u128)`, `RationalInstant`, `BinaryHeap`, dispatcher, single-thread, granularidade de avanço e interfaces continuam sujeitos à comparação contra R1 v0.3.22, R2 v0.3.22, evidências R3/R4 e revisão adversarial. A seção 5 não seleciona definitivamente uma estrutura de agenda; o dossiê R5 mantém essa decisão aberta. Nenhum código de produção CHRONOS/V2 está autorizado antes da aprovação formal de R5.

> **Supersessão — 14/12/2026:** a decisão vigente foi consolidada em [R5_CLOSEOUT_20261214.md](R5_CLOSEOUT_20261214.md): Modelo F aceito pelo responsável; política semântica de tempo exato e deadlines adotadas para o closeout; tipo concreto, estrutura física da agenda e otimizações permanecem adiados. Este documento é baseline de implementação e evidência histórica, não fonte de decisão vigente.

**Alvo inicial:** Sega Master System (SMS)
**Base de evidência vigente:** R1 v0.3.22 APROVADA; R2 v0.3.22 APROVADA; R3/R4 aprovados com limitações aceitas; crates e protótipos existentes como evidência/candidatos, não como seleção de arquitetura. A referência R1 v0.3.20/PR #1567 é histórica e foi supersedida.

## 1. Proposta executiva para deliberação

O **CHRONOS híbrido mínimo F** foi selecionado como arquitetura semântica; esta baseline descreve possibilidades de implementação e não seleciona tipos ou estruturas concretas:

1. tempo virtual exato, com contadores inteiros e resto/fase racional;
2. avanço dos dispositivos limitado pelo menor horizonte seguro, deadline autônomo, fronteira externa ou limite causal;
3. sincronização sob demanda imediatamente antes de uma observação ou efeito entre dispositivos;
4. agenda central apenas para deadlines/transições autônomas que precisam ser observadas;
5. execução de CPU/barramento suspensível e retomável nas fronteiras que alteram o resultado observável;
6. coordenação determinística inicialmente single-thread;
7. snapshot/replay como um único corte causal composto.

A arquitetura F não exige lockstep global por T-state, quantum fixo universal, corrotinas, polling de todos os dispositivos ou um scheduler global que transforme cada transição interna em evento. A seleção semântica de F está aceita; as alternativas de implementação continuam abertas.

F é a escolha semântica aprovada, não uma escolha de estruturas concretas. R3 não selecionou P-A, P-D ou P-E e não mediu P-F integrado; não há alegação de superioridade de performance. As alternativas de implementação permanecem adiadas.

## 2. Evidência aproveitável — e limites

### 2.1 Fundações existentes

- `sun-chronos-time`: `MachineTime(u128)`, `ClockRatio`, `RationalInstant`, domínio de clock com fase residual, conversão exata, preview/commit e restore validado.
- `sun-chronos-coordinator`: seleção do limite conservador de avanço, validação de resultados `Reached`, `StoppedAt`, `Blocked` e `Failed`, e preservação de limites simultâneos como conjunto.
- `sun-z80-chronos-bridge`: ponte de T-states/identidade de barramento e proteção de commit exatamente-uma-vez, com cobertura ainda parcial de WAIT/TW, I/O e continuação.
- Resultados históricos de 302/302 testes e 22/22 mutantes direcionados pertencem à revisão antiga do oracle indicada no WORK_STATE; não substituem nem revalidam R2 v0.3.22, e não provam runtime integrado.
- Os modelos auxiliares P_d/H_d (62/62) e R2-B (384/384, 23/23 mutantes) são evidência experimental isolada, não autorização para importar implementação.
- Os protótipos R3/P-A/P-D/P-E e a matriz FUP-01 demonstram cobertura significativa de watermark, admissão e ciclo de vida de deadlines, mas FUP-01 permanece PARTIAL; W06 continua UNKNOWN e W07 UNKNOWN/BLOCKED.

### 2.2 Restrições de desempenho sustentadas — não seleção arquitetural

- `MachineTime(u128)` existe no baseline de código, mas sua adoção como representação de produção não está ratificada. Não migrar para `u64` com base em microbenchmark isolado; largura e limites continuam abertos.
- Não promover o FastScheduler de aproximadamente 9,3 ns/evento: a medição usa uma lane, razão fixa, `u64` e modelo simplificado; não representa o custo do scheduler real.
- Não usar a projeção de 17x como expectativa de ganho do SUN.
- Não colapsar as quatro transições M1 com base em ROM sintética ou microbenchmark.
- Não substituir `BTreeMap`/estrutura atual por array sem perfil real e análise de snapshot.
- Evitar alocação por T-state/instrução/evento recorrente; reservar capacidade e manter hot paths sem alocação sempre que possível.
- Medir throughput headless, frame pacing, áudio e apresentação separadamente.

## 3. Representação temporal — opções candidatas para deliberação R5

### 3.1 Modelo candidato

- Uma coordenada inteira monotônica por perfil (com `MachineTime(u128)` como opção existente) é candidata, não decisão.
- Cada domínio poderia manter ciclos locais, razão reduzida e resto/fase residual exata.
- `RationalInstant` é uma opção para posições fracionárias necessárias à comparação exata de bordas entre domínios; não converter repetidamente por arredondamento.
- Conversões são checked; overflow, razão inválida, regressão ou fase inconsistente produzem erro explícito.
- Frequência nominal, divisor, fase inicial, reset phase, revisão do hardware e incerteza continuam campos separados do perfil.
- Não assumir alinhamento físico de fases só porque frequências são múltiplas matemáticas.

### 3.2 Regra de uso proposta no hot path

O Z80 avança em unidades locais inteiras e o bridge converte fronteiras necessárias. Conversões e comparações racionais ocorrem nas fronteiras entre domínios, não como operação genérica em cada instrução. Fast paths inteiros só podem ser introduzidos mantendo o caminho checked e equivalência exata.

**Questão em aberto:** comparar a representação ampla existente com alternativas limitadas por prova de faixa, overflow, snapshot, conversão e workload. Não congelar epoch universal, largura, tipo ou fast path antes de decisão formal e evidência.

## 4. Política candidata de coordenação

### 4.1 Loop determinístico candidato

O coordenador opera em um único fluxo lógico:

1. recebe o alvo solicitado;
2. obtém o conjunto completo de limites já convertidos para a linha temporal comum;
3. calcula o menor entre alvo, horizonte seguro, deadline autônomo, fronteira externa e limite causal;
4. concede avanço limitado aos participantes relevantes;
5. processa obrigações no limite antes de declarar conclusão semântica;
6. resolve ou registra dependências causais;
7. repete até `Reached(T)`, `StoppedAt`, `Blocked` ou `Failed`.

O coordenador não executa lógica interna dos chips e não avança um dispositivo além do limite concedido.

### 4.2 Sincronização sob demanda

Antes de CPU, barramento ou dispositivo observar/alterar outro dispositivo em T, o destino deve estar sincronizado até o ponto de amostragem ou commit definido pela transação. Não avançar dispositivos sem relação causal com a observação.

### 4.3 Horizonte e admissão

- O horizonte seguro global só pode ser calculado com o conjunto completo de participantes exigidos pela classe de operação.
- Uma conversão ausente/inválida não pode ser ignorada para produzir um máximo parcial.
- O watermark W é monotônico e fecha o corte causal.
- Admissão usa a fronteira definida em R1: W e o progresso convertido dos participantes; timestamp retroativo é rejeitado sem mutação.
- A semântica de `accept_batch()` é atômica: pré-validar o lote inteiro e publicar uma única vez; erro mantém exatamente o estado anterior.
- `input_cursor` é a quantidade de entradas consumidas do log aceito; as entradas consumidas formam prefixo contíguo.

## 5. Agenda de deadlines — candidata para avaliação (nenhuma estrutura selecionada)

Avaliar uma **agenda binária mínima baseada em `BinaryHeap` min-oriented (`Reverse`)**, encapsulada atrás de uma API própria, como candidata de implementação. A adoção permanece pendente da decisão R5 e da validação exigida. A agenda conterá somente deadlines autônomos e fronteiras que exigem despacho central; não conterá cada T-state, dot ou transição interna periódica.

Cada entrada contém:
- instante exato comum;
- microstep/delta-cycle;
- owner;
- identidade estável;
- generation;
- identificador do efeito;
- classificação causal necessária à resolução.

### 5.1 Empates

A agenda retira todos os eventos do mesmo instante/microstep como um lote. A sequência estável do heap garante repetibilidade de armazenamento, mas **não define precedência física**.

O resolvedor:
- aplica ordem de fase somente quando sustentada pelo perfil/evidência;
- permite lote sem ordem interna quando os efeitos são comprovadamente comutativos;
- retorna/propaga `IndeterminateCausalOrder` quando efeitos não comutativos não têm relação conhecida;
- nunca usa ordem de inserção, endereço ou escalonamento de thread como prova física.

### 5.2 Cancelamento e custo

Cancelamento/substituição usa owner + identity + generation. Entradas antigas podem permanecer fisicamente no heap por invalidação preguiçosa, mas são ignoradas pelo fence de geração. A agenda deve compactar entradas obsoletas em ponto seguro quando atingir limiar de tamanho/obsolescência; a política não pode permitir crescimento ilimitado.

Capacidade inicial é reservada na criação da máquina. O hot path não deve alocar por T-state. Snapshot serializa a agenda em ordem normalizada, independente da disposição interna do heap.

**Justificativa da hipótese BinaryHeap:** fila mínima contígua, inserção/remoção O(log n), implementação padrão e simples, potencialmente adequada a eventos esparsos. Não se declara ganho medido sobre BTreeMap. A comparação ainda precisa considerar requisitos R1/R2, snapshot normalizado, cancelamento, capacidade, crescimento por entradas obsoletas e benchmark integrado; nenhuma estrutura está selecionada nesta fase.

## 6. Transações de barramento e Z80 — forma de contrato candidata

A forma proposta usa a transação/ciclo observável como unidade de suspensão, não um callback genérico por instrução. A granularidade exata e os pontos físicos dependem da evidência por operação/perfil.

Estado mínimo de uma transação:
- identidade estável e descritor original;
- fase atual (iniciada, aguardando, amostrada, comprometida, concluída/cancelada/falha);
- ponto de amostragem e ponto de commit separados;
- valor amostrado, quando houver leitura;
- ledger de efeitos já comprometidos;
- origem WAIT tipada;
- TW automático requerido/consumido e WAIT externo consumido;
- próximo ponto de retomada e token/progresso.

Regras:
- leitura é amostrada uma única vez;
- escrita/acknowledge é comprometido uma única vez;
- retomar continua do primeiro estágio ainda pendente;
- retry idêntico não reaplica efeito;
- TW automático do Z80, WAIT externo e WAIT de fixture permanecem distintos;
- não inferir WAIT externo de cartridge sem evidência;
- IRQ/NMI/INT acknowledge respeitam fronteiras observáveis e ledger de efeitos.

## 7. Snapshot e replay — requisitos candidatos de integração

Snapshot/replay deverá representar um corte causal composto, não a concatenação de snapshots independentes; suporte e formato continuam bloqueados até integração validada.

O envelope futuro deverá ligar:
- ROM SHA-256, perfil e estado inicial;
- versão do contrato/modelo;
- estados tipados de CPU/microsequência, bridge, barramento, memória, VDP, PSG e CHRONOS;
- domínios de clock e fases residuais;
- agenda e gerações de deadlines;
- transações pendentes e ledgers de efeitos;
- IRQ/NMI, EI delay, WAIT/TW;
- accepted input log, digest e cursor;
- replay identity, causal line identity e restore operation identity.

Restore valida tudo antes da publicação. Falha retorna erro sem substituir parcialmente a máquina. Cortes em que a fronteira física/efeito é UNKNOWN retornam `UnsupportedSnapshot` sem artefato e sem mutação.

## 8. Paralelismo e fronteira com host

Hipótese inicial a avaliar: coordenador single-thread, sem uma thread por dispositivo. Esta hipótese não está ratificada como política de produção. O determinismo e a ausência de contenção são critérios; single-thread não está ratificado como decisão de produção. Paralelismo só poderá ser considerado após perfil demonstrar gargalo e uma fronteira causal segura.

CHRONOS não depende de relógio de parede, VSync, WGPU, Slint, CPAL, SDL3 ou callbacks de host. Vídeo/áudio consomem saídas temporizadas; underrun, VSync e latência de apresentação nunca alteram o tempo virtual.

## 9. Plano de entrega proposto após aprovação de R5

Se aprovado, a ordem de construção deverá ser curta e vertical; nenhuma etapa autoriza implementação antes da aprovação formal:

1. **CHRONOS core operacional:** agenda, dispatcher, watermark/admission, avanço dos participantes e erros explícitos.
2. **Z80 + bridge + bus:** completar suspensão/retomada e WAIT/TW nas fronteiras documentadas.
3. **SMS Machine:** integrar mapa de memória/cartucho/I/O, VDP e PSG sob a autoridade do coordenador.
4. **Snapshot/replay composto:** adicionar quando a primeira máquina tiver estados reais para serializar.
5. **Compatibilidade:** ROMs de diagnóstico e jogos SMS selecionados por impacto de gameplay.
6. **Host:** Slint, WGPU, CPAL e input através de API coarse-grained.
7. **Otimização:** perfil Release no runtime integrado; otimizar somente hot paths dominantes.

Não criar `sms-machine` antes de R5; este documento fixa a fronteira e a ordem de implementação, não cria código antecipado.

## 10. Estratégia proposta de validação — proporcional ao risco

A validação será proporcional ao risco e focada em propriedades discriminantes:

- tempo: monotonicidade, conversão exata/resto e overflow;
- coordenador: limite mínimo, empate como conjunto, endpoint inclusivo e rejeição de avanço além do limite;
- agenda: ordenação determinística, geração obsoleta, lote de timestamp igual, microstep limitado e compactação;
- barramento: amostragem/commit exactly-once, WAIT/TW e retomada;
- snapshot/replay: corte composto, restore sem mutação em falha, cursor/ledger e fencing de geração;
- integração SMS: ROM diagnóstica representativa, estado/frame determinístico e benchmark integrado.

Não repetir suítes históricas sem mudança de contrato ou risco novo. Não criar mutantes para diferenças cosméticas. Um caso discriminante por classe de falha pode complementar, mas não substituir, a cobertura completa do subsistema quando seu código for alterado. A suficiência final da campanha é decisão R5; nenhum teste obrigatório é dispensado por este documento.

## 11. Política de reabertura

Uma decisão só volta à mesa se ocorrer pelo menos um dos seguintes:
- contraexemplo reproduzível;
- falha de propriedade ou divergência diferencial relevante;
- incompatibilidade demonstrada em ROM/jogo;
- regressão mensurável no caminho integrado;
- evidência primária de hardware que invalide uma premissa;
- impossibilidade de cumprir R1/R2/R4/R5.

Diferenças de microbenchmark sem impacto em gameplay, correção, memória ou latência não justificam reabrir arquitetura.

## 12. Estado e autoridade

Este documento consolida uma **baseline proposta** para deliberação R5. Não altera contratos R1, não aprova R2/R3/R4/R5, não promove protótipos a produção e não autoriza implementação antes da aprovação vigente de R5.

Este documento foi originalmente elaborado contra a publicação da R1 v0.3.20 pela PR #1567. Esse estado é histórico e foi supersedido: a autoridade vigente é R1 v0.3.22 APROVADA, conforme `R1_TEMPORAL_CONTRACTS.md` e seu closeout. Todas as propostas deste documento devem ser reavaliadas contra R1 v0.3.22 e R2 v0.3.22; a menção histórica a v0.3.20 não representa o estado atual. As lacunas AUD-015–019 são validações/composições R2, não decisões adicionais de R1. Não repetir campanhas já concluídas sem risco novo ou contraexemplo.

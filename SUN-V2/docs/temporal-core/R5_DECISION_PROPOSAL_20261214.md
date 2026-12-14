# SUN V2 — R5 decision proposal (owner review)

**Date:** 2026-12-14
**Status:** PROPOSAL — NOT ACCEPTED / NOT AN ADR APPROVAL
**Baseline:** `main` `5a763cccd021435a2e4dbe02f1dbfb8ef0505d48`
**Gate:** R5 IN PROGRESS — NOT APPROVED
**Candidate selected:** NONE
**Production CHRONOS/V2:** NOT AUTHORIZED

> Este documento prepara uma decisão explícita do responsável. Não substitui a matriz R5, não altera R1/R2, não transforma modelos descartáveis em produção e não autoriza implementação.

## 1. Pergunta e escopo da decisão

A decisão R5 deve selecionar uma arquitetura semântica capaz de satisfazer R1/R2, definir o escopo inicial SMS e registrar quais decisões concretas continuam abertas. A escolha não deve ser feita por benchmark sintético, votação de emuladores ou preferência por uma estrutura de dados já existente.

A proposta abaixo é deliberadamente dividida em:

- **decisões semânticas propostas**, que podem ser aprovadas com evidência contratual;
- **decisões de implementação adiadas**, que dependem de integração/benchmark e não devem ser confundidas com a arquitetura;
- **operações/perfis bloqueados**, que não herdam fronteiras de outros dispositivos.

## 1.1 Evidência documental e executável consultada

| Entrega | HEAD exato | Resultado |
|---|---|---|
| PR #1701 — baseline/comparação | `0d1faadfef3b492f4bac3de56c056a19e4942d4a` | CI #49313910054 SUCCESS nos jobs aplicáveis |
| PR #1702 — BUS-A01/A04 | `f78cce1062a807c010f6397969e8c8dcee07c4bb` | 21/21 Linux e 21/21 Windows, workflow #49336527897; CI #49336528857 SUCCESS |
| PR #1703 — contratos críticos | `833a1f89a460b432ce786c3833dcca518363b466` | 45/45 Linux e 45/45 Windows, workflow #49337260734; CI #49337260732 SUCCESS |
| PR #1704 — reconciliação documental | `f19f16c5deb3d71b6115e83f476659621ae00af0` | CI #49335562966 SUCCESS nos jobs aplicáveis |
| PR #1705 — escopo SMS1 | `4a67c63b2e1668bc5089ee63226dc73f50cdacc3` | CI #49337191004 SUCCESS nos jobs aplicáveis |
| PR #1706 — checklist | `c02c693876eabbecb5a93bbc51197fc2ae4066cb` | CI #49337384809 SUCCESS nos jobs aplicáveis |

Jobs condicionais SKIPPED continuam SKIPPED e não são promovidos a PASS. Os workflows de modelo executam modelos Python descartáveis; não demonstram adapter Rust, máquina SMS integrada, gameplay ou snapshot integral; não envolvem ensaios em hardware físico. R2-T11/T12/R2-B permanecem gaps de cobertura/composição aceitos, não fechados por essas execuções.

## 1.2 Regra vinculante de validação comparativa

**Não serão realizados testes comparativos contra hardware físico.** O SUN será comparado exclusivamente com outros emuladores. Não fazem parte do plano consoles reais, placas, chips, analisadores lógicos, osciloscópios ou captura elétrica como referência experimental.

Método admitido:
- Comparação diferencial entre emuladores identificados por nome, versão e commit/revisão fixados.
- Mesma ROM/fixture e SHA-256, perfil/região, estado inicial, sequência de entradas, configuração e cenário.
- Registro de resultados, traces disponíveis, divergências, limitações e reprodutibilidade.
- Quando houver divergência entre emuladores, não decidir por maioria ou votação. Classificar o resultado como OBSERVATION/UNKNOWN conforme a evidência e restringir a operação/perfil dependente.
- Manuais, esquemas e documentação técnica podem ser usados como fontes documentais para FACT; isso não autoriza nem pressupõe ensaio comparativo com hardware físico.

**Interpretação obrigatória:** FACT documental não é medição física realizada pelo projeto. Concordância entre emuladores sustenta compatibilidade software-visível com as referências testadas, não prova isoladamente o comportamento elétrico do console original. A expressão “fronteira física UNKNOWN” descreve limite epistemológico/documental; não é pendência para executar teste em hardware. Nenhum gate R5 poderá exigir esse tipo de ensaio.

## 2. Proposta de coordenação temporal

### 2.1 Modelo F — híbrido mínimo como arquitetura semântica proposta

**Proposta:** selecionar F como modelo conceitual de coordenação, composto por três mecanismos complementares:

1. **Avanço limitado:** cada participante avança apenas até um horizonte seguro solicitado/permitido, sem ultrapassar a próxima obrigação causal conhecida.
2. **Sincronização sob demanda:** antes de uma observação ou efeito cross-device, o proprietário sincroniza os participantes relevantes até o instante comum exigido.
3. **Deadlines seletivos:** eventos autônomos que precisam limitar avanço ou acordar participantes usam deadlines com owner, identity, generation e ciclo de vida explícito. Não converter cada T-state/dot em evento global.

**Justificativa contratual:** A isoladamente não resolve observações intrainstrução; D isoladamente não define avanço nem SAMPLE/COMMIT; E isoladamente não acorda eventos autônomos. F combina as obrigações sem presumir microtiming físico. Essa é uma justificativa de cobertura semântica, não uma alegação de superioridade de performance.

**Alternativas:**
- A permanece baseline/comparador, não arquitetura exclusiva.
- B permanece técnica possível de batching, não fronteira universal.
- C permanece técnica opcional de implementação, não requisito arquitetural.
- D e E permanecem mecanismos internos de F, não alternativas exclusivas.
- F só pode ser aceita com revisão adversarial e com a incerteza de performance registrada; P-F não foi prototipado/medido.

**Condição de reversão:** se a primeira fatia integrada demonstrar que um mecanismo de F é desnecessário ou que uma alternativa mais simples satisfaz todos os invariantes com menor complexidade, abrir ADR de supersessão antes de congelar a arquitetura. Não manter complexidade por fidelidade ao nome F.

### 2.2 Ownership e execução causal inicial

**Proposta:**
- CHRONOS é o único proprietário do tempo virtual, do horizonte seguro global, da admissão A(E), dos deadlines e da arbitragem causal.
- Cada dispositivo é proprietário do seu estado e da sua função de avanço local; não avança tempo global por conta própria.
- Z80 é proprietário do estado arquitetural e da microsequência.
- Bus é proprietário da transação pendente, origem/progresso de WAIT/TW, marcadores SAMPLE/COMMIT e ledger de efeitos.
- A primeira implementação usa um caminho causal serial determinístico. Paralelismo não é requisito e só poderá ser introduzido com dados imutáveis/versionados, fronteiras de publicação explícitas e prova de independência da ordem de execução do host.
- GUI/Slint, WGPU, CPAL, SDL3, VSync, SO e wall clock nunca avançam, pausam ou retrocedem o tempo virtual.

**Limite:** integração coarse-grained do host permanece em `start()`, `pause()`, `stop()`, `reset()`, `load_rom()` e `step_frame()`; nunca callbacks por instrução.

## 3. Política de tempo proposta

**Proposta semântica:** contadores locais inteiros por domínio, conversões exatas para coordenada comum e preservação explícita de resto/fase. Conversões devem ser chunk-invariant e checked; razão inválida, overflow ou conversão não exata produzem erro explícito antes de mutação.

**Não selecionar nesta etapa:**
- `MachineTime(u128)` como representação pública final;
- `RationalInstant` em todos os caminhos;
- migração global para `u64`;
- epoch, frequência física ou fase de domínio não sustentada por perfil/evidência.

A escolha de tipos concretos exige bounds documentados, comparação de custo no caminho real e testes de overflow/restore. Os testes do modelo R5 usam razões inteiras abstratas e não selecionam clocks físicos.

## 4. Deadlines e simultaneidade

**Proposta semântica:**
- API de deadline preserva owner, identity, generation, instante, status e lifecycle `Scheduled -> Claimed -> Dispatched -> Completed`, com cancelamento/falha/recovery conforme contrato.
- Claim lógico e despacho operacional são estados distintos.
- Rejeitar gerações obsoletas; retry idêntico é idempotente; descritor conflitante é `InvalidInput`.
- Watermark fechado não é reaberto.
- Eventos simultâneos são agrupados por instante. Só uma relação causal validada ou comutatividade demonstrada permite ordenação determinística.
- W06 permanece UNKNOWN; W07 permanece UNKNOWN/BLOCKED. Ordem de inserção, enum, thread ou prioridade de software nunca resolve conflito físico não comutativo.

**Implementação adiada:** BinaryHeap, BTreeMap, vetor ordenado, timing wheel e política de tombstones/capacidade não estão selecionados. A seleção requer benchmark representativo de insert/cancel/replace/dispatch, empates, densidade, memória, capacidade e snapshot.

## 5. Barramento, SAMPLE/COMMIT e falhas

**Proposta semântica:**
- Transações são suspensíveis/retomáveis apenas nas fronteiras nomeadas por operação/perfil.
- SAMPLE e COMMIT são streams distintos, cada um com prefixo ordenado; marcador posterior não pode ultrapassar o primeiro pendente.
- Retry com mesma identidade e descritor retorna estado/resultado registrado sem reaplicar efeitos; identidade igual com descritor divergente falha antes de mutação.
- Recuperação de Failed é comando explícito do proprietário e retoma apenas o sufixo pendente.
- Irreversibilidade é classificada por operação/efeito; COMMIT não é universalmente irreversível.
- Falha ambígua após possível efeito externo não autoriza retry automático.
- A(E) é global e deve ser resolvida pelo coordenador com o conjunto completo de participantes/conversões antes de qualquer mutação local.

**Restrição de produção:** BUS-A01/A04 continuam violações confirmadas no adapter de produção; BUS-A02/A03/A05/A06/A07/A08 ainda não demonstram conformidade integrada. Os modelos PR #1702/#1703 são evidência descartável de contrato, não correções do adapter. Até a correção/validação posterior autorizada, operações dependentes permanecem `BlockUnresolved`.

## 6. Escopo SMS inicial proposto

### 6.1 Perfil e operações delimitadas

Perfil diagnóstico de referência documentado: SMS1 NTSC-U/Export, preferência de modelo Master System I; revisão física de placa/ASIC não determinada.

O subconjunto de evidência atual é:
- PSG integrado: volume latch seguido de DATA, sequência diagnóstica específica de 12T e portas `$7E/$7F`.
- VDP 315-5124: cinco fixtures de readback/control da disposição N02, na cadência exata registrada.
- RAM comum: envelope de escrita Z80 documentado.
- INT acknowledge: somente ciclo CPU-side Z80; efeito device-side permanece UNKNOWN.

Para as operações PSG/VDP testadas, a fronteira admissível é um evento de compatibilidade software-visível local à operação. Não é edge físico, T3 universal, WR universal, slot interno nem fase do ASIC.

### 6.2 Fora do escopo suportado

Permanecem `BlockUnresolved` até evidência e identidade operação × dispositivo × perfil × revisão:
- outros registradores/aliases PSG e saída analógica;
- VDP active-status clear, read-ahead multi-byte exaustivo, fases/cadências não testadas e edge físico de escrita;
- mapper/SRAM e qualquer mapper de jogo não selecionado;
- Light Phaser, Sports Pad, TH/TR e periféricos avançados;
- WAIT externo por dispositivo/perfil;
- efeito device-side de INT acknowledge;
- snapshot de transação real ou snapshot integral da máquina SMS ainda não implementado.

**Jogo de compatibilidade:** NONE SELECTED. Nenhum jogo, região/revisão, ROM SHA-256 e cenário formam atualmente uma matriz de gameplay aprovada. Não alegar boot/gameplay/compatibilidade. O responsável precisa escolher explicitamente entre:
1. primeira fatia diagnóstica sem alegação de gameplay; ou
2. jogo legal/homebrew identificado, com ROM SHA-256 e todas as operações exigidas mapeadas antes da implementação correspondente.

A escolha de um jogo não pode fazer UNKNOWN herdar uma fronteira de outro dispositivo.

## 7. Snapshot, restore e replay

**Proposta semântica:**
- Snapshot é um corte causal composto, com payloads tipados/versionados de todos os participantes obrigatórios no mesmo corte.
- Replay identity, log imutável, digest, sequência e cursor representam exatamente o prefixo consumido.
- Restore valida todos os componentes antes de publicar a nova máquina; retry de restore usa identidade estável e registry caller-owned; fork usa nova operação/linha causal.
- WAIT/TW, CPU/IRQ/NMI/acknowledge, transações e subefeitos pendentes preservam origem, fronteira e progresso.
- Se a composição não puder ser validada/serializada sem ambiguidade, retornar `UnsupportedSnapshot` sem artefato e sem mutação; incompatibilidade retorna `IncompatibleSnapshot`.

**Limite:** full-machine SMS snapshot permanece NOT IMPLEMENTED/BLOCKED. Modelos abstratos não promovem W09 candidate-local a suporte de máquina.

## 8. Evidência, gaps e critérios para reconsideração

| Item | Estado atual | Condição antes de declarar suporte |
|---|---|---|
| BUS-A01/A04 | Modelos independentes 21/21 Linux/Windows no HEAD #1702; adapter de produção NOT FIXED | Correção do adapter, testes de integração, snapshots e retries no SHA exato |
| BUS-A02/A03/A05/A07/A08 | Modelo crítico 45/45 Linux/Windows no código/teste #1703; integração NOT RUN | Ledger e A(E) integrados com dispositivo real do modelo, proveniência por operação/perfil e falhas injetadas |
| BUS-A06/W09 | Modelo de composição abstrata; full-machine snapshot NOT IMPLEMENTED | Payloads reais CPU/bus/memória/VDP/PSG/WAIT/IRQ no mesmo corte; round-trip/replay e rejeição atômica |
| W05 | FUP-01 PARTIAL | Completar ou justificar gaps aplicáveis sem extrapolar casos diretos |
| W06/W07 | UNKNOWN / UNKNOWN-BLOCKED | Manter restrição ou obter fixture discriminante com comparação diferencial entre emuladores |
| N02 | PASS WITH ACCEPTED LIMITATION no escopo exato; bordas físicas UNKNOWN | Não ampliar operações/perfis sem nova evidência |
| Performance | C16 sintético; P-F e runtime integrado não medidos | Benchmark A/B no runtime Rust integrado; p50/p95/p99, alocações, memória e throughput; frame pacing/CPAL/WGPU separados |
| Gameplay | Nenhum jogo selecionado | Jogo/perfil/revisão/ROM SHA e operação matrix aprovada |

Os resultados de PR #1702/#1703 não são equivalência integral R2-T11/T12 nem fecham R2-B. R2 permanece aprovado com os gaps de cobertura/composição aceitos; não reabrir o gate por inferência.

## 9. Decisões que exigem aceite explícito do responsável

1. Aceitar ou rejeitar F como arquitetura semântica proposta, reconhecendo que P-F não foi medido.
2. Aceitar ou rejeitar execução causal serial como política inicial.
3. Aceitar ou rejeitar tempo local inteiro + conversão racional exata como política semântica, mantendo o tipo concreto em aberto.
4. Aceitar ou rejeitar deadlines seletivos como interface semântica, mantendo estrutura física em aberto.
5. Decidir se a primeira fatia é diagnóstica sem gameplay ou selecionar jogo legal/homebrew com hash e operações mapeadas.
6. Aceitar a lista explícita de operações/perfis `BlockUnresolved`.
7. Aceitar que snapshot integral e replay SMS não são pré-condição de toda execução, mas qualquer snapshot não suportado deve falhar fechado; nenhum snapshot integral será alegado antes da integração.

Nenhum item acima está marcado como aceito neste documento.

## 10. Critérios de saída R5

R5 só pode ser proposto para aprovação quando:
- decisões acima forem explicitamente aceitas/rejeitadas e registradas em ADRs vigentes;
- baseline R1–R4 e SHAs de evidência forem fixados;
- revisão adversarial dos modelos e dos ADRs for concluída;
- gaps R2-T11/T12/R2-B forem mantidos como limitações/follow-ups, sem alegar fechamento;
- cada operação habilitada tiver provenance completa; demais operações forem bloqueadas localmente;
- adapter de produção tiver um plano executável de correção para BUS-A01/A04 e critérios de integração para BUS-A02..A08;
- a primeira fatia SMS, suas ROMs/diagnósticos e testes diferenciais exclusivamente entre emuladores forem definidos;
- performance, snapshot, replay, host e rollback tiverem gates explícitos;
- o responsável registrar aprovação formal do gate.

**Conclusão deste documento:** decisão preparada, não tomada. R5 permanece IN PROGRESS — NOT APPROVED. Nenhum código de produção CHRONOS/V2 está autorizado.

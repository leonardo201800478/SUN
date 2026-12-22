# SUN V2 — R5 decision proposal (owner review)

**Date:** 2026-12-14
**Status:** HISTORICAL PROPOSAL — DECISIONS CONSOLIDATED IN R5_CLOSEOUT_20261214.md
**Baseline:** `main` `5a763cccd021435a2e4dbe02f1dbfb8ef0505d48`
**Gate:** R5 IN PROGRESS — NOT APPROVED
**Candidate selected:** F — SEMANTIC ARCHITECTURE ACCEPTED BY OWNER (CONDITIONAL)
**Production CHRONOS/V2:** NOT AUTHORIZED

> Este documento é uma fotografia pré-decisão, preservada para rastreabilidade. O closeout em `R5_CLOSEOUT_20261214.md` e o registro atualizado do responsável supersedem seus status e campos PENDING. A frase “R5 continua não aprovado” abaixo descreve somente o estado na data de elaboração desta proposta.

## 1. Pergunta e escopo da decisão

A decisão R5 deve selecionar uma arquitetura semântica capaz de satisfazer R1/R2, definir o escopo inicial SMS e registrar quais decisões concretas continuam abertas. ADR-0004 e ADR-0005 preservam aceites históricos de 30/11, mas seus próprios cabeçalhos registram supersessão pelo reset de 04/12; esses aceites não satisfazem a deliberação R5 vigente e precisam de ratificação explícita contra R1 v0.3.22. A escolha não deve ser feita por benchmark sintético, votação de emuladores ou preferência por uma estrutura de dados já existente.

A proposta abaixo é deliberadamente dividida em:

- **decisões semânticas propostas**, que podem ser aprovadas com evidência contratual;
- **decisões de implementação adiadas**, que dependem de integração/benchmark e não devem ser confundidas com a arquitetura;
- **operações/perfis bloqueados**, que não herdam fronteiras de outros dispositivos.

## 1.1 Evidência documental e executável consultada

| Entrega | HEAD exato | Resultado |
|---|---|---|
| PR #1701 — baseline/comparação | `66896d370355ff6341e72fc8d7e899cb36e9a48a` | CI #49346679859 SUCCESS nos jobs aplicáveis |
| PR #1702 — BUS-A01/A04 | `119e4ebcb5717055661c7283dbb9f4c8117fc540` | 26/26 Linux e 26/26 Windows, workflow #49345408168; CI #49345408043 SUCCESS |
| PR #1703 — contratos críticos | HEAD `eef4add5aa6b2180d20a9b4966046c144737dbe1`; código/teste descartável `bf90f067d6043d595177a170b1a23607d5f53280` | 45/45 Linux e Windows, workflow #49347886734; CI #49347886794 SUCCESS nos jobs aplicáveis |
| PR #1704 — reconciliação documental | `305bdd757b8a8b4fee8d92e3e411a57901e4f53a` | CI #49345977255 SUCCESS, incluindo composição R4-N02 Linux/Windows |
| PR #1705 — escopo SMS1 | `ade9885e33c5455bf93b71e99406bfd10d063f36` | CI #49345857910 SUCCESS nos jobs aplicáveis |
| PR #1706 — checklist | `5bddc888b6ab0cb4b63af52b7777d1b3fa475857` | CI #49358007405 SUCCESS nos jobs aplicáveis |
| PR #1707 — esta proposta | branch `r5/r5-07-decision-proposal-20261214` | HEAD/CI do pacote final registrados no metadado e no corpo desta PR; não usar autorreferência na tabela de evidências |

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

### 2.1 Modelo F — híbrido mínimo como arquitetura semântica aprovada

**Decisão do responsável (2026-12-14):** F está APROVADO como modelo conceitual de coordenação, composto por três mecanismos complementares:

1. **Avanço limitado:** cada participante avança apenas até um horizonte seguro solicitado/permitido, sem ultrapassar a próxima obrigação causal conhecida.
2. **Sincronização sob demanda:** antes de uma observação ou efeito cross-device, o proprietário sincroniza os participantes relevantes até o instante comum exigido.
3. **Deadlines seletivos:** eventos autônomos que precisam limitar avanço ou acordar participantes usam deadlines com owner, identity, generation e ciclo de vida explícito. Não converter cada T-state/dot em evento global.

**Justificativa contratual:** A isoladamente não resolve observações intrainstrução; D isoladamente não define avanço nem SAMPLE/COMMIT; E isoladamente não acorda eventos autônomos. F combina as obrigações sem presumir microtiming físico. Essa é uma justificativa de cobertura semântica, não uma alegação de superioridade de performance.

**Alternativas:**
- A permanece baseline/comparador, não arquitetura exclusiva.
- B permanece técnica possível de batching, não fronteira universal.
- C permanece técnica opcional de implementação, não requisito arquitetural.
- D e E permanecem mecanismos internos de F, não alternativas exclusivas.
- F foi aceita pelo responsável com a incerteza de performance registrada; P-F não foi prototipado/medido. A revisão adversarial independente continua necessária para R5, não para reabrir o aceite já dado de F.

**Condição de revisão futura:** se a primeira fatia integrada demonstrar que um mecanismo de F é desnecessário ou que uma alternativa mais simples satisfaz todos os invariantes com menor complexidade, abrir ADR de supersessão antes de congelar a arquitetura. Não manter complexidade por fidelidade ao nome F.

### 2.2 Ownership e execução causal inicial

**Proposta:**
- CHRONOS é o único proprietário do tempo virtual, do horizonte seguro global, da admissão A(E), dos deadlines e da arbitragem causal.
- Cada dispositivo é proprietário do seu estado e da sua função de avanço local; não avança tempo global por conta própria.
- Z80 é proprietário do estado arquitetural e da microsequência.
- Bus é proprietário da transação pendente, origem/progresso de WAIT/TW, marcadores SAMPLE/COMMIT e ledger de efeitos.
- A primeira implementação usa um caminho causal serial determinístico. Paralelismo não é requisito e só poderá ser introduzido com dados imutáveis/versionados, fronteiras de publicação explícitas e prova de independência da ordem de execução do host.
- GUI/Slint, WGPU, CPAL, SDL3, VSync, SO e wall clock nunca avançam, pausam ou retrocedem o tempo virtual.

**Limite:** integração coarse-grained do host permanece em `start()`, `pause()`, `stop()`, `reset()`, `load_rom()` e `step_frame()`; nunca callbacks por instrução.


### 2.3 Rastreabilidade semântica R1 → R2 → proposta R5

A proposta é uma seleção de política arquitetural, não uma nova semântica normativa. O crosswalk abaixo delimita o que cada decisão precisa preservar; não declara integração de produção.

| Decisão proposta | Base normativa R1 | Propriedades do oracle R2 | Limite da evidência atual |
|---|---|---|---|
| Tempo local inteiro + conversão exata | §§3.1–3.3, 16.4, 16.13 | T01 monotonicidade, T02 chunk invariance, T03 conversão exata, T04 limite seguro | R2 usa inteiros/Fraction sem overflow de máquina; bounds e tipos Rust continuam abertos |
| Avanço limitado/horizonte/A(E) | §§3.2–3.3, 16.1–16.5 | T01–T04; T06 quando deadlines participam da admissão | Modelos R5 não demonstram A(E) integrado ao adapter de produção |
| Sincronização sob demanda e dependências causais | §4, §§16.3 e 16.6 | T05 sincronização causal; T07 ordem parcial/UNKNOWN | W06/W07 permanecem UNKNOWN/BLOCKED nos empates não resolvidos |
| Deadlines seletivos e lifecycle | §§5–6, §§16.5–16.6 e 16.11 | T06 deadlines/cancelamento; T07 ordem parcial; T14 microstep finito | Estrutura física, capacidade e benchmark do runtime não selecionados |
| Transações suspensíveis, SAMPLE/COMMIT e exactly-once | §§7.2–7.6, 16.7 | T08 transações/efeitos; T15 atomicidade/recursos | Modelos #1702/#1703 são descartáveis; BUS-A01/A04 no adapter permanecem NOT FIXED |
| WAIT/TW | §8, 16.8 | T09 WAIT | WAIT externo por perfil continua UNKNOWN; não inferir inatividade |
| IRQ/NMI/acknowledge | §9, 16.9 | T10 IRQ/NMI | Efeito device-side de INT acknowledge continua UNKNOWN |
| Isolamento do host | §10, 16.13 | T13 independência do host | R2 é sintético; integração Slint/WGPU/CPAL permanece NOT RUN |
| Snapshot/restore/replay | §§11–12, 16.10–16.12 | T11 snapshot, T12 replay/admissão, T15 atomicidade | R2 comprova o fixture abstrato delimitado; não comprova snapshot integral SMS |
| Limite finito de microsteps/erros | §§5–6, 12.1, 16.14–16.15 | T14 e T15 | Tipos/recursos finitos do runtime Rust exigem validação própria |

### 2.1.1 Ressalvas vinculantes do aceite de F

O aceite de F não elimina os riscos nem transforma evidência de modelo em evidência de produção. Permanecem obrigatórios:

1. **BUS-A01/A04:** violações reproduzidas no adapter candidato; os modelos #1702/#1703 não corrigem nem validam o adapter de produção. SAMPLE, COMMIT, retry e recovery devem ser demonstrados sem duplicação de efeitos ou estado parcial inconsistente.
2. **A(E)/horizonte:** prova integrada considerando todos os participantes e conversões temporais; resultados sintéticos/locais não bastam para a máquina SMS.
3. **W06/W07:** `UNKNOWN` e `UNKNOWN/BLOCKED`; não impor precedência a eventos simultâneos não comutativos por ordem de inserção ou conveniência. Bloquear operações dependentes sem evidência.
4. **WAIT/fronteiras:** distinguir WAIT externo, TW automático do Z80 e WAIT de fixture. Fronteiras desconhecidas de VDP, PSG, mapper e periféricos não equivalem a ausência de efeito.
5. **Snapshot/replay:** W05 `PARTIAL`, W09 local ao candidato e snapshot integral SMS não demonstrado. Gate próprio para cortes causais coerentes de CPU, bus, dispositivos, deadlines, interrupções e estados pendentes.
6. **Performance:** C16 sintético não demonstra runtime integrado nem frame pacing. Exigir benchmark A/B e métricas separadas de headless, frame pacing, input-to-photon e underruns de áudio.

Estas ressalvas são restrições de implementação e critérios de bloqueio por operação; não reabrem a seleção de F.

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

**Jogo de compatibilidade:** Kenseiden (Japan) — SELECTED BY OWNER. Motivação declarada: gameplay automatizável/abrangente, benchmark e suporte ao som FM. A diretriz permanente do projeto é gameplay-first: a primeira fatia vertical deve estar vinculada a um jogo SMS disponível localmente, com título, região/revisão, perfil, ROM SHA-256, cenário e sequência de inputs fixados. ROMs diagnósticas permanecem fixtures auxiliares de validação de subsistemas; não substituem o alvo de gameplay nem autorizam alegação de compatibilidade. ROMs/BIOS não serão versionadas no repositório.

O título está selecionado; ainda é necessário identificar o arquivo ROM local exato e registrar seu SHA-256 antes de fechar o escopo de compatibilidade. Todas as operações exigidas pelo jogo devem ser mapeadas à matriz operação × dispositivo × perfil × fronteira. A seleção do jogo não pode fazer UNKNOWN herdar uma fronteira de outro dispositivo.

### 6.3 Papel do alvo e limites de benchmark/FM

A documentação de planejamento do projeto classifica Kenseiden Japan como benchmark secundário, OutRun como benchmark principal de desempenho e Phantasy Star Japan Rev 1 como referência específica para validação de inicialização e continuidade FM. A lista de compatibilidade do SMS Power registra Kenseiden e Kenseiden (JP) com FM `Ok`. Assim, Kenseiden foi selecionado como alvo integrado gameplay/FM, mas não substitui OutRun como referência principal de throughput nem Phantasy Star como teste dedicado de continuidade FM. A execução deve registrar cenas, entradas, duração e evidência de FM efetivamente ativo; não presumir que todo o gameplay use FM continuamente.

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
| BUS-A01/A04 | Modelo independente 26/26 Linux/Windows no HEAD `119e4ebcb5717055661c7283dbb9f4c8117fc540`; adapter de produção NOT FIXED | Correção do adapter, testes de integração, snapshots e retries no SHA exato |
| BUS-A02/A03/A05/A07/A08 | Modelo crítico 45/45 Linux/Windows no código/teste #1703; integração NOT RUN | Ledger e A(E) integrados no modelo descartável com participantes de dispositivo concretos, proveniência por operação/perfil e falhas injetadas; sem referência a hardware físico |
| BUS-A06/W09 | Modelo de composição abstrata; full-machine snapshot NOT IMPLEMENTED | Payloads reais CPU/bus/memória/VDP/PSG/WAIT/IRQ no mesmo corte; round-trip/replay e rejeição atômica |
| W05 | FUP-01 PARTIAL | Completar ou justificar gaps aplicáveis sem extrapolar casos diretos |
| W06/W07 | UNKNOWN / UNKNOWN-BLOCKED | Manter restrição ou obter fixture discriminante com comparação diferencial entre emuladores |
| N02 | PASS WITH ACCEPTED LIMITATION no escopo exato; bordas físicas UNKNOWN | Não ampliar operações/perfis sem nova evidência |
| Performance | C16 sintético; P-F e runtime integrado não medidos | Benchmark A/B no runtime Rust integrado; p50/p95/p99, alocações, memória e throughput; frame pacing/CPAL/WGPU separados |
| Gameplay | Nenhum jogo selecionado | Jogo/perfil/revisão/ROM SHA e operação matrix aprovada |

Os resultados de PR #1702/#1703 não são equivalência integral R2-T11/T12 nem fecham R2-B. R2 permanece aprovado com os gaps de cobertura/composição aceitos; não reabrir o gate por inferência.


### 8.1 Finding adversarial preliminar — fronteira entre gate R5 e gates de implementação

A matriz `R4_R5_PRECONDITIONS_MATRIX_20261214.md` §1 define suas entradas como precondições para a deliberação e a implementação posterior de R5; §§5–6 registram BUS-A01/A04 como precondições vinculantes e mantêm operações dependentes em `BlockUnresolved` até implementação e evidência. A matriz, porém, não explicita se a implementação/evidência é condição para a aprovação arquitetural de R5 ou condição para habilitar cada operação após R5. A regra do projeto proíbe código de produção CHRONOS/V2 antes da aprovação formal de R5.

**Interpretação de trabalho recomendada:** as precondições descrevem findings e obrigações que precisam estar delimitados na deliberação R5 e satisfeitos antes de habilitar cada operação dependente; a aprovação arquitetural autoriza iniciar a implementação da fatia aprovada, não declara adapter conforme. Essa leitura é coerente com §1 da matriz (deliberação e implementação posterior) e com §§5–6 (operações permanecem BlockUnresolved até implementação/evidência).

O responsável orientou a continuidade após a recomendação (“prossiga”). Essa orientação foi aplicada para preparar ADRs e gates sob essa interpretação; não foi convertida em aprovação formal de R5, seleção de candidato ou autorização de produção. A ratificação normativa de ADR-0006 continua PENDING OWNER RATIFICATION. Os modelos descartáveis #1702/#1703 não satisfazem integração de produção e não são apresentados como se satisfizessem.

**Reconciliação proposta, ainda não ratificada:** separar:
1. **R5 arquitetural:** aprovar contratos, ownership, semântica, escopo restrito, decisões ADR, evidência independente descartável e plano executável de implementação/validação; R5 autoriza somente o início da implementação da fatia aprovada.
2. **Gates pós-R5 por feature/operação:** antes de habilitar cada operação no runtime, corrigir e validar BUS-A01/A04; demonstrar BUS-A02..A08 aplicáveis, A(E), cancelamento, falhas/recovery e exatamente-uma-vez; operações sem evidência continuam `BlockUnresolved`.
3. **Snapshot/replay:** não expor suporte a snapshot de transação real ou snapshot integral SMS até a composição real passar round-trip, replay e rejeição atômica. Enquanto isso, qualquer corte não suportado retorna `UnsupportedSnapshot` sem artefato e sem mutação. Execução comum sem snapshot não deve ser confundida com suporte a snapshot.

A reconciliação não altera a matriz normativa. A interpretação de trabalho está documentada em [ADR-0006](../decisions/ADR-0006-r5-approval-boundary-and-post-r5-operation-gates.md), ainda PROPOSED — PENDING OWNER RATIFICATION. O plano verificável correspondente está em [R5_POST_APPROVAL_IMPLEMENTATION_GATES_20261214.md](R5_POST_APPROVAL_IMPLEMENTATION_GATES_20261214.md). A orientação do responsável para prosseguir autorizou a preparação sob essa leitura, mas não substitui a ratificação formal da ADR nem a aprovação R5.

**Limite da revisão:** esta leitura adversarial preliminar foi realizada no mesmo fluxo que preparou a proposta; portanto, não é revisão independente e não satisfaz o requisito de revisor distinto. A inspeção estática dos modelos confirma seus limites declarados: #1702 mantém registro/closures de transação isolados e não modela A(E), atomicidade real de dispositivo ou composição de máquina; #1703 usa participantes, payload digests e cortes abstratos, não adapters/dispositivos SMS integrados. As 21/21 e 45/45 execuções demonstram os casos definidos nesses modelos Python, não overflow de tipos finitos Rust, efeitos reais de dispositivos, gameplay ou snapshot integral. Não foi identificado nesta leitura um finding que transforme esses resultados em evidência de produção; a revisão independente ainda precisa tentar falsificar as propriedades e os casos negativos.



### 8.2 ADRs e plano de gates preparados nesta revisão

Foram criados, na branch desta proposta, os seguintes registros **PROPOSED — PENDING OWNER ACCEPTANCE/RATIFICATION**:

- [ADR-0006 — fronteira R5 arquitetural × gates pós-R5 por operação](../decisions/ADR-0006-r5-approval-boundary-and-post-r5-operation-gates.md): separa aprovação arquitetural de habilitação operacional e mantém snapshot/replay como gate independente.
- [ADR-0007 — arquitetura semântica híbrida mínima](../decisions/ADR-0007-chronos-minimal-hybrid-semantic-architecture.md): propõe F, ownership CHRONOS/Z80/Bus/dispositivos/host e execução causal serial inicial; P-F permanece não prototipado/não medido.
- [ADR-0008 — política semântica de tempo exato](../decisions/ADR-0008-exact-virtual-time-semantic-policy.md): propõe inteiros locais, conversões racionais exatas, resto/fase preservados e erros explícitos; não escolhe tipo concreto.
- [ADR-0009 — deadlines seletivos e ordem causal](../decisions/ADR-0009-selective-deadline-and-causal-order-policy.md): propõe lifecycle/identidade/generation e mantém W06/W07 UNKNOWN/BLOCKED; não escolhe estrutura de agenda.
- [Plano de gates pós-R5](R5_POST_APPROVAL_IMPLEMENTATION_GATES_20261214.md): organiza autorização, escolha de jogo local, correção do adapter, fatia vertical, compatibilidade diferencial, snapshot/replay, performance, host e rollback.

Nenhum desses documentos é ADR aceito. Os registros históricos ADR-0004/0005 não são automaticamente reativados; os novos ADRs precisam de decisão explícita do responsável. A matriz normativa permanece inalterada.


- [Registro consolidado de decisões do responsável](R5_OWNER_DECISION_RECORD_20261214.md): defaults recomendados e campos PENDING para aceite/rejeição explícitos.

## 9. Decisões que exigem aceite explícito do responsável

1. **ACEITO — F como arquitetura semântica**, com as ressalvas vinculantes da §2.1.1; P-F continua não prototipado/não medido.
2. Aceitar ou rejeitar execução causal serial como política inicial.
3. Aceitar ou rejeitar tempo local inteiro + conversão racional exata como política semântica, mantendo o tipo concreto em aberto.
4. Aceitar ou rejeitar deadlines seletivos como interface semântica, mantendo estrutura física em aberto.
5. Selecionar o alvo gameplay-first da primeira fatia SMS a partir de uma ROM local, registrando título, região/revisão, perfil, SHA-256, cenário e inputs; manter diagnósticos como fixtures auxiliares e mapear todas as operações requeridas.
6. Aceitar a lista explícita de operações/perfis `BlockUnresolved`.
7. Ratificar a separação entre decisão arquitetural R5 e gates pós-R5 de implementação/ativação, conforme §8.1; em particular, decidir se a evidência de integração real exigida pela matriz será gate pós-R5 por operação ou se há protótipo descartável adicional obrigatório antes do aceite.
8. Aceitar o limite de snapshot: execução sem snapshot pode existir na fatia inicial, mas snapshot de transação real e snapshot integral SMS ficam desabilitados até validação composta; qualquer corte não suportado falha fechado com `UnsupportedSnapshot`, sem artefato nem mutação.

O item 1 está ACEITO pelo responsável. Os demais itens continuam pendentes; este aceite parcial não aprova R5 nem autoriza produção.

## 10. Critérios de saída R5

R5 só pode ser proposto para aprovação quando:
- decisões acima forem explicitamente aceitas/rejeitadas e registradas em ADRs vigentes;
- baseline R1–R4 e SHAs de evidência forem fixados;
- revisão adversarial dos modelos e dos ADRs for concluída;
- gaps R2-T11/T12/R2-B forem mantidos como limitações/follow-ups, sem alegar fechamento;
- cada operação habilitada tiver provenance completa; demais operações forem bloqueadas localmente;
- adapter de produção tiver um plano executável de correção para BUS-A01/A04 e critérios de integração para BUS-A02..A08;
- a ambiguidade de fronteira entre precondições R5 e gates pós-R5 de implementação, registrada em §8.1, for ratificada pelo responsável;
- o alvo gameplay-first da primeira fatia SMS, suas ROMs locais identificadas por SHA-256, diagnósticos auxiliares e testes diferenciais exclusivamente entre emuladores forem definidos;
- performance, snapshot, replay, host e rollback tiverem gates explícitos;
- o responsável registrar aprovação formal do gate.

**Conclusão histórica desta proposta:** na data de elaboração, a decisão estava preparada, mas não tomada. A rastreabilidade R1/R2 foi explicitada; a circularidade potencial entre precondições de integração e a proibição de produção antes de R5 foi identificada e aguardava decisão do responsável. Naquele momento, R5 constava como IN PROGRESS — NOT APPROVED e produção não estava autorizada. O estado atual e a condição de início de produção estão no closeout vigente.


---

## Addendum de supersessão

As decisões arquiteturais foram consolidadas no documento R5_CLOSEOUT_20261214.md e nos ADRs 0006–0009. Este documento permanece como histórico da proposta e da evolução da deliberação; em caso de divergência de status, prevalece o closeout e o registro atualizado do responsável. O responsável aprovou F e as condições de R5; publicação do pacote e checks aplicáveis ainda são condições para iniciar produção.

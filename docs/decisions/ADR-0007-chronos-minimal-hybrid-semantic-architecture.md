# ADR-0007 — arquitetura semântica CHRONOS como híbrido mínimo

- **Status:** ACCEPTED BY OWNER — ARCHITECTURAL DECISION; IMPLEMENTATION AUTHORIZATION CONDITIONAL.
- **Date:** 2026-12-14.
- **Gate:** R5.
- **Baseline:** R1 v0.3.22 / R2 v0.3.22.
- **Scope:** arquitetura semântica; não seleciona estruturas físicas nem tipos concretos.

> Esta ADR atualiza a proposta histórica de ADR-0004 para a baseline vigente. O responsável aprovou explicitamente F e, em decisão subsequente, a execução serial inicial. As ressalvas e bloqueios abaixo permanecem vinculantes. P-F não foi prototipado/medido; produção aguarda publicação do pacote e PASS dos checks aplicáveis.

## Contexto

R1 define contratos temporais, mas não impõe um scheduler ou estrutura de dados. R2 fornece oracle independente. R3 avaliou protótipos descartáveis P-A/P-D/P-E; C16 é sintético e não representa runtime Rust ou gameplay. W05 permanece PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 candidate-local. A composição P-F não foi prototipada nem medida.

## Decisão aprovada

Adotar F como arquitetura semântica composta por três mecanismos complementares:

1. **Avanço limitado:** participantes avançam somente até um horizonte seguro autorizado.
2. **Sincronização sob demanda:** antes de observação ou efeito causal cross-device, CHRONOS sincroniza os participantes relevantes.
3. **Deadlines seletivos:** eventos autônomos usam deadlines tipados com owner, identity, generation e lifecycle explícito.

F é proposta por cobertura semântica complementar, não por superioridade de benchmark. P-F permanece NOT PROTOTYPED / NOT MEASURED.

## Ownership

- CHRONOS: tempo virtual comum, horizonte seguro, admissão A(E), deadlines e coordenação causal.
- Z80: estado arquitetural e microsequência; não é autoridade de tempo global.
- Bus: transações pendentes, WAIT/TW, SAMPLE/COMMIT e ledger de efeitos.
- Dispositivos: estado e avanço local, sem alterar tempo global por conta própria.
- Host: GUI, input, áudio, vídeo, lifecycle e SO; não controla tempo virtual.

## Política de execução aprovada

O caminho causal da primeira fatia será serial e determinístico, conforme aceite explícito do responsável. Paralelismo fica fora do escopo inicial; introduzi-lo futuramente requer ADR própria, prova de independência, dados imutáveis/versionados e publicação determinística.

A integração do host permanece coarse-grained: `start()`, `pause()`, `stop()`, `reset()`, `load_rom()` e `step_frame()`. Não haverá callbacks por instrução.

## Alternativas

- A: baseline/comparador, não arquitetura exclusiva.
- B: batching opcional; não é quantum universal.
- C: corrotinas opcionais de implementação, não requisito.
- D: agenda seletiva como mecanismo de F, não scheduler completo.
- E: sincronização sob demanda como mecanismo de F, não scheduler completo.

A proposta deve ser rejeitada ou simplificada se a fatia integrada demonstrar que algum mecanismo é desnecessário ou se alternativa mais simples satisfizer R1/R2 com menor complexidade.

## Ressalvas vinculantes e condições de bloqueio

A aprovação de F não reduz nem resolve os seguintes riscos. Eles permanecem critérios obrigatórios de validação e, quando aplicável, bloqueiam localmente as operações dependentes:

1. **Transações de barramento:** BUS-A01/A04 foram reproduzidos como violações no adapter candidato. Modelos descartáveis #1702/#1703 não corrigem nem validam o adapter de produção. Antes de habilitar operações dependentes, a integração deve demonstrar SAMPLE, COMMIT, retry e recovery sem duplicação de efeitos e sem estado parcial inconsistente.
2. **Composição temporal:** A(E) e o horizonte seguro devem considerar todos os participantes e conversões temporais. Resultados sintéticos ou locais ao candidato não demonstram causalidade na máquina SMS integrada.
3. **Simultaneidade:** W06 permanece `UNKNOWN` e W07 `UNKNOWN/BLOCKED`. Para eventos não comutativos, F não pode desempatar por ordem de inserção ou conveniência de implementação. A operação dependente permanece bloqueada enquanto não houver evidência.
4. **WAIT e fronteiras:** WAIT externo, TW automático do Z80 e WAIT de fixture permanecem distintos. Fronteiras desconhecidas de VDP, PSG, mapper e periféricos não podem ser tratadas como ausência de efeito.
5. **Snapshot/replay:** W05 permanece `PARTIAL`; W09 permanece local ao candidato; snapshot integral SMS não foi demonstrado. O gate próprio deve validar cortes causais coerentes para CPU, bus, dispositivos, deadlines, interrupções e estados pendentes. Até lá, não anunciar nem habilitar suporte integral.
6. **Desempenho/integração:** C16 é sintético e não demonstra performance integrada ou frame pacing. Exigir benchmark A/B e métricas separadas de headless, frame pacing, input-to-photon e underruns de áudio.

Essas ressalvas não reabrem a escolha arquitetural de F; restringem a implementação, a habilitação de operações e as alegações de suporte.

## Consequências e limites

- A arquitetura evita transformar cada T-state/dot em evento global.
- Eventos autônomos não dependem de acesso incidental de consumidor.
- Nenhuma fase física, precedência ou microtiming UNKNOWN é inferida.
- W06/W07 continuam bloqueando apenas operações/casos que dependam de desempate não demonstrado.
- A arquitetura não afirma compatibilidade com jogo, performance, frame pacing ou snapshot integral.

## Condições pós-R5

A composição deve ser validada na primeira fatia vertical integrada SMS gameplay-first. O alvo exige ROM local identificada por título, região/revisão, perfil, SHA-256, cenário e inputs. ROMs diagnósticas são fixtures auxiliares. Integração CPU Z80 + bus/memória + VDP + PSG e validação diferencial exclusivamente entre emuladores são obrigatórias para o escopo exercitado.

**Decisão:** ACCEPTED BY OWNER — F (HYBRID MINIMAL), WITH THE BINDING CAVEATS ABOVE.
**Política de execução serial inicial:** ACCEPTED BY OWNER em 14/12/2026; paralelismo fora do escopo até ADR e validação futuras.
**R5:** APROVADO PELO RESPONSÁVEL; closeout documental e checks aplicáveis pendentes.
**Production CHRONOS/V2:** NOT AUTHORIZED até publicação dos documentos revisados e PASS dos checks aplicáveis.

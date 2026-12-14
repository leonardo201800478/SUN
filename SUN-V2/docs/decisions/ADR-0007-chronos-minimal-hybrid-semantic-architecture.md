# ADR-0007 — arquitetura semântica CHRONOS como híbrido mínimo

- **Status:** PROPOSED — PENDING OWNER ACCEPTANCE.
- **Date:** 2026-12-14.
- **Gate:** R5.
- **Baseline:** R1 v0.3.22 / R2 v0.3.22.
- **Scope:** arquitetura semântica; não seleciona estruturas físicas nem tipos concretos.

> Esta ADR atualiza a proposta histórica de ADR-0004 para a baseline vigente. Não herda o aceite histórico de 30/11, não declara P-F prototipado/medido e não autoriza produção.

## Contexto

R1 define contratos temporais, mas não impõe um scheduler ou estrutura de dados. R2 fornece oracle independente. R3 avaliou protótipos descartáveis P-A/P-D/P-E; C16 é sintético e não representa runtime Rust ou gameplay. W05 permanece PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 candidate-local. A composição P-F não foi prototipada nem medida.

## Decisão proposta

Adotar F como arquitetura semântica composta por três mecanismos complementares:

1. **Avanço limitado:** participantes avançam somente até um horizonte seguro autorizado.
2. **Sincronização sob demanda:** antes de observação ou efeito causal cross-device, CHRONOS sincroniza os participantes relevantes.
3. **Deadlines seletivos:** eventos autônomos usam deadlines tipados com owner, identity, generation e lifecycle explícito.

F é proposta por cobertura semântica complementar, não por superioridade de benchmark. P-F permanece NOT PROTOTYPED / NOT MEASURED.

## Ownership proposto

- CHRONOS: tempo virtual comum, horizonte seguro, admissão A(E), deadlines e coordenação causal.
- Z80: estado arquitetural e microsequência; não é autoridade de tempo global.
- Bus: transações pendentes, WAIT/TW, SAMPLE/COMMIT e ledger de efeitos.
- Dispositivos: estado e avanço local, sem alterar tempo global por conta própria.
- Host: GUI, input, áudio, vídeo, lifecycle e SO; não controla tempo virtual.

## Política de execução proposta

O caminho causal inicial é serial e determinístico. Paralelismo não é requisito de arquitetura; somente poderá ser introduzido com prova de independência, dados imutáveis/versionados e publicação determinística.

A integração do host permanece coarse-grained: `start()`, `pause()`, `stop()`, `reset()`, `load_rom()` e `step_frame()`. Não haverá callbacks por instrução.

## Alternativas

- A: baseline/comparador, não arquitetura exclusiva.
- B: batching opcional; não é quantum universal.
- C: corrotinas opcionais de implementação, não requisito.
- D: agenda seletiva como mecanismo de F, não scheduler completo.
- E: sincronização sob demanda como mecanismo de F, não scheduler completo.

A proposta deve ser rejeitada ou simplificada se a fatia integrada demonstrar que algum mecanismo é desnecessário ou se alternativa mais simples satisfizer R1/R2 com menor complexidade.

## Consequências e limites

- A arquitetura evita transformar cada T-state/dot em evento global.
- Eventos autônomos não dependem de acesso incidental de consumidor.
- Nenhuma fase física, precedência ou microtiming UNKNOWN é inferida.
- W06/W07 continuam bloqueando apenas operações/casos que dependam de desempate não demonstrado.
- A arquitetura não afirma compatibilidade com jogo, performance, frame pacing ou snapshot integral.

## Condições pós-R5

A composição deve ser validada na primeira fatia vertical integrada SMS gameplay-first. O alvo exige ROM local identificada por título, região/revisão, perfil, SHA-256, cenário e inputs. ROMs diagnósticas são fixtures auxiliares. Integração CPU Z80 + bus/memória + VDP + PSG e validação diferencial exclusivamente entre emuladores são obrigatórias para o escopo exercitado.

**Decisão:** PENDING OWNER ACCEPTANCE.  
**R5:** NOT APPROVED.  
**Production CHRONOS/V2:** NOT AUTHORIZED.

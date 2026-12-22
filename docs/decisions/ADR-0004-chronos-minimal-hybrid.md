# ADR-0004 — arquitetura-alvo CHRONOS como híbrido mínimo

> **Estado vigente após reset de governança de 04/12/2026:** esta ADR permanece como proposta/decisão histórica de 30/11/2026, mas não é aprovação arquitetural vigente. R5 atual está **NÃO APROVADO**; não autoriza implementação de produção até nova deliberação formal.

- **Status histórico:** ACCEPTED BY OWNER em 30/11/2026; não constitui aprovação vigente após reset de governança de 04/12/2026.
- **Data:** 2026-11-30.
- **Contexto:** SUN V2 / CHRONOS / Sega Master System.
- **Decisores:** responsável pelo projeto SUN V2.
- **Gate:** R5; nenhuma implementação de produção autorizada por este rascunho.

## Contexto

R1 v0.3.18 define os contratos temporais observáveis, mas não escolhe a arquitetura de execução. R2 fornece um oráculo independente. R3 avaliou protótipos descartáveis P-A (baseline por instrução/orçamento), P-D (agenda/deadlines) e P-E (sincronização sob demanda). O closeout R3 explicitamente manteve `NO CANDIDATE SELECTED`: os benchmarks são Python sintético, subconjuntos não são todos comparáveis e não demonstram desempenho de runtime Rust ou hardware SMS.

R4 foi encerrado como `CLOSED — APPROVED WITH ACCEPTED LIMITATIONS`. W05 permanece PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 P-D/P-E candidate-local. R4-001 foi waived pelo responsável, não declarado PASS. Nenhum resultado SKIPPED foi promovido.

A especificação CHRONOS já descreve uma hipótese de híbrido mínimo com três mecanismos ortogonais. Esta ADR propõe congelar essa arquitetura em nível conceitual, sem afirmar que o protótipo P-F foi construído ou validado.

## Decisão proposta

Adotar como arquitetura-alvo o **híbrido mínimo F**, aceito explicitamente pelo responsável em 30/11/2026:

1. avanço limitado por horizonte seguro;
2. sincronização sob demanda em pontos de observação/efeito causal;
3. agenda seletiva para deadlines autônomos.

As três responsabilidades são ortogonais. Nenhum mecanismo pode assumir silenciosamente a responsabilidade dos demais.

### Autoridade e ownership

- CHRONOS possui tempo virtual comum confirmado, limites seguros, admissão/fechamento causal e coordenação de deadlines.
- Cada dispositivo mantém seu próprio estado e invariantes.
- CPU Z80 e barramento expõem operações suspensíveis/retomáveis; isso não constitui um quarto scheduler.
- Host não controla tempo virtual.
- Caminho causal começa serial e determinístico. Paralelismo é permitido somente para tarefas independentes com dados imutáveis/versionados e publicação determinística.

### Restrições arquiteturais

- Não executar um scheduler por T-state/dot.
- Não inserir cada transição interna de dispositivo na agenda sem necessidade observável.
- Não fixar heap, timing wheel ou outra estrutura de agenda nesta ADR.
- Não fixar largura/frequência-base de timestamp sem prova de aritmética e limites.
- Não inferir fase física ou precedência não documentada.
- UNKNOWN não comutativo deve permanecer indeterminado/restrito; sequência de inserção não prova hardware.
- WAIT automático Z80, WAIT externo e WAIT de fixture permanecem conceitos separados.
- Snapshot candidate-local P-D/P-E não é snapshot de máquina SMS.

## Alternativas consideradas

### A — avanço por instrução/orçamento como arquitetura completa

Não recomendada como modelo único. É baseline simples, mas o contrato deve preservar eventos autônomos e pontos de observação dentro da instrução; catch-up posterior não pode aplicar efeitos retroativamente.

### D — agenda central de eventos discretos como arquitetura completa

Não recomendada como modelo único. É adequada para deadlines autônomos, mas uma agenda não resolve sozinha dependências observadas em acessos nem deve transformar todo tick/dot em evento.

### E — sincronização sob demanda como arquitetura completa

Não recomendada como modelo único. Atualiza estados em pontos de observação, mas eventos autônomos não podem depender de que algum consumidor faça acesso; exigem deadlines seletivos.

### B — quantum/interleave

Não selecionada. A granularidade universal por scanline/quantum não é justificada pelos limites intra-scanline e de barramento; custo/precisão precisariam de comparação específica.

### C — corrotinas

Não selecionada como requisito arquitetural. Podem ser avaliadas como técnica interna se houver benefício mensurável em suspensão/retomada e custo aceitável de snapshot; não são sinônimo de paralelismo.

## Consequências

### Positivas
- Cada mecanismo cobre uma classe diferente de necessidade temporal.
- O modelo evita tanto execução global a cada tick quanto catch-up sem fronteiras.
- Ownership de estado permanece nos dispositivos.
- A granularidade pode ser refinada por evidência de gameplay.
- O caminho causal serial simplifica determinismo inicial.

### Negativas / riscos
- O modelo híbrido pode acumular complexidade ou duplicar mecanismos.
- P-F não foi prototipado nem comparado; a composição ainda é uma hipótese arquitetural.
- A representação numérica concreta e a estrutura de agenda permanecem pendentes de prova/benchmark.
- W06/W07 e fases físicas não resolvidas restringem os perfis suportados.

## Condições de implementação e verificação pós-aceite

1. Responsável aceita explicitamente a arquitetura-alvo e a lacuna de P-F, ou exige experimento adicional descartável antes da aprovação.
2. ADR de representação temporal define política exata, limites e prova de overflow/conversão antes de congelar tipos.
3. ADR/contrato de agenda define interface semântica, capacidade, cancelamento, geração, erro e snapshot; a estrutura física é escolhida por benchmark.
4. Plano de integração preserva a primeira fatia vertical CPU + barramento/memória + VDP + PSG.
5. Riscos W05/W06/W07/W09 permanecem explícitos e não são promovidos a PASS.
6. Nenhum código de produção é criado até a aprovação formal do conjunto R5.

## Referências

- `CHRONOS_MINIMAL_HYBRID_SPEC.md`
- `CHRONOS_ARCHITECTURE_EVALUATION.md`
- `R1_TEMPORAL_CONTRACTS.md`
- `R2_CLOSEOUT.md` / `R2_REFERENCE_MODEL.md`
- `R3_CLOSEOUT.md`
- `R4_ADVERSARIAL_REVIEW.md`
- `ADR-0003-minimal-vertical-slice.md`


## Registro de decisão do responsável — 30/11/2026

O responsável respondeu: **“Sim, aceito a arquitetura hibrida mínima”**, aceitando também a condição deliberada: a composição será validada na primeira fatia vertical integrada, sem exigir um protótipo P-F descartável adicional antes de iniciar essa fatia.

**Disposição:** ACCEPTED. A ausência de P-F prototipado/medido é risco residual aceito para a integração; não é evidência de desempenho, compatibilidade SMS ou superioridade sobre P-A/P-D/P-E. P-F continua marcado como NÃO PROTOTIPADO / NÃO MEDIDO.

O aceite congela o modelo conceitual e suas fronteiras: (1) avanço limitado até horizonte seguro; (2) sincronização sob demanda em observações/efeitos causais; (3) agenda seletiva de deadlines autônomos. Caminho causal inicialmente serial; estado pertence aos dispositivos; CHRONOS coordena o tempo comum; host não tem autoridade temporal.

A estrutura física da agenda e a codificação numérica concreta permanecem decisões de implementação condicionadas a prova, testes diferenciais e benchmark. O aceite desta ADR não inventa fatos físicos nem promove W05/W06/W07/W09: W05 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 P-D/P-E candidate-local. R4-001 permanece WAIVED BY OWNER, não PASS.

Esta decisão aceita a arquitetura-alvo e o risco de composição; **não declara por si só o closeout R5 concluído**, nem autoriza ignorar os critérios de validação, os limites de perfil, os testes da fatia vertical ou as condições de qualidade antes de iniciar a implementação.

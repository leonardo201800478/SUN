# ADR-0006 — fronteira entre aprovação arquitetural R5 e gates pós-R5 por operação

- **Status:** ACCEPTED BY OWNER — R5 ARCHITECTURE APPROVED; IMPLEMENTATION AUTHORIZATION CONDITIONAL.
- **Date:** 2026-12-14.
- **Context:** SUN V2 / CHRONOS / SMS.
- **Decision owner:** responsável pelo projeto SUN V2.
- **Gate:** R5.
- **Normative baseline:** R1 v0.3.22 e R2 v0.3.22 aprovados; R3 e R4 aprovados com limitações aceitas.
- **Production status:** NOT AUTHORIZED until the revised decision/ADRs are published in PR and applicable checks pass.

> O responsável aprovou esta fronteira: a decisão arquitetural R5 autoriza somente iniciar a primeira fatia após publicação dos documentos revisados e PASS dos checks aplicáveis; cada operação permanece bloqueada até seu gate pós-R5.

## 1. Contexto

A matriz `R4_R5_PRECONDITIONS_MATRIX_20261214.md` define no §1 suas entradas como precondições para a deliberação e a implementação posterior de R5. Os §§5–6 registram BUS-A01/A04 como precondições vinculantes, preservam os findings como violações não corrigidas e mantêm operações dependentes em `BlockUnresolved` até implementação e evidência.

A matriz registrava, na data de sua elaboração, que R5 estava IN PROGRESS — NOT APPROVED e que nenhuma implementação de produção podia ocorrer antes da aprovação formal. O estado posterior de R5 e a condição de autorização estão no closeout vigente.

A leitura conjunta recomendada é:
- as violações, limitações e UNKNOWNs precisam estar identificados, delimitados e acompanhados de um plano verificável na deliberação R5;
- a aprovação arquitetural R5 autoriza iniciar a implementação da fatia aprovada, mas não declara operações conformes ou suportadas;
- cada operação/perfil só pode ser habilitado após cumprir os critérios de implementação, integração e evidência que lhe são aplicáveis.

Essa interpretação não exige corrigir adapter de produção antes de autorizar a própria implementação e evita transformar modelos descartáveis em evidência de produção.

## 2. Decisão aprovada pelo responsável

Separar formalmente dois níveis de autorização:

### 2.1 Gate R5 — aprovação arquitetural

R5 pode ser aprovado quando:
1. contratos, ownership, semântica temporal e limites arquiteturais estiverem definidos e vinculados à baseline R1/R2;
2. as decisões e alternativas estiverem registradas em ADRs vigentes, com evidências e riscos explícitos;
3. violações, limitações, UNKNOWNs e gaps estiverem classificados, com escopo local de bloqueio;
4. a primeira fatia SMS gameplay-first estiver especificada com critérios verificáveis e dependências;
5. existir plano pós-R5 executável para corrigir e validar os adapters e integrar CPU, bus/memória, VDP e PSG;
6. snapshot/replay, compatibilidade, performance, host, rollback e critérios de regressão tiverem gates próprios;
7. revisão adversarial independente estiver concluída;
8. o responsável aprovar explicitamente R5 e declarar o escopo de autorização.

**Efeito da aprovação R5:** autoriza somente iniciar a implementação de produção da fatia e do escopo aprovados. Não concede automaticamente suporte a qualquer operação, perfil, jogo, snapshot ou recurso.

### 2.2 Gates pós-R5 — habilitação de operação/perfil

Cada operação/perfil permanece `BlockUnresolved` até que:
- a identidade operação × dispositivo × perfil × revisão e a proveniência estejam fixadas;
- os findings BUS aplicáveis estejam corrigidos e validados no adapter/runtime;
- A(E), fronteiras de irreversibilidade, atomicidade, retry, failure/recovery e exactly-once sejam demonstrados conforme aplicável;
- testes de integração e diferenciais sejam executados no SHA exato;
- as referências comparativas sejam emuladores identificados por versão/commit, com ROM/fixture SHA-256, perfil, estado inicial, inputs, configuração e cenário fixados;
- a evidência não dependa de majority vote entre emuladores nem extrapole a operação testada.

Um PASS de modelo descartável, teste unitário isolado ou CI documental não substitui o gate de integração da operação.

### 2.3 Gates independentes de snapshot/replay

- A execução comum não implica suporte a snapshot.
- Snapshot de transação real e snapshot integral SMS permanecem desabilitados até existir corte causal composto com payloads reais de CPU, bus, memória, dispositivos, WAIT/TW, IRQ/NMI, deadlines, transações, efeitos e replay.
- Restore deve validar todos os componentes antes de publicar estado; falha de validação não pode mutar a máquina.
- Corte não suportado retorna `UnsupportedSnapshot` sem artefato e sem mutação; incompatibilidade retorna `IncompatibleSnapshot`.
- Replay só é anunciado no escopo efetivamente coberto por log, digest, sequência e cursor validados.

## 3. Consequências

### Positivas
- A proibição de produção pré-R5 permanece íntegra.
- R5 pode decidir arquitetura sem fingir que a implementação já existe.
- Findings de adapter continuam obrigatórios, mas bloqueiam somente as operações dependentes até correção.
- Modelos descartáveis mantêm seu valor como evidência de contrato, sem promoção indevida a evidência de runtime.
- Snapshot/replay e compatibilidade não são implicitamente incluídos na autorização arquitetural.

### Negativas e riscos
- A aprovação R5 não entrega imediatamente uma máquina SMS compatível.
- A matriz de operações pode manter boa parte do perfil em `BlockUnresolved` até os gates pós-R5.
- A seleção do jogo local e a execução da primeira fatia ainda exigem identificação e evidência reproduzível.
- A interpretação foi ratificada pelo responsável em 14/12/2026. A autorização para iniciar produção ainda depende da publicação dos documentos revisados e do PASS dos checks aplicáveis.

## 4. Alternativa rejeitada

**Exigir a correção e integração de todos os adapters de produção antes da aprovação arquitetural R5.**

Rejeitada como interpretação de trabalho porque a regra do projeto proíbe implementar produção antes de R5. Essa leitura faria a aprovação depender de trabalho que só pode começar depois dela. Se o responsável quiser exigir um protótipo adicional antes do aceite, deverá delimitá-lo como descartável, independente e sem dependências de produção; não se deve reinterpretar silenciosamente os modelos #1702/#1703 como tal evidência.

## 5. Relação com os findings vigentes

- BUS-A01/A04: violações confirmadas no adapter de produção; devem ser corrigidas após R5 e antes de habilitar operações dependentes.
- BUS-A02/A03/A05/A06/A07/A08: critérios de integração por operação; modelos descartáveis não fecham o adapter.
- W05: PARTIAL; não promover a cobertura parcial a equivalência completa.
- W06: UNKNOWN; W07: UNKNOWN/BLOCKED; preservar bloqueio nos casos não comutativos sem relação causal demonstrada.
- W09/full-machine snapshot: NOT IMPLEMENTED/BLOCKED.
- R2-T11/T12/R2-B: gaps de cobertura/composição permanecem registrados.
- N02: limitação aceita somente no escopo exato; não generalizar fronteiras.

## 6. Política de evidência

A comparação experimental será exclusivamente entre emuladores. Não serão realizados nem exigidos testes comparativos com consoles, placas, chips, osciloscópios, analisadores lógicos ou captura elétrica. Documentação técnica e esquemas podem fundamentar FACT documental, sem serem apresentados como medições físicas executadas pelo projeto.

Divergências entre emuladores serão classificadas como OBSERVATION/UNKNOWN conforme a evidência; não haverá decisão por maioria. Concordância entre emuladores sustenta compatibilidade software-visível relativa às referências testadas, não prova isoladamente comportamento elétrico do console original.

## 7. Registro de decisão

- **Preparação autorizada:** continuidade do trabalho R5 e elaboração desta proposta.
- **Decisão arquitetural:** ACCEPTED BY OWNER em 14/12/2026, conforme registro do responsável.
- **R5:** APROVADO PELO RESPONSÁVEL; publicação do pacote e checks aplicáveis pendentes como condições para produção.
- **Candidate selected:** F — híbrido mínimo, com limites em ADR-0007.
- **Production CHRONOS/V2:** NOT AUTHORIZED até publicação dos documentos revisados e PASS dos checks aplicáveis no SHA final.
- **Effective date:** aceite registrado em 14/12/2026; autorização de implementação efetiva somente após cumprir as condições acima.

## 8. Referências

- `R4_R5_PRECONDITIONS_MATRIX_20261214.md` §§1–6.
- `R5_DECISION_PROPOSAL_20261214.md`.
- `R5_DECISION_READINESS_CHECKLIST_20261214.md`.
- `R5_POST_APPROVAL_IMPLEMENTATION_GATES_20261214.md`.
- `R1_TEMPORAL_CONTRACTS.md` v0.3.22.
- `R2_REFERENCE_MODEL.md` / `R2_CLOSEOUT.md` v0.3.22.

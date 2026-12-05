# Sprint S1 — revisão independente da candidata R1 v0.3.20

**Data:** 2026-12-05  
**Resultado geral:** BLOCKED  
**Revisor desta passada:** ChatGPT — revisão técnica independente do autor da candidata; não equivale a parecer Gemini.  
**Branch do relatório:** `review/s1-r1-v0.3.20-independent-audit`

## 1. Identificação e escopo

- Repositório: `leonardo201800478/SUN`
- Candidata: R1 v0.3.20.
- Commit HEAD da PR #1567: `126d11db2500096fe2fd458cefbc2808afcb5e36`.
- Merge da PR #1567: `56e61768e3dc4854b075acbc02e284cee1ecd96f`.
- Blob do contrato revisado: `e61f10ff0a6bcf7d5d99154bdebbc762ca1f0c27`.
- SHA de `main` no início desta revisão, após PR #1570: `c89dd40b2cd9d7d8085ed738376c371709354374`.
- Arquivo normativo: `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`.

Foram lidos também `README.md`, `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md`, `R1_GAP_AUDIT_001.md`, `R1_GAP_AUDIT_002.md`, `R0_CLOSEOUT.md`, `CHRONOS_IMPLEMENTATION_BASELINE.md` e a política de revisão externa.

A baseline CHRONOS foi tratada como proposta para R5. Ela não substitui nem amplia a autoridade normativa de R1.

## 2. Matriz dos critérios de saída

| Critério | Resultado | Evidência / disposição |
|---|---|---|
| R1-EXIT-01 — taxonomia temporal | **PASS** | C01, §12.1 e §16.12 concordam: avanço externo retroativo é `LateInput` antes de mutação; regressão interna é `InvariantViolation`; `InvalidInput` fica reservado a defeitos estruturais/de domínio, perfil, identidade, ID, geração ou descritor. |
| R1-EXIT-02 — classificação normativa e rastreabilidade | **BLOCKED** | C01–C16 estão classificados (C01–C15 MUST; C16 SHOULD), com proprietário, pré/pós-condições, falhas, proveniência e destino de validação. Porém, a linha C06 da matriz §17.1 omite o caso `W` ausente na condição de `IndeterminateCausalOrder`; ver R1-S1-001. |
| R1-EXIT-03 — ciclo transacional e fronteiras | **BLOCKED** | §7.2–§7.4 definem estados, transições, marcadores e restore; §7.5 mapeia os marcos de barramento. Entretanto, a semântica de NMI descrita em §9 e testada por R2-T10 não possui linha própria na matriz de fronteiras §7.5; ver R1-S1-002. |

## 3. Findings

### R1-S1-001 — C06 da matriz §17.1 não cobre W ausente

- **Severidade:** P1 — bloqueador de EXIT-02.
- **Classe:** DOCUMENTATION / TRACEABILITY / NORMATIVE SUMMARY.
- **Local:** §17.1, linha C06.
- **FACT:** §16.1 item 15 define que `D=P_owner` sem microstep explícito resulta em `IndeterminateCausalOrder` quando `W` está ausente **ou** quando `W<D`.
- **FACT:** a coluna de erro da linha C06 da matriz resume somente `D=P_owner` sem microstep e `D>W`; a condição não representa o caso em que `W` ainda não existe.
- **Impacto:** a matriz exigida pelo EXIT-02 não resume integralmente a regra normativa detalhada. A regra detalhada é explícita, mas o artefato de rastreabilidade permanece incompleto.
- **Correção proposta:** ajustar a condição de erro da linha C06 para: `D=P_owner` sem microstep explícito, quando `W` estiver ausente ou `W<D`, resulta em `IndeterminateCausalOrder`. Preservar `D<=W` como `LateInput`.
- **Estado:** OPEN — não corrigido nesta revisão.

### R1-S1-002 — NMI não possui fronteira nomeada na matriz §7.5

- **Severidade:** P1 — bloqueador de EXIT-03.
- **Classe:** CONTRACT COVERAGE / BUS-BOUNDARY TRACEABILITY.
- **Local:** §§9, 13 (R2-T10), 14 (EXIT-03) e §7.5.
- **FACT:** §9 define NMI como disparada por borda negativa e reconhecida ao final da instrução corrente. R2-T10 inclui a borda NMI entre os cenários exigidos.
- **FACT — fonte primária:** Zilog, *Z80 CPU User Manual*, UM008011-0816, revisão 11 (2016), seção Pin Functions e seção Nonmaskable Interrupt Response (páginas impressas 5 e 13). O manual declara NMI negative-edge-triggered e que o sinal é amostrado ao mesmo tempo que INT; a aceitação ocorre ao final da instrução corrente. Fonte: https://www.zilog.com/docs/z80/um0080.pdf
- **OBSERVATION documental:** §7.5 possui linha para amostragem de INT e linhas para INT acknowledge, mas não possui linha correspondente à captura/observação de NMI e sua aceitação.
- **Impacto:** o ciclo NMI está descrito conceitualmente, mas sua fronteira de observação não está rastreada na matriz que sustenta EXIT-03. Não se deve inferir uma fase elétrica adicional.
- **Correção proposta:** adicionar linha própria para NMI em §7.5, distinguindo (a) captura da borda negativa como entrada da CPU e (b) reconhecimento ao final da instrução, com referência às páginas 5 e 13 do manual. Preservar como UNKNOWN qualquer relação de fase externa que a fonte/perfil não estabeleça. Ajustar a redação do EXIT-03 para aceitar fronteiras nomeadas de observação de entrada da CPU quando não forem transações de barramento.
- **Estado:** OPEN — não corrigido nesta revisão.

## 4. Revisão dos contratos críticos

### 4.1 `accept_batch()`

**Resultado da revisão documental: PASS.**

§16.11.10 fixa uma única transação lógica:
- pré-validação do lote completo antes da publicação;
- identidade repetida dentro do lote é `InvalidInput`, mesmo com descritor igual;
- retry idêntico só é idempotente quando o lote inteiro corresponde aos itens previamente aceitos, na mesma sequência;
- sobreposição parcial e descritor divergente são rejeitados antes da mutação;
- qualquer falha preserva exatamente o `ReplayState` pré-lote;
- publicação única após validação e reserva de recursos;
- falha de capacidade pré-publicação não expõe prefixo;
- C13 e R2-T12/T15 apontam para validação executável futura.

A semântica está suficientemente definida em R1. A divergência histórica do oracle e a ausência dos testes discriminantes são lacunas R2, não motivo para reabrir a decisão normativa R1.

### 4.2 `input_cursor`

**Resultado da revisão documental: PASS.**

§16.10.13 define:
- cursor como quantidade zero-based de entradas consumidas;
- log com sequências one-based contíguas;
- `0 <= input_cursor <= accepted_count`;
- prefixo consumido exatamente `1..input_cursor`;
- próxima entrada não consumida em `input_cursor + 1`;
- cursor não avança por mera aceitação/agendamento;
- entrega causal consumida quando o efeito está representado no estado composto, inclusive transação pendente iniciada;
- cursor, ledger, identidade e digest devem apontar para o mesmo corte.

A semântica está fechada no contrato. A prova de composição com log, snapshot, restore e ledger pertence a R2-T11/T12/T15.

### 4.3 Ledger, digest, identidade e causalidade

**Resultado da revisão documental: PASS, com validação executável pendente em R2.**

O contrato exige:
- log imutável/versionado e digest;
- identidade de replay e `causal_line_id`;
- `restore_operation_id` para distinguir retry idempotente de fork;
- escopo de deadlines, transações, eventos, tokens e entradas por linha causal;
- fencing entre linha pai e linhas irmãs;
- snapshot/restore como composição atômica;
- rejeição sem publicação parcial em caso de incompatibilidade.

Não foi identificada contradição normativa nova nesta passada. R1-AUD-013 e R1-AUD-015–019 continuam como gaps de representação/composição do oracle R2, conforme registrados em R1_GAP_AUDIT_002.md.

### 4.4 Ciclo transacional e exactly-once

**Resultado da revisão documental: PASS, exceto pela lacuna de fronteira NMI.**

§7.2 define condições de entrada, transições e efeitos dos estados Criada, Em andamento, Aguardando, Pronta, Concluída, Cancelada e Falha. §7.3 distingue marcadores de amostragem e commit; §7.4 especifica restore por estado e marcador. A regra de retry idempotente está separada da recuperação explícita de Falha. A matriz §7.5 nomeia as fronteiras de memória, I/O, WAIT, INT acknowledge, conclusão, cancelamento e snapshot.

A lacuna R1-S1-002 permanece para NMI.

## 5. Evidências de CI e testes

- PR #1567, HEAD `126d11db2500096fe2fd458cefbc2808afcb5e36`, workflow #47505811865: **SUCCESS**.
- No workflow #47505811865: Rust fmt, Clippy, testes do workspace e build Release Windows x64 = PASS; V1 isolation, PowerShell, change-impact, documentação e quality regression = PASS.
- R2 Python reference, R3 prototypes, SMS diagnostic generator e workflow validation = SKIPPED. Não são PASS e não foram usados como evidência de aprovação R1.
- Após a integração de PR #1570, workflow #47516148874 no SHA `c89dd40b2cd9d7d8085ed738376c371709354374`: jobs aplicáveis de Rust, PowerShell, isolamento V1, change-impact, documentação e quality regression = PASS; jobs R2/R3/PSG/workflow validation = SKIPPED.
- Testes semânticos executáveis de R1: **NOT RUN nesta revisão**. A validação do oracle é atribuída a R2 após aprovação R1.

Links:
- PR #1567: https://github.com/leonardo201800478/SUN/pull/1567
- CI candidata R1: https://github.com/leonardo201800478/SUN/actions/runs/47505811865
- CI após PR #1570: https://github.com/leonardo201800478/SUN/actions/runs/47516148874

## 6. Disposição de lacunas R2 já conhecidas

R1-AUD-011 e R1-AUD-012 estão normativamente fechadas pela candidata v0.3.20:
- atomicidade de `accept_batch()`;
- semântica de `input_cursor`.

R1-AUD-015–019 permanecem gaps de validação/composição do oracle R2. Não devem ser tratados como decisões normativas pendentes de R1, nem podem ser promovidos a PASS antes da execução pertinente em R2.

## 7. Decisão proposta do gate

| Critério | Resultado |
|---|---|
| R1-EXIT-01 | PASS |
| R1-EXIT-02 | BLOCKED — R1-S1-001 |
| R1-EXIT-03 | BLOCKED — R1-S1-002 |
| Revisão técnica desta passada | CONCLUÍDA |
| Parecer Gemini específico para R1 v0.3.20 | NOT RUN / não localizado no registro da PR #1567 |
| Aprovação explícita do responsável | PENDENTE |

**Decisão geral proposta: R1 BLOCKED.**

A candidata v0.3.20 não deve ser aprovada nem R2 iniciado enquanto R1-S1-001 e R1-S1-002 não forem corrigidos e a versão corrigida não passar por revisão no SHA exato. A aprovação formal dos EXIT-01/02/03 continua sendo decisão explícita do responsável.

Nenhum código de produção CHRONOS/V2 foi alterado ou autorizado por esta revisão.

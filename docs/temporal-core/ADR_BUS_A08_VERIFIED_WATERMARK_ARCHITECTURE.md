# ADR — BUS-A08: arquitetura do watermark causal verificado

**Data:** 2026-12-16
**Status:** ACCEPTED BY OWNER — D0–D6; implementação incremental condicionada aos gates
**Gate:** G2 PARTIAL/OPEN
**Baseline:** R1 v0.3.22 aprovado; R5 / Modelo F aprovado; execução inicial serial
**Branch:** `docs/bus-a08-verified-watermark-adr-20261216`
**Base SHA:** `cbe8068f6bce1791165bb249c8eaa3bdd062f7f5`
**Escopo desta ADR:** decisão arquitetural e contratos; somente documentação. Nenhuma API, estrutura de runtime, participante SMS ou operação é habilitada por este documento.

> **Disposição vigente em 20/12/2026:** D0–D6 aceitos; G0 PASS. A08-1 até A08-6 foram implementados em PRs isoladas, incluindo o ledger atômico A08-6 na PR #1907 (MERGED, HEAD `1005c50f0b2b30c1557871e49ca6c54cad05fab4`, merge `87151b528b5c1d4e366e75a8755384535a832557`). Esta ADR não altera R1, não fecha BUS-A06/BUS-A08 nem habilita operações. O registry e issuer de closures de produção continuam ausentes; W de produção permanece UNKNOWN e operações dependentes permanecem `BlockUnresolved`. A08-7 permanece DEFERRED até BUS-A06/G5.

## 1. Contexto e problema

R1 v0.3.22 define W como corte causal global da máquina/perfil. W não é progresso local, horizonte seguro, nem o máximo/mínimo calculado a partir de uma lista improvisada de dispositivos. Somente o coordenador pode confirmar W, depois de obter evidência de fechamento de todos os participantes relevantes do perfil. A relação de participação e independência pertence ao perfil e não pode ser inferida por ausência de eventos, ordem de iteração ou conveniência de implementação.

O código atual já fornece identidade/proveniência tipada, progresso local verificado, cálculo de A(E), provas específicas de cancelamento/substituição e um guard read-only de deadlines. Ainda não fornece o manifesto global, atestações de fechamento causal, candidato global completo, ledger de W ou publicação de watermark sustentada por esse fechamento.

O construtor crate-private atual de `VerifiedWatermark` aceita digest não zero fornecido pelo chamador. Essa propriedade não prova que o digest representa fechamento causal completo. O tipo não deve ser usado como evidência de W global até que a construção seja subordinada ao lifecycle definido nesta ADR e validado por testes.

## 2. Autoridade e rastreabilidade

Esta ADR deriva suas restrições normativas de:

- `R1_TEMPORAL_CONTRACTS.md` v0.3.22, especialmente §§16.1, 16.5, 16.10, 16.12 e 16.15;
- `R1_V0_3_22_CLOSEOUT.md`, EXIT-01/02/03 aprovados;
- `R5_POST_APPROVAL_IMPLEMENTATION_GATES_20261214.md`, em especial G0, G2 e G5;
- `BUS_A08_WATERMARK_LIFECYCLE_DESIGN_20261216.md`;
- implementação existente em `crates/chronos-coordinator`, incluindo `admission_profile.rs` e `deadline.rs`.

R1 é a autoridade normativa. Esta ADR decide somente a decomposição arquitetural e os limites de implementação abaixo; não reescreve semântica R1 nem transforma modelos sintéticos em fatos sobre hardware.

### 2.1 Classes de evidência

- **FACT (contrato):** requisito explicitamente definido por R1 v0.3.22.
- **FACT (código):** comportamento diretamente presente no SHA-base identificado.
- **OBSERVATION:** resultado de teste/CI ou comportamento observado, limitado ao SHA e cenário registrados.
- **HYPOTHESIS:** alternativa arquitetural ainda não aprovada.
- **UNKNOWN:** dado, relação ou evidência não estabelecidos. UNKNOWN não recebe default e não autoriza efeito.

A aprovação desta ADR não muda a classe de evidência de qualquer clock, fase, epoch, fronteira física, dependência ou participante SMS.

## 3. Decisão arquitetural proposta

**D0 — Separar progresso, admissão e fechamento global.**

1. `VerifiedParticipantProgress` continua sendo prova de progresso local convertido segundo uma definição de clock do profile. Não é prova de fechamento.
2. `VerifiedAdmissionFrontier` e os participantes de A(E) continuam específicos à classe de admissão. Não são o manifesto global de W.
3. `VerifiedParticipantClosure` será uma prova opaca, distinta, emitida pelo owner do participante somente quando ele puder demonstrar o fechamento local exigido.
4. `WatermarkClosureCandidate` será composto pelo coordenador, não pelo chamador, e conterá a evidência exata exigida pelo manifesto global.
5. `WatermarkLedger` será a única autoridade de armazenamento/avanço de W para um profile, revisão e timeline exatos.
6. `VerifiedWatermark` só poderá ser emitido pelo caminho de confirmação do ledger após validação completa do candidato e dos bloqueadores globais. Timestamp bruto, progresso local ou digest fornecido pelo chamador nunca serão suficientes.

Os nomes acima são conceitos de contrato; não aprovam assinaturas, visibilidade, layout, armazenamento ou crate API concretos.

## 4. Decisões por questão

### D1 — Manifesto global de participantes e dependências

**Decisão proposta: manifesto próprio, versionado e pertencente ao profile, separado dos manifests de A(E).**

O manifesto de watermark deve declarar o conjunto completo de participantes cujo estado ou decisões causais podem afetar o fechamento global, bem como o escopo de dependência/independência necessário para interpretar o conjunto.

Requisitos:

- Identidade vinculada a `ProfileId`, `ProfileRevision` e versão do contrato.
- Participantes identificados por tipos/identidades estáveis já reconhecidos pelo domínio; labels diagnósticos não são identidade.
- Declaração explicitamente completa e revisada, ou disposição explícita `Unresolved`.
- Dependência/independência não pode ser inferida de ausência de eventos, ordem de iteração, conjunto de A(E), classe de admissão, nomes de dispositivos ou defaults.
- Manifesto ausente, vazio quando participantes são exigidos, incompleto, contraditório ou `Unresolved` bloqueia o fechamento.
- Mudança do manifesto exige nova revisão do profile e não pode reinterpretar silenciosamente evidências emitidas sob revisão anterior.

**Não decidido aqui:** quais participantes pertencem ao profile SMS, quantos são, suas relações causais, clocks, razões, fases, epochs, fronteiras ou revisões de placa. Permanecem UNKNOWN até evidência e aceite próprios.

### D2 — Attestation de fechamento por participante

**Decisão proposta: prova opaca emitida pelo owner do participante; nunca derivada automaticamente de progresso.**

Uma `VerifiedParticipantClosure` deve vincular, no mínimo:

- profile e revisão exatos;
- identidade do participante declarado;
- timeline comum do profile;
- target de fechamento;
- proveniência da evidência e identidade da definição/contrato que lhe dá significado.

A attestation somente pode ser emitida quando o owner puder demonstrar que:

1. todas as transições e efeitos locais devidos até o target foram aplicados;
2. todas as obrigações que possam afetar o target foram resolvidas ou explicitamente representadas;
3. não há conflito causal local não resolvido capaz de alterar o resultado até o target;
4. a continuação retida contém somente efeitos restantes estritamente posteriores ao target.

Um timestamp, digest, `VerifiedParticipantProgress`, contador de ciclos, retorno `Reached(T)` isolado ou afirmação caller-owned não cria essa prova. O owner deve manter a autoridade de emissão privada até que o subsistema possua mecanismo verificável para sustentar cada condição.

Se o owner não puder provar qualquer condição, não emite attestation; o coordenador retorna `Blocked` ou `IndeterminateCausalOrder`, conforme a natureza da lacuna.

### D3 — Candidato global e integração com DeadlineBook

**Decisão proposta: candidato completo e imutável antes de qualquer mutação do ledger.**

O coordenador constrói um `WatermarkClosureCandidate` com exatamente uma attestation para cada participante declarado no manifesto resolvido.

Validação estrutural obrigatória:

- nenhuma attestation ausente;
- nenhuma duplicada;
- nenhuma attestation extra/não declarada;
- profile, revisão, timeline e target exatamente compatíveis;
- evidência/proveniência válida e pertencente ao owner autorizado;
- nenhuma conversão ou relação temporal UNKNOWN necessária à comparação.

O guard read-only `DeadlineBook::closure_blockers_through(target)` é uma precondição necessária, não suficiente. O coordenador também deve cobrir obrigações não representadas no DeadlineBook: eventos, entradas admitidas, transações, efeitos parciais, fontes externas e conflitos causais relevantes.

Para deadlines em ou antes do target, permanecem bloqueadores: `Scheduled`, `CancelPending`, `Claimed`, `Dispatched` e `Failed`. `Completed`, `Cancelled` e `Superseded` só deixam de bloquear dentro das garantias já fornecidas pelas transições existentes. Em particular, cancelamento admitido com C<D deve ser arbitrado antes de W fechar D; atraso operacional do dispatcher não remove essa obrigação.

A validação e a publicação devem ocorrer sob uma única autoridade serial do coordenador. A primeira implementação não introduzirá paralelismo nem dependerá de ordenação de threads. Se a consistência do candidato não puder ser garantida entre preflight e commit, o candidato deve ser rejeitado/revalidado sem mutação.

### D4 — Canonicalização e digest de proveniência

**Decisão aceita pelo responsável em 2026-12-18:** encoding binário canônico v1, determinístico e com domain separation, com SHA-256 (256 bits / 32 bytes).

A especificação normativa detalhada e os vetores de referência estão em [A08-5 canonical encoding and digest decision](A08_5_CANONICAL_ENCODING_DIGEST_DECISION_20261218.md). A implementação deve seguir esse documento byte a byte; não usar serialização derivada de structs, discriminants Rust, Debug, Hash, locale, endereços, ordem de alocação, relógio de parede ou threads.

O formato v1 fixa:
- prefixo de domain separation `SUN\0BUS-A08\0WATERMARK-CLOSURE\0`, versão `u16` big-endian e ID do algoritmo SHA-256;
- profile ID, revisão, contrato, timeline, versão/disposição do manifesto, causal-scope ID/revisão/disposição e target;
- closures em ordem numérica estrita de ParticipantId, incluindo locator UTF-8 exato;
- bloqueadores A08-4 em ordem estrita `(owner,id,generation)`, incluindo coordenada, microstep, comutatividade, estado e failure code opcional;
- inteiros big-endian de largura fixa, strings UTF-8 com comprimento em bytes `u32`, coleções com contagem `u32`, tags explícitas de enum/option/bool.

O digest é apenas fingerprint determinístico do candidate A08-3 mais o report A08-4 exato. Ele não autentica locators, não prova identidade do owner, não estabelece fechamento causal global e não é capability ou autorização para publicar W. Um report limpo significa somente que o guard de deadlines A08-4 não encontrou bloqueadores.

A implementação A08-5 deve rejeitar mismatch entre candidate/report, duplicatas ou ordenação não canônica, status fora do conjunto encodável e overflow/falha de reserva. A08-6, quando autorizado separadamente, deverá rerodar o preflight autoritativo e recomputar o digest antes de qualquer publicação.

### D5 — Fronteira com BUS-A06, snapshot/restore e replay

**Decisão proposta: BUS-A08 não implementa nem declara resolvido snapshot/restore composto; depende do contrato e do gate BUS-A06/G5.**

R1 §16.10 exige que snapshot suportado represente o mesmo corte causal e preserve profile/revisão, estado dos domínios, watermark, deadlines, gerações, transações/efeitos, WAIT, IRQ/NMI e identidade/log/cursor de replay, com validação antes da publicação do estado restaurado.

Consequências para BUS-A08:

- W e a identidade do ledger precisam integrar o estado composto quando snapshot de máquina for suportado.
- Não serializar somente o valor de W omitindo profile, revisão, timeline ou identidade causal que lhe dá significado.
- Attestations/candidatos não podem ser reutilizados após restore apenas porque seus timestamps/digests coincidem.
- A validade após restore exige que BUS-A06 prove a continuidade/identidade correspondente; alternativamente, o owner deve reemitir as attestations no estado restaurado.
- Se a validade ou composição não puder ser provada, a operação de snapshot/restore correspondente permanece `UnsupportedSnapshot` ou `IncompatibleSnapshot`, conforme R1, sem artefato parcial nem mutação.
- Snapshot candidate-local não é snapshot integral SMS.

**Fora do escopo desta ADR:** fechar BUS-A06, definir formato persistente, migrar snapshots, implementar replay integral ou reivindicar G5 PASS.

### D6 — Monotonicidade, igualdade, idempotência e atomicidade

**Decisão proposta: ledger monotônico; igualdade só é idempotente para a mesma situação causal sem novas obrigações.**

- Ledger sem W representa W ausente/UNKNOWN; não existe valor inicial inventado.
- Target menor que W não pode regredir o ledger; regressão interna é `InvariantViolation`.
- Target maior que W exige manifesto completo, attestations completas, ausência de bloqueadores e validação integral.
- Target igual a W não autoriza ignorar novo input, cancelamento, deadline, efeito ou obrigação causal.
- Repetição em W igual só pode ser idempotente/no-op quando for a mesma solicitação já satisfeita, sem nova entrada causal e sem obrigação pendente no corte, conforme R1 §16.1. Nova obrigação exige revalidação e não pode ser escondida por igualdade numérica do target.
- Nova entrada causal em ou antes de W permanece sujeita à admissão R1 e deve ser rejeitada como `LateInput` quando aplicável; não reabre W.
- Qualquer falha de validação ou commit deixa W anterior, DeadlineBook e estado de fechamento exatamente inalterados.
- O commit de W é indivisível. Não publicar attestation parcial, candidato parcial, digest parcial ou ledger parcialmente avançado.

O mecanismo concreto de detecção de mudança entre candidato e commit (versão, geração, token ou outra representação) permanece decisão de implementação, mas deve provar que nenhuma obrigação causal foi admitida/alterada entre a validação e a publicação. A primeira versão é serial e não pode presumir concorrência inexistente nem depender de race ordering.

## 5. Precedência de validação e resultados

A implementação deve preservar a precedência diagnóstica de R1 §16.12:

1. **Validação estrutural:** formato, perfil, revisão, identidade, IDs, duplicatas, escopo e coerência do candidato. Defeito estrutural → `InvalidInput`, sem mutação.
2. **Resolução do manifesto e proveniência:** manifesto ausente/incompleto ou owner sem prova → `Blocked`; conversão/comparabilidade ou relação causal necessária UNKNOWN → `IndeterminateCausalOrder`.
3. **Fechamento de obrigações:** deadline, cancelamento, transação, efeito ou evento não resolvido no/antes do target → `Blocked`.
4. **Monotonicidade/invariantes internas:** regressão de W ou estado interno impossível → `InvariantViolation`.
5. **Publicação:** somente após todas as validações, por operação indivisível do coordenador.

| Condição | Resultado exigido |
|---|---|
| Manifesto ausente, vazio quando obrigatório, incompleto ou Unresolved | `Blocked` |
| Attestation ausente ou owner incapaz de provar fechamento | `Blocked` |
| Attestation duplicada, extra ou participante não declarado | `InvalidInput` |
| Profile/revisão/timeline/target incompatível | `InvalidInput` para mismatch estrutural |
| Conversão ou ordem causal necessária UNKNOWN/incomparável | `IndeterminateCausalOrder` |
| Deadline/efeito/cancelamento pendente até target | `Blocked` |
| Conflito não comutativo sem ordem causal definida | `IndeterminateCausalOrder` |
| Target abaixo de W por regressão interna | `InvariantViolation` |
| Falha antes/depois do preflight e antes da publicação | Estado anterior integralmente preservado |
| Snapshot/restore sem composição/identidade suportada | `UnsupportedSnapshot` ou `IncompatibleSnapshot`, conforme R1 |

A tabela não substitui a taxonomia R1; se houver ambiguidade de precedência, R1 §16.12 prevalece.

## 6. Sequência de implementação autorizável após aceite e G0

D0–D6 foram aceitos e G0 permanece PASS. A implementação é incremental, em PRs isoladas, com os limites e gates desta ADR; a sequência e o estado em 20/12/2026 são:

1. **A08-1 — Manifesto tipado:** tipos e validação estrutural para manifesto global; registry de produção continua vazio; fixtures sintéticas.
2. **A08-2 — Closure attestation:** contrato opaco e issuer privado de teste/owner, sem issuer SMS de produção enquanto não houver prova local real.
3. **A08-3 — Candidate builder:** composição exata, validação de ausentes/duplicados/extras/mismatch e ordenação determinística.
4. **A08-4 — Deadline preflight:** inspeção read-only do DeadlineBook para bloqueadores até o target; obrigações não-deadline devem estar cobertas por closures verdadeiras dos owners, sem inferência a partir do DeadlineBook.
5. **A08-5 — Canonicalização:** encoding binário v1 e SHA-256 aceitos e implementados pela PR #1850, MERGED em `92e51f470a5d2ce82a0978e66c5b13ebd9956dd6`; o digest permanece fingerprint de conteúdo, não autorização.
6. **A08-6 — Ledger atômico (INTEGRADO):** PR #1907 MERGED; exige VerifiedAdmissionProfile e conjunto exato de participantes; reexecuta A08-4, recalcula A08-5, aplica monotonicidade e publica o VerifiedWatermark existente em uma única atribuição final. 14 testes sintéticos; sem issuer/registry de produção e sem W de produção.
7. **A08-7 — Integração BUS-A06 (DEFERRED):** somente em incremento próprio, quando o contrato de snapshot/restore BUS-A06/G5 puder ser demonstrado.

**Estado de implementação em 20/12/2026:** A08-1..A08-5 já integrados; A08-6 foi integrado pela PR #1907. CI da PR #15330 / run `50640644532` e pós-merge #15331 / run `50640814898` SUCCESS nos SHAs exatos. fmt, Clippy `-D warnings`, testes workspace, Release, Linux A08-5, V2 change-impact, documentação, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED permanecem não executados. G2 continua PARTIAL/OPEN; nenhum gate foi promovido.

Cada incremento deve ser PR isolada, com revisão, testes do subsistema, fmt, Clippy, diff-check e demais checks aplicáveis PASS no HEAD exato. SKIPPED não é PASS. Não integrar diretamente em main.

## 7. Testes de aceitação mínimos

Todos os testes iniciais serão sintéticos e não atribuirão clocks ou hardware ao SMS.

### Manifesto e identidade
1. Manifesto resolvido contém identidade estável, revisão e declaração explícita de completude.
2. Ausência, vazio obrigatório, incompletude, duplicidade ou `Unresolved` não fecha W.
3. Mudança de profile/revisão invalida provas vinculadas à revisão anterior.
4. A(E) por classe não é aceito como substituto do manifesto global.
5. Nenhum conjunto é inferido de ordem de iteração, devices conhecidos ou ausência de eventos.

### Attestations e candidato
6. Progress local, timestamp ou digest isolado não constrói closure attestation.
7. Owner não emite attestation com obrigação local pendente, conflito causal ou continuação não estritamente posterior ao target.
8. Candidato exige exatamente uma attestation para cada participante declarado.
9. Ausente, duplicada, extra, stale, timeline mista ou owner incorreto falha antes da mutação.
10. Permutar as attestations não altera candidato canônico.

### Deadline e obrigações
11. Scheduled, CancelPending, Claimed, Dispatched e Failed em/antes do target bloqueiam.
12. Completed, Cancelled e Superseded deixam de bloquear somente quando invariantes de lifecycle existentes forem satisfeitos.
13. Cancelamento admitido C<D é arbitrado antes de fechar W em D, independentemente do atraso do dispatcher.
14. Efeito/entrada/transação não representado no DeadlineBook continua capaz de bloquear.
15. Conflito não comutativo sem relação causal definida retorna indeterminação; nenhuma ordem do host resolve o conflito.

### Ledger, atomicidade e idempotência
16. W ausente permanece ausente até um fechamento válido.
17. W só avança após validação do conjunto completo e do preflight global.
18. Target menor não regride W.
19. Target igual sem novas entradas/obrigações pode repetir idempotentemente; target igual com nova obrigação não pode ignorá-la.
20. Qualquer rejeição preserva W, deadlines, attestations/candidato e estado de efeitos sem mutação parcial.
21. Injeção de falha em cada fronteira preflight/commit preserva estado anterior ou publica o novo estado integral, nunca intermediário.

### Digest e replay
22. Encoding é versionado, sem ambiguidades e estável entre plataformas.
23. Permutação de coleções produz os mesmos bytes canônicos e digest.
24. Mudança de qualquer identidade/proveniência/obrigação relevante muda a representação canônica.
25. Digest não autoriza construção de `VerifiedWatermark` por caller.
26. Provas de snapshot/restore/replay não são reivindicadas por estes testes; BUS-A06/G5 mantém gate próprio.

## 8. Fora de escopo e proibições

Esta ADR não:

- seleciona participantes, independências ou relações causais reais do SMS;
- define clock ratio, fase, epoch, tick mestre, edge físico ou microtiming;
- preenche UNKNOWN com default;
- popula registry de produção;
- habilita publicação, cancelamento, substituição, dispatch ou qualquer operação `BlockUnresolved`;
- implementa agenda, dispatcher, máquina SMS composta ou snapshot integral;
- fecha BUS-A06, BUS-A07, G2, G3 ou G5;
- declara gameplay, compatibilidade, fidelidade elétrica, desempenho ou 60 FPS;
- autoriza dependência/cópia de V1;
- introduz paralelismo ou uma nova estrutura física de agenda.

## 9. Riscos e condições de aceite

| Risco | Mitigação/condição |
|---|---|
| Manifesto incompleto apresentado como completo | Owner, revisão e evidência explícitos; ausência/UNKNOWN bloqueia |
| Progress confundido com closure | Tipos opacos distintos e testes que rejeitam conversão implícita |
| Digest arbitrário tratado como prova | Emissão privada após validação; digest não é autoridade |
| DeadlineBook tratado como inventário de todos os efeitos | Preflight global inclui fontes e efeitos não representados no book |
| Candidate invalidado por nova obrigação | Serialização e revalidação no ponto de publicação |
| Restore reutiliza prova stale | Dependência explícita de BUS-A06; regenerar ou validar identidade/continuidade |
| Teste sintético promovido a evidência SMS | Manifesto de evidência mantém FACT/OBSERVATION/HYPOTHESIS/UNKNOWN e escopo explícito |

**Condições para aceite desta ADR:**

1. O responsável aceita a separação entre manifesto global, A(E), progresso local e closure attestation.
2. O responsável aceita que algoritmo/encoding final do digest permaneçam pendentes de decisão técnica antes da implementação correspondente.
3. O responsável aceita a dependência explícita de BUS-A06/G5 e a ausência de alegação de snapshot/restore nesta ADR.
4. A revisão confirma consistência com R1 v0.3.22, R5, BUS-A07 e o design BUS-A08.
5. Nenhuma decisão é interpretada como autorização para registrar participantes SMS ou habilitar operações.

## 10. Disposição

**Decisão:** D0–D6 ACEITOS EXPLICITAMENTE PELO RESPONSÁVEL. A decomposição em manifesto global, progresso local, A(E), closure attestation, candidato coordenado e ledger monotônico passa a ser a direção arquitetural aprovada para BUS-A08.

**Limites preservados:** participantes SMS, relações causais/dependências reais, owners concretos, clocks/razões/fases/epochs, algoritmo/encoding final do digest e política concreta de continuidade em restore continuam pendentes de evidência/decisão específica. O `CausalScopeReference` introduzido em A08-1 é somente uma referência tipada; não codifica nem valida relações causais.

**Estado:** G0 PASS no baseline `86ccc3ecd1964594084d10f91b20df9042517a2d`. A implementação A08-1 pode avançar em PR isolada: tipos de manifesto e validação estrutural com fixtures sintéticas. BUS-A08 continua OPEN; G2 continua PARTIAL/OPEN; BUS-A06/G5 permanece independente. W de produção permanece ausente/UNKNOWN e todas as operações dependentes permanecem `BlockUnresolved`.


### 10.1 Registro do aceite do responsável

O responsável confirmou: **“Aceito”**, referindo-se às decisões D0–D6 e às ressalvas explicitadas nesta ADR. O aceite cobre a arquitetura e seus limites; não aprova participantes SMS, não resolve o conteúdo do escopo causal, não seleciona hash, não fecha BUS-A06/G5 e não autoriza publicação de W ou operações anteriormente `BlockUnresolved`.

A revisão de consistência desta etapa foi limitada aos contratos R1 v0.3.22 §§16.1, 16.5, 16.10, 16.12 e 16.15, ao plano G0–G7 e aos tipos de proveniência/perfil já existentes no `chronos-coordinator`. O primeiro incremento A08-1 permanece estrutural e não autoriza confiança de produção.
---

## Referências

- [R1 temporal contracts v0.3.22](R1_TEMPORAL_CONTRACTS.md)
- [R1 v0.3.22 closeout](R1_V0_3_22_CLOSEOUT.md)
- [R5 post-approval implementation gates](R5_POST_APPROVAL_IMPLEMENTATION_GATES_20261214.md)
- [BUS-A08 watermark lifecycle design proposal](BUS_A08_WATERMARK_LIFECYCLE_DESIGN_20261216.md)
- [R4/R5 preconditions matrix](R4_R5_PRECONDITIONS_MATRIX_20261214.md)
- [R5 critical findings disposition](R5_CRITICAL_FINDINGS_DISPOSITION_20261214.md)

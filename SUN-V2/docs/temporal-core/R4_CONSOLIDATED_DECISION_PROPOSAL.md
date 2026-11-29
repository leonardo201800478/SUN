# CHRONOS R4 — proposta consolidada de arquitetura e transição para R5

**Estado:** PROPOSTA PARA REVISÃO INDEPENDENTE — NÃO É CLOSEOUT NEM APROVAÇÃO R4/R5
**Data:** 29/11/2026
**Repositório:** `leonardo201800478/SUN`
**Main consultada:** `24154793dbc940c6be0c47b696f422e51e11e896`
**Alvo técnico da revisão independente:** `d0281a1368b87ea3b603db1049908b7ad3355206`
**R3:** READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED
**R4:** IN PROGRESS — NOT APPROVED
**R5:** BLOCKED

> Este documento consolida uma recomendação técnica para apreciação no R5. Não substitui a revisão independente exigida por R4-001, não resolve silenciosamente R1/R2 e não autoriza código de produção CHRONOS/V2.

## 1. Decisão executiva proposta

**Candidato recomendado para decisão no R5:** híbrido mínimo com semântica de coordenação P-A, composto por:

1. avanço limitado por safe horizon;
2. sincronização sob demanda em pontos de observação/commit declarados;
3. agenda seletiva apenas para deadlines autônomos que precisem interromper ou limitar o avanço;
4. transações de barramento suspensíveis/retomáveis, com amostragem e commit exactly-once;
5. ciclo de vida de deadlines explícito, com geração, watermark, claim, dispatch idempotente e completion.

**P-A é a referência semântica e a base conceitual. P-D fornece mecanismos candidatos de lifecycle/fencing e uma implementação de agenda discreta, mas não deve ser adotado integralmente. P-E permanece uma alternativa/otimização seletiva para dependências de observação.**

A recomendação não seleciona ainda heap, vetor ordenado, timing wheel ou outra estrutura concreta para a agenda. A estrutura deverá ser escolhida por perfil de carga representativo e benchmark do caminho de produção após R5, sem mudar a semântica normativa.

## 2. Estado do repositório e proveniência

### 2.1 HEAD e baseline técnica

- `main` consultada: `24154793dbc940c6be0c47b696f422e51e11e896`.
- O pacote independente fixa o alvo técnico em `d0281a1368b87ea3b603db1049908b7ad3355206`.
- A comparação entre esses SHAs retorna exatamente um commit à frente e um único arquivo alterado: `SUN-V2/docs/temporal-core/R4_INDEPENDENT_REVIEW_PACKET.md` (45 adições, 26 remoções).
- Portanto, a alteração após o alvo técnico é documental e não altera os protótipos, R1 ou R2. O revisor deve registrar que leu o alvo técnico `d0281a1` e a atualização documental em `2415479`; não deve atribuir à revisão um SHA diferente daquele efetivamente inspecionado.
- PR #1305 foi merged em `24154793dbc940c6be0c47b696f422e51e11e896`; a PR alterou somente o pacote de revisão independente.

### 2.2 Documentos de autoridade inspecionados

| Documento | SHA/blob consultado | Uso |
|---|---|---|
| `SUN-V2/README.md` | `14dad6c9be9317fda1d48e2d51d7f7e87598b86c` | Estado dos gates e governança |
| `SUN-V2/PROJECT_INSTRUCTIONS.md` | consultado em `main` | Limites de arquitetura e produção |
| `SUN-V2/ROADMAP.md` | `a02cc2a5513bd95bcf8b22c51eff574c52b5e6f8` | Sequência de integração pós-R5 |
| `R0_CLOSEOUT.md` | `710ce16d86bee1290ff2a34ca782dcb4248eef9c` | Evidências e UNKNOWN físicos |
| `R1_TEMPORAL_CONTRACTS.md` | `aa37cb8239f37b9f2a8765b3090a2e40bb37f252` | Contrato normativo v0.3.18 |
| `R2_CLOSEOUT.md` | `70da841d817fa3c131848e9e7fe78a639a48b68b` | Independência e validação do oráculo |
| `R2_TRACEABILITY.md` | `2438a729883397e768efe41eec963759b1167380` | Rastreabilidade T01–T15 |
| `R3_CLOSEOUT.md` | `a5d679914d917db6a1b4de874a84e6e14459ca84` | Evidências integradas e limites R3 |
| `R3_PROTOTYPE_PLAN.md` | `f0c33ed7e9225aba66d746b1c0ca81c889e2d40c` | Hipóteses falsificáveis P-A/P-D/P-E |
| `R3_FUP01_W05_TRACEABILITY.md` | consultado em `main` | Crosswalk W05 |
| `R4_ADVERSARIAL_REVIEW.md` | `30d7b568199a224793a3c0f2ba71adf336ec9054` | Findings e auto-revisão |
| `R4_INDEPENDENT_REVIEW_PACKET.md` | baseline em `main`: `6cfe5fb13611a687451c9b41b3572d596877d956`; suplemento na branch desta proposta: blob `a8f0288a3cc512a30f86770d448626a5864227d8` | Pacote, alvo imutável e suplemento R4-012/W09 |
| `R3_FOLLOWUP_BACKLOG.md` | `20e325259141d187d28d2b6ce20cf2a59113c43a` | FUP-01..07 |

### 2.3 Estado dos gates

| Gate | Estado |
|---|---|
| R0 | APROVADO no escopo documental |
| R1 | APROVADO v0.3.18 |
| R2 | APROVADO e merged |
| R3 | READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED |
| R4 | IN PROGRESS — NOT APPROVED |
| R5 | BLOCKED |

Nenhuma implementação de produção CHRONOS/V2 está autorizada.

## 2.4 Reconciliação das frentes paralelas de prototipagem

A auditoria de branches FUP-01..FUP-05 confirmou que os arquivos representativos das branches de pesquisa possuem blobs idênticos aos arquivos atuais em `main`. As branches continuam divergentes no histórico por squash merge e não devem ser reintegradas.

| Frente | Branch de pesquisa | PR integrada | Evidência de integração |
|---|---|---:|---|
| W05 / deadlines | `research/chronos-r3-fup01-w05-watermark-all-ops` | #1296 | emitter e testes P-A/P-D com blobs idênticos em `main` |
| P-E / W03-W04 | `research/chronos-r3-fup02-pe-differential` | #1291 | matriz diferencial com blob idêntico em `main` |
| W08 / generation | `research/chronos-r3-fup03-w08-generation-contract` | #1292 | merge SHA `7d119f2` |
| W08 / ResourceLedger | `research/chronos-r3-fup03-resource-ledger` | #1293 | ResourceLedger e bridge com blobs idênticos em `main` |
| W09 / projeções snapshot | `research/chronos-r3-fup04-pd-r2-projection` | #1294 | projeções P-D/P-E e replay audit com blobs idênticos em `main` |
| FUP-05 / benchmarks | `research/chronos-r3-fup05-benchmarks` | #1297 | benchmark pareado com blob idêntico em `main` |
| Fechamento R3 | `research/chronos-r3-follow-up` | #1289 | pacote documental integrado |
| Auditoria R4 | `research/chronos-r4-adversarial-audit` | #1299 | revisão preliminar integrada |

As PRs #1289, #1290–#1294, #1296–#1297 e #1299 estão merged. A PR #1295 permanece aberta e trata de documentação de funcionalidades cross-system, não da integração dos protótipos CHRONOS R3. Os commits exclusivos que ainda aparecem ao comparar branches são consequência do histórico não linear/squash e da evolução posterior da `main`; não constituem automaticamente trabalho novo. A versão de `r3_transaction_core.py` na branch antiga de ResourceLedger, por exemplo, antecede a correção R4-011 e não deve substituir a versão atual.

**Conclusão operacional:** não fazer cherry-pick, merge ou cópia dessas branches. O trabalho paralelo já integrado está disponível na `main`; as branches são trilha histórica para auditoria. A continuidade permitida é adicionar casos discriminantes sem alterar protótipos concorrentes.

## 3. Findings consolidados

| Finding | Estado recomendado | Evidência/disposição |
|---|---|---|
| R4-001 — revisão independente | **BLOCKER / OPEN** | Não há review independente formal APPROVED no SHA técnico. Auto-revisão e comentários do autor não satisfazem o requisito. |
| R4-002 — consistência documental | **CORRIGIDO** | Backlog/closeout e estado atual sincronizados; snapshots antigos permanecem identificados como históricos. |
| R4-003 — W05 | **PARTIAL, limite explícito** | Crosswalk cobre sete operações P-D/P-A/R2 e fixtures nomeadas. `Failed`, claim candidate-local sem W, `schedule_microstep` sem contraparte e casos malformados não comparáveis permanecem fora da alegação de equivalência. |
| R4-004 — TransactionBook | **ACEITO COM LIMITES** | Identidade estável, generation no descritor, retry idempotente e lifecycle lógico testado. Não equivale a barramento SMS end-to-end. |
| R4-005 — ResourceLedger | **ACEITO COM LIMITE SEMÂNTICO** | Capacity é orçamento abstrato do cenário; recovery TransactionBook/ResourceLedger permanece `IncomparableRecovery`. |
| R4-006 — W09 snapshot/replay | **PARTIAL / OPEN** | Projeções candidate-local não demonstram snapshot completo SMS nem equivalência integral P-D/P-E→R2. Os limites de snapshot/replay permanecem explícitos e não são resolvidos pela caracterização separada de canonicalização R4-012. |
| R4-007 — W06/W07 | **UNKNOWN / BLOCKED** | Sem evidência física de fase/ordem; preservar UNKNOWN e não inferir precedência. |
| R4-008 — performance | **PASS NO ESCOPO SINTÉTICO** | CI #46217265563: 40 pontos/plataforma, 30 amostras/ponto; Windows CPU-time `SKIPPED_COARSE_RESOLUTION`. Não prova Rust, hardware ou 60 FPS. |
| R4-009 — independência R2 | **PASS NA EVIDÊNCIA CI; revisão externa pendente** | R2 independente executado com sucesso nos jobs registrados; a revisão R4 independente ainda precisa inspecionar o desenho e a imutabilidade. |
| R4-010 — COMMIT/irreversibilidade | **P1 / OPEN** | `COMMIT + irreversible=false` é aceito, mas cancelamento após commit retorna `LateInput`; R1 §7.3 não define o campo de protótipo nem resolve se COMMIT é sempre irreversível. |
| R4-011 — invariantes TransactionBook | **CORRIGIDO NO PROTÓTIPO; revisão independente pendente** | Validação cruzada corrigida pela PR #1303/CI #11491; S8/S9 ganharam testes adicionais na PR #1306, CI #46233738063 SUCCESS (413/413 R3 Linux e Windows). Revisão independente permanece pendente. |
| R4-012 — canonicalização racional W09 | **P2 / OPEN** | O decoder aceita pares racionais equivalentes não reduzidos, embora o encoder emita pares reduzidos. Caracterização P-D/P-E em `restore()` e `replay_from_snapshot()` passou na CI #46235656852 no SHA `a6e8a30bce666c132b74c14226cafc861e1e7faa`. Finding candidate-local; R1 não define o formato JSON. Revisão independente pendente. |

### 3.1 R4-010 — recomendação normativa para avaliação

FACT de implementação: R2/P-A/R3 bloqueiam cancelamento após qualquer commit registrado. O protótipo R3 aceita o descritor `COMMIT + irreversible=false`, embora a flag não altere a regra de cancelamento do ledger de commits. Para SAMPLE, a flag altera o resultado de cancelamento.

FACT normativo: R1 §7.3 exige cancelamento somente antes do primeiro efeito classificado como irreversível pelo contrato da operação; efeitos comprometidos são exactly-once e não podem ser repetidos. R1 não define o campo Python `TxMarker.irreversible`.

**Interpretação candidata recomendada para avaliação independente:** COMMIT aplicado fecha a janela de cancelamento porque representa a aplicação de um efeito exactly-once que não é desfeito por cancelamento; a flag `irreversible` tem semântica efetiva para SAMPLE, enquanto seu valor em COMMIT é redundante no modelo legado. Isso é INFERENCE compatível com R2/P-A/R3, não FACT literal de R1. Não rejeitar `COMMIT + irreversible=false` sem antes resolver que o R2 aprovado usa exatamente esse default nos testes de commit.

Opções A/B/C, evidência linha a linha e matriz T1–T10 estão em [R4_010_COMMIT_SEMANTICS_DECISION.md](R4_010_COMMIT_SEMANTICS_DECISION.md). R1/R2 permanecem imutáveis; qualquer esclarecimento normativo exige revisão controlada após parecer independente.

### 3.2 R4-011 — S8 e S9

- S8: o validador candidato rejeita `CANCELLED` com `ready_marker` ou `wait_source` residual, e a PR #1306 exercita capture/restore. A rejeição é coerente com a ausência de fronteira/WAIT ativo em estado terminal, mas R1 não prescreve nominalmente a limpeza desses campos opcionais; classificar como invariante de representação candidate-local, não como violação física/normativa confirmada sem parecer independente.
- S9: estado não terminal com `failure` residual **não é, por si só, inválido**. R1 §7.2 permite recuperação explícita de FAILED, preservando erro histórico e ledger parcial. A PR #1306 testa recuperação explícita, contador de recovery, efeito comprometido e round-trip de snapshot.

Não adicionar regra que apague `failure` após recuperação. Distinguir estado operacional atual de diagnóstico histórico. S9 tem suporte normativo explícito para recuperação e preservação do ledger; S8 continua sujeito à confirmação de que `ready_marker`/`wait_source` são fronteiras ativas, e não campos históricos.

### 3.3 R4-012 — canonicalização de racionais W09

- FACT de implementação: o encoder emite Fraction como par numerador/denominador normalizado. O decoder verifica lista de dois inteiros e denominador positivo, mas constrói Fraction(n, d) sem exigir representação reduzida.
- FACT de implementação: _decode_artifact() valida o checksum e a serialização JSON canônica, mas não compara o payload original com a reserialização canônica do estado tipado.
- OBSERVATION preliminar: o teste da PR #1309 transforma [n,d] em [2n,2d], recalcula SHA-256 e observa que restore() aceita o artefato e retorna o mesmo estado. Como replay_from_snapshot() usa o mesmo decoder, a PR amplia a caracterização para ambos os pontos de entrada e candidatos P-D/P-E.
- CI #46235028545 confirmou SUCCESS no SHA inicial `3a072ed46c48d833839d9ee96a86a2973ba2ca19`. A CI intermediária #46235587338 falhou exclusivamente no teste P-E por `NameError` (import ausente de `Fraction`) no SHA `0b16ae1ab3634843afd76a49edd057d37058fa06`; o import foi corrigido. A CI #46235656852 concluiu com SUCCESS no HEAD ampliado `a6e8a30bce666c132b74c14226cafc861e1e7faa`: testes R3 isolados Linux/Windows, emissores P-A/P-D/P-E, equivalência dos corpora Linux/Windows, R2 independente, R2 Python Windows, documentação e Rust quality/unit regression passaram. Hardware/runtime e workspace foram SKIPPED, não PASS.
- INFERENCE: se o formato exige uma representação canônica única por estado, aceitar pares equivalentes não reduzidos viola essa propriedade candidate-local. Não é falha de autenticação nem evidência de divergência temporal.
- UNKNOWN: R1 não prescreve o formato JSON candidate-local; não classificar como violação normativa ou física sem revisão.

**Disposição proposta:** R4-012 P2 / OPEN até revisão independente. A caracterização ampliada tem CI SUCCESS no SHA informado. Correção candidate-local recomendada: rejeitar frações não reduzidas ou comparar bytes originais com a reserialização canônica integral do estado. Não alterar R1/R2 ou o protótipo durante a caracterização.

## 4. Comparação P-A / P-D / P-E

### P-A — referência semântica

- Avanço limitado/catch-up com participantes, progress e safe horizon.
- Deadline lifecycle por busca linear e agrupamento temporário.
- Sincronização causal serial/DFS, apenas para participantes declarados.
- Modelo de transações, sample/commit, WAIT, falha e recuperação.
- Snapshot/restore/replay com corpus R2 diferencial.
- Menor complexidade estrutural e maior cobertura consolidada como baseline.

**Decisão:** ADOTAR COMO REFERÊNCIA SEMÂNTICA E BASE CONCEITUAL.

### P-D — agenda discreta central

- Heap de deadlines e contexto explícito de participantes/obligations.
- Ciclo `Claimed → Dispatched → Completed`.
- Dispatch idempotente, completion após dispatch e generation fencing.
- `Superseded` e claim local sem watermark são comportamentos candidate-local; não projetar como equivalentes a R2/P-A.
- W05 tem crosswalk ampliado, porém ainda PARTIAL.
- O benchmark final mostra mediana p50 favorável em alguns pontos, mas pior ponto regressivo; W08 TransactionBook custa aproximadamente 2,1–2,4x P-A no fixture medido.

**Decisão:** ADOTAR COM ADAPTAÇÕES somente os contratos de lifecycle/fencing que complementam a especificação; MANTER heap e agenda como referência experimental. Não adotar `Superseded` como status normativo nem `claim_next()` sem W como claim global.

### P-E — sincronização sob demanda

- Calcula fecho de dependências somente para a observação solicitada.
- Mantém índices imutáveis por identidade, owner, tempo e relações.
- Isola domínios não relacionados.
- W03/W04 comparável com P-A em cenários selecionados.
- A mediana p50 é favorável em parte dos pontos, mas há regressões no pior ponto; W08 também custa aproximadamente 2,1–2,4x P-A no fixture compartilhado.

**Decisão:** MANTER COMO REFERÊNCIA; investigar índices somente quando perfis reais demonstrarem custo relevante de fechamento causal. Não adotar P-E integralmente por vantagem sintética mediana.

### 4.1 Benchmark — interpretação permitida

CI #46217265563, HEAD `e10fb58a8304bf449001ec74e1997a21077ed13d`:
- 40 pontos por plataforma, 30 amostras por ponto.
- P-D/P-A: mediana das razões p50 0,820x Linux e Windows; pior razão 1,396x Linux e 1,295x Windows.
- P-E/P-A: mediana das razões p50 0,847x Linux e 0,871x Windows; pior razão 1,153x Linux e 1,166x Windows.
- TransactionBook P-D/P-E aproximadamente 2,1–2,4x P-A no fixture único.
- Windows CPU-time `SKIPPED_COARSE_RESOLUTION`; wall-time não é CPU-time.
- W09 candidate-local não é comparável entre P-D/P-E.

Esses dados não selecionam algoritmo de produção, não provam throughput Rust e não representam gameplay ou frame pacing.

## 5. Arquitetura candidata consolidada

### 5.1 Autoridade temporal

CHRONOS é a autoridade única do tempo virtual, avanço seguro e coordenação causal. CPU, barramento, VDP, PSG e YM2413 mantêm propriedade dos próprios estados.

### 5.2 Três mecanismos mínimos

1. **Avanço limitado:** processar intervalos somente até o menor limite seguro imposto por deadlines, dependências e fronteiras de observação.
2. **Sincronização sob demanda:** antes de uma leitura/commit, avançar somente os participantes declarados até a fronteira causal exigida.
3. **Agenda seletiva:** registrar apenas eventos autônomos que precisam acordar/limitar avanço sem observador; não agendar cada dot/T-state por padrão.

### 5.3 Lifecycle e transações

- Deadline: identidade, geração, owner, timestamp, estado, watermark e regra de empate explícita.
- Claim global somente após fechamento válido de watermark.
- Dispatch idempotente; completion somente após dispatch.
- Geração antiga nunca despacha após substituição válida; operação em voo não é substituída antes da conclusão quando o contrato exigir.
- Transação de barramento: request identity, amostragem, WAIT, efeitos comprometidos/pendentes, falha e retomada exactly-once.
- R1/R2 determinam semântica; estruturas P-A/P-D/P-E são descartáveis e não são importadas.

### 5.4 Tempo, causalidade e UNKNOWN

- Inteiros/racionais exatos, resto/fase preservados; sem float como verdade temporal.
- Sem precedência por ordem de inserção.
- W06 permanece UNKNOWN; W07 permanece UNKNOWN/BLOCKED.
- Sem fases físicas, microtiming ou WAIT externo inventados.
- Host, CPAL, WGPU, VSync e SO não comandam tempo virtual.

## 6. Matriz de conformidade R1/R2

| Área | R1/R2 | Evidência R3 | Disposição |
|---|---|---|---|
| Monotonicidade/conversão/overflow | R1 §§3–4; R2 T01–T04 | P-A e testes diferenciais | Preservar P-A como referência; validar representação Rust após R5 |
| Safe horizon/watermark | R1 §§4–6; R2 T04/T06 | W05 crosswalk P-A/R2 e P-D/P-A | Parcial explicitamente; não generalizar além das fixtures |
| Dependências causais | R1 §4; R2 T05/T07 | P-A/P-E W03/W04 | Parcial/comparável nos cenários identificados |
| Simultaneidade UNKNOWN | R1 §6; R2 T07 | Controles P-A/P-D/P-E | UNKNOWN permanece; sem ordem por inserção |
| Microsteps | R1 §§5–6; R2 T14 | P-A/P-D testes finitos | Sem alegação de fase física |
| Exactly-once/partial effects | R1 §7; R2 T08/T15 | P-A/P-D/P-E W08 | Lifecycle lógico coberto; R4-010 aberto |
| WAIT | R1 §8; R2 T09 | Fontes external/fixture/dependency em R3 | Não converter fixture em WAIT físico |
| IRQ/NMI/ack | R1 §9; R2 T10 | Limites W09/T11 preservados | UNKNOWN/UnsupportedSnapshot conforme contrato |
| Snapshot/restore | R1 §§7.4/11; R2 T11 | W09 candidate-local e projeções | Não há snapshot integral SMS nem equivalência integral P-D/P-E→R2 |
| Replay | R1 §12; R2 T12 | P-A corpus e replay; P-D/P-E projeções limitadas | Não generalizar para estado completo de máquina |
| Host independence | R1 §10; R2 T13 | R2 independente | Host fora da autoridade temporal |
| Recursos/atomicidade | R1 §§12/15; R2 T15 | ResourceLedger/bridge abstratos | `IncomparableRecovery` preservado |

R2 permanece imutável. Testes Python R3 não provam implementação Rust ou equivalência física SMS.

## 7. Resultados de CI e SHA

| Evidência | SHA | CI | Resultado registrado |
|---|---|---:|---|
| R3 W05 | `ba4797bd098ee448e9dbc37acdee127256ad5417` | #46213397812 | R2/R3 Linux/Windows, corpus W05 equivalentes |
| R3 W03/W04 | `0f6fe0fac67e897a081fa7a04ceac703c53d1a7f` | #46216226765 | R2/R3 Linux/Windows e corpus equivalentes |
| R3 W08 generation | `88faa47f556981e94fcbcc5b87b262082f355c8e` | #46216682288 | CI SUCCESS |
| R3 W08 ResourceLedger | `262bcb8b2276e39241ee454ecdd4f4714dd7eda3` | #46216858194 | CI SUCCESS; recovery incomparável preservado |
| R3 W09 | `b25a3245fbcba56a0f7ec376b555d243041df087` | #46216498666 | CI SUCCESS; projeções limitadas |
| R3 benchmarks | `e10fb58a8304bf449001ec74e1997a21077ed13d` | #46217265563 | CI SUCCESS; 40 pontos/plataforma |
| R4-011 original | PR #1303 / merge `a637c0b6c7fb7af3be14b8155f845abdbb52421f` | #11491 | 410/410 R3 Linux/Windows conforme closeout |
| R4 S8/S9 adicional | `325e12833d3575bb53746557e97de24a22942a92` | #46233738063 | **SUCCESS**; R3 413/413 Linux e Windows; R2 independente 256/256 Linux e Windows; R2 Python Windows 256/256; P-A emitter 211/211 por OS; W05 emitter 7/7 por OS; equivalência de corpora e Rust quality/unit regression PASS |

CI #46233738063 concluiu SUCCESS no HEAD `325e12833d3575bb53746557e97de24a22942a92`. Logs confirmam R3 413/413 testes em Linux e Windows, incluindo os três casos S8/S9; P-A corpus emitter 211/211 por OS; W05 emitter 7/7 por OS; R2 independente 256/256 e mutation checks PASS; R2 Python Windows 256/256; equivalência canônica/replayável/W05 Linux/Windows PASS; Rust quality/unit regression PASS. Jobs de hardware/runtime Rust workspace, VDP, PSG, YM2413, CPAL, Slint/WGPU, SDL3 e frame pacing foram SKIPPED. Não contar SKIPPED como PASS.

## 8. Revisão independente — blocker não satisfeito

R4-001 permanece BLOCKER.

- O pacote independente exige leitura direta de R1/R2/R3, reprodução dos casos e review formal APPROVED/COMMENTED/REQUEST_CHANGES no SHA exato.
- A auditoria R4 existente é auto-revisão do agente que preparou parte do R3; não satisfaz independência.
- A consulta de reviews às PRs de preparação não apresentou review independente APPROVED.
- PR #1305 atualizou o pacote documental; não é parecer de revisor.
- PR #1306 contém testes adicionais; não é parecer de revisor.

**Não inventar identidade, aprovação ou manifestação de terceiro.** Se não houver revisor independente autorizado disponível, manter R4 BLOCKED e prosseguir somente com preparação documental/testes de escopo permitido.

## 9. ADRs propostos para decisão no R5

### ADR-R5-001 — Híbrido mínimo como arquitetura temporal

**Proposta:** aceitar avanço limitado + sincronização sob demanda + agenda seletiva, com CHRONOS como autoridade temporal única e estado de dispositivo distribuído por propriedade.

**Base:** R1/R2 aprovados; R3 P-A mais abrangente como baseline; CHRONOS_MINIMAL_HYBRID_SPEC.

**Não decide:** granularidade física universal, estrutura de agenda, thread por dispositivo ou fase W06.

### ADR-R5-002 — Lifecycle de deadlines e fencing

**Proposta:** preservar identidade/generation, watermark, claim global, dispatch idempotente e completion após dispatch. A geração obsoleta não pode produzir efeito. Não adotar `Superseded` candidate-local como estado normativo sem contrato explícito.

**Base:** R2 T06; P-A lifecycle; diferenciais P-D/P-A W05.

### ADR-R5-003 — Sync-on-demand e índices

**Proposta:** usar fecho causal declarado como semântica; começar com estrutura simples equivalente a P-A. Índices P-E são otimização condicional, com invalidação e atomicidade testadas.

**Base:** R2 T05/T07; P-A/P-E W03/W04.

### ADR-R5-004 — Agenda seletiva e estrutura de dados

**Proposta:** agenda somente para deadlines autônomos demonstrados. A estrutura concreta permanece escolha de implementação sob benchmark representativo; heap P-D não é selecionado apenas por mediana sintética.

**Base:** R3 P-D/P-A W05 e custo W08.

### ADR-R5-005 — Irreversibilidade de COMMIT

**Estado:** NÃO PRONTO PARA APROVAÇÃO.

**Proposta para revisão:** avaliar a Opção A da nota [R4_010_COMMIT_SEMANTICS_DECISION.md](R4_010_COMMIT_SEMANTICS_DECISION.md): COMMIT aplicado fecha o cancelamento; `irreversible` governa SAMPLE, e seu valor em COMMIT é redundante no modelo legado. A proposta é INFERENCE, não decisão normativa aprovada. R1/R2 não podem ser alterados oportunisticamente; qualquer esclarecimento exige processo formal de revisão normativa.

### ADR-R5-006 — Snapshot/replay e UNKNOWN

**Proposta:** snapshot somente em cortes suportados; restaurar exatamente ledgers, pending transactions, deadlines e gerações. Preservar W06/W07 UNKNOWN e UnsupportedSnapshot nos cortes ambíguos.

**Base:** R1 §§7.4/11; R2 T10/T11/T12; limites W09.

## 10. Plano de transição para R5

1. **Concluído:** CI #46233738063 confirmou S8a/S8b/S9 em Linux e Windows; CI #46279433851 confirmou o S9 ampliado com prefixo committed e sufixo pending atravessando recovery e snapshot/restore.
2. **Novo finding R4-011/S10 reproduzido:** CI #46279648294 no SHA `b26484f5ac613d6789c5209b384f61ad3c11af48` aceitou R3 415/415 Linux/Windows e demonstrou restore de ledger fora de ordem seguido de regressão de progresso 2→1 em `reach_next_marker()`. O caso contraria R1 §16.7.4; a correção candidate-local não foi aplicada.
3. Incorporar S8/S9/S10 ao crosswalk; manter S8 como invariante candidate-local, S9 como recuperação válida e S10 como finding P1 aberto até correção/revalidação.
4. Obter revisão independente formal no SHA técnico `d0281a1368b87ea3b603db1049908b7ad3355206`, com comparação documental até `24154793dbc940c6be0c47b696f422e51e11e896` e o suplemento S10 em SHA separado.
5. Obter decisão do revisor sobre R4-010 e disposição explícita do R4-011/S10.
5. Registrar aceitação explícita ou resolução dos limites P1/PARTIAL sem converter UNKNOWN em PASS.
6. Publicar closeout R4 e ADRs em PR, com CI e SHA exatos.
7. Somente após aprovação formal de R4, iniciar R5.
8. R5 aprova arquitetura, contratos finais, ADRs, estratégia de integração e critérios de aceitação.
9. Somente após R5 aprovado iniciar produção: Z80 → barramento/memória → VDP → PSG → compatibilidade → refinamento temporal → YM2413 → hardening → SG-1000.

## 11. Disposição desta proposta

**Recomendação arquitetural:** híbrido mínimo baseado na semântica P-A, com lifecycle/fencing explícito validado por P-D; P-E permanece otimização seletiva. Nenhum protótipo é promovido integralmente a produção.

**Prontidão para R5:** a recomendação técnica pode ser submetida ao processo decisório, mas R4 ainda não satisfaz seus critérios de encerramento.

**R4 permanece IN PROGRESS — NOT APPROVED. R5 permanece BLOCKED.**

Blockers remanescentes:
- R4-001: revisão independente formal.
- R4-010: decisão normativa explícita COMMIT/irreversibilidade.
- R4-011: S8/S9 têm CI #46233738063 SUCCESS; S9 ampliado tem CI #46279433851 SUCCESS; S10 tem CI #46279648294 SUCCESS e reproduz restore de ledger fora de ordem com regressão de progresso 2→1, contrário a R1 §16.7.4. R4-011 permanece P1/OPEN até correção e revisão/disposição independente.
- R4-012: finding P2 candidate-local; a ampliação P-D/P-E + restore/replay passou na CI #46235656852 no HEAD `a6e8a30bce666c132b74c14226cafc861e1e7faa`. A falha intermediária #46235587338 foi um NameError no teste P-E e foi corrigida. Revisão independente pendente.
- Limites W05/W09 e UNKNOWN W06/W07 devem continuar explícitos e receber aceitação formal, sem alegação de equivalência não demonstrada.

**Nenhum código de produção CHRONOS/V2 foi criado ou autorizado por esta proposta.**
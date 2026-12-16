# BUS-A07 — autorização tipada de COMMIT para I/O de dispositivos SMS

**Data:** 2026-12-16
**Status:** IMPLEMENTAÇÃO PARCIAL — fundação neutra PR #1772 MERGED e integração ao ledger/adapter/bridge PR #1773 MERGED; registry de produção vazio; NÃO AUTORIZA OPERAÇÕES SMS
**Base histórica da proposta:** `main` `993235c35cc42e04f2183c48b12a47d9e8fd5753`; base da implementação #1772: `fbb811f0bc95570544c8c3c997a346ba68518a0e`
**Arquitetura:** R5 Modelo F, execução serial inicial
**Gates:** G2 PARTIAL/OPEN; G3 sem máquina SMS composta

> Esta proposta fecha uma lacuna de proveniência no caminho `OUT (n),A`. Não seleciona edge físico, não preenche o registry de produção, não cria participante SMS e não habilita VDP/PSG. Qualquer operação sem autorização tipada e evidência exata permanece `BlockUnresolved`.

## 1. Objetivo e limite

O Z80-IO-001 implementou os M-cycles de `IN A,(n)` e `OUT (n),A`, WAIT/TW e ledger exactly-once. Antes da PR #1773, o adapter exigia um `DeviceSpecific` plan para I/O write, sem vincular o token à operação, dispositivo, perfil ou evidência. A PR #1773 substitui esse requisito por autorização opaca no descritor e validação fail-closed; não adiciona registros de produção.

Esta proposta define a fronteira mínima para que uma autorização de COMMIT seja:
- emitida somente por autoridade interna do coordenador/owner do dispositivo;
- imutável e não forjável por chamadores externos;
- vinculada a uma operação software-visible estreita;
- comparável no retry e preservada na identidade da transação;
- recusada antes de avançar tempo quando perfil, dispositivo, operação ou evidência não correspondem.

Não faz parte deste escopo implementar decoder SMS, clock profile, scheduler composto, renderer VDP, saída PCM, snapshot integral, gameplay ou YM2413.

## 2. FACTs do código atual

No HEAD-base indicado:

1. `bus-core::CommitPlan` contém somente `marker_id`, `BusBoundary` e `EvidenceClass`.
2. `BusBoundary::DeviceSpecific(u16)` é um token numérico opaco, sem registry de resolução.
3. `TransactionDescriptor` não carrega identidade de profile, dispositivo/revisão, operação evidenciada, referência de evidência ou versão contratual.
4. A validação aceita `DeviceSpecific(_)` para qualquer classe diferente de `Unknown`; o adapter restringe o primeiro I/O write a marker 0, boundary `DeviceSpecific` e evidência não-UNKNOWN.
5. O `EvidenceClass` de `bus-core` é `Fact | Inference | Unknown`; não preserva diretamente a taxonomia de projeto FACT / OBSERVATION / HYPOTHESIS / UNKNOWN.
6. `chronos-coordinator::admission_profile` possui identidades tipadas e prova de A(E), mas esses dados não são transportados pelo `CommitPlan` do bus.
7. O registry de produção de A(E) continua vazio; nenhum conjunto SMS de participantes/conversões foi aprovado.

Esses pontos são fatos de estrutura do código, não afirmações sobre sinais elétricos ou comportamento físico do console.

## 3. Evidência N02 que pode sustentar autorizações limitadas

R4/N02 já encerrou a comparação software-visible nos seguintes limites:

### VDP 315-5124

Cinco fixtures geradas localmente foram executadas contra Mesen2 2.1.1 e ares v148, três cold starts por referência:
- controle de um byte configurando endereço de leitura;
- controle de um byte configurando endereço de escrita;
- readback VRAM back-to-back;
- write/status-read/write/readback;
- write-then-read.

Os 30 runs brutos corresponderam aos bytes esperados e entre as referências para esses fixtures. O owner aceitou uma fronteira de compatibilidade operation-local para essas sequências. Isso não prova a edge física do ASIC, flags ativos, read-ahead exaustivo, fases internas ou outras cadências.

### PSG SN76489

A sequência diagnóstica 12T de volume-latch + DATA continuation foi comparada com Gearsystem 3.9.27, Mesen2 2.1.1 e ares v148. Gearsystem/Mesen2 correspondem ao protocolo documentado; ares diverge no DATA posterior à volume latch, com causa localizada no source pinned. O owner aceitou somente esse caso delimitado.

### Interpretação obrigatória

O evento aceito é **a conclusão da operação I/O como uma unidade de compatibilidade software-visible**. Não o denominar edge físico em T3, WR deassertion, slot de Mesen2 ou callback de ares. A edge física VDP/PSG permanece UNKNOWN.

Não repetir os cinco fixtures VDP ou a sequência PSG 12T sem uma nova pergunta discriminante. O relatório comparativo V1 vs ares anexado ao projeto é OBSERVATION histórica sem proveniência suficiente para ampliar este escopo.

Referências:
- `docs/temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md`
- `docs/temporal-core/R4_MESEN2_COMPARATIVE_AUDIT.md`
- `docs/z80/Z80_IO_001.md`
- `docs/sms/SMS_IO_DECODE_EVIDENCE.md`
- `docs/sms/PSG_SMS1_001.md`

## 4. Contrato proposto

### 4.1 Autorização opaca

Introduzir um tipo de autorização de COMMIT cuja construção seja privada à autoridade de perfil/owner. A API pública pode inspecionar uma visão diagnóstica, mas não construir nem alterar a autorização.

A autorização deve vincular no mínimo:

| Campo | Obrigação |
|---|---|
| Contract version | Versão R1/R2 exata que rege a operação |
| Profile ID + revision | Perfil e revisão exatos; sem wildcard implícito |
| Device identity | Família e revisão explícita; revisão UNKNOWN não casa com revisão exata |
| Operation ID | Operação software-visible estreita; nunca autorização genérica para todo o dispositivo |
| Port/decode scope | Porta/direção e regras de decode efetivamente evidenciadas |
| Evidence class | FACT, OBSERVATION, HYPOTHESIS ou UNKNOWN, preservados sem colapsar categorias |
| Evidence identity | Digest imutável do artefato/registro e source locator recuperável |
| Compatibility boundary | Evento operation-local aceito, sem alegação de edge físico |
| Owner/participant | Identidade estável do owner autorizado a emitir a prova |

HYPOTHESIS e UNKNOWN nunca autorizam COMMIT. OBSERVATION só autoriza a operação, perfil, revisão, cenário e cadência explicitamente registrados. FACT só autoriza o escopo realmente estabelecido pelo contrato/documento.

O digest de evidência externa não é o digest canônico futuro de A08-5. Esta proposta não escolhe algoritmo, encoding ou domain tag para A08-5.

### 4.2 Vinculação ao bus ledger

A autorização validada deve fazer parte da identidade efetiva do descritor da transação, ou de um token opaco cuja identidade seja preservada pelo descritor/snapshot.

Requisitos:
- retry com a mesma chave e a mesma autorização retorna o resultado terminal já registrado sem reaplicar o efeito;
- mesma chave com profile, device, operation, evidence ou boundary divergente retorna conflito sem mutação;
- snapshot do adapter não pode restaurar uma transação sem preservar a identidade da autorização;
- a autorização não pode ser substituída depois de T1 ou depois que a transação está pendente;
- o token não pode ser fabricado por crates externos nem por fixtures disponíveis em builds de produção.

Não basta validar um token no bridge e descartá-lo antes de construir o `TransactionDescriptor`.

### 4.3 Fronteira operation-local

A autorização deve expressar a conclusão da operação I/O delimitada pelo N02. O implementation detail usado para sincronizar a CPU com o bridge não pode ser exposto como uma alegação de timing físico.

Questão obrigatória de design antes do código:
- verificar se o T3 grant existente pode servir exclusivamente como rendezvous de conclusão do M-cycle, enquanto a semântica registrada continua sendo `CompletedIoWriteCompatibilityEvent`; ou
- se essa separação não puder ser garantida, alterar a API do bridge para representar explicitamente a conclusão operation-local.

É proibido renomear silenciosamente a edge para T3/WR ou aproximar uma sub-T-state edge desconhecida.

## 5. Escopo inicial de fixtures — não é registry de produção

Fixtures de teste podem demonstrar a estrutura e a falha fechada para os casos N02, sem inserir entradas de produção.

Candidatos de fixture, limitados à evidência R4:
- PSG: volume latch + DATA continuation no cenário 12T e portas testadas;
- VDP: os cinco cenários readback/control acima.

Não incluir:
- outros registradores/aliases PSG;
- Tone-2-derived noise, divider/reset phase ou período 0/1;
- flags VDP ativas/destructive status clearing;
- read-ahead multi-byte exaustivo;
- mapper, periféricos, external WAIT ou device-side INT acknowledge;
- revisão de placa/ASIC não identificada;
- qualquer operação que exija W global ainda inexistente.

Nenhum fixture pode ser promovido automaticamente a entrada do registry de produção.

## 6. Testes de aceitação requeridos para a futura implementação

1. Construção da autorização é inacessível a crates chamadores.
2. Profile/revision incompatível bloqueia antes de T1 e sem avanço temporal.
3. Device family/revision incompatível bloqueia antes de T1.
4. Operation ID ou porta/direção fora do escopo bloqueia antes de T1.
5. OBSERVATION não pode ser reutilizada fora do cenário/perfil/revisão registrados.
6. HYPOTHESIS e UNKNOWN nunca autorizam.
7. Identidade de evidência ou contract version divergente é rejeitada.
8. Token de fixture não pode aparecer em registry de produção.
9. Retry idêntico retorna recibo/result existente e não repete efeito.
10. Mesmo transaction key com autorização divergente é conflito não-mutante.
11. Snapshot/restore preserva a identidade de autorização e o estado terminal.
12. Nenhuma rejeição altera CPU, clock, adapter, ledger ou dispositivo.
13. O evento operation-local não afirma T3/WR/slot/callback como edge física.
14. Testes Linux/Windows, fmt, Clippy, workspace tests, Release build, diff-check e revisão final no SHA exato, conforme checks aplicáveis.

## 7. Dependências A08-5/A08-6

A08-5 e A08-6 não são dependências globais desta autorização nem da preparação dos componentes que não publicam W.

- A08-5 só se torna dependência quando uma operação exige digest canônico do candidato global de fechamento. Antes de implementar, resolver o conjunto exato de campos canônicos, especialmente a representação do estado/identidade de deadlines além da lista de blockers de A08-4.
- A08-6 só se torna dependência quando a operação exige publicar/avançar W. Exige A08-5, candidate completo, closures reais de todos os owners e validação/revalidação serial imediatamente antes do commit.
- A(E), manifesto de participantes e conversões de profile continuam sendo requisitos próprios para as operações que os exigem. Registry de produção vazio significa fail-closed; não inventar participantes, razões, fases ou epochs.
- BUS-A06/G5 é independente; esta proposta não cria snapshot composto.

Issue #1445 permanece OPEN. Irreversibilidade continua por operação/efeito/marker; COMMIT não é universalmente irreversível.

## 8. Estado e próxima etapa

**Estado desta proposta:** somente contrato para revisão; nenhum código alterado, nenhum I/O habilitado e nenhum gate promovido.

Próxima sequência, após revisão/aceite do contrato:
1. implementar o token opaco e a identidade persistente no descritor/ledger em PR de código separada;
2. testar somente fixtures sintéticas e os escopos N02 já aceitos;
3. manter registry de produção vazio até existir perfil/owner/evidência completos e revisados;
4. integrar VDP/PSG apenas nas operações N02 delimitadas, quando G2 permitir;
5. manter todas as demais operações `BlockUnresolved`.

G1 gameplay continua DEFERRED até existir runtime SMS executável. Não versionar ROM/BIOS. Não iniciar SG-1000 antes da estabilização SMS.


## 9. Reauditoria do rendezvous T3 e fronteira de dependências — 16/12/2026

> **Nota de baseline:** esta seção registra a reauditoria do código imediatamente anterior à implementação da PR #1773. As referências a DeviceSpecific e ao receipt anterior são históricas e foram substituídas para I/O writes pela integração descrita na Seção 11. Os fatos sobre o rendezvous como sincronização interna, sem edge física, permanecem válidos.

**FACT — caminho atual do Z80/bridge:** `Z80ChronosBridge::commit_io_write()` aceita somente um grant cuja ação é `IoWrite`, fase `IoCyclePhase::T3` e `device_commit_pending=true`. O bridge encaminha o boundary declarado ao adapter/ledger. Em seguida, `Z80::complete_io_write_tstate()` exige o `CommitReceipt` da mesma transação, marker 0 e boundary `DeviceSpecific(_)`, e então encerra a continuação CPU no instruction boundary. O ledger valida a igualdade com o boundary do plano declarado.

**Decisão semântica para a implementação:** o T3 grant pode ser usado apenas como *rendezvous interno CPU/bridge* para entregar o receipt necessário à continuação do Z80. Esse uso não afirma que o dispositivo SMS aceitou eletricamente a escrita em T3, em WR deassertion ou em qualquer sub-T-state. A identidade de autorização deve representar a operação software-visible estreita; o boundary físico permanece UNKNOWN. Não renomear o rendezvous como edge física.

**FACT — dependências atuais dos crates:** `sun-bus-core` não declara dependências; `sun-chronos-coordinator` depende somente de `sun-chronos-time`; `sun-z80-bus-adapter` depende de `sun-bus-core` e `sun-z80-core`. `VerifiedAdmissionProfile`, `DeviceIdentity`, `OperationId`, `EvidenceRef`, `ProfileRevision` e `ContractVersion` estão em `chronos-coordinator::admission_profile`; os campos internos do perfil/prova são privados e o registry de produção é vazio.

**Questão arquitetural obrigatória antes do código:** definir onde vive o tipo opaco de autorização e como bus-core/adapter validam e preservam sua identidade sem expor construtor público forjável e sem introduzir dependência circular ou inversão de camadas injustificada. A autorização deve chegar ao `TransactionDescriptor` antes da admissão e permanecer nele através de retry, terminal snapshot e restore. Não basta validar no bridge e descartar o token. Não escolher algoritmo/encoding de digest A08-5 por conveniência.

**Gaps independentes — fora do escopo BUS-A07 inicial:** a auditoria R4 também registra `MAX_MARKERS=4` sem suficiência demonstrada para o inventário completo; a representação de irreversibilidade ainda não cobre corretamente todos os casos COMMIT/reversibilidade/fronteira posterior; e `InterruptAcknowledge` não exige disposição explícita por perfil para efeito device-side. Manter esses itens separados na matriz G2/N02; não os declarar resolvidos pelo token de autorização I/O.

**Estado:** esta seção refina a proposta a partir da inspeção do código; não habilita operações, não adiciona perfil/participante SMS e não promove G2/G3.


## 10. Implementação parcial — crate neutro de contratos (PR #1772)

**Branch:** `feat/sun-v2-device-contracts-bus-a07-20261216`
**HEAD inicial da PR:** `f9077d3a502a9463886ab7d4345171764587c876`
**Status:** CI PR #14609 / run `49886846912` SUCCESS no HEAD `093277849636181b64a73517a544f6a83920616b`; revisão manual registrada nesse SHA; Codex review indisponível por limite de uso.
**Escopo:** fundação de contrato, sem integração de runtime.

Foi criado o crate `sun-device-contracts` em `crates/device-contracts`, registrado no workspace e no lockfile. Ele não depende de CHRONOS nem de bus-core. O contrato contém:

- `ProfileIdentity`: profile ID, revisão e contract version exatos, sem wildcard;
- `DeviceIdentity`: família e revisão explícita;
- `IoOperationId` e `PortMatch`: operação e escopo de porta/demultiplexação explícitos;
- `EvidenceClass`: FACT, OBSERVATION, HYPOTHESIS e UNKNOWN sem colapso;
- `CompatibilityBoundary::CompletedIoWriteOperation`: evento software-visible operation-local;
- `IoCommitRendezvous::CpuBridgeCompletion`: sincronização interna CPU/bridge, sem semântica de edge física;
- `IoCommitAuthorization`: token Copy/immutable com campos privados e sem construtor público.

A função pública `resolve_io_commit_authorization(selector)` recebe apenas um selector não confiável e consulta um registry privado do crate. O registry de produção é deliberadamente vazio, então selectors válidos retornam BLOCKED. A função interna de construção valida digest não-zero, source locator/revision, owner, revisão exata do device, disposição de revisão (somente Accepted) e classificação da evidência. Pending/Rejected bloqueiam; OBSERVATION exige cenário nomeado; HYPOTHESIS e UNKNOWN nunca emitem token.

A feature não-default `test-fixtures` contém a API para tokens sintéticos e não deve entrar no grafo de dependências de produção. Os testes unitários atuais exercitam a validação interna sem inserir registros de produção.

**Limitação intencional desta PR:** o token ainda não é consumido por `TransactionDescriptor`, `CommitPlan`, bus-core, adapter, bridge ou coordinator. Também não atravessa retry, terminal snapshot ou restore nesta etapa. Logo, esta PR não fecha BUS-A07, não altera a execução existente e não autoriza qualquer write VDP/PSG.

### Próximo incremento obrigatório

1. Integrar `IoCommitAuthorization` a `CommitPlan` e `TransactionDescriptor`, exigindo token para `IoWrite` e mantendo as operações sem token em `BlockUnresolved`.
2. Vincular validação à porta/operação e ao profile/device ativos, sem aceitar selector fornecido como prova.
3. Preservar o mesmo token no descriptor, igualdade de retry, terminal ledger snapshot e restore.
4. Adaptar adapter/bridge para usar `CompletedIoWriteOperation` e `CpuBridgeCompletion` sem chamar isso de T3 físico ou WR edge.
5. Injetar somente fixtures sintéticas nos testes; não adicionar registros de produção.
6. Validar recusa antes de T1 e sem mutação de CPU, clock, adapter, ledger ou dispositivo.
7. Só depois avaliar conexão de operações N02 já aceitas; demais operações seguem UNKNOWN/`BlockUnresolved`.

A08-5/A08-6 permanecem independentes enquanto nenhuma operação exigir publicação de W. Os gaps de MAX_MARKERS, irreversibilidade e INT acknowledge permanecem fora desta implementação parcial.


## 11. Integração ao ledger e ao rendezvous CPU/bridge — PR #1773

**Base:** merge da fundação PR #1772, `797b8b402d0031c3a94b777fd4a0773d846f802f`.
**Branch:** `feat/sun-v2-bus-a07-io-auth-ledger-20261216`.
**Status:** MERGED por squash; HEAD revisado `1e87198e839459aa66b7a9e973e71ad69cda48a8`; merge SHA `59f0f84fdc7bb5f0d20a70b8d30b2bb0ae4b0d4d`; CI PR #14621 / run `49890309497` SUCCESS; revisão manual final registrada na PR #1773.

A PR #1773 integra o contrato neutro ao caminho transacional sem adicionar autoridade de produção:

1. `sun-bus-core` depende de `sun-device-contracts`; o crate neutro continua sem dependência de CHRONOS ou bus-core.
2. `CommitPlan` carrega `Option<IoCommitAuthorization>`. Para `BusOperation::IoWrite`, `TransactionDescriptor::new` exige exatamente um COMMIT marker 0, token válido, owner igual ao da transação, porta coberta pelo port match e classe de evidência consistente.
3. `BusBoundary::IoWriteOperationCompletion` substitui `DeviceSpecific(u16)` exclusivamente para I/O writes. A boundary numérica permanece disponível para outros contratos que a usam; não autoriza I/O.
4. `TransactionDescriptor::plans_valid` revalida token/boundary/owner/port. O token participa da igualdade do descritor e é preservado no ledger, retry, terminal snapshot e restore.
5. `sun-z80-bus-adapter` rejeita token ausente ou divergente antes de admitir a transação.
6. `sun-z80-chronos-bridge` compara owner e port com a transação antes de chamar plan_advance/avançar MachineTime. Testes verificam que owner/port divergentes não alteram relógio nem CPU.
7. `sun-z80-core` só consome o `CommitReceipt` com boundary `IoWriteOperationCompletion`.
8. O rendezvous declarado é `CpuBridgeCompletion`. Não representa T3 físico, WR deassertion, latch edge ou sub-T-state.

A feature `test-fixtures` continua não-default e é ativada somente em dependências de teste. Os fixtures usam tokens sintéticos e owner/port explícitos. O registry de produção permanece vazio; a função pública de resolução continua retornando BLOCKED para qualquer selector válido até que um registro exato e revisado seja adicionado. Portanto, nenhum I/O write de produção, VDP ou PSG está autorizado.

### Validações adicionadas

- Token ausente, boundary numérica `DeviceSpecific`, owner divergente, port divergente e evidence class divergente: rejeição.
- Rejeição na admissão T1 antes de avanço de MachineTime e sem mutação da CPU.
- Snapshot/restore do adapter preserva o token; retry terminal com descritor idêntico reutiliza a mesma autorização.
- Retry de COMMIT continua exactly-once; receipt com boundary operation-local é exigido pelo Z80.
- Escritas de memória continuam sem autorização I/O; planos com token ou boundary I/O são rejeitados fora de `BusOperation::IoWrite`.

### Limites que permanecem

- O coordinator ainda não oferece um método de resolução vinculado a `VerifiedAdmissionProfile`; o registry de produção vazio impede qualquer emissão runtime.
- O mapa/decode SMS ainda precisa selecionar o operation ID correto a partir do profile/dispositivo ativo. O token é uma capability exata, mas a máquina SMS composta ainda não existe para validar contexto de perfil em runtime.
- VDP/PSG continuam sem registros de produção; os escopos N02 aceitos não devem ser ampliados.
- MAX_MARKERS=4, irreversibilidade por efeito e disposição de INT acknowledge continuam gaps independentes.
- G2 permanece PARTIAL/OPEN; G3 permanece sem máquina SMS composta.

**Próxima unidade:** integrar a resolução da autorização ao coordinator/owner de perfil sem duplicar registry, e somente então ligar a seleção de operações N02 aceitas. Nenhuma entrada de produção deve ser criada sem revisão de evidência e contexto SMS exato.

## 12. Coordinator-bound resolution — design amendment (2026-12-16)

Do not reuse a deadline A(E) class for device I/O. Add a distinct `AdmissionClass::DeviceIoCommit` to the existing coordinator profile registry:

- It is a profile-owned operation class, not a deadline publish/cancel/replace frontier and not a global W.
- A participant may own multiple exact operations (e.g. PSG volume-latch and volume-data) under the same device identity. Duplicate `(participant, operation)` pairs or conflicting device identities for one participant are invalid.
- Device-I/O bindings carry no clock conversion. The A(E) frontier calculators explicitly reject `DeviceIoCommit`; no deadline watermark, cross-domain ratio or temporal frontier is inferred.

Expose `resolve_io_commit_authorization(profile, participant, operation, port)` from `sun-chronos-coordinator`. It accepts only an opaque `VerifiedAdmissionProfile` of class `DeviceIoCommit`. The caller selects participant and operation and supplies the port scope; participant/operation must match exactly one profile binding, while profile/device/evidence/owner are derived from that binding. The exact port/direction must then resolve in the existing private `sun-device-contracts` authorization registry; the coordinator does not maintain a second authorization registry.

Before returning a token, the coordinator verifies every claim against the profile binding: profile identity/revision/contract, device family/revision, operation, exact port and Write direction, participant owner ID, evidence class/review/digest/source locator/source revision/scenario, `CompletedIoWriteOperation` boundary and `CpuBridgeCompletion` rendezvous. A mismatch is `InvalidInput`; missing profile/operation/authorization evidence is `Blocked`.

**Fail-closed state:** both coordinator `PRODUCTION_REGISTRY` and device-contracts production authorization registry remain empty. Therefore production resolution returns `Blocked`; no token can be issued and no `SmsMachine` I/O path is enabled by this amendment. Test fixtures may validate the binding algorithm, but `test-fixtures` remains dev-only.

### Implementation and validation sequence

1. Add the DeviceIoCommit profile class and operation-scoped binding validation; permit multiple operations for one participant only when device identity is identical.
2. Add the coordinator resolver wrapper and token-claim cross-validation; add no production profile or device authorization entries.
3. Prove that DeviceIoCommit cannot enter A(E), missing registries return Blocked, and mismatched profile/device/operation/port/evidence/owner tokens are rejected.
4. Keep SMS production IoRead/IoWrite BlockUnresolved until a separately reviewed profile and exact device-contract registry entry are backed by accepted evidence. No VDP/PSG clock mapping or physical edge is inferred.

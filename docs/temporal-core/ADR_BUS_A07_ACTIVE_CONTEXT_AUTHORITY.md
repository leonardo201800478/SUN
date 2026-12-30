> **Atualização de estado — 30/12/2026 (decisão preservada):** a ADR continua sendo a autoridade sobre propriedade/identidade de autorização, não uma autorização universal de I/O. A afirmação histórica de que production IoRead/IoWrite permanecem BlockUnresolved deve ser interpretada como ausência de entradas no registry de hardware físico. A implementação posterior adicionou um registry separado de software-compatibility para operações SMS1_NTSC_JAPAN delimitadas. Não altera a decisão nem promove evidência de software a identidade física.

---

# ADR BUS-A07 — autoridade de admissão I/O vinculada ao contexto SMS ativo

**Status:** ACCEPTED BY OWNER — implementation remains gated
**Data:** 2026-12-16
**Baseline:** `main` em `3d31e40b0ddc4ea98f0fe6476d0d13be2a805321`
**Escopo:** autoridade, identidade do owner, generation e admissão de operações I/O software-visible do SMS
**Relacionados:** BUS-A07; R5 Modelo F; execução serial; `BUS_A07_ACTIVE_SMS_CONTEXT_AUTHORITY_AUDIT_20261216.md`; `BUS_A07_DEVICE_IO_COMMIT_AUTHORIZATION_DESIGN_20261216.md`

> Esta ADR decide a propriedade da autorização de I/O. Ela não aprova entradas de produção, não habilita decoder SMS, não seleciona edge física e não altera os UNKNOWNs de hardware. Até a implementação e validação dos gates posteriores, production `IoRead` e `IoWrite` permanecem `BlockUnresolved`.

## 1. Contexto e problema

A implementação atual tem três responsabilidades que não podem ser confundidas:

1. `sun-chronos-coordinator` mantém o registry de perfis de admissão temporal e emite `VerifiedAdmissionProfile`. Essa prova pertence à admissão temporal/participantes e às operações de CHRONOS.
2. `sun-device-contracts` mantém os tipos neutros de identidade, operação, escopo de porta, evidência e `IoCommitAuthorization` opaco. Seu registry de autorização de produção está vazio.
3. `sun-sms-machine` compõe `SmsMachineContext`, que contém `ProfileIdentity`, `DeviceModelIdentity`, identidade de hardware, `z80_owner` e `generation`. `validate_candidate` é uma barreira de igualdade de identidade; não é prova de admissão.

O audit BUS-A07 de 16/12/2026 identificou que os namespaces de profile ainda não têm ponte autoritativa, que o token não contém generation e que o owner estático do registry não está ligado ao owner runtime da máquina. Também registrou três alternativas arquiteturais. A PR #1792 começou a adicionar `AdmissionClass::DeviceIoCommit` e um resolver no coordinator, mas o diff atual ainda não recebe `SmsMachineContext` nem generation e usa o `ParticipantId` como `owner_id` do token. Isso não resolve, por si só, a vinculação exigida por esta ADR.

O projeto precisa de uma única autoridade para cada domínio, sem:
- tratar identidade selecionada pelo chamador como prova;
- duplicar silenciosamente a mesma admissão/evidência em registries independentes;
- equiparar participante de clock, owner da transação Z80 e geração da máquina;
- introduzir dependência circular entre coordinator, bus-core e device contracts;
- promover revisão de hardware `UNKNOWN` para uma revisão exata;
- inferir clocks, ratios, fases, epochs, WAIT interno, edges ou microtiming.

## 2. Decisão aceita

### 2.1 Alternativa escolhida: C — autoridade de operação em `sun-device-contracts`

**`sun-device-contracts` será a autoridade única do contrato de autorização I/O por operação.**

O registry privado desse crate será a única fonte normativa para a combinação exata de:

- profile ID, profile revision e contract version;
- identidade do modelo de software e sua revisão contratual;
- família e revisão de hardware;
- operação software-visible;
- direção e escopo exato de porta/decode;
- classe, digest, locator, revisão e disposição de revisão da evidência;
- boundary de compatibilidade e rendezvous permitido.

O token `IoCommitAuthorization` permanece opaco, imutável e sem construtor público. A construção continua restrita ao caminho de resolução interno do crate. O selector fornecido pelo chamador é somente uma consulta não confiável; nunca constitui prova.

**`sun-chronos-coordinator` continua sendo a autoridade temporal**, responsável por perfis/participantes, conversões exatas, progresso e contratos CHRONOS. Ele não terá uma segunda cópia de bindings de operação I/O nem uma classe `DeviceIoCommit` usada como substituto de A(E), deadline ou watermark. Uma operação I/O N02 não exige, por si só, inventar um W global ou clock mapping.

A separação é intencional:
- device-contracts responde: “esta operação, neste profile/modelo/hardware/port/evidence, pode receber esta capability?”;
- CHRONOS responde: “em que progresso/ordem temporal o runtime pode avançar, segundo os contratos temporais já admitidos?”;
- sms-machine responde: “a capability resolvida pertence exatamente à instância ativa que está executando esta transação?”.

### 2.2 Vinculação obrigatória ao contexto ativo

A resolução usada pela máquina deve ser mediada por `sun-sms-machine` a partir do seu `SmsMachineContext`. A máquina não aceitará um token solto fornecido pelo chamador para substituir o contexto ativo.

A consulta deve comparar, sem normalização permissiva:

1. profile ID, revision e contract version;
2. software device model ID, revision e contract revision;
3. hardware family e revision;
4. operação e port/direction exatos;
5. owner runtime e generation da instância ativa;
6. classe/disposição/digest/source da evidência.

A capability retornada deve carregar a identidade de contexto suficiente para que o bridge rejeite owner ou generation divergentes antes de T1 e antes de qualquer avanço temporal ou efeito. Owner e generation também devem participar da identidade efetiva do descritor transacional, de sua igualdade de retry e do estado terminal preservado pelo ledger/snapshot do adapter.

A API de produção não deve aceitar um selector arbitrário como autorização nem permitir que uma capability resolvida para uma instância seja reaproveitada em outra.

## 3. Semântica normativa de owner e generation

### 3.1 Owner

`SmsMachineContext::z80_owner` é o **owner runtime da transação de barramento iniciada pelo Z80**. É o valor que deve corresponder ao owner do adapter/bridge/transaction e ao owner vinculado à capability.

`ParticipantId` de CHRONOS é uma identidade estável de participante temporal. Não é automaticamente o owner da transação Z80 e não pode ser convertido ou copiado para `z80_owner` sem um contrato explícito e evidência de mapeamento. Um participante PSG/VDP e o iniciador Z80 são papéis distintos.

O owner:
- deve ser não-zero;
- identifica o owner runtime do caminho CPU/barramento;
- permanece estável durante a vida daquela instância de execução;
- não substitui generation;
- se for substituído, a nova instância também deve receber uma generation nova.

### 3.2 Generation

`SmsMachineContext::generation` é a **geração da instância composta da máquina**, independente do owner. Ela impede que uma autorização, transação ou receipt de uma instância anterior seja aceito pela instância atual.

Regras:
- generation deve ser não-zero;
- deve ser monotônica dentro da linhagem de owner e avançar por incremento checked, sem wrap;
- deve avançar quando a composição ativa é invalidada/substituída: troca de profile/modelo/hardware, substituição do owner/bridge ou reconstrução/reset que crie uma nova instância operacional;
- não avança por instrução ou T-state;
- não pode ser inferida de timestamp, frame, clock ratio, phase ou epoch físico;
- owner e generation nunca são intercambiáveis.

A capability I/O deve estar vinculada a `(z80_owner, generation)`. Um token com owner correto e generation antiga é obsoleto; um token com generation correta e owner divergente também é inválido. Ambos devem bloquear sem mutação.

Snapshots futuros deverão preservar a identidade da capability e a generation quando restaurarem a mesma instância lógica. Um restore que publique uma nova instância deverá invalidar as capabilities da instância anterior. Isso não declara snapshot integral SMS implementado ou suportado; G5 continua independente.

## 4. Profile, hardware e evidência

- `ProfileIdentity` precisa corresponder exatamente ao profile ativo, incluindo revisão e contract version.
- `DeviceModelIdentity` é a identidade do modelo de software e não pode ser confundida com a revisão física do ASIC/placa.
- `DeviceIdentity` mantém família e revisão física explícitas.
- `DeviceRevision::Unknown` permanece dado UNKNOWN e bloqueia a emissão de capability de produção. Não usar wildcard, fallback ou revisão sintética para produção.
- `SmsMachineContext::validate_candidate` permanece uma validação de identidade; não é uma admissão verificada.
- `VerifiedAdmissionProfile` de CHRONOS não é, isoladamente, uma autorização I/O e não deve ser reempacotado como se fosse uma.
- FACT pode autorizar somente o escopo realmente estabelecido. OBSERVATION pode autorizar somente a operação, profile, revisão, cenário e cadência explicitamente aceitos. HYPOTHESIS e UNKNOWN nunca autorizam COMMIT. Evidence review diferente de Accepted bloqueia.
- O digest de evidência do contrato I/O não é o digest canônico futuro de BUS-A08-5.

## 5. Limites N02 preservados

A capability inicial poderá abranger somente operações explicitamente aceitas no R4/N02 e já reproduzidas nos testes:

### PSG
- `sms1.psg.n02.tone0-volume-latch`;
- `sms1.psg.n02.tone0-volume-data`;
- somente os ports completos e os cenários exatos registrados na evidência N02;
- somente a sequência volume-latch/DATA aceita, sem generalizar para outros registradores, aliases, noise, divider/reset phase ou outros profiles.

### VDP
- somente os cinco cenários N02 aceitos: one-byte control read-address, one-byte control write-address, VRAM back-to-back readback, write/status-read/write/readback e write-then-read;
- cada efeito deve ter contrato específico por operação;
- status/data reads destrutivos permanecem bloqueados até existir plano de efeito de leitura e bus-drive mask por bit.

O boundary permitido continua sendo a conclusão da operação I/O software-visible aceita. `CpuBridgeCompletion` é rendezvous interno de receipt, não edge física, T3 físico, `/WR`, latch edge, slot VDP ou sub-T-state. Não avançar clocks de VDP/PSG por esta ADR. Ratios, fases, epochs e microtiming continuam UNKNOWN até evidência própria.

## 6. Grafo de dependências

O grafo deve permanecer acíclico e preservar a neutralidade:

- `sun-device-contracts`: tipos, registry privado e emissão/validação da capability; não depende de CHRONOS, bus-core ou sms-machine.
- `sun-bus-core`: consome e preserva a capability; não decide profile admission nem consulta registry de hardware.
- `sun-chronos-coordinator`: continua dependente de `sun-chronos-time`; não passa a depender de bus-core nem mantém registry duplicado de operações I/O.
- `sun-z80-bus-adapter` e `sun-z80-chronos-bridge`: validam owner/generation/port e preservam a capability no ciclo transacional; não emitem autorização.
- `sun-sms-machine`: composition root que fornece o contexto ativo ao resolver e garante que somente a instância atual use a capability.

Se a implementação exigir que bus-core conheça tipos do coordinator ou que coordinator dependa de bus-core, parar e revisar esta ADR antes de introduzir a dependência.

## 7. Alternativas consideradas

| Alternativa | Disposição | Motivo |
|---|---|---|
| A — coordinator como issuer de I/O | Rejeitada como autoridade de operação | Mistura admissão temporal com autorização de efeito de dispositivo e tende a duplicar bindings entre o registry CHRONOS e o registry neutro. CHRONOS continua autoridade temporal, não dono do decode/contrato I/O. |
| B — novo crate neutro de admission proof | Não escolhida nesta etapa | Poderia separar tipos/provas, mas cria um novo crate e migração ampla sem necessidade demonstrada: `sun-device-contracts` já é neutro, já contém os tipos e já é dependência do bus-core. Reavaliar somente se a implementação provar que a separação atual não consegue manter uma única autoridade sem ciclo. |
| C — device-contracts como autoridade única de I/O | **Escolhida nesta proposta** | Mantém a autoridade de operação junto aos contratos de dispositivo, preserva o grafo acíclico e evita que CHRONOS e device-contracts mantenham registries concorrentes para a mesma operação. |

## 8. Consequências

### Positivas
- Uma única fonte normativa para profile/modelo/hardware/operação/port/evidência I/O.
- Owner runtime e generation ficam explícitos e não são confundidos com participantes temporais.
- CHRONOS não precisa inventar A(E), W, ratio ou clock mapping para a autorização operation-local N02.
- A máquina SMS torna-se a fronteira que liga capability à instância ativa.
- A ausência de qualquer binding continua falhando fechada.

### Custos
- O token e o descritor transacional precisarão preservar generation além do owner.
- `DeviceModelIdentity` precisará ser representado/validado no contrato neutro.
- O caminho de resolução e os testes de integração precisarão atravessar device-contracts, bus-core, adapter, bridge e sms-machine.
- A PR #1792 deverá ser reavaliada/retrabalhada antes de ser integrada; seu resolver no coordinator não deve ser tratado como decisão arquitetural aprovada.

### Não objetivos
- Não preencher registries de produção.
- Não habilitar decoder SMS geral.
- Não habilitar `IoRead`, VDP reads, controller, FM, mapper ou periféricos.
- Não alterar a semântica de A(E), deadlines, watermark ou scheduler.
- Não definir edge física, clock de PSG/VDP, bus-drive mask, reversibilidade, snapshot integral ou rollback.
- Não promover G2/G3/G1 nem iniciar gameplay.

## 9. Critérios de aceitação da ADR e da implementação subsequente

### Aceitação arquitetural
- [x] Responsável aceita explicitamente a alternativa C e as definições de owner/generation — aceite registrado na seção 10 e integrado pela PR #1793 (merge SHA `5489cec7abb0e5e76dda0e3a0d78ed734c2ff420`).
- [x] Revisão técnica final registra dependências, superfície pública e limites de UNKNOWN — revisão técnica do assistente/responsável registrada nesta reconciliação em 17/12/2026, confrontando a ADR com o código de `device-contracts`, `sms-machine`, `bus-core`, adapter e bridge na baseline `3119520f5a31c0fe47e6e2a498af004e8ed0e3bd` e PR #1794 HEAD `0f4424ed139bb54818208cfb949dc1af9b45bf49`. O projeto é solo e a política vigente permite revisão responsável/assistente; isto não é uma revisão independente de terceiro.
- [x] PR #1792 é reconciliada com a decisão; nenhuma implementação concorrente de autoridade é integrada — PR #1792 foi encerrada como supersedida, sem merge; a alternativa C foi integrada pela PR #1793.

### Resolver/contexto — incremento posterior e separado
- [x] Ausência de contexto/admission, profile mismatch, model mismatch e hardware mismatch bloqueiam antes de T1 — `missing_active_context_is_rejected`, `incompatible_profile_or_device_context_is_rejected` e resolver contextual.
- [x] Hardware revision UNKNOWN bloqueia; nenhuma revisão sintética chega ao registry de produção — `structured_unknown_hardware_identity_blocks_io_authorization`; registry de produção continua vazio.
- [x] Operation ID, port, direção ou evidence digest fora do escopo bloqueiam — selector exato, validação de direção e resolução exclusivamente por igualdade com registro imutável; sem registro aceito, retorna `Blocked`.
- [x] Owner divergente e generation obsoleta bloqueiam antes de avanço temporal e sem mutação de CPU, adapter, ledger ou dispositivo — validação no `bus-core` e testes de mismatch de owner/generation antes de T1.
- [x] Token ausente/mismatched permanece `BlockUnresolved` — `io_writes_remain_blocked_before_the_io_cycle_advances`, `psg_io_write_without_fixture_authorization_blocks_before_t1` e testes do adapter.
- [x] Retry idêntico preserva token/owner/generation e não reaplica o efeito; descritor divergente é conflito não-mutante — testes de exactly-once, descriptor/retry e restore no `bus-core`/adapter.
- [x] Capability e generation são preservadas pela identidade transacional e por snapshots já suportados — `io_write_requires_typed_authorization_and_commits_exactly_once_after_restore` e snapshots terminais.
- [x] DeviceIoCommit não entra em A(E) e não cria W ou clock mapping — separação explícita entre autoridade I/O de `sun-device-contracts` e autoridade temporal CHRONOS.
- [x] Fixtures test-only permanecem não-default; registry de produção permanece vazio nesta etapa — feature `test-fixtures` não-default e `PRODUCTION_REGISTRY` vazio.
- [x] Somente as duas operações PSG N02 podem ser consideradas no primeiro incremento; VDP permanece etapa separada — sem entrada de produção; PSG N02 segue test-only e VDP separado.
- [x] `cargo fmt`, Clippy `-D warnings`, testes do workspace, Release, `git diff --check`, revisão técnica e checks aplicáveis passaram no HEAD exato da PR #1794. CI #14738 / run [49942249042](https://github.com/leonardo201800478/SUN/actions/runs/49942249042) SUCCESS; pós-merge [#49942457339](https://github.com/leonardo201800478/SUN/actions/runs/49942457339) SUCCESS. SKIPPED não é PASS.

## 10. Aceitação do responsável

Em 2026-12-17, após a apresentação explícita das alternativas A/B/C e da recomendação C, o responsável instruiu **“prossiga”**. Esta instrução é registrada como aceitação da alternativa C e das definições de owner/generation desta ADR. A aceitação autoriza continuar o trabalho de implementação em branches/PRs; não autoriza merge sem checks PASS, criação de entradas no registry de produção, nem habilitação de I/O. Os limites fail-closed e os critérios de aceitação da seção 9 permanecem normativos.

## 11. Estado após a aceitação

**Esta ADR foi aceita pelo responsável em 17/12/2026 e a implementação contextual foi validada e integrada pela PR #1794 (HEAD `0f4424ed139bb54818208cfb949dc1af9b45bf49`, merge SHA `008d05f97e0582dff84cb5329dc7371fbe156c17`; CI #14738 e pós-merge #49942457339 SUCCESS). Ainda assim, até que uma operação específica receba registro de produção revisado, permanecem os seguintes limites:
- production BUS-A07 registry permanece vazio;
- production `IoRead` e `IoWrite` permanecem `BlockUnresolved`;
- PSG N02 continua apenas como replay/test fixture;
- VDP N02 continua limitado às fixtures já aceitas, sem write de produção;
- VDP/PSG não avançam clocks sob CHRONOS;
- hardware revision UNKNOWN, edge física, ratios, fases, epochs, reversibilidade e demais UNKNOWNs permanecem inalterados;
- G0 PASS histórico; G1 DEFERRED; G2 PARTIAL/OPEN; G3 em andamento; G4–G7 NOT RUN;
- SG-1000 permanece posterior à estabilização do SMS.

Nenhum merge desta ADR deve ser interpretado como autorização para emitir tokens de produção ou executar I/O SMS.

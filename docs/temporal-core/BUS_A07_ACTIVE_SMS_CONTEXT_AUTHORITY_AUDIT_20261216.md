> **Atualização de estado — 30/12/2026:** a decisão de manter o registry físico fail-closed continua válida, mas o status “não emitir tokens de produção nem habilitar I/O” é histórico e deve ser lido como ausência de autorização de hardware físico. O código atual possui registry separado de software-compatibility para operações delimitadas de SMS1_NTSC_JAPAN, incluindo PSG/VDP e controladores. O modelo de autoridade/owner/generation permanece; a admissão é seletiva por operação e perfil. Consulte SMS_IO_DECODE_EVIDENCE.md.

---

# BUS-A07 — auditoria da ligação entre autorização I/O e contexto SMS ativo

**Data:** 2026-12-16
**Baseline:** `main` após PR #1790, merge SHA `3bc3ee4741cde35eee65f003885ee44b063b1061`.
**Classificação:** FACT de arquitetura V2, OBSERVATION de implementação e UNKNOWN de autoridade.
**Decisão:** não emitir tokens de produção nem habilitar I/O. A próxima alteração é arquitetural, não um preenchimento especulativo do registry.

## 1. O que mudou desde a proposta original

PRs #1777, #1779, #1781, #1782, #1786, #1788, #1789 e #1790 avançaram a composição da máquina SMS:
- `SmsMachineContext` agora carrega profile, software device model, hardware identity, Z80 owner e generation;
- CPU, adapter e bridge são construídos com o mesmo owner/generation;
- o stepper executa M1, MemoryRead e uma janela limitada de system RAM;
- o Z80 executa os sete encodings documentados de `ED OUT (C),r`;
- o fast-burst PSG N02 é reproduzido em testes com tokens sintéticos de uso único;
- a operação PSG de teste ocorre em `IoWriteOperationCompletion`, com receipt em `CpuBridgeCompletion`.

PR #1790 reconciliou WORK_STATE/ROADMAP/PROJECT_INSTRUCTIONS, mas o merge SHA dela é posterior ao baseline de código que esses documentos citam. Este documento usa o merge SHA efetivo `3bc3ee4741cde35eee65f003885ee44b063b1061`.

## 2. FACT — composição e contratos atuais

### 2.1 `SmsMachineContext`

O contexto contém:
- `ProfileIdentity` (ID, revision, contract version);
- `DeviceModelIdentity` (modelo de software, revision e contract revision);
- `DeviceIdentity` (família e revisão de hardware, incluindo `Unknown`);
- `z80_owner`;
- `generation`.

`validate_candidate` verifica igualdade exata de profile, software model e hardware, além de owner/generation. É uma barreira de identidade; não emite prova de que o profile foi aprovado por uma autoridade de admissão.

O construtor é público e aceita `DeviceRevision::Unknown`. Isso é necessário para preservar o estado atual de conhecimento; não deve ser substituído por uma revisão inventada.

### 2.2 `sun-device-contracts`

`IoCommitAuthorization` tem campos privados. O resolver público recebe selector não confiável e consulta `PRODUCTION_REGISTRY`, que continua vazio. O selector exige revisão de hardware exata; `Unknown` é rejeitado. A feature `test-fixtures` é não-default.

O token atual contém profile/device/operation/port/direction/evidence/boundary/rendezvous/owner. Não contém `SmsMachineContext::generation`.

### 2.3 `sun-chronos-coordinator`

`VerifiedAdmissionProfile` é opaco e deriva de um registry privado, atualmente sem profiles SMS de produção. A API pública expõe key/class/participant count, mas não expõe uma autorização operation-specific para I/O. O registry vazio bloqueia a admissão de produção.

### 2.4 Grafo de dependências

- `sun-chronos-coordinator` depende somente de `sun-chronos-time`.
- `sun-device-contracts` é neutro e não depende de CHRONOS.
- `sun-bus-core` depende de `sun-device-contracts`.
- `sun-z80-chronos-bridge` depende de coordinator, bus-core, adapter e Z80.
- `sun-sms-machine` compõe coordinator, device-contracts, bus-core, bridge e devices.

A integração de uma prova de admissão ao token não deve introduzir ciclo, dependência de bus-core dentro do coordinator, nem duplicar dois registries autoritativos.

## 3. OBSERVATION — caminho test-only já fechado

O caminho `cfg(test)`:
- aceita somente as operações `sms1.psg.n02.tone0-volume-latch` e `sms1.psg.n02.tone0-volume-data`;
- aceita somente os ports completos `0x9F7E` e `0x9F7F`;
- compara profile, hardware, owner, direção, evidence class, boundary e rendezvous com o contexto;
- verifica payload `0x9F` para volume latch e `0x00/0x05/0x0A` para DATA, com Tone-0 volume latch ativo;
- consome o token após uma operação e bloqueia ausência/mismatch antes de T1;
- preserva reversibilidade UNKNOWN.

O teste usa uma identidade de hardware exata sintética para permitir testar a capability. O contexto padrão preserva hardware revision UNKNOWN. Essa fixture não é uma revisão de hardware real e não pode ser promovida para produção.

## 4. Gaps que impedem uma resolução de produção

1. **Profile de admissão não vinculado:** `SmsMachineContext` contém uma identidade selecionada pelo chamador, mas não contém `VerifiedAdmissionProfile`. Igualdade de contextos não equivale a admissão validada.
2. **Dois namespaces de profile:** `ProfileIdentity` em device-contracts e `AdmissionProfileKey` em coordinator são tipos distintos; ainda não existe mapeamento autoritativo que preserve revision e contract version.
3. **Hardware revision:** os testes atuais preservam UNKNOWN por padrão. A autorização de produção não pode aceitar wildcard ou converter UNKNOWN em Exact(1) por conveniência.
4. **Owner dinâmico:** o registry de device-contracts carrega `owner_id` estático, enquanto o owner é fornecido ao compor a máquina. É necessário definir se o owner no token é uma identidade estável do participante ou uma instância runtime, e quem o vincula ao profile verificado.
5. **Generation:** `SmsMachineContext` e CPU/adapter possuem generation, mas `IoCommitAuthorization` não. Antes de produção, decidir se owner é globalmente único entre gerações ou se a capability deve carregar generation/epoch. Não presumir que owner e generation são intercambiáveis.
6. **Seleção da operação:** a máquina ainda precisa classificar uma operação a partir de decoder/profile ativos. Não transformar um selector recebido do chamador em prova.
7. **Registry:** o registry de device-contracts e o registry de admission do coordinator estão vazios. Não inserir registro PSG/VDP antes de resolver os pontos anteriores e revisar o escopo de evidência.

## 5. Alternativas arquiteturais para decisão

Não implementar uma alternativa implicitamente. A revisão deve escolher e registrar uma:

- **A — coordinator como issuer:** adicionar ao coordinator uma prova operation-specific, e definir uma ponte de dependência para device-contracts sem ciclo e sem tornar o construtor do token público/forjável.
- **B — novo crate neutro de admission proof:** extrair os tipos mínimos de profile/evidence/owner para um crate sem CHRONOS/bus-core, compartilhado pelo coordinator e device-contracts. Evita dependência reversa, mas aumenta a superfície de arquitetura.
- **C — registry de autorização único em device-contracts:** mover para ele a autoridade de profile/device/operation/evidence e fazer o coordinator consumir prova desse registry. Evita dois registries para I/O, mas muda o dono da autoridade hoje descrita no BUS-A07.

Qualquer alternativa deve especificar owner/generation, hardware revision UNKNOWN, source/evidence digest, review disposition, operation scope, port mask, boundary e snapshot/retry identity. O token continua opaco.

## 6. Decisão imediata

- Manter production BUS-A07 registry vazio.
- Manter production `IoRead` e `IoWrite` em `BlockUnresolved`.
- Não criar entradas PSG/VDP.
- Não converter hardware revision UNKNOWN em revisão exata.
- Não afirmar que `validate_candidate` é prova de admissão.
- Não avançar VDP/PSG clocks nem definir ratio, phase, epoch, latch edge ou microtiming.
- Preservar o caminho PSG N02 `cfg(test)` como harness de regressão, não como autorização runtime.

## 7. Próxima unidade verificável

Antes de qualquer código de produção, aprovar uma ADR curta que:
1. escolha A/B/C e o crate proprietário da autoridade;
2. defina o significado e a unicidade de owner/generation;
3. defina como o contexto SMS recebe uma admissão verificada, sem aceitar prova fornecida pelo chamador;
4. mantenha profile/device revision UNKNOWN como bloqueio;
5. permita emitir token somente para uma operação/port N02 exatos e com evidence digest revisado;
6. inclua testes negativos de ausência, profile/device mismatch, owner/generation obsoletos, port/operação divergentes e ausência de avanço temporal.

Depois dessa ADR, implementar somente a emissão/consumo de capability para o PSG N02 já aceito, sem abrir VDP reads, decoder geral, outros registradores ou clocks de dispositivo.

## 8. Gates

R5 aprovado. G0 PASS. G1 DEFERRED e G3 sem runtime SMS executável eram estados do baseline de 16/12; o runtime SMS executável e a composição limitada foram integrados posteriormente. Isso não fecha automaticamente G1/G3 nem os gates de hardware físico; reavaliar apenas com evidência atual e contratos próprios. G2 permanece sujeito às limitações de autorização e G4–G7 não são promovidos por esta nota. SG-1000 permanece posterior à estabilização SMS.

> **ARTEFATO DE PROPOSTA HISTÓRICA — 16/12/2026.** A proposta de contexto ativo e decode I/O foi implementada parcialmente em contratos/código posteriores. O perfil SMS1 de software possui registry próprio e operações I/O delimitadas; o registry de hardware físico permanece vazio. Não usar este documento como declaração de que “não há código/decoder/autorização” na main atual. Consulte `crates/device-contracts/src/lib.rs`, `crates/sms-machine/src/io_decode.rs` e [SMS_IO_DECODE_EVIDENCE.md](SMS_IO_DECODE_EVIDENCE.md).

---

# SMS — contexto ativo de máquina e fronteira de decode I/O

**Data:** 2026-12-16
**Status:** PROPOSTA DE ARQUITETURA — documentação; sem código, decoder ou autorização de produção
**Baseline:** `main` = `34b38d8c0b11250195078dea93834c28418aa108`
**Relações:** BUS-A07; [issue operacional #1712](https://github.com/leonardo201800478/SUN/issues/1712); [I/O evidence #1506](https://github.com/leonardo201800478/SUN/issues/1506); [PSG evidence #1509](https://github.com/leonardo201800478/SUN/issues/1509)

## 1. Decisão arquitetural

A autoridade para selecionar uma autorização I/O é a **composição da máquina SMS**, não o perfil A(E) do CHRONOS.

- `sun-device-contracts` mantém o contrato neutro, selector exato, token opaco e registry privado fail-closed.
- O owner da composição SMS mantém o contexto ativo de máquina e seleciona o token compatível com esse contexto e com a operação decodificada.
- O decoder SMS é responsável por classificar endereço, direção e destino segundo um perfil explícito; não cria evidência nem autorização.
- O bridge Z80/CHRONOS e o ledger validam os claims do token que conseguem observar (owner/port/operação/boundary) antes de avançar/admitir e preservam o mesmo token em descritor, retry e snapshot.
- CHRONOS continua responsável pelo avanço serial e por A(E)/deadlines. Não transforma `VerifiedAdmissionProfile` — que descreve participantes de deadline — em autorização de periférico.

Não adicionar dependência `sun-chronos-coordinator` → I/O nem adicionar port/direction de VDP/PSG aos `ParticipantBinding` de A(E). Isso misturaria duas autoridades e semânticas diferentes.

## 2. FACT — estado atual do código

1. `sun-device-contracts` não depende de CHRONOS nem de bus-core. `IoCommitAuthorization` tem representação privada; o selector público é apenas uma solicitação não confiável.
2. O registry `PRODUCTION_REGISTRY` é privado e vazio. `resolve_io_commit_authorization` valida o selector e retorna `Blocked` quando não há registro.
3. O token vincula profile/revision/contract, device/revision, operation, port mask, direction, evidence class/review/digest/source/scenario, compatibility boundary, rendezvous e owner.
4. `sun-bus-core` e `sun-z80-bus-adapter` já exigem e preservam o token para `IoWrite`; o bridge rejeita owner/port incompatíveis antes do avanço temporal.
5. `IoCommitAuthorization::authorizes_port_write` verifica port/direction/boundary/rendezvous, mas declara expressamente que o owner da máquina deve comparar também o profile e o device ativos.
6. O workspace contém `sms-memory`, `sms-vdp` e `sms-psg`, mas não contém ainda um crate/composição `sms-machine` nem um decoder SMS único. `sms-memory` não possui decoder I/O; `sms-vdp::decode_vdp_port` implementa apenas o subconjunto VDP baseado no modelo de espelhamento documentado como OBSERVATION; PSG não faz decode de porta.

Esses fatos são de estrutura de código. Não são afirmações de compatibilidade integral ou de comportamento elétrico.

## 3. Contexto ativo proposto

A futura composição deve possuir um contexto imutável, vinculado à geração da máquina, com pelo menos:

- **MachineProfileIdentity:** identidade/revisão/versão do perfil de compatibilidade selecionado. Não é um `AdmissionProfileKey` de A(E).
- **DeviceModelIdentity:** identidade do modelo de software do dispositivo e revisão do contrato/modelo implementado.
- **HardwareTargetEvidence:** identificação da família/revisão de placa ou silício quando conhecida, com estado explícito UNKNOWN quando não identificada. Não inferir revisão física a partir do nome do modelo de software.
- **MachineGeneration:** geração que invalida tokens/handles de uma composição anterior.
- **Owner identity:** identidade do participante Z80 que originou a transação.

A estrutura deve distinguir explicitamente **revisão do modelo de software** de **revisão física do silício/placa**. O atual `DeviceRevision::Exact(u32)` do contrato neutro não deve ser interpretado como uma revisão física específica sem que a semântica seja fixada. Se necessário, evoluir o tipo para representar as duas dimensões separadamente antes de criar registros de produção.

O contexto é fornecido pelo owner da composição; não pode ser montado a partir de campos livres de uma requisição OUT. A mudança de perfil/dispositivo cria nova geração e invalida qualquer autorização pendente da geração anterior.

## 4. Fluxo de uma escrita I/O

1. O Z80 apresenta uma intenção `IoWrite` com owner, transaction ID, generation, endereço/porta e byte.
2. O owner da máquina verifica que existe contexto ativo válido e que a geração da intenção corresponde à geração ativa.
3. O decoder classifica a operação usando somente regras autorizadas para o perfil ativo. O resultado deve preservar a classificação e proveniência de cada regra; um endereço sem decode suficiente resulta em `BlockUnresolved`.
4. O owner constrói o selector exato a partir do contexto ativo e do resultado do decoder. Não aceita profile, device, operation, port mask, evidence ou owner fornecidos livremente pelo chamador.
5. O resolver de `sun-device-contracts` procura o selector no registry privado. Sem registro aceito, retorna `Blocked`; não há fallback nem token sintético em produção.
6. Se houver token, a composição compara novamente profile, device/model, operation, port/direction, owner e generation com o contexto ativo e com a intenção Z80.
7. Só então entrega o plano ao bridge. O bridge valida owner/port antes de `plan_advance`; bus-core valida o token no descritor. A ausência/divergência deve bloquear antes de avanço de MachineTime, mudança de estado da CPU ou efeito.
8. O mesmo token permanece na identidade do descritor, retry terminal, snapshot e restore. Restore sob contexto/profile/device/generation diferente é incompatível e falha fechado.

O rendezvous `CpuBridgeCompletion` e a boundary `CompletedIoWriteOperation` são software-visible e operation-local. Não significam T3 físico, WR deassertion, latch edge, slot de emulador ou sub-T-state.

## 5. Fronteira do decoder

O decoder deve ser uma camada da composição SMS, separada dos cores de dispositivo. Deve retornar uma classificação tipada, não efetuar I/O nem avançar tempo.

A matriz em `SMS_IO_DECODE_EVIDENCE.md` contém fatos de interface documentada e hipóteses/observações de espelhamento. Em particular:

- FACT: o manual Mark III documenta `$7F` como PSG write, `$BE` como VDP data e `$BF` como VDP command/status, com assimetria por direção.
- OBSERVATION: o modelo A7/A6/A0, endereços espelhados, alta byte ignorada e o alcance de escritas PSG para `$40-$7F` derivam de reverse engineering e não devem ser generalizados silenciosamente a todas as revisões.
- UNKNOWN: bus drive mask por bit, valores undriven, resolução/hold, sobreposição de decoders e vários comportamentos de controle/perfil.
- UNKNOWN: edge físico de aceitação de escrita do 315-5124 e latch edge do PSG integrado.

O decode atual do VDP é um helper local do core e não equivale a um decoder de máquina. Não o promover automaticamente a autoridade de decode do SMS. Também não criar um `match` global que trate as tabelas OBSERVATION como FACT.

## 6. Escopo N02 e política de autorização

Os resultados N02 aceitos são **observações de compatibilidade software-visible limitadas**:

- VDP: cinco fixtures diagnósticas específicas de control/read address, control/write address, VRAM readback e sequências de status/readback, nos emuladores/versões e hashes registrados no closeout R4.
- PSG: sequência 12T volume-latch/DATA no escopo exato registrado no closeout R4, incluindo a divergência documentada de ares.

Esses resultados não são uma autorização de dispositivo inteira. Um futuro registro, se aprovado, deve apontar para uma operação individual, perfil, modelo de software, escopo de porta/direção e cenário/evidência exatos. A classificação OBSERVATION deve carregar o cenário discriminante; HYPOTHESIS e UNKNOWN nunca emitem token.

**Não adicionar registros de produção nesta etapa.** G1 ainda não selecionou e validou o perfil/workload operacional. Além disso, o owner de máquina e o contexto ativo ainda não existem. Os nomes SMS1/315-5124 e SN76489 não identificam, por si só, uma revisão de silício/placa nem um perfil regional completo.

## 7. Testes de aceitação para a futura composição

### Contexto e identidade
- ausência de contexto ativo bloqueia;
- perfil diferente, revisão/contract version diferente ou geração obsoleta bloqueiam;
- modelo de software diferente bloqueia;
- revisão física UNKNOWN não é convertida em revisão exata;
- token de outro owner/Z80 bloqueia;
- token de outro device ou operação bloqueia.

### Decode e autorização
- direção read/write é verificada separadamente;
- port/mask deve corresponder exatamente ao selector do token;
- decoder sem regra suportada retorna `BlockUnresolved`;
- selector válido sem registro de produção retorna `Blocked`;
- HYPOTHESIS, UNKNOWN, revisão Pending/Rejected e OBSERVATION sem cenário não emitem token;
- nenhuma falha acima avança MachineTime, CPU, adapter ou dispositivo.

### Retry e snapshot
- descritor com token divergente não é igual ao original;
- retry idêntico não reaplica efeito;
- token é preservado em terminal snapshot/restore;
- restore em contexto/generation diferente falha sem mutação;
- nenhuma operação UNKNOWN é promovida por snapshot ou retry.

### Propriedades
- determinismo e ausência de dependência de host time;
- nenhuma regra de decode inventa drive mask ou valor de barramento;
- nenhum teste sintético habilita registro de produção;
- `test-fixtures` permanece não-default e restrita a grafos de desenvolvimento/teste.

## 8. Ordem de implementação

1. **Regra G1 — não é pré-condição para iniciar G3:** G1 de ROM/gameplay permanece DEFERRED até existir runtime SMS funcional e executável. Não executar ROMs, gameplay, capturas externas ou campanhas de compatibilidade antes desse marco. Essa restrição não bloqueia a implementação da composição SMS em G3; durante a construção, usar testes unitários, integração de subsistemas e fixtures sintéticas. Nenhuma ROM/BIOS precisa ser versionada.
2. Criar a composição `sun-sms-machine` como owner de contexto/generation e integração serial dos componentes existentes; não iniciar SG-1000.
3. Introduzir tipos de identidade de modelo de software e alvo físico sem colapsar as duas dimensões.
4. Integrar o decoder como módulo da composição, ativando apenas regras classificadas e aceitas para o perfil selecionado. Regras OBSERVATION continuam explicitamente marcadas; UNKNOWN retorna bloqueio.
5. Adicionar o caminho de seleção/validação do token entre contexto, decoder e bridge, sem alterar o papel de A(E) no CHRONOS.
6. Testar primeiro ausência/mismatch/fail-closed e ausência de avanço; somente depois considerar um registro de produção para uma operação N02 exata, mediante revisão explícita do perfil/evidência. Nenhum registro ou write de produção é habilitado por G3 ou por esta proposta.
7. Compor snapshot da máquina em gate próprio; esta proposta não fecha BUS-A06/G5.

## 9. Não objetivos e gates preservados

- Não conectar ainda VDP/PSG writes de produção.
- Não afirmar compatibilidade de jogo, runtime executável ou 60 FPS.
- Não escolher clocks, razões, fases, epochs, edges físicas ou microtiming.
- Não implementar YM2413, controllers, FM overlap, open bus ou drive masks sem evidência.
- Não adicionar ROM/BIOS ao Git.
- Não alterar A08-5/A08-6: continuam separados e necessários apenas para operações que efetivamente dependam de publicação de W.
- G2 permanece PARTIAL/OPEN; G3 permanece sem máquina SMS composta; G1 continua DEFERRED até runtime SMS executável.

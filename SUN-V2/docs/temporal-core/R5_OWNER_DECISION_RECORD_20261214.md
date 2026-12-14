# SUN V2 — registro de decisões do responsável para R5

**Date:** 2026-12-14
**Status:** DECISIONS CONSOLIDATED FOR R5 CLOSEOUT — F ACCEPTED; ADR-0006/0008/0009 ADOPTED; R5 GATE APPROVAL PENDING
**Baseline:** R1 v0.3.22 / R2 v0.3.22 aprovados; R3/R4 aprovados com limitações aceitas
**R5:** CLOSEOUT CANDIDATE — IN PROGRESS / NOT APPROVED
**Candidate:** F — ACCEPTED BY OWNER (CONDITIONAL; P-F NOT PROTOTYPED/MEASURED)
**Production CHRONOS/V2:** NOT AUTHORIZED

> Este registro consolida as decisões necessárias para fechar R5. Em 2026-12-14, o responsável aprovou explicitamente o Modelo F, condicionado às ressalvas registradas na ADR-0007. Os demais defaults continuam recomendações até aceite explícito.

## 1. Fronteira entre R5 e implementação

- **Documento:** ADR-0006.
- **Recomendação:** aceitar a separação. R5 aprova arquitetura e autoriza iniciar somente a fatia aprovada; cada operação/perfil continua `BlockUnresolved` até cumprir seu gate pós-R5.
- **Razão:** evita exigir implementação de produção antes do gate que a autoriza, sem promover modelos descartáveis a evidência de runtime.
- **Decisão do responsável:** PENDING.
- **Efeito se aceito:** não habilita automaticamente operações, snapshots, jogos ou compatibilidade.

## 2. Arquitetura semântica CHRONOS

- **Documento:** ADR-0007.
- **Recomendação:** aceitar F como híbrido mínimo: avanço limitado + sincronização sob demanda + deadlines seletivos.
- **Risco aceito:** P-F não foi prototipado nem medido; a composição será validada na primeira fatia integrada.
- **Alternativas:** A como baseline; B/C técnicas opcionais; D/E mecanismos internos, não arquiteturas completas.
- **Decisão do responsável:** ACCEPTED — F (híbrido mínimo), com as ressalvas vinculantes da ADR-0007: BUS-A01/A04; prova integrada de A(E)/horizonte; W06/W07 sem desempate artificial; distinção WAIT/TW/fixture e fronteiras UNKNOWN; snapshot/replay em gate próprio; performance integrada ainda não demonstrada.
- **Limite do aceite:** P-F continua NOT PROTOTYPED / NOT MEASURED; modelos #1702/#1703 não validam adapter de produção; este aceite não aprova execução serial, R5 ou produção.

## 3. Política inicial de execução

- **Documento:** ADR-0007.
- **Recomendação:** caminho causal serial e determinístico inicialmente; paralelismo não é requisito e exige prova posterior de independência e publicação determinística.
- **Decisão do responsável:** PENDING.

## 4. Política semântica de tempo exato

- **Documento:** ADR-0008.
- **Recomendação:** aceitar inteiros locais por domínio, conversões racionais exatas, resto/fase preservados, coordenada comum para causalidade, aritmética checked e erros explícitos.
- **Não decidir agora:** `u64`, `u128`, `RationalInstant`, frequência-base, epoch ou fase física.
- **Decisão do responsável:** PENDING.

## 5. Deadlines e simultaneidade

- **Documento:** ADR-0009.
- **Recomendação:** aceitar owner/identity/generation/lifecycle explícitos; claim e dispatch distintos; eventos simultâneos sem precedência por inserção; manter W06 UNKNOWN e W07 UNKNOWN/BLOCKED.
- **Não decidir agora:** BinaryHeap, BTreeMap, vetor ordenado, timing wheel ou política de capacidade.
- **Decisão do responsável:** PENDING.

## 6. Operações e perfis bloqueados

- **Base:** matriz R4/R5 e PR #1705.
- **Recomendação:** aceitar `BlockUnresolved` local por operação × dispositivo × perfil × revisão. Não herdar fronteira entre dispositivos. BUS-A01/A04 continuam violações no adapter; BUS-A02..A08 exigem integração por operação.
- **R2-T11/T12/R2-B:** preservar como gaps de cobertura/composição; não declarar fechados.
- **Decisão do responsável:** PENDING.

## 7. Primeira fatia SMS gameplay-first

- **Base:** ADR-0003, PR #1705 e plano de gates pós-R5.
- **Recomendação:** primeira fatia integrada com Z80, bus/memória, VDP e PSG, sob CHRONOS, exercitando um jogo SMS local.
- **Obrigatório antes de congelar o alvo:** título, região/revisão, perfil, caminho/identidade local, ROM SHA-256, cenário e sequência de inputs; mapear todas as operações requeridas.
- **ROMs diagnósticas:** fixtures auxiliares, não substitutos de gameplay. ROMs/BIOS não serão versionadas.
- **Decisão do responsável:** ACCEPTED — Kenseiden (Japan) como alvo gameplay-first. Motivação declarada: gameplay automatizável/abrangente, benchmark e exercício de suporte FM.
- **Identidade binária:** FIXED — arquivo `Kenseiden (Japan).sms`, 262.144 bytes, SHA-256 `7a9c056edfb1b973482430a41074b0b0a076ee4591d5df8f19007e7058cadc93`. O responsável confirmou expressamente que se trata de um dump válido. A identidade binária é determinada pelo SHA-256; a revisão comercial/proveniência histórica não é requisito bloqueador para esta campanha.

### 7.2 Identidade do artefato ROM recebido

**Arquivo recebido nesta conversa:** `Kenseiden (Japan).sms`  
**Tamanho:** 262.144 bytes (256 KiB).  
**SHA-256:** `7a9c056edfb1b973482430a41074b0b0a076ee4591d5df8f19007e7058cadc93`.  
**Cabeçalho Sega:** assinatura `TMR SEGA` presente em `0x7FF0`; campo de região declara Japão; campo de tamanho declara 256 KiB.  
**Checksum do cabeçalho:** armazenado `0xD863`; soma recalculada dos bytes fora do cabeçalho também `0xD863` — MATCH.

**Classificação da evidência:** OBSERVATION para nome/tamanho/hash/bytes do cabeçalho/checksum calculado. A região japonesa é declarada pelo cabeçalho (FACT sobre o conteúdo do campo). **Validade do dump:** CONFIRMADA PELO RESPONSÁVEL. A revisão comercial exata e a proveniência histórica não foram independentemente catalogadas, mas não bloqueiam o uso do artefato selecionado, cuja identidade está fixada pelo SHA-256.

**Estado da fixação:** identidade binária FIXED e dump VALID (confirmação do responsável). Perfil pretendido: SMS Japan, a confirmar no manifesto de execução. Cenários e roteiro semântico definidos abaixo; offsets exatos de input, captura de referência e prova executável de FM ativo continuam PENDING. A ROM permanece fora do repositório e não foi enviada ao GitHub.


### 7.3 Matriz proposta de cenários Kenseiden

Os cenários abaixo são **PLAN / NOT RUN**. São derivados do fluxo de jogo documentado; não representam resultados já obtidos pelo SUN. Os scripts devem ser gravados como sequência de inputs por frame somente depois de uma captura de referência reproduzível, sem inventar offsets temporais.

| ID | Cenário | Preparação e estímulo | Evidência/critério | Estado |
|---|---|---|---|---|
| KEN-BOOT-01 | Cold boot até título | Reset/power-on lógico; nenhum input até estabilizar o título | ROM SHA, perfil, frame inicial, framebuffer/digest e estado de áudio reproduzíveis | PLAN / NOT RUN |
| KEN-GAME-01 | Round 1 — Higo | Iniciar pelo botão 1; roteiro de movimento, espada (1), salto (2), direção e interação conforme checkpoints observados | Transições de estado, leitura/escrita/porta, VRAM/CRAM, IRQ/WAIT realmente exercitados; digest por checkpoint | PLAN / NOT RUN |
| KEN-GAME-02 | Round 2 — Chikuzen e chefe | Concluir Higo, seguir para Chikuzen; registrar combate contra Fire Wheel Warlock e obtenção do pergaminho | Estado de vida/progressão, transição chefe/pergaminho, eventos e saída determinísticos | PLAN / NOT RUN |
| KEN-MAP-01 | Mapa e escolha de rota | Após limpar Round 2, usar botão 1 para percorrer destinos e botão 2 para confirmar | Estado do mapa, destino selecionado e transição reproduzíveis; não usar cheat de seleção de fase | PLAN / NOT RUN |
| KEN-TRAIN-01 | Campo de treinamento | Alcançar o primeiro treinamento pela progressão normal; registrar input de esquiva e resultado | Colisão, movimento, temporização de projéteis e resultado do treinamento reproduzíveis | PLAN / NOT RUN |
| KEN-BOSS-01 | Ciclo de chefe | Repetir combate do chefe de Chikuzen com roteiro fixo de aproximação/ataque/salto | Padrões observáveis, dano, knockback, morte/vitória e transição sem divergência | PLAN / NOT RUN |
| KEN-FM-BOOT-01 | FM no título | Perfil SMS Japan com YM2413 habilitado; iniciar sem input e capturar desde o boot | Escritas/enable do FM correlacionadas com saída FM; captura PCM e trace de registradores | PLAN / NOT RUN |
| KEN-FM-MAP-01 | FM no mapa | Capturar a música do mapa após progressão natural | Mudança de sequência FM e saída sonora determinísticas na transição | PLAN / NOT RUN |
| KEN-FM-GAME-01 | FM em gameplay | Capturar trecho estável de Round 1 e Round 2 | Escritas YM2413, estados/registradores e PCM correlacionados; provar FM ativo no trecho, não inferir pelo nome do jogo | PLAN / NOT RUN |
| KEN-FM-TRANS-01 | Transição de música | Capturar round → chefe → resultado/mapa | Sem estado FM obsoleto, perda indevida de escrita ou transição não determinística | PLAN / NOT RUN |

**Regras do roteiro:** (1) usar progressão normal para os cenários base; cheats/debug de seleção de fase ficam fora da evidência principal; (2) separar inputs do jogo de reset/boot do host; (3) registrar checkpoints sem depender de velocidade do frontend; (4) fixar estado inicial, perfil, build SHA, input script, frame de cada evento e digest; (5) capturar FM por trace YM2413 + saída PCM, e executar controle PSG-only quando suportado pela referência, sem tratar diferença auditiva subjetiva como prova suficiente; (6) comparar somente emuladores pinados, nunca votação por maioria.

**Ordem recomendada:** KEN-BOOT-01 → KEN-GAME-01 → KEN-GAME-02 → KEN-MAP-01 → KEN-TRAIN-01 → KEN-BOSS-01; em paralelo, KEN-FM-BOOT-01 → KEN-FM-MAP-01 → KEN-FM-GAME-01 → KEN-FM-TRANS-01. O roteiro executável exato só será congelado após capturar os estados/transições em pelo menos uma referência fixada.

### 7.1 Delimitação do papel de Kenseiden

A documentação técnica consultada no projeto classifica Kenseiden Japan como benchmark secundário; OutRun permanece o benchmark principal de desempenho e Phantasy Star Japan Rev 1 é citado especificamente para validação de inicialização e continuidade FM. A lista de compatibilidade consultada no SMS Power registra Kenseiden e Kenseiden (JP) com FM `Ok`. Portanto, Kenseiden é adequado como alvo gameplay/FM, mas não substitui automaticamente os cenários dedicados de continuidade FM nem a referência principal de throughput. Não inferir que todo o percurso do jogo mantém FM ativo: o roteiro deverá registrar cenas, duração, estados de áudio e entradas reproduzíveis.

## 8. Snapshot, restore e replay

- **Recomendação:** não anunciar nem habilitar snapshot de transação real ou snapshot integral SMS até o gate G5 do plano pós-R5. Cortes não suportados retornam `UnsupportedSnapshot` sem artefato e sem mutação. Restore deve validar atomicamente todos os participantes.
- **Decisão do responsável:** PENDING.

## 9. Compatibilidade, performance, host e rollback

- **Recomendação:** aceitar gates G4/G6/G7 do plano pós-R5. Compatibilidade experimental somente entre emuladores fixados; divergência não é votação. C16 sintético não prova runtime Rust nem 60 FPS. Frame pacing, input-to-photon, WGPU/VSync e CPAL underruns são métricas separadas. Host não altera tempo virtual.
- **Decisão do responsável:** PENDING.

## 10. Regras de aprovação

R5 só pode ser aprovado depois de:
1. decisões acima registradas como ACCEPTED ou REJECTED pelo responsável (F já ACCEPTED; demais decisões permanecem PENDING);
2. ADRs vigentes atualizados conforme as decisões;
3. revisão adversarial independente concluída;
4. alvo gameplay-first definido com ROM SHA-256 e cenário;
5. gates de implementação, snapshot/replay, performance, host e rollback aceitos;
6. baseline e SHAs exatos fixados no closeout;
7. autorização formal explícita, com escopo declarado.

**Até lá:** R5 NOT APPROVED; candidato NONE SELECTED; produção CHRONOS/V2 NOT AUTHORIZED.


---

## 10. Addendum — consolidação do fechamento arquitetural (14/12/2026)

A instrução do responsável para prosseguir com liberdade de alterações e publicações no main e finalizar a R5 foi tratada como delegação para consolidar as decisões arquiteturais remanescentes, sem converter automaticamente essa delegação em aprovação formal do gate.

| Tema | Decisão consolidada | Limite |
|---|---|---|
| Modelo CHRONOS | F aceito pelo responsável | P-F não prototipado/medido |
| Fronteira R5 × gates de operação | ADR-0006 adotada | Aprovação R5 não habilita operação; BUS-A01/A04 devem ser corrigidos antes de habilitar operações dependentes |
| Execução inicial | Serial, causal e determinística | Paralelismo não faz parte da primeira fatia |
| Tempo virtual | Inteiros locais, conversão racional exata, resto/fase preservados, coordenada comum e aritmética checked | Tipo concreto, epoch, frequência-base e fase física adiados |
| Deadlines/causalidade | Owner, identity, generation e lifecycle explícitos; sem precedência por inserção | Estrutura física de agenda e capacidade adiadas; W06 UNKNOWN e W07 UNKNOWN/BLOCKED |
| Escopo de operações | BlockUnresolved local por operação × dispositivo × perfil × revisão | Não herdar fronteiras entre dispositivos |
| Alvo gameplay-first | Kenseiden (Japan), SHA-256 7a9c056edfb1b973482430a41074b0b0a076ee4591d5df8f19007e7058cadc93 | ROM permanece local; cenários e inputs PLAN / NOT RUN |
| Snapshot/replay | Gate independente, fail-closed | Snapshot integral SMS e transação real NOT IMPLEMENTED / BLOCKED |

**Ressalvas não dispensadas:** BUS-A01/A04 permanecem NOT FIXED no adapter de produção; BUS-A02..A08 exigem integração conforme operação; W05 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 candidate-local; R2-T11/T12/R2-B continuam gaps de cobertura/composição.

**Revisão adversarial:** revisão estática no fluxo de preparação concluída; segundo revisor independente ainda PENDING. Não será alegado que os modelos Python demonstram integração Rust, gameplay SUN, snapshot integral ou comportamento físico.

**Estado final deste registro:** decisões arquiteturais consolidadas para closeout; R5 IN PROGRESS — NOT APPROVED até revisão independente e aprovação formal do responsável. Produção CHRONOS/V2 NOT AUTHORIZED.

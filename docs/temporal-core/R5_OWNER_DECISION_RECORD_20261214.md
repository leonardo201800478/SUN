# SUN V2 — registro de decisões do responsável para R5

**Date:** 2026-12-14
**Status:** OWNER APPROVAL RECORDED — F AND SERIAL FIRST-SLICE POLICY ACCEPTED; VALIDATION TRACKED ON CURRENT PR HEAD
**Baseline:** R1 v0.3.22 / R2 v0.3.22 aprovados; R3/R4 aprovados com limitações aceitas
**R5:** ARQUITETURA ACEITA PELO RESPONSÁVEL; INÍCIO DE PRODUÇÃO DEPENDE DE REVISÃO FINAL E CHECKS NO HEAD ATUAL DA PR #1711
**Candidate:** F — ACCEPTED BY OWNER (CONDITIONAL; P-F NOT PROTOTYPED/MEASURED)
**Production CHRONOS/V2:** NOT AUTHORIZED UNTIL DECISION/ADRs ARE PUBLISHED, FINAL REVIEW IS COMPLETE, AND APPLICABLE CHECKS PASS ON THE CURRENT PR HEAD

> Em 14/12/2026, o responsável aprovou F nos termos propostos, incluindo o escopo `BlockUnresolved` e as limitações remanescentes. Em seguida, aprovou execução serial na primeira fatia, com paralelismo fora do escopo até ADR e validação futuras. A decisão não habilita operações bloqueadas nem inicia produção antes da publicação dos documentos revisados, da revisão final e do PASS dos checks aplicáveis no HEAD atual da PR #1711. Um novo commit exige repetir essas verificações.

## 1. Fronteira entre R5 e implementação

- **Documento:** ADR-0006.
- **Recomendação:** aceitar a separação. R5 aprova arquitetura e autoriza iniciar somente a fatia aprovada; cada operação/perfil continua `BlockUnresolved` até cumprir seu gate pós-R5.
- **Razão:** evita exigir implementação de produção antes do gate que a autoriza, sem promover modelos descartáveis a evidência de runtime.
- **Decisão do responsável:** ACCEPTED nos termos explicitamente aprovados: iniciar a primeira fatia somente após publicação da decisão/ADRs, revisão final e PASS dos checks aplicáveis no HEAD atual da PR; operações/perfis continuam `BlockUnresolved` até os gates pós-R5.
- **Efeito se aceito:** não habilita automaticamente operações, snapshots, jogos ou compatibilidade.

## 2. Arquitetura semântica CHRONOS

- **Documento:** ADR-0007.
- **Recomendação:** aceitar F como híbrido mínimo: avanço limitado + sincronização sob demanda + deadlines seletivos.
- **Risco aceito:** P-F não foi prototipado nem medido; a composição será validada na primeira fatia integrada.
- **Alternativas:** A como baseline; B/C técnicas opcionais; D/E mecanismos internos, não arquiteturas completas.
- **Decisão do responsável:** ACCEPTED — F (híbrido mínimo), com as ressalvas vinculantes da ADR-0007: BUS-A01/A04; prova integrada de A(E)/horizonte; W06/W07 sem desempate artificial; distinção WAIT/TW/fixture e fronteiras UNKNOWN; snapshot/replay em gate próprio; performance integrada ainda não demonstrada.
- **Limite do aceite:** P-F continua NOT PROTOTYPED / NOT MEASURED; modelos #1702/#1703 não validam adapter de produção. Produção segue condicionada à publicação do pacote, revisão final e checks aplicáveis PASS no HEAD atual da PR.

## 3. Política inicial de execução

- **Documento:** ADR-0007.
- **Recomendação:** caminho causal serial e determinístico inicialmente; paralelismo não é requisito e exige prova posterior de independência e publicação determinística.
- **Decisão do responsável:** ACCEPTED em 14/12/2026 — caminho causal serial e determinístico para a primeira fatia; paralelismo fora do escopo até ADR própria, prova de independência causal e validação da publicação determinística.

## 4. Política semântica de tempo exato

- **Documento:** ADR-0008.
- **Recomendação:** aceitar inteiros locais por domínio, conversões racionais exatas, resto/fase preservados, coordenada comum para causalidade, aritmética checked e erros explícitos.
- **Não decidir agora:** `u64`, `u128`, `RationalInstant`, frequência-base, epoch ou fase física.
- **Decisão:** requisito normativo de conformidade com R1 v0.3.22, não escolha de representação. Inteiros locais, conversões exatas, resto/fase preservados e erros explícitos; tipo concreto permanece adiado.

## 5. Deadlines e simultaneidade

- **Documento:** ADR-0009.
- **Recomendação:** aceitar owner/identity/generation/lifecycle explícitos; claim e dispatch distintos; eventos simultâneos sem precedência por inserção; manter W06 UNKNOWN e W07 UNKNOWN/BLOCKED.
- **Não decidir agora:** BinaryHeap, BTreeMap, vetor ordenado, timing wheel ou política de capacidade.
- **Decisão:** semântica alinhada ao contrato R1 v0.3.22 e ao modelo F. Owner/identity/generation/lifecycle explícitos; simultaneidade sem precedência por inserção. Estrutura e capacidade da agenda adiadas.

## 6. Operações e perfis bloqueados

- **Base:** matriz R4/R5 e PR #1705.
- **Recomendação:** aceitar `BlockUnresolved` local por operação × dispositivo × perfil × revisão. Não herdar fronteira entre dispositivos. BUS-A01/A04 continuam violações no adapter; BUS-A02..A08 exigem integração por operação.
- **R2-T11/T12/R2-B:** preservar como gaps de cobertura/composição; não declarar fechados.
- **Decisão do responsável:** ACCEPTED nos termos aprovados para F — UNKNOWNs e operações dependentes de BUS-A01/A04 e demais gaps ficam `BlockUnresolved` até validação pós-R5. O bloqueio é local por operação/dispositivo/perfil/revisão.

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

**Ordem recomendada:** KEN-BOOT-01 → KEN-GAME-01 → KEN-GAME-02 → KEN-MAP-01 → KEN-TRAIN-01 → KEN-BOSS-01; a trilha de cenários FM fica organizada como sequência independente: KEN-FM-BOOT-01 → KEN-FM-MAP-01 → KEN-FM-GAME-01 → KEN-FM-TRANS-01. “Independente” descreve a organização do roteiro, não execução paralela do runtime; a primeira fatia permanece serial e determinística. O roteiro executável exato só será congelado após capturar os estados/transições em pelo menos uma referência fixada.

### 7.1 Delimitação do papel de Kenseiden

A documentação técnica consultada no projeto classifica Kenseiden Japan como benchmark secundário; OutRun permanece o benchmark principal de desempenho e Phantasy Star Japan Rev 1 é citado especificamente para validação de inicialização e continuidade FM. A lista de compatibilidade consultada no SMS Power registra Kenseiden e Kenseiden (JP) com FM `Ok`. Portanto, Kenseiden é adequado como alvo gameplay/FM, mas não substitui automaticamente os cenários dedicados de continuidade FM nem a referência principal de throughput. Não inferir que todo o percurso do jogo mantém FM ativo: o roteiro deverá registrar cenas, duração, estados de áudio e entradas reproduzíveis.

## 8. Snapshot, restore e replay

- **Recomendação:** não anunciar nem habilitar snapshot de transação real ou snapshot integral SMS até o gate G5 do plano pós-R5. Cortes não suportados retornam `UnsupportedSnapshot` sem artefato e sem mutação. Restore deve validar atomicamente todos os participantes.
- **Decisão do responsável:** ACEITO COMO LIMITAÇÃO E GATE PÓS-R5, dentro da aceitação das limitações remanescentes da matriz. Snapshot de transação real e integral SMS permanecem NOT IMPLEMENTED / BLOCKED até G5.

## 9. Compatibilidade, performance, host e rollback

- **Recomendação:** aceitar gates G4/G6/G7 do plano pós-R5. Compatibilidade experimental somente entre emuladores fixados; divergência não é votação. C16 sintético não prova runtime Rust nem 60 FPS. Frame pacing, input-to-photon, WGPU/VSync e CPAL underruns são métricas separadas. Host não altera tempo virtual.
- **Decisão do responsável:** ACEITO COMO LIMITAÇÕES E GATES PÓS-R5, dentro da autorização condicionada à publicação dos documentos e PASS dos checks aplicáveis.

## 10. Regras de aprovação

R5 só pode ser aprovado depois de:
1. decisões arquiteturais e escopo aprovados pelo responsável ou vinculados como requisitos normativos R1;
2. ADRs vigentes atualizados conforme as decisões;
3. revisão adversarial independente concluída;
4. alvo gameplay-first definido com ROM SHA-256 e cenário;
5. gates de implementação, snapshot/replay, performance, host e rollback aceitos;
6. baseline e SHAs exatos fixados no closeout;
7. autorização formal explícita, com escopo declarado.

**Estado após aprovação do responsável:** candidato F selecionado; decisões necessárias e limites registrados. A formalização pública do pacote e os checks aplicáveis ainda são condições pendentes para iniciar produção CHRONOS/V2.


---

## 10. Addendum — consolidação do fechamento arquitetural (14/12/2026)

O responsável aprovou “F nesses termos” em 14/12/2026. A aprovação abrange o escopo com `BlockUnresolved`, a aceitação das limitações remanescentes e o início da primeira fatia somente após publicação da decisão/ADRs revisados e confirmação dos checks aplicáveis. Em seguida, o responsável aprovou a execução serial da primeira fatia, com paralelismo fora do escopo até ADR e validação futuras. Nenhuma autorização para publicar diretamente na `main` foi concedida nesta decisão.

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

**Revisão independente:** três revisões independentes foram registradas em [R5_INDEPENDENT_REVIEW_20261214.md](R5_INDEPENDENT_REVIEW_20261214.md). A revisão semântica não encontrou bloqueador; a revisão dos gates pós-R5 não encontrou bloqueador operacional; a revisão de governança encontrou quatro inconsistências documentais agora endereçadas. A verificação final deve ser vinculada ao SHA da PR após as correções.

**Estado deste registro:** o responsável aprovou as decisões arquiteturais e restrições registradas. O closeout permanece sujeito à publicação em PR e aos checks aplicáveis PASS; produção segue bloqueada até esse ponto. Não declarar BUS-A01/A04 ou qualquer gap resolvido por esta aprovação.

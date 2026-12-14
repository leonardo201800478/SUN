# SUN V2 — registro de decisões do responsável para R5

**Date:** 2026-12-14
**Status:** PARTIALLY DECIDED — F ACCEPTED; OTHER OWNER DECISIONS PENDING
**Baseline:** R1 v0.3.22 / R2 v0.3.22 aprovados; R3/R4 aprovados com limitações aceitas
**R5:** IN PROGRESS — NOT APPROVED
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
- **Identidade binária:** PENDING — ainda é necessário identificar o arquivo ROM local exato, região/revisão do dump e SHA-256. A seleção do título não equivale à fixação do artefato.

### 7.2 Identidade do artefato ROM recebido

**Arquivo recebido nesta conversa:** `Kenseiden (Japan).sms`  
**Tamanho:** 262.144 bytes (256 KiB).  
**SHA-256:** `7a9c056edfb1b973482430a41074b0b0a076ee4591d5df8f19007e7058cadc93`.  
**Cabeçalho Sega:** assinatura `TMR SEGA` presente em `0x7FF0`; campo de região declara Japão; campo de tamanho declara 256 KiB.  
**Checksum do cabeçalho:** armazenado `0xD863`; soma recalculada dos bytes fora do cabeçalho também `0xD863` — MATCH.

**Classificação da evidência:** OBSERVATION para nome/tamanho/hash/bytes do cabeçalho/checksum calculado. A região japonesa é declarada pelo cabeçalho (FACT sobre o conteúdo do campo, não sobre procedência). A revisão comercial exata, origem/proveniência do dump e correspondência com uma revisão catalogada permanecem UNKNOWN; a busca pública pelo SHA-256 não retornou correspondência verificável.

**Estado da fixação:** identidade binária local agora FIXED pelo SHA-256 acima. O perfil pretendido é SMS Japan, sujeito à confirmação no manifesto de execução. Cenários automatizados, sequência de inputs e prova de FM ativo continuam PENDING. A ROM permanece fora do repositório e não foi enviada ao GitHub.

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

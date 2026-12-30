> **Atualização de estado — 30/12/2026:** os estados G1/G3 que estavam condicionados à ausência de runtime SMS são históricos. O runtime executável foi integrado desde então, mas isso não fecha automaticamente os gates de snapshot global, integração temporal completa, I/O físico ou gameplay. Reavaliar cada gate com evidência atual e manter UNKNOWN/NOT RUN onde ainda não há teste. A decisão R5 Modelo F permanece vigente.

---

# SUN V2 — gates de implementação e habilitação pós-R5

**Date:** 2026-12-14
**Status:** ADOPTED IMPLEMENTATION PLAN — G0 PASS at `86ccc3ecd1964594084d10f91b20df9042517a2d`; G1 DEFERRED; G2 PARTIAL/OPEN
**Normative baseline:** R1 v0.3.22 / R2 v0.3.22
**Related ADR:** ADR-0006 — ACCEPTED BY OWNER; PRODUCTION AUTHORIZATION CONDITIONAL

> R5 / Modelo F foi aprovado e publicado pela PR #1711 (merge SHA `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`). A preparação G0/G1 está autorizada pela instrução do responsável. Este plano não exige review de terceiro: o projeto é solo. Cada PR de produção deve receber revisão técnica documentada pelo responsável/assistente e checks aplicáveis PASS no SHA exato. O plano não altera a matriz normativa nem declara operações suportadas.

## 1. Princípios de execução

1. R5 aprova arquitetura e autoriza iniciar somente a fatia aprovada; não habilita operações por si só.
2. Cada operação × dispositivo × perfil × revisão possui gate independente. UNKNOWN permanece `BlockUnresolved`.
3. A primeira fatia é gameplay-first: jogo SMS local identificado por título, região/revisão, perfil, SHA-256, cenário e sequência de inputs. ROMs diagnósticas são fixtures auxiliares e ROMs/BIOS não serão versionadas.
4. Comparação experimental exclusivamente entre emuladores fixados por nome, versão/commit, executável SHA-256, ROM/fixture SHA-256, perfil, estado inicial, inputs, configuração e cenário.
5. Nenhum resultado de modelo descartável, teste unitário isolado, job SKIPPED ou benchmark sintético pode ser promovido a evidência de integração/gameplay.
6. Todo gate registra PASS, FAIL, BLOCKED, NOT RUN ou SKIPPED no SHA exato. SKIPPED nunca equivale a PASS.
7. Não reescrever subsistemas validados sem evidência de defeito/regressão; manter V2 isolado em ``, sem dependência/cópia automática de V1.

## 2. Sequência de gates

| Gate | Escopo | Critério mínimo de saída | Se não passar |
|---|---|---|---|
| G0 — autorização e baseline | R5 aprovado, ADRs aceitos, branch/SHA de base, plano e rollback | Registro explícito do responsável; baseline e artefatos imutáveis; branch dedicada, toolchain e rollback/disable path reproduzíveis | PASS — evidência local e rollback/disable path registrados em `G0_CLOSEOUT_20261215.md`; baseline histórica `86ccc3ecd1964594084d10f91b20df9042517a2d` |
| G1 — alvo de gameplay | Kenseiden (Japan), dump local e perfil | Título selecionado; ainda exige arquivo/revisão exatos, SHA-256, perfil, cenários automatizados, inputs, legitimidade de uso e operações mapeadas; ROM permanece local | BLOCKED para alegação de gameplay/compatibilidade até fixar o artefato |
| G2 — bus/adapter | BUS-A01/A04 e BUS-A02..A08 aplicáveis | Prefixo SAMPLE/COMMIT, retry idempotente, atomicidade ou ledger parcial, irreversibilidade por efeito, fail/recover explícito, A(E) global antes da mutação, provenance tipada e testes adversariais | Operações dependentes ficam BlockUnresolved |
| G3 — fatia vertical integrada | Z80, bus/memória, VDP 315-5124, PSG SN76489 e coordenação CHRONOS | Jogo-alvo executa cenário fixado; traces causais reproduzíveis; IRQ/WAIT e fronteiras necessárias mapeadas; estado/saídas determinísticos; nenhum suporte extrapolado | Bloquear apenas operações/perfil não demonstrados; corrigir antes de habilitar |
| G4 — compatibilidade diferencial | Operações exercitadas pelo jogo e fixtures auxiliares | Comparação com pelo menos duas referências independentes quando viável; versões/commits e binários pinados; divergências analisadas, não votadas; cada claim limitado ao corpus | OBSERVATION/UNKNOWN; manter BlockUnresolved |
| G5 — snapshot/replay | Corte composto real | CPU, bus, memória, VDP, PSG, WAIT/TW, IRQ/NMI, deadlines, transações/efeitos e replay identity/log/digest/cursor no mesmo corte; restore atômico; continuous-vs-restored equivalente | Snapshot/replay desabilitado; UnsupportedSnapshot sem artefato/mutação |
| G6 — performance | Runtime Rust integrado | A/B no mesmo build/workload/ambiente; p50/p95/p99, alocações, memória, throughput; headless separado de frame pacing, input-to-photon, WGPU/VSync e CPAL underruns | Não declarar 60 FPS ou benefício; pausar feature e otimizar |
| G7 — host e release | Slint, WGPU, CPAL, input/SDL3, lifecycle e rollback | API coarse-grained; host não altera tempo virtual; start/pause/stop/reset/load_rom/step_frame; CI/testes e rollback reproduzíveis | Não publicar release nem habilitar feature |

### 2.1 Alvo escolhido e função na validação

**Kenseiden (Japan) foi selecionado pelo responsável** como alvo gameplay-first, pela extensão/automatização do gameplay, valor de benchmark e suporte FM. A lista de compatibilidade consultada no SMS Power marca `Kenseiden` e `Kenseiden (JP)` como FM `Ok`. A documentação de planejamento já existente no projeto, porém, posiciona Kenseiden Japan como benchmark secundário, OutRun como benchmark principal de desempenho e Phantasy Star Japan Rev 1 como teste específico de inicialização/continuidade FM. Preservar esses papéis: Kenseiden amplia o cenário gameplay/FM, mas não substitui os outros dois casos.

A campanha deve comprovar FM efetivamente ativo no trecho escolhido, registrando cena, duração, inputs, escritas YM2413 e saída PCM. Não presumir que FM permaneça ativo durante todo o jogo.

**Artefato local recebido:** `Kenseiden (Japan).sms`, 262.144 bytes (256 KiB), SHA-256 `7a9c056edfb1b973482430a41074b0b0a076ee4591d5df8f19007e7058cadc93`. O cabeçalho Sega contém `TMR SEGA` em `0x7FF0`, declara região Japão e tamanho 256 KiB. Checksum armazenado `0xD863` confere com a soma recalculada dos bytes fora do cabeçalho.

**Validade:** dump confirmado como válido pelo responsável. **Evidência/limites:** tamanho, hash, assinatura, campos do cabeçalho e igualdade do checksum são OBSERVATION; o campo de região declara Japão. A revisão comercial exata/proveniência histórica não foram catalogadas independentemente, mas não bloqueiam o uso deste binário, cuja identidade é fixa pelo SHA-256. Perfil pretendido SMS Japan, a confirmar no manifesto. Cenários planejados na seção 2.2; execução, offsets de input e prova de FM ativo continuam pendentes. ROM local, não versionada.


### 2.2 Matriz de cenários Kenseiden — planejamento, não execução

Todos os itens desta matriz estão **PLAN / NOT RUN**. O objetivo é transformar gameplay real em workload reproduzível para G1/G3 e em evidência de comportamento FM. A sequência de inputs por frame e os checkpoints exatos devem ser gravados após uma captura de referência fixada; não estimar nem inventar offsets.

| ID | Cenário | Estímulo reproduzível | Evidência mínima | Estado |
|---|---|---|---|---|
| KEN-BOOT-01 | Cold boot → título | Reset lógico; nenhum input até título estável | Framebuffer/digest, estado de áudio, perfil e ROM SHA | PLAN / NOT RUN |
| KEN-GAME-01 | Round 1 — Higo | Iniciar com botão 1; movimentação, espada (1), salto (2), direção/interação conforme checkpoints | Bus/VDP/CPU/IRQ/WAIT realmente exercitados; digest por checkpoint | PLAN / NOT RUN |
| KEN-GAME-02 | Round 2 — Chikuzen/chefe | Progressão normal até Fire Wheel Warlock; combate e pergaminho | Vida/progressão, chefe, scroll e transição determinísticos | PLAN / NOT RUN |
| KEN-MAP-01 | Mapa/rota | Após limpar Round 2, botão 1 percorre destinos; botão 2 confirma | Destino selecionado e transição reproduzíveis; sem cheat | PLAN / NOT RUN |
| KEN-TRAIN-01 | Treinamento | Atingir treinamento pela progressão normal e executar esquivas | Movimento/colisão/projéteis/resultado reproduzíveis | PLAN / NOT RUN |
| KEN-BOSS-01 | Repetição do chefe | Mesmo estado inicial e script fixo do chefe de Chikuzen | Dano, knockback, morte/vitória e saída determinísticos | PLAN / NOT RUN |
| KEN-FM-BOOT-01 | FM no título | SMS Japan + YM2413 habilitado; captura desde boot | Enable/escritas YM2413 correlacionadas com PCM | PLAN / NOT RUN |
| KEN-FM-MAP-01 | FM no mapa | Captura da música do mapa após progressão natural | Escritas FM, PCM e transição de música determinísticas | PLAN / NOT RUN |
| KEN-FM-GAME-01 | FM em gameplay | Trecho estável de Higo e Chikuzen | Trace YM2413 + PCM; provar FM ativo no trecho | PLAN / NOT RUN |
| KEN-FM-TRANS-01 | Transição de música | Round → chefe → resultado/mapa | Sem estado FM obsoleto ou perda não explicada de escrita | PLAN / NOT RUN |

**Regras:** (1) progressão normal nos cenários principais; seleção por cheat/debug não conta como gameplay; (2) inputs de jogo separados de reset/boot do host; (3) cada execução registra estado inicial, perfil, build SHA, input script, frames dos eventos, digests e ambiente; (4) FM não é provado apenas pelo fato de o jogo ser listado como compatível: exigir escrita/enable YM2413 e saída PCM correlacionada; (5) quando possível, executar controle PSG-only com o mesmo script; (6) comparar somente emuladores fixados por versão/commit e SHA do executável, sem votação por maioria.

**Ordem recomendada:** KEN-BOOT-01 → KEN-GAME-01 → KEN-GAME-02 → KEN-MAP-01 → KEN-TRAIN-01 → KEN-BOSS-01. Campanha FM: KEN-FM-BOOT-01 → KEN-FM-MAP-01 → KEN-FM-GAME-01 → KEN-FM-TRANS-01. Essa matriz define escopo; não afirma que qualquer cenário já foi executado.

## 3. Gate G2 — critérios detalhados do adapter

### BUS-A01 — prefixo ordenado
- SAMPLE e COMMIT são streams independentes e aceitam somente o primeiro marcador pendente.
- Marcador posterior antes do prefixo é rejeitado antes de closure/efeito.
- Retry de marcador já aplicado retorna registro existente sem duplicar efeito.
- Snapshot/restore futuro preserva prefixo aplicado e sufixo pendente.

### BUS-A04 — terminalidade e retry
- Mesmo ID e descritor após terminalidade retorna resultado/estado terminal registrado.
- Mesmo ID com descritor divergente retorna `InvalidInput` antes de mutação.
- Identidade e resultado sobrevivem ao snapshot/restore quando snapshot for habilitado.
- Watermark isolado não substitui o ledger terminal.

### BUS-A02/A03/A05 — efeitos, irreversibilidade e recovery
- Efeito all-or-nothing ou ledger explícito de prefixo parcial; nunca fingir rollback.
- Classificar reversibilidade por efeito/operação; COMMIT não é universalmente irreversível.
- Falha registra prefixo aplicado e sufixo pendente.
- Retry idêntico não recupera; somente comando explícito do owner retoma o sufixo.
- Falha ambígua após possível efeito externo bloqueia reexecução automática.

### BUS-A06/A07/A08 — composição, proveniência e A(E)
- Snapshot composto exige gate G5; BUS-A06 não é considerado resolvido por ledger-local.
- Identidade de dispositivo/perfil/revisão/operação/evidência/contrato é tipada e validada.
- A(E) é calculado pelo coordenador com todos participantes e conversões válidas antes de qualquer mutação local.
- Conjunto incompleto, conversão inválida ou resultado indeterminado bloqueia antes da mutação.

## 4. Gate G3 — primeira fatia SMS

- Selecionar um jogo da biblioteca local e registrar manifesto sem incluir a ROM no repositório.
- Mapear cada leitura/escrita/porta/IRQ/WAIT/efeito requerido pelo cenário para a matriz operação × dispositivo × perfil × fronteira.
- A fatia mínima contém CPU Z80, bus/memória, VDP e PSG integrados sob a única autoridade temporal.
- PSG/VDP usam apenas fronteiras demonstradas no escopo N02; outras operações permanecem bloqueadas.
- Não incluir YM2413 nesta fatia; sua entrada depende da estabilização do PSG e do contrato de áudio.
- Se o jogo exigir mapper, periférico, WAIT externo ou device-side acknowledge UNKNOWN, escolher outro cenário/jogo ou caracterizar a operação antes de habilitá-la. Não ampliar fronteiras por inferência.

## 5. Snapshot, replay e recuperação

Snapshot integral SMS não é pré-requisito para executar a primeira fatia se o escopo aprovado não o exigir; porém, não poderá ser anunciado ou exposto como suportado sem G5. Cortes que contenham estado não serializável/ambíguo falham fechados. Restore valida tudo antes de publicar estado. Replay deve demonstrar identidade de sequência, digest e cursor e equivalência entre execução contínua e restaurada.

## 6. Compatibilidade e desempenho

- Compatibilidade é alegada somente para jogo, perfil, cenário, ROM SHA e operações efetivamente exercitadas.
- Emuladores de referência são comparadores software; divergência não é decidida por maioria.
- C16 sintético não demonstra runtime Rust nem 60 FPS.
- Benchmark de runtime deve fixar build SHA, configuração, workload e ambiente, e medir p50/p95/p99, alocações, memória e throughput.
- Frame pacing, input-to-photon, VSync/WGPU e underruns CPAL são medições separadas; headless não substitui essas medições.

## 7. Evidência obrigatória por gate

Cada execução deve registrar:
- gate e operação/perfil cobertos;
- branch e commit SHA;
- ROM/fixture e SHA-256;
- emulador de referência, versão/commit e executável SHA-256;
- sistema operacional, toolchain, configuração e ambiente;
- estado inicial e sequência de inputs;
- comandos/workflows, resultados por plataforma e logs;
- artefatos brutos, digest e limitações;
- status PASS/FAIL/BLOCKED/NOT RUN/SKIPPED.

## 8. Rollback e proteção contra regressão

- Cada feature/operação habilitada deve ter flag/capability explícita e caminho de desativação seguro.
- Falha de gate mantém a operação bloqueada; não degradar silenciosamente para timing aproximado.
- Regressão em subsistema já validado exige reprodução no SHA anterior e atual, diff causal e correção mínima.
- Rollback de release deve restaurar build/configuração anterior sem alterar ROMs/BIOS locais nem estado de usuário não relacionado.
- CI de produção só pode executar após G0; antes disso, este documento permanece plano documental.

## 9. Estado do snapshot inicial — 14/12/2026 (histórico, supersedido)

**Estado naquele snapshot:** G0 IN PROGRESS; G1 NOT RUN; G2 BLOCKED / NOT RUN; G3–G7 NOT RUN. Esse estado foi supersedido pelo closeout G0 de 15/12 e pela atualização BUS-A07 de 17/12: G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 em andamento, ainda sem runtime SMS executável; G4–G7 NOT RUN. Estado detalhado e backlog em [issue #1712](https://github.com/leonardo201800478/SUN/issues/1712).
**R5:** APROVADO PELO RESPONSÁVEL E PUBLICADO na `main` pela PR #1711, merge SHA `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`.
**Candidate:** F — híbrido mínimo; execução serial inicial.
**Production CHRONOS/V2:** preparação autorizada; implementação e habilitação por operação seguem G0–G7. BUS-A01/A04 continuam NOT FIXED; operações dependentes permanecem `BlockUnresolved` até G2.

> Closeout e limites em `R5_CLOSEOUT_20261214.md`. O workflow operacional é `docs/production/PRODUCTION_WORKFLOW_20261214.md`. Não há exigência de review formal de terceiro no projeto solo; registrar a revisão técnica realizada, seus findings/limitações e os checks aplicáveis no SHA exato.

## 10. Adendo operacional — 15/12/2026

### Diretiva do responsável sobre ROM

Testes com ROM ficam adiados até existir uma implementação SMS funcional e executável, capaz de iniciar e executar jogos. A validação de ROM não é pré-requisito para iniciar produção. Até esse marco, usar apenas testes unitários, integração de subsistemas e fixtures sintéticas; não executar gameplay/capturas em emuladores externos nem campanhas de jogos. Não versionar ROM/BIOS. Esta diretiva supersede qualquer gate anterior que exigia ROM manifest/captura para liberar codificação.

### BUS-A01 e BUS-A04

PR [#1724](https://github.com/leonardo201800478/SUN/pull/1724), branch `production/sms-first-slice-20261215-r1`, código `631e908d96e963d5e5dadd16122c0877b53ee295` implementa:
- **BUS-A01:** prefixos ordenados para SAMPLE/COMMIT, rejeição antes de closure/efeito, retry idempotente e validação de prefixo em snapshot/restore.
- **BUS-A04:** registro terminal limitado à última transação, identidade e resultado restauráveis, retry idêntico retornando a mesma chave, descritor conflitante rejeitado como `InvalidInput`.

Evidência: R4 bus probes #49529607420 SUCCESS; SUN V2 CI #49529607137 SUCCESS; Windows x64 fmt, Clippy, testes de workspace e build release PASS; quality gate PASS. Jobs não aplicáveis foram SKIPPED e não contam como PASS.

**Disposição:** BUS-A01 e BUS-A04 estão corrigidos no candidato da PR e validados no SHA indicado. Isso não fecha G2 integralmente. BUS-A02/A03/A05/A06/A07/A08 e as composições de máquina permanecem pendentes; nenhuma operação dependente é liberada por esta PR. `BlockUnresolved` continua obrigatório onde aplicável.
## 11. Implementação candidata BUS-A02 / BUS-A03 / BUS-A05 — 15/12/2026

PR [#1725](https://github.com/leonardo201800478/SUN/pull/1725), branch `production/bus-effects-recovery-20261215-r1`.

- **BUS-A02:** `sample_staged`/`commit_staged` publicam transformação staged e marcador após sucesso; `commit_infallible` cobre efeito único explicitamente infallible; Err/panic em closure caller-owned genérica vira efeito ambíguo Failed e bloqueia replay automático. Dispositivos sem uma dessas garantias continuam `BlockUnresolved`.
- **BUS-A03:** política por marcador `Reversible`/`Irreversible`/`Unknown`; cancelamento local só prossegue para efeitos declarados reversíveis. Irreversível => `LateInput`; UNKNOWN => `Blocked`. A(E) global não é inferida nem substituída por essa política local.
- **BUS-A05:** fail/recover são comandos distintos autorizados pelo owner. Recovery preserva o prefixo e apenas libera o primeiro marcador pendente; não executa efeitos automaticamente. Estado e efeito ambíguo sobrevivem a snapshot/restore; ambiguidades não admitem recovery automático.

Os probes adversariais e testes de workspace desta PR são sintéticos. Nenhuma ROM ou captura externa foi executada.

**Disposição provisória:** implementação candidata de BUS-A02/A03/A05; só marcar PASS após checks aplicáveis PASS no HEAD final. BUS-A06/A07/A08 permanecem pendentes, G2 permanece aberto e operações dependentes continuam `BlockUnresolved`.


## 12. G0 closeout and BUS-A08 architectural acceptance — 15/12/2026

G0 was reconfirmed PASS on exact baseline `86ccc3ecd1964594084d10f91b20df9042517a2d`. The owner workstation had a clean synchronized clone, Rust/Cargo 1.100.1, rustfmt 1.11.0, Clippy 0.1.100, fmt PASS, Clippy PASS, 270 workspace tests PASS, Release build PASS and `git diff --check` PASS. Post-merge CI #14541 completed workflow-level SUCCESS on the same SHA, but the run was documentation-only: Rust workspace/Windows validation jobs were SKIPPED and are not PASS. G0 PASS is grounded in the owner workstation evidence recorded in G0_CLOSEOUT_20261215.md, not in treating that docs-only CI run as Rust test evidence. Full evidence and rollback/disable path: [G0_CLOSEOUT_20261215.md](G0_CLOSEOUT_20261215.md).

The responsible owner explicitly accepted D0–D6 in `ADR_BUS_A08_VERIFIED_WATERMARK_ARCHITECTURE.md`. This authorizes only the incremental A08-1 typed-manifest/structural-validation work in a dedicated PR. The production registry remains empty; no SMS participants or dependency relations are inferred; no closure attestation, global candidate, ledger, digest algorithm, or watermark publisher is introduced by A08-1. BUS-A08 and G2 remain PARTIAL/OPEN; BUS-A06/G5 remains separate; W remains absent/UNKNOWN and dependent operations remain `BlockUnresolved`.


## 13. A08-3 merge closeout — 16/12/2026

PR #1764 is MERGED. The validated PR HEAD is `9e9e5bb257c9b0e251b3c22b3f289fccfe4e4daf`; merge SHA and resulting `main` HEAD are `7912cdb58278d7e62c408dfad15ac8302397a5d2`. Exact PR CI #14571 and post-merge CI #14572 completed SUCCESS. Applicable V2 change-impact classification, documentation hygiene, R3 exact-source package, Windows Rust workspace regression and Windows x64 quality/unit regression jobs were SUCCESS. Conditional jobs were SKIPPED and are not counted as PASS.

A08-3 closes only deterministic composition of the structurally validated manifest and opaque participant closure attestations. It does not authenticate evidence locators, establish causal independence, populate a production profile registry, issue real participant closures, define a canonical digest, create a ledger/publisher, or establish production W. W remains absent/UNKNOWN and dependent operations remain `BlockUnresolved`.

**Next increment boundary:** A08-4 is not started by this closeout. Before implementation, resolve the lifecycle design's open decisions for the deadline/effect preflight API, complete obligation coverage beyond DeadlineBook, consistency between preflight and publication under serial execution, and equal-W/new-obligation idempotence. Do not begin A08-5/A08-6 in parallel or treat this closeout as BUS-A06/G5 evidence. SMS G2 remains PARTIAL/OPEN; G3–G7 are not promoted.


## 14. BUS-A07 authority decision and contextual implementation — 17/12/2026

A ADR `ADR_BUS_A07_ACTIVE_CONTEXT_AUTHORITY.md` foi aceita pelo responsável e integrada pela PR #1793 (merge SHA `5489cec7abb0e5e76dda0e3a0d78ed734c2ff420`). Alternativa C: `sun-device-contracts` é a autoridade única de admissão I/O por operação; `sun-chronos-coordinator` permanece autoridade temporal; `sun-sms-machine` medeia a resolução a partir do contexto ativo. `z80_owner` é owner runtime da transação; `ParticipantId` temporal não é intercambiável; generation é identidade independente da instância.

PR #1792 foi encerrada como supersedida, sem merge. PR #1794 foi MERGED em `008d05f97e0582dff84cb5329dc7371fbe156c17` e implementa o vínculo contextual: software-model identity exata separada da revisão física, capability com owner/generation, `SmsMachineContextAuthority` para alocação crescente sem wrap por linhagem, contexto move-only consumido por uma única instância e comparação de owner/generation no bus-core. Fixtures sintéticas em sms-machine, z80-core, adapter e bridge foram atualizadas. Checks aplicáveis no HEAD exato da PR PASS; R4 bus probes #49942249053 PASS; CI pós-merge #49942457339 PASS. Execuções anteriores com falha/cancelamento não contam como validação; SKIPPED não é PASS.

**Disposição de gates:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento — existe composition root `sun-sms-machine`, mas ainda não existe runtime SMS executável; G4–G7 NOT RUN. A unicidade do owner entre lifetimes/processos permanece responsabilidade do composition root; não há persistência de generation entre processos nesta unidade.

**Limites obrigatórios:** registry BUS-A07 de produção permanece vazio; production `IoRead`/`IoWrite` continuam `BlockUnresolved`; PSG N02 permanece test-only; VDP continua em etapa separada. Não habilitar clocks de VDP/PSG, ratios, fases, epochs, edges físicas, bus-drive masks, WAIT interno ou microtiming por inferência. Nenhuma ROM/gameplay/captura externa até runtime SMS executável. SG-1000 somente após estabilização do SMS.

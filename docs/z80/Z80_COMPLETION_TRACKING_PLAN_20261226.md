## Operational addendum — 27/12/2026: Z80-08A composite snapshot candidate

- **Main baseline:** PR #2152 merged at 371e07648a7888c4db63013f4f315a9b6adb33a4; post-merge CI #52064238127 SUCCESS.
- **Candidate:** feat/sms-machine-composite-snapshot-v1-20261227; implements SmsMachineSnapshotV1 and SmsRuntimeSnapshotV1.
- **IMPLEMENTED candidate:** bridge/Z80, SmsMemory, VDP, PSG, machine context, pending WAIT and I/O authorization fields, mapper-write intent/re-authorization, raster state, runtime frame assembler and pending completed frame.
- **VALIDATED:** PASS for candidate tests/workspace regression in CI #52093576114 on HEAD `085e44e103294d860b9a589883d382731c0bc34a`; full fmt/Clippy and release build remain pending until ready-for-review CI.
- **PR:** #2153 OPEN, DRAFT. **MERGED:** PENDING.
- **Tests present:** 10 machine snapshot tests and 5 runtime snapshot tests. They cover device round-trip, incompatible context/media atomic rejection, DD-prefix continuation, pending mapper-write reauthorization, partial-frame continuation, pending completed-frame handling, raster-driver phase, malformed assembler rejection and context-authority mismatch.
- **Known evidence gaps before acceptance:** these cases now have candidate tests for pending WAIT sample/cursor restore, pending I/O read/write authorization restore, and atomic rejection of mismatched transaction identities. CI validation of the current exact HEAD remains pending.
- **Boundary:** this remains an in-memory process-local snapshot, not a byte codec, disk persistence, save-state UI, rewind, external replay queue, CPAL/audio queue, WGPU/Slint state or complete G5 proof. A successful compile does not close Z80-08A.

Z80 completion status remains OPEN. E7 is CLOSED only for SMS1_NTSC_JAPAN; E8/ZEXDOC/ZEXALL remain sequenced after prerequisites. The seven opcode spaces must still be reconciled from the live matrix. Do not claim complete Z80 or commercial gameplay compatibility.

---

# Plano Mestre de Fechamento Integral do Z80 — SUN V2

**Data:** 2026-12-26
**Tipo:** plano de execução e rastreabilidade de longa duração
**Baseline inicial:** `main` em `31795e4fba643c3eaabe9406d5f1e48946dbf8eb`.
**Última integração registrada:** PR #2150 (BASE decode module) squash-merged em `e5096cf178988a0d4aa779ed065393e4c5164168` (27/12/2026); CI pós-merge `52056890715` SUCCESS.
**Auditoria-base:** PR #2135 (MERGED)
**Primeira correção:** PR #2136 (MERGED)
**Estado:** índice documental contínuo; permanece OPEN enquanto houver marcos obrigatórios do Z80 pendentes. E7 está fechado para o modelo de compatibilidade SMS1; RESET V2 e modularizações CB, ED e BASE foram integrados.

---

## 1. Objetivo e regra de encerramento

Este documento é o índice operacional único para concluir o Z80 do SUN V2. Ele transforma os achados da auditoria integral #2135 e a pesquisa técnica complementar recebida do Gemini em etapas executáveis, critérios de aceite, evidências exigidas e estados rastreáveis.

**Esta PR #2137 é o índice documental de acompanhamento.** A implementação funcional será entregue em marcos independentes, em PRs independentes; lotes com dependências explícitas podem avançar em paralelo durante a fase de conclusão do Z80, sem misturar escopos ou dispensar validação por SHA. O primeiro marco foi integrado pela PR #2138 (`99c3c852d6a0a90efd4504c0986c24ca64edd717`). PRs #2146/#2147 (RESET V2 e correção), #2148 (CB decode), #2149 (ED decode) e #2150 (BASE decode) estão integradas. PR #2139 fechou 07E IM0. A sequência continua a modularização DD/FD, depois E8, reconciliação diferencial dos sete espaços e BUSREQ/BUSACK, respeitando os pré-requisitos. Esta PR documental só poderá ser encerrada quando:

1. todas as etapas obrigatórias estiverem marcadas como MERGED;
2. todos os critérios de aceite e testes discriminantes estiverem satisfeitos;
3. a matriz de sete espaços de opcode estiver reconciliada e os itens de compatibilidade admitidos estiverem validados;
4. E7 estiver formalmente fechado;
5. E8 (ZEXDOC/ZEXALL) tiver sido executado e avaliado após E7;
6. os gates finais aplicáveis estiverem PASS no SHA exato da integração final;
7. a documentação operacional e os contratos refletirem o estado real da `main`.

Não fechar esta PR apenas porque o plano foi aprovado, porque todos os códigos foram escritos ou porque uma compilação passou.

## 2. Regras arquiteturais e de governança

- SUN V2 na raiz do workspace; `legacy/v1/` é referência comportamental/documental apenas. Não importar, compilar, copiar sua arquitetura nem introduzir dependência de runtime.
- Backend de emulação em Rust. CHRONOS é a autoridade temporal única; execução serial e determinística.
- CPU, microestado, barramento, transações, IRQ/NMI, snapshots e replay pertencem ao backend. GUI/host não controla ciclos.
- Não usar JIT, frame skipping, timing hacks, floats no núcleo temporal ou atalhos que ocultem ciclos.
- Distinguir sempre `SAMPLE`, `COMMIT`, WAIT externo e TW automático interno.
- Preservar `BlockUnresolved` e UNKNOWNs fora de operações/perfis explicitamente admitidos. Não fabricar fronteiras temporais, vetores ou efeitos de dispositivo.
- Classificar evidências como FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN. Emulador de referência não é prova isolada.
- Uma única PR funcional de produção aberta por vez. Dividir o fechamento do Z80 em marcos completos e verificáveis; integrar cada marco validado por squash antes de abrir a próxima PR. Cada marco inclui código, testes discriminantes e atualização documental. Não manter uma PR monolítica até a conclusão de todas as etapas, nem empilhar PRs funcionais. Esta PR #2137 é o índice documental contínuo.
- Nunca commitar diretamente em `main`. Criar branch, validar o SHA exato, integrar por squash quando os gates aplicáveis estiverem PASS.
- Durante a conclusão do Z80, manter adiados os gates locais finais deliberadamente reservados até todos os lotes estarem integrados; CI automatizado de cada PR funcional continua obrigatório.
- PR #2134 (YM2413/Manus) permanece pausada/intocada; PR #2050 permanece HOLD; PR #2054 permanece fora do escopo deste plano.
- Não versionar ROMs, BIOS, dumps protegidos ou artefatos não redistribuíveis. Não executar ROM/BIOS antes da etapa manual autorizada após runtime SMS executável.

## 2.1. PR #2150 — extração BASE decode (MERGED)

- **IMPLEMENTED:** 12 helpers puros BASE foram extraídos para `crates/z80-core/src/base_decode.rs`; o sequenciador, microestados, transações, T-states, WAIT e snapshots permaneceram em `lib.rs`.
- **OBSERVATION:** o primeiro HEAD `2b9ea480741c5150da23d1792e0476116c9a84af` falhou em um teste recém-adicionado por construção incorreta dos opcodes JR inválidos. A correção usou soma em vez de OR; o defeito estava no teste, não no classificador.
- **VALIDATED:** HEAD `1b68523e897905e73a31b23b06e187ababfd72d7`; CI PR `52056540567` SUCCESS e R4 adversarial probes SUCCESS. Gates aplicáveis: workspace Windows, regressões SMS, Rustfmt, Clippy, release build, R3, A08-5 e documentação PASS.
- **MERGED:** PR #2150 squash-merged em `e5096cf178988a0d4aa779ed065393e4c5164168`. CI pós-merge `52056890715` SUCCESS no SHA exato. Jobs condicionais SKIPPED não foram contados como PASS.

## 2.2. PR #2151 — extração DD/FD index-prefix classifiers (em implementação)

- **IMPLEMENTED — branch em preparação:** os classificadores puros de load/store em memória indexada, ALU/INC/DEC indexados e operações com IXH/IXL/IYH/IYL foram movidos de `lib.rs` para `crates/z80-core/src/index_prefix.rs`.
- O módulo concentra a classificação DD/FD; não assume execução de opcodes não implementados e não altera a distinção entre prefixo ignorado, substituição por IX/IY e DDCB/FDCB.
- **Preservado em `lib.rs`:** execução das instruções, validação dos contextos/microestados indexados, cálculo de endereços efetivos, fases internas, T-states, transações de barramento, WAIT e snapshots.
- **Testes adicionados:** cobertura das famílias E4A/E4B/E4C e dos campos IXH/IXL/IYH/IYL, incluindo rejeição de campos de memória, HALT e codificações fora das famílias admitidas.
- **OBSERVATION — primeiro Windows format run:** `52060531473` identificou somente diferenças de ordenação de imports e linhas em branco em `lib.rs`/`index_prefix.rs`. Ajustadas manualmente para a saída do rustfmt 1.100.1; nenhuma mudança semântica.
- **OBSERVATION — primeiro R4 run:** `52060442745` falhou na compilação porque a remoção em bloco também retirou acidentalmente os helpers operacionais `read_indexed_half_register` e `write_indexed_half_register`. A falha foi de escopo da extração, não de semântica dos classificadores; ambos foram restaurados em `lib.rs`, pois fazem leitura/escrita de estado arquitetural e não pertencem ao lote de classificadores puros.
- **CORRECTION IN PROGRESS:** helpers operacionais permanecem em `lib.rs`; somente os sete classificadores puros são transferidos. Aguardando novo CI/R4 no HEAD atualizado. Nenhuma mudança de opcode admitido, flags, WZ/Q, timing, ordem de transações ou contrato de snapshot é intencional.

## 3. Baseline confirmado e progresso já integrado

| Item | Estado em 2026-12-26 | Evidência / observação |
|---|---|---|
| Auditoria integral Z80 | MERGED | PR #2135; `docs/z80/Z80_FULL_AUDIT_20261226.md` |
| Z80-07A — saída de HALT por NMI | MERGED | PR #2136; amostragem da borda NMI no T4 do M1 repetido de HALT |
| INT acceptance 07B | MERGED | PR #2138; merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717`; validated functional HEAD `8254e254f46431cc236ddbafd946dc28b1bbf312` |
| INT acknowledge 07C (six-T + T4 refresh tail) | MERGED | PR #2138; T3 vector SAMPLE, T4 refresh tail, R increment and terminal adapter ledger; earlier five-T predecessor superseded |
| IM1 / generic IM2 service | MERGED | PR #2138; IM1 13T software model; generic IM2 19T software model with raw vector, stack/table reads and address wrap; SMS1 remains IM1-only |
| IM0 service | MERGED — 07E fechado | PR #2139; INTACK handoff snapshot, FDCB injected-prefix continuation and JP nn continuous-vs-restore with WAIT; SMS1 remains IM1-only |
| Bridge snapshot + NOP partition | VALIDATED + MERGED (partial scopes) | PR #2138: bridge-owned clock/CPU/adapter/pending-state snapshot; NOP restore after each T-state; full SMS machine snapshot and general replay remain pending |
| E7 — WZ/Q/flags | CLOSED — SMS1 software-compatibility model | PRs #2140–#2145 integradas; F-023 permanece OBSERVATION e UNKNOWNs físicos continuam delimitados |
| E8 — ZEXDOC/ZEXALL | NOT STARTED — sequenciado após RESET V2 e modularização | E7 fechado; não iniciar antes dos pré-requisitos operacionais seguintes |
| Reset contract | MERGED | PR #2146; merge SHA `b5892ecc705174f711ceda958e56290be15c492e`; PR #2147 corrigiu Rustfmt/Clippy; main `d9104e3960cbebd75ba483ff66efb06d65d6a068` CI pós-merge PASS |
| Cobertura dos sete espaços | AUDIT REQUIRED | reconciliar matriz e estado real sem confundir encoding classificado, implementado, validado e merged |

### Cobertura de prefixos — não confundir inventário com conclusão

O checkpoint pré-auditoria registrou DD/FD com 252 implementados por espaço, 3 prefixos parciais e 1 estado ausente por espaço; DDCB/FDCB com 256/256 por espaço. A família IXH/IXL/IYH/IYL tinha 92 encodings integrados (E4D 48, E4E 32 e F-028 12). Esses números são um checkpoint histórico de baseline e devem ser recalculados a partir da matriz atual ao iniciar a etapa de cobertura diferencial. Eles não demonstram, por si só, cobertura integral BASE/CB/ED/DD/FD/DDCB/FDCB nem compatibilidade total.

## 4. Sequência obrigatória de execução

A ordem abaixo é o caminho de fechamento. Ajustes só podem ocorrer com justificativa documentada e sem pular dependências.

### Z80-07A — HALT exit / NMI

**Estado: MERGED — PR #2136.**

Critérios já integrados:
- NMI pendente é observada no T4 do M1 repetido de HALT.
- Saída de HALT preserva PC e mantém a borda pendente até o boundary de reconhecimento.
- A entrada NMI subsequente consome a borda uma única vez, limpa IFF1 e preserva IFF2.
- Testes cobrem HALT sem NMI, publicação após T3, amostragem T4, PC/R, snapshots antes/depois e início do acknowledge.

**Limite remanescente:** 07B implementa aceitação INT e saída de HALT; 07C INTACK seis-T com T4 refresh tail e 07D IM1 (13T) estão VALIDATED no SHA `dd145c99dc7e5ae1bd92b80b17abd5616c92ef0a` (CI `51988971386`, R4 `51988971527` SUCCESS); não mergeados. IM2 e IM0 permanecem pendentes. IM2 permanece pendente em 07D e IM0 em 07E.

### Z80-07B — Aceitação de INT e fronteira de instrução

**Estado: MERGED — PR #2138, merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717`.** Validado no functional HEAD `8254e254f46431cc236ddbafd946dc28b1bbf312`; SUN V2 CI `52009174481` SUCCESS; R4 `52009174482` SUCCESS.
**Dependência:** 07A integrada.

Implementar:
- Amostragem da linha INT na fronteira de instrução definida pela documentação Zilog.
- Aceitação somente quando IFF1 permitir e não houver EI inhibition ativo.
- Prioridade de NMI sobre INT, sem perder a distinção entre borda NMI latched, evento pendente e aceitação.
- Transição correta de IFF1/IFF2 na aceitação INT e preservação do nível externo INT como estado do dispositivo.
- EI delay de exatamente uma instrução subsequente; DI deve impedir aceitação enquanto desabilitado.
- Saída de HALT por INT e retomada com PC correto.
- Persistência da decisão de INT já aceita, de modo que uma desasserção posterior da linha não cancele um acknowledge já iniciado.

Testes discriminantes:
- INT ativo com IFF1=0/1.
- EI seguido de INT ativo; instrução subsequente normal, prefixada e HALT.
- DI com INT ativo; EI consecutivo; NMI durante EI delay.
- INT e NMI simultâneos; NMI deve prevalecer sem apagar indevidamente a linha INT externa.
- INT durante HALT e restauração de snapshot em cada fronteira suspensível.
- Particionamento de grants/WAIT equivalente à execução contínua.

Aceite: decisão de aceitação reproduzível, estado de interrupção serializável, nenhum pulso artificial criado e nenhuma linha externa descartada pelo core.

### Z80-07C — Interrupt Acknowledge no bus adapter e na bridge

**Estado: MERGED — PR #2138, merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717`.** O predecessor cinco-T foi superseded; o contrato integrado usa T4 refresh tail.
**Dependência:** 07B.

Implementar um ciclo tipado e retomável:
- Ação CPU explícita para INT acknowledge.
- Sinais/campos do ciclo coerentes com M1 + IORQ, sem converter o acknowledge em leitura comum de memória ou I/O.
- Dois T-states automáticos documentados separados de WAIT externo e WAIT de fixture.
- SAMPLE do vetor separado do COMMIT/efeito do dispositivo que reconhece/limpa a fonte.
- Integração com adapter, bridge e CHRONOS, incluindo identity/generation, retry, erro, cancelamento autorizado e exatamente-uma-vez.
- Snapshot/restore em todas as fases suspensíveis.

**Regra crítica de evidência:** UM008011-0816 Figure 9, p.13, rotula T1/T2/TW1/TW2/T3; a regra WAIT da p.7 determina amostragem na descida de T2 e em cada TW subsequente. A Figura 12, p.14, é Power-Down Acknowledge, não INTACK. O predecessor V2 modelava cinco estados e foi historicamente validado, mas agora está SUPERSEDED. O contrato atual acrescenta T4 como refresh tail: T3 é a janela de vector SAMPLE e T4 conduz endereço I:R, MREQ/RFSH, incremento R e terminal do ledger. Essa subdivisão é HYPOTHESIS/INFERENCE sustentada pela prosa ZiLOG (IM1 dois clocks acima de NMI; IM2 19=7+6+6) e pela trace cycle-stepped de floooh, que mostra seis T-states de acknowledge, um clock interno e duas escritas para 13T IM1. A fonte floooh alerta que o netlist pode ser Z8400-derived; usar como corroboration, não identidade de silício. A borda sub-T-state exata permanece UNKNOWN. O WAIT é observado em T2/TW1/TW2, com TW externo se WAIT persistir. O COMMIT de periférico daisy-chain é device-specific (UM0081), não regra universal. No perfil SMS1, SMS Official Docs indica que o VDP limpa a solicitação na leitura do status `$BF`; o contrato de INTACK SMS1 usa efeito NONE como software-compatibility contract/inference. Ver `Z80_INTACK_004_BUS_CONTRACT.md`.

Testes discriminantes:
- M1/IORQ e ausência de RD/WR no acknowledge.
- Dois TW automáticos em toda execução, independentes de WAIT externo.
- WAIT externo em cada ponto permitido, com retenção e identidade da transação.
- Vetor estável, vetor ausente, vetor alterado antes/depois do SAMPLE e falha do dispositivo.
- SAMPLE e COMMIT distintos quando o contrato do dispositivo assim exigir.
- Retry/replay não duplica consumo do vetor nem efeito do dispositivo.
- Operação sem autorização ou com boundary UNKNOWN falha antes de mutar CPU/adapter/dispositivo.

Aceite: adapter deixa de rejeitar o tipo somente para o contrato/perfil explicitamente admitido; operações sem autorização continuam fail-closed.

### Z80-07D — Serviço IM1 e IM2

**Estado: PARTIAL — IM1 VALIDATED; IM2 VALIDATED no core genérico, sem autorização de dispositivo.**
**Dependência:** 07C.

**Implementação IM1 (PR #2138): MERGED.** Código core e integração SMS machine no functional branch; snapshot CPU-local v45. Após INTACK T4, o serviço usa T5 interno e o sequenciador de stack-entry: push high/low do PC em transações de memória separadas, WAIT/commit por ledger, wrap de SP e boundary no PC `0038h`. O contexto sintético RST é metadado interno, não opcode fisicamente buscado. Snapshot/restore é exercitado no prewrite, T5 e em cada fase de escrita. **Validação exata:** functional HEAD `dd145c99dc7e5ae1bd92b80b17abd5616c92ef0a`; SUN V2 CI `51988971386` SUCCESS; R4 `51988971527` SUCCESS. Windows SMS component regression: 124 testes PASS, incluindo `accepted_sms1_im1_intack_runs_six_states_and_snapshots_each_phase` e `sms1_profile_executes_im1_intack_without_clearing_external_int_level`; Windows Rust workspace regression, Linux A08-5, docs hygiene e R3 também SUCCESS. Jobs condicionais SKIPPED não contam como PASS.

**Pesquisa primária vinculante — ZiLOG UM008011-0816:**
- IM1 responde executando RST para `0038h`, empilhando o PC; o manual descreve a resposta como equivalente à resposta NMI, com destino `0038h` em vez de `0066h` e os dois wait states adicionais do acknowledge (seção *CPU Response*, pp. 19–20).
- IM2 forma o ponteiro da tabela com o registrador I como byte alto e o valor fornecido pelo dispositivo como byte baixo. O manual especifica que, na convenção de periférico, somente sete bits são necessários e o bit menos significativo é zero; a primeira posição da tabela contém o byte baixo do destino e a seguinte o byte alto. O PC é empilhado antes de obter o destino. O manual informa 19 períodos de clock: sete para obter o vetor, seis para salvar PC e seis para obter o destino (pp. 19–20, Fig. 17).
- **Separação obrigatória de contratos:** o barramento/INTACK conserva o byte bruto de 8 bits amostrado. A convenção de sete bits + LSB zero pertence à codificação do dispositivo/perfil; qualquer normalização para formar o ponteiro IM2 deve ser explícita, mode-specific e sustentada pelo contrato de fonte do vetor. Não aplicar máscara genérica no caminho comum do Z80 nem confundir formato do vetor periférico com largura do sample.
- A amostra do vetor ocorre no boundary INTACK já definido em 07C. O contrato de dispositivo SMS1 atualmente autorizado é IM1 com vetor ignorado; não ampliar essa autorização para IM2 por consequência da implementação genérica do core.

**Reconciliação de timing — software model VALIDATED; subdivisão física sub-edge permanece INFERENCE:**
- FACT (ZiLOG UM008011-0816, CPU Response pp. 19–20): IM1 consome dois clocks a mais que NMI; IM2 é descrito como 19 clocks, decompostos em 7 acknowledge/vector + 6 stack + 6 table fetch.
- OBSERVATION (floooh, cycle-stepped Z80 netlist trace): a tabela IM1 mostra seis T-states de acknowledge, um clock interno adicional e duas escritas de três T-states (13 total). O autor alerta que o netlist pode derivar de Z8400 e conter diferenças undocumented; serve como corroboration de timing, não identidade de silício.
- INFERENCE adotada no V2: INTACK é T1/T2/TW1/TW2/T3(vector SAMPLE)/T4(refresh tail). T3 captura o vetor bruto; T4 conduz endereço I:R, MREQ/RFSH, incrementa R e encerra o ledger. IM1 = 6T INTACK + T5 interno + 6T stack = 13T. IM2 VALIDATED implementa 6T INTACK + T5 + 6T stack + 6T table = 19T, conforme a decomposição ZiLOG.
- Figure 9 (p.13) rotula o segmento final como T3 sem explicitar a subdivisão; interpretar T3/T4 como sample/refresh é uma inferência coerente com a prosa e a contagem total. A borda sub-T-state física dentro de T3/T4 permanece UNKNOWN; não declarar isso como FACT de silício.

IM1:
- Fluxo de restart para `0038h`: VALIDATED no functional HEAD `dd145c99dc7e5ae1bd92b80b17abd5616c92ef0a` (CI `51988971386`, R4 `51988971527` SUCCESS).
- Push high/low do PC, SP wrap, WAIT, ledger commit e snapshot/restore em cada fase: VALIDATED nos testes core + SMS machine.
- Modelo total de 13T (6T INTACK + T5 interno + 6T stack): VALIDATED como software timing model; a subdivisão física T3/T4 continua INFERENCE, não afirmação de borda de silício.
- WZ permanece sem nova atribuição; não inventar atualização sem evidência.

IM2:
- **VALIDATED — NOT MERGED no functional SHA `1ff93ea6a34089dff21f49bf307d13d2a3392217`**; SUN V2 CI `51991704119` SUCCESS; R4 `51991704132` SUCCESS.
- Formação do endereço `(I << 8) | raw_vector` sem máscara genérica; contexto persistido entre INTACK, stack e table reads.
- Push do PC high/low em transações separadas, seguido de leitura low/high da tabela; wrap de 16 bits; WAIT e snapshot/restore em cada fase.
- Teste `im2_service_preserves_raw_vector_wraps_table_and_snapshots_all_phases` PASS: vetor sintético `FFh` prova ausência de normalização e leitura high em `0000h` após low em `FFFFh`; bytes `34h/12h` produzem PC `1234h`; total 19T. O teste também deasserta INT e registra borda NMI durante o serviço; snapshot/restore não congela os latches externos.
- Regressão Windows: 197 testes `sun-z80-core` PASS (inclui IM2), 124 testes `sms-machine` PASS e demais pacotes direcionados PASS. Windows workspace, Linux A08-5, docs hygiene, R3 e Rust quality PASS. Release build e jobs condicionais SKIPPED não são PASS.
- A convenção de periféricos ZiLOG de sete bits + LSB zero continua separada da largura do byte que o core recebe. O teste com `FFh` é do core genérico e não autoriza qualquer perfil de dispositivo. O fixture de `BusSample` usa descriptor de teste `MemoryRead` com boundary `InterruptVectorT3`; não cria `InterruptAcknowledgeAuthorization` nem amplia autorização de dispositivo.
- WZ não recebe novo valor sem evidência; preserva-se o estado anterior.
- O contrato de autorização de SMS1 continua IM1-only; nenhuma capability IM2 foi concedida ao SMS machine.

Testes: valores de I/vetor nas bordas `0000`, `00FF`, `FF00`, `FFFF`; wrap de endereço; WAIT nas leituras/escritas; snapshots em cada fase; execução contínua vs restore/replay.

Aceite: traces completos, estado final e tempos coerentes com fontes primárias e contratos de software explicitamente classificados.

### Z80-07E — Serviço IM0 e opcode injetado

**Estado: PARTIAL — subconjunto testado MERGED na PR #2138; fechamento integral PENDING.**
**Dependência:** 07C e caminho INTACK integrado.

Implementar:
- Byte de opcode fornecido pelo dispositivo como fetch inicial da instrução.
- Operand fetches subsequentes pela memória/PC quando exigidos pela instrução.
- Prefixos CB/ED/DD/FD e sequências DDCB/FDCB somente conforme comportamento demonstrado.
- PC, R, refresh, WAIT, snapshots e continuação da instrução injetada.

**Incerteza explícita:** o comportamento de IM0 com instruções multi-byte complexas e prefixos injetados é HYPOTHESIS/INFERENCE no relatório Gemini. Não promover a FACT sem fonte/teste de hardware confiável. Cada comportamento não resolvido deve permanecer UNKNOWN e ter teste/probe isolado.

Aceite: instruções injetadas executam pelo mesmo decoder/stepper sem caminho paralelo inconsistente; o acknowledge e o efeito do dispositivo são exactly-once.

### Z80-08A — Snapshot/restore composto CPU + adapter + bridge + CHRONOS

**Estado: PARTIAL — bridge-owned snapshot VALIDATED + MERGED na PR #2138; snapshot completo da máquina SMS PENDING.**
**Dependências:** fluxos de interrupção e transações necessários definidos.

Definir primeiro safe points suportados e explicitamente não suportados. Capturar atomicamente, conforme o safe point:
- estado arquitetural e microestado CPU;
- prefixo ativo, micro-step e continuação de instrução;
- clock CHRONOS e constraints relevantes;
- adapter, transação pendente, SAMPLE/COMMIT, WAIT/TW e identidades/generations;
- pending grant, plan, endpoint empatado e credenciais pendentes da bridge;
- linhas/latches IRQ/NMI e estado do dispositivo necessário ao corte.

Não exigir campos especulativos em todo snapshot: persistir exatamente o estado necessário aos safe points declarados. Restore incompatível deve ser rejeitado antes de qualquer mutação. IDs/grants/transactions não podem ser reutilizados de forma a duplicar efeitos.

Aceite:
- round-trip em cada safe point;
- restore atômico;
- execução contínua == snapshot/restore/replay;
- replay com diferentes partições de grants/WAIT produz o mesmo resultado;
- falhas e snapshots incompatíveis preservam o estado anterior.

### Z80-08B — Auditoria diferencial dos sete espaços de opcode

**Estado: NOT STARTED.**
**Dependências:** fluxos de interrupção e snapshot estabilizados o suficiente para não mascarar falhas.

Auditar individualmente:
1. BASE
2. CB
3. ED
4. DD
5. FD
6. DDCB
7. FDCB

Para cada encoding, registrar estados distintos:
- IMPLEMENTED: há caminho de execução no código.
- VALIDATED: há teste discriminante que prova semântica e estados relevantes.
- MERGED: a implementação validada está integrada em main.
- PARTIAL: há cobertura incompleta ou dependência pendente.
- BLOCKED: não pode ser implementado sem evidência/autorização.
- UNKNOWN: comportamento não determinado.

Cobrir prefixos repetidos/alternados, DD/FD→ED, DD/FD→CB, DDCB/FDCB, exceções H/L, aliases, opcodes não documentados, instruções condicionais tomadas/não tomadas, flags, PC/R, M-cycles/T-states, WAIT, snapshot e efeitos de barramento.

Não declarar 256/256 apenas porque todos os bytes têm uma classificação. Não preencher os 178 ED undefined/reserved por conveniência; manter comportamento fora do contrato explicitamente fail-closed ou conforme política de compatibilidade aprovada.

Aceite: matriz gerada/verificada contra o decoder real e testes, sem contagens manuais divergentes; todas as linhas com proveniência e estado correto.

### Z80-09 — Fechamento E7: WZ/MEMPTR, Q/previous-Q e flags

**Estado: OPEN — bloqueador formal de conclusão.**

Construir matriz por família/instrução, com:
- entradas e saídas de A/F, flags documentadas e não documentadas;
- WZ/MEMPTR, Q e previous-Q;
- I/R, IFF1/IFF2, PC/SP;
- endereço efetivo, barramento e sequência de ciclos;
- fonte e classificação da evidência.

Famílias mínimas: ALU 8/16 bits, CP, INC/DEC, rotações, BIT register/(HL)/(IX+d)/(IY+d), indexed-CB, loads/stores absolutos, JP/CALL/RET/RST/JR/DJNZ, I/O imediato e via C, ED block transfer/search/compare/I/O, SCF/CCF, DAA, aliases e prefixos.

Regras:
- Não generalizar F3/F5 entre famílias por analogia.
- `None` nos carriers opcionais permanece UNKNOWN; não substituir por zero.
- Separar evidência do manual Zilog, OBSERVATION de hardware/testes, inferência de decoder e divergência de perfil/software.
- Usar vetores identificados da V1 apenas como comparação de comportamento, sem copiar arquitetura V1 e sem promover resultado V1 a FACT.
- Cada UNKNOWN deve ter razão, impacto, teste/probe possível e decisão explícita: permanece fora do contrato ou exige pesquisa adicional.

**Atenção ao relatório Gemini:** as tabelas de WZ/Q/F3/F5 são hipóteses de trabalho e pistas de pesquisa, não contrato pronto para codificação. A afirmação sobre `EI` seguido de `DI` não deve ser descrita como “INT totalmente perdida”: o core não aceita INT enquanto desabilitado; a persistência da solicitação pertence à linha/dispositivo externo. A borda exata de SAMPLE/WAIT em INTACK deve ser confirmada diretamente no diagrama Zilog. A lista de campos de snapshot deve ser ajustada aos safe points reais.

Aceite E7:
- nenhuma transição implementada sem evidência e teste;
- todas as linhas exigidas classificadas;
- UNKNOWNs residuais explicitamente delimitados e não bloqueantes para o perfil admitido, ou mantidos como bloqueio;
- testes de regressão por família e rastreabilidade atualizada;
- aprovação formal do gate E7 documentada.

### Z80-10 — Contrato de RESET e estado inicial

**Estado: IN PROGRESS — PR #2146, branch `feat/z80-reset-v2-sms1-ntsc-20261226`.**

Contrato/API candidato para reset do processador e integração CPU/adapter/CHRONOS/dispositivos:
- valores documentados pelo fabricante;
- escolhas determinísticas do perfil de software SMS1 admitido;
- valores físicos não especificados que permanecem UNKNOWN;
- limpeza/cancelamento/fencing de transações e grants pendentes;
- consistência de IFF, modo de interrupção, HALT, EI delay, NMI latch e prefix state;
- snapshot antes/depois de reset e rejeição de estado incompatível.

Não assumir todos os registradores zerados nem copiar reset da V1 automaticamente.

Aceite: reset reproduzível, atômico e testado; contrato separa FACT físico de software-compatibility contract/OBSERVATION.

### Z80-11 — Modularização interna

**Estado: IN PROGRESS — primeira fatia CB decoder em PR de modularização.**

Depois dos bloqueadores funcionais:
- separar decoder BASE/CB/ED/DD/FD;
- separar execução de memória, I/O, ciclos internos e interrupções;
- separar snapshot/restore e testes por família;
- preservar API pública, contratos de ciclo e schema ou versioná-los explicitamente.

Não misturar refatoração mecânica com correções de semântica. Aceite: equivalência integral dos testes e traces antes/depois, sem regressões ou mudanças de contrato não declaradas.

### Z80-13 — BUSREQ/BUSACK e arbitragem de barramento

**Estado: NOT STARTED — requisito obrigatório identificado na fonte primária.**

Implementar:
- Entrada BUSREQ com semântica ativa-baixa e publicação causal pelo dispositivo/CHRONOS.
- Amostragem de BUSREQ na fronteira documentada do último clock de cada M-cycle.
- Resposta BUSACK e liberação de barramento para alta impedância nas linhas aplicáveis.
- Bloqueio de aceitação INT/NMI enquanto BUSREQ está ativo/bus grant concedido, conforme UM008011-0816.
- Retomada determinística após BUSREQ desassertado, sem perder transações, refresh ou estados suspensos.
- Snapshot/replay das fases de solicitação, concessão e retomada.

Testes: BUSREQ em cada classe de M-cycle; requisição durante INT/NMI pendentes; BUSREQ antes do boundary INT; duração variável do grant; snapshot durante bus grant; geração/owner stale; execução contínua versus particionada.

Aceite: BUSREQ/BUSACK implementado e testado para o contrato genérico Z80. O perfil SMS1 pode declarar a linha inativa por software contract, mas isso não substitui a implementação genérica.

### Z80-12 — E8: ZEXDOC, ZEXALL e validação ampliada

**Estado: BLOCKED até E7 fechado.**

Após E7:
- executar suites permitidas em ambiente controlado e com versões/hashes fixados;
- registrar comandos, ambiente, SHA, resultados completos e falhas;
- separar falhas de implementação, divergências documentadas/UNKNOWN e limitações do harness;
- corrigir divergências admitidas em PRs sequenciais, sem mascarar resultados;
- atualizar matriz e estado operacional.

Aceite: resultados avaliados, regressões cobertas e decisão explícita para cada falha. Não declarar PASS por execução parcial ou por suite ignorada.

## 5. Pesquisa Gemini — uso e limites

O relatório recebido em `Pesquisa Técnica — Fechamento Integral do Z80 (SUN Emulator V2).md` é fonte complementar. Ele é útil para orientar verificações de INTACK, IM0/1/2, WZ, Q, flags, prefixos e snapshots, mas não substitui:
- documentação primária ZiLOG;
- contratos e ADRs aprovados no repositório;
- observações de hardware com método reproduzível;
- testes discriminantes no código V2.

Antes de codificar as afirmações abaixo, validar a fonte original:
- bordas exatas de SAMPLE/COMMIT e WAIT em INTACK;
- ordenação dos sinais M1/IORQ e os dois TW automáticos;
- EI/DI e persistência da linha INT externa;
- latch NMI versus ponto de aceitação;
- comportamento IM0 com prefixos e instruções multi-byte;
- regras WZ/Q/F3/F5 por família;
- campos necessários em cada safe point de snapshot.

O relatório contém diagramas textuais resumidos; eles não devem ser usados como waveform normativo sem conferência com os diagramas oficiais. Toda conclusão deve carregar a classificação FACT/OBSERVATION/HYPOTHESIS/UNKNOWN e a referência exata.

## 6. Gates e validação

### Por PR funcional

Cada PR funcional deve conter:
- escopo mínimo e dependências;
- matriz opcode/estado atualizada;
- rastreabilidade requisito → código → teste → evidência;
- testes unitários e de integração discriminantes;
- ciclos, WAIT/TW, SAMPLE/COMMIT e snapshots pertinentes;
- execução contínua versus particionada/replay;
- casos negativos e fail-closed;
- documentação e estado operacional atualizados na mesma PR;
- SHA exato e status individual de cada workflow.

Classificar checks como PASS, FAIL, BLOCKED ou NOT RUN. SKIPPED nunca é PASS.

### Gates finais do Z80

Somente após todos os lotes integrados:
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --all-targets --locked`
- `cargo build --release --workspace --locked`
- `git diff --check`
- CI pós-merge no SHA resultante da main.

Os gates locais finais ficam adiados conforme a regra operacional durante a conclusão dos lotes; CI automatizado por PR continua obrigatório. ROM/BIOS locais e validação manual só entram quando o runtime SMS estiver executável e houver autorização explícita.

## 7. Quadro mestre de acompanhamento

Atualizar este quadro a cada marco funcional. Nunca marcar VALIDATED ou MERGED antes da evidência correspondente. Manter uma única PR funcional de produção aberta por vez; marcos validados são integrados por squash independentemente, e a PR seguinte parte da main atualizada.

| Etapa | Estado inicial | PR / SHA integrado | Critério de conclusão |
|---|---|---|---|
| Auditoria integral | MERGED | #2135 | Auditoria e backlog no repositório |
| 07A HALT/NMI | MERGED | #2136 / `31795e4fba643c3eaabe9406d5f1e48946dbf8eb` | NMI sai de HALT no T4 |
| 07B INT acceptance | MERGED | [PR #2138](https://github.com/leonardo201800478/SUN/pull/2138), merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717` | Aceitação, EI/DI, IFF, HALT, prioridade; CI/R4 PASS no HEAD `8254e254f46431cc236ddbafd946dc28b1bbf312` |
| 07C INTACK + T4 refresh tail | MERGED | PR #2138, merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717`; six-T model and adapter ledger close at T4; predecessor five-T superseded | T1/T2/TW1/TW2/T3 vector SAMPLE/T4 refresh; ledger terminal em T4; R atualizado em T4; WAIT T2/TW1/TW2; SMS1 IM1 capability preservada |
| 07D IM1 | MERGED | PR #2138, merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717` | 6T INTACK + T5 interno + push PC high/low; 13T software model, WAIT, ledger commit, SP wrap, snapshots; vetor `0038h` |
| 07D IM2 | MERGED | PR #2138, merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717` | Core genérico 19T; raw vector; stack high/low; table low/high; wrap FFFF→0000; WAIT; snapshots; SMS1 permanece IM1-only |
| 07E IM0 | PARTIAL — tested subset MERGED; closure PENDING | PR #2138, merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717` | Injected opcode, operand/prefix continuation, WAIT and SMS1 fail-closed cases; complete suspended-phase/prefix matrix remains for next PR |
| 08A snapshot composto | PARTIAL — bridge layer MERGED; full machine snapshot PENDING | PR #2138, merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717` | Bridge clock/CPU/adapter/pending-state round-trip; SMS memory/mapper, VDP, PSG/audio, device queues and replay cursor remain outside |
| 08B partition/replay baseline | PARTIAL — NOP partition case MERGED | PR #2138, merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717` | Snapshot/restore after each T-state equals uninterrupted NOP; broader memory/I/O/WAIT/INT/prefix/event replay pending |
| 09 E7 WZ/Q/flags | OPEN | — | Gate E7 formalmente fechado |
| 10 RESET contract | OPEN | — | Reset V2 explícito e testado |
| 11 modularização | DEFERRED | — | Refatoração sem mudança semântica |
| 12 E8 ZEXDOC/ZEXALL | BLOCKED | — | Só após E7; resultados avaliados |
| 13 BUSREQ/BUSACK | NOT STARTED | — | Arbitragem, alta impedância, bloqueio INT/NMI e replay |

## 8. Estado desta PR documental

- **OPEN:** esta PR permanece aberta enquanto houver etapas do Z80 não concluídas; não é uma PR funcional e não bloqueia a integração de marcos funcionais independentes.
- **PR funcional #2138:** MERGED por squash em `99c3c852d6a0a90efd4504c0986c24ca64edd717`; HEAD validado `8254e254f46431cc236ddbafd946dc28b1bbf312`.
- **Próximo marco funcional:** fechar 07E IM0 em uma nova PR criada a partir da main atualizada.
- **Política:** uma única PR funcional aberta por vez; concluir, validar e integrar um marco antes de abrir o próximo. Não manter PR monolítica nem empilhar entregas.
- **Atualização obrigatória:** cada marco registra SHA, CI, testes, evidência, limitações e estado IMPLEMENTED/VALIDATED/MERGED/PENDING/BLOCKED.
- **Condição de encerramento desta PR documental:** todos os itens obrigatórios concluídos, E7 fechado, E8 executado/avaliado, gates finais aplicáveis PASS e estado operacional reconciliado.

## 9. Referências internas

- PR #2135 — auditoria integral Z80.
- PR #2136 — saída de HALT por NMI em T4.
- `docs/z80/Z80_FULL_AUDIT_20261226.md` — auditoria, achados, evidências, backlog e plano técnico anterior.
- `docs/z80/Z80_CHRONOS_INTEGRATION_CONTRACT.md` — ownership temporal, IRQ/NMI, WAIT e integração.
- `docs/z80/Z80_INT_001_INTEGRATION_PLAN.md` e `Z80_INT_002A_DEADLINE_CAUSALITY_AUDIT.md` — histórico de interrupção/bridge; considerar o código e aditivos mais recentes.
- `docs/z80/Z80_OPCODE_MATRIX_20261225.md` e TSV associada — inventário de opcodes a reconciliar.
- `docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md` — validação proporcional ao risco.
- ZiLOG, *Z80 CPU User Manual*, UM008011-0816 — fonte primária para arquitetura, interrupções e ciclos.
- Pesquisa Gemini — fonte secundária complementar, com incertezas preservadas.

---

**Declaração de status:** este documento é um plano, não evidência de implementação. A CPU Z80 não está declarada completa. O encerramento desta PR depende de trabalho efetivo, validação e integração de todas as etapas listadas.

## Execução iniciada — Z80-07B (26/12/2026)

- PR funcional #2138 aberta na branch `feat/z80-07b-int-acceptance-20261226`, baseada em main `31795e4fba643c3eaabe9406d5f1e48946dbf8eb`.
- 07B VALIDATED no SHA `5f890dc77e82b02f19471787fa1814f49ad5d4bd`: SUN V2 CI `51975789151` SUCCESS; R4 `51975789109` SUCCESS. O SHA anterior `5edc378...` falhou em 3 testes e fixture, corrigidos antes da validação final.
- A implementação funcional e todas as etapas subsequentes permanecem na mesma branch/PR #2138, com commits incrementais. Contrato 07C criado em `docs/z80/Z80_INTACK_004_BUS_CONTRACT.md` (commit `9b4e87cbd48341708759651fb1c147fcf146790e`).
- PR #2138 foi MERGED como primeiro marco funcional; a próxima PR funcional deverá fechar 07E IM0.
- PR documental #2137 permanece OPEN para acompanhar os marcos restantes.


## Atualização de execução — 07C INTACK (26/12/2026, revisão do SHA)

- HEAD funcional anterior auditado: `b5c54933a6d9228065f7c43e37bb8352d153010c`.
- R4 bus adversarial probes: run `51981232450` — PASS.
- SUN V2 CI: run `51981232424` — FAIL. A falha real está em `sun-sms-machine`: teste `sms1_profile_executes_im1_intack_without_clearing_external_int_level`, que terminou com `BlockUnresolved { UnmappedMemory { address: 0x0100 } }` (123 testes passaram; 1 falhou). O teste inicializava PC em `0x0100`, mas fornecia fixture de ROM de apenas um byte (`vec![0x00]`), logo o segundo fetch não tinha backing mapeado. O título/registro anterior que dizia que a fixture havia sido movida para RAM `0xC000` não correspondia ao código efetivo no HEAD: o teste ainda continha PC `0x0100`.
- Correção aplicada na mesma PR #2138: commit `fc892bc01885f8f5c758659b4ae8cd9e2394f973`, alterando apenas o PC inicial desse teste para `0x0000`, endereço coberto pelo byte de cartridge já fornecido pela fixture. Não altera contratos de produção nem relaxa fail-closed.
- O SHA corrigido possui SUN V2 CI `51981907754` SUCCESS e R4 `51981907748` SUCCESS. 07C está VALIDATED, não mergeado. Os passos condicionais de fmt/Clippy/release marcados SKIPPED não contam como PASS.
- Próxima etapa: 07E — implementar IM0 e opcode injetado na mesma PR #2138. Nenhuma ROM/BIOS será usada.


**Documentação integrada na PR funcional #2138:** commit f967faf24408a71b692c67a9c381fb8620737a95 atualiza README, PROJECT_INSTRUCTIONS, WORK_STATE, ROADMAP, OPERATIONAL_STATE, crates/z80-core/README e contratos CHRONOS/INTACK para IM2 e snapshot v46. CI do checkpoint documental 51992249460 SUCCESS; workspace, componentes, Linux A08-5, R3, docs hygiene e Rust quality SUCCESS. R4 51992249452 SUCCESS. Release build e jobs condicionais SKIPPED não são PASS.

## V1 compatibility baseline and performance evidence — owner clarification (26/12/2026)

**OBSERVATION reported by the project owner; not an independently reproduced benchmark:**

- SUN V1 ran multiple commercial games satisfactorily; some games were completed from beginning to end without observed bugs.
- This practical compatibility experience covered the Z80, VDP and PSG together. Their V1 behavior is therefore a high-priority compatibility reference for V2. Porting must preserve observed behavior unless a specific, evidenced defect or an explicit V2 contract requires a change.
- V1 had a broad raw-performance deficiency across the project. The dominant bottleneck was never isolated through conclusive profiling; it may have been in any subsystem or in their interaction.
- Enabling FM/YM2413 pushed the already marginal overall performance beyond the usable limit, preventing meaningful end-to-end FM validation. This does **not** establish FM as the original or dominant bottleneck, and does **not** establish FM incompatibility.
- Do not infer subsystem cost from the point at which the whole system became unusable. V2 performance work must use subsystem-level profiling and representative end-to-end workloads before assigning bottleneck ownership.

**Implementation consequences:**

1. Treat V1 as a behavioral compatibility oracle for demonstrated Z80/VDP/PSG gameplay, not as a physical cycle-accuracy oracle or an architectural template.
2. In any V1/V2 behavioral discrepancy, first investigate whether V2 lost behavior already demonstrated by V1; then classify the difference using FACT, OBSERVATION, HYPOTHESIS/INFERENCE or UNKNOWN.
3. Improve computational cost without changing emulated results arbitrarily. CHRONOS remains the sole temporal authority; no JIT, frame skipping or timing shortcuts.
4. Profile Z80, VDP, PSG, FM, bus, CHRONOS, allocation and presentation independently and together before attributing a performance bottleneck.
5. FM requires its own implementation and validation. V1's performance-limited FM experience is inconclusive for both compatibility and isolated FM performance.

This clarification changes the prioritization of compatibility evidence; it does not waive opcode-family tests, temporal contracts, snapshot/replay invariance, E7 closure or any final validation gate.

## Z80-07E — IM0 injected-opcode continuation (26/12/2026)

**Functional candidate:** PR #2138, HEAD `f3e45f8652cbe68a9a50baf632e275a4602652d4` — OPEN/Draft, not merged.

**IMPLEMENTED candidate:**
- The six-T INTACK path samples and preserves the raw device byte for IM0.
- At T4, the byte is passed into the existing M1 T4 decoder with `advance_pc = false`; no normal memory opcode fetch is performed for the injected byte.
- The existing decoder then determines whether subsequent bytes are fetched from memory. The current implementation allocates a continuation transaction ID and preserves PC for the injected byte.
- SMS1 remains IM1-only. Its software-compatibility capability does not authorize IM0; the generic IM0 path must not be used to widen SMS1 device authorization.

**Tests added, awaiting exact-HEAD CI:**
- Injected NOP: PC remains unchanged and R increments once for INTACK.
- Injected `LD A,n`: the next memory read is directed at the original PC, proving that the injected opcode did not consume a memory byte.
- Injected `ED` prefix: the terminal opcode is fetched from memory and decoded through the existing ED path; R accounts for INTACK and the subsequent M1.

**VALIDATED: PENDING.** The earlier candidate CI failed before Rust tests ran because `git diff --check` found trailing whitespace in `crates/z80-core/src/lib.rs`. That whitespace was removed. R4 probes passed on the latest candidate; SUN V2 CI for exact HEAD `f3e45f8652cbe68a9a50baf632e275a4602652d4` is queued at this documentation checkpoint. Do not mark 07E VALIDATED until the exact-HEAD Rust jobs pass.

**Remaining 07E coverage before closure:** operand bytes must be executed end-to-end (not only address-checked); prefix classes CB/DD/FD and mixed/repeated prefix behavior need discriminating tests; snapshot/restore at each suspended continuation and WAIT/transaction behavior must be verified; unsupported or unauthorized device paths must remain fail-closed. Any unresolved behavior remains UNKNOWN rather than being inferred from the generic decoder.

### 07E candidate checkpoint correction — 26/12/2026

- Latest functional HEAD at this documentation update: `a00a7893533b2c55a2e974ec146b751a9d6cccf1` on PR #2138.
- The three IM0 tests listed above are present on this HEAD. The preceding candidate `f3e45f8652cbe68a9a50baf632e275a4602652d4` was not validated: its CI stopped at `git diff --check` because the test file had an extra blank line at EOF. The file ending was normalized in `a00a789...`.
- Latest exact-HEAD SUN V2 CI run: `51997343967` — QUEUED at this checkpoint. R4 run: `51997344041` — IN PROGRESS. No Rust test, fmt or Clippy result is claimed from these queued jobs.
- Status remains **IMPLEMENTED candidate / VALIDATED PENDING / MERGED NO**. Further 07E work remains mandatory: execute operand continuation end-to-end, cover CB/DD/FD and repeated/mixed prefixes, verify suspended snapshot/restore and WAIT, and test fail-closed behavior outside authorized device profiles.

### 07E progress — expanded IM0 continuation coverage (26/12/2026)

Functional PR #2138 remains OPEN/Draft. Current candidate HEAD: `c849d13eee65fbfb1c04cc9ec8145ab14e629476`.

The preceding exact HEAD `a00a7893533b2c55a2e974ec146b751a9d6cccf1` passed its applicable CI:
- Windows targeted SMS component regression: PASS; Z80 core 200 unit tests, opcode matrix 4 tests, workload fixture 8 tests, plus VDP/PSG/memory/bridge/machine packages. The three initial IM0 tests passed.
- Windows Rust workspace regression: PASS.
- Linux A08-5 canonical byte/digest regression: PASS.
- Documentation patch hygiene and R3 exact-SHA source package: PASS.
- R4 bus adversarial probes: PASS.
- Release build was SKIPPED (not counted as PASS).

The next candidate adds discriminating IM0 continuation tests:
- `LD A,n` now completes the operand memory-read cycle, restores the CPU snapshot between T-states, and asserts the loaded value, PC advancement and unchanged single INTACK refresh increment.
- Injected `CB` prefix fetches its terminal opcode from memory and executes `RLC B`.
- Injected `DD` and `FD` prefixes fetch `JP (IX)/(IY)` from memory and select the correct index register.
- Injected `DD` followed by memory-fetched `FD` proves the last index prefix takes precedence.

An intermediate candidate `12cb35311f75ff3ef71283cf8b06c35ae6bdc547` failed only the patch-hygiene step because the appended test file had an extra blank line at EOF; Rust tests did not run on that SHA. The EOF whitespace was removed in `c849d13...`. Exact-HEAD CI for `c849d13...` is now the validation authority; do not transfer results from earlier SHAs.

**Status:** IMPLEMENTED candidate / VALIDATED PENDING / MERGED NO. Remaining before 07E closure: RST and multi-byte control-flow instruction behavior from injected opcode, WAIT and snapshot/restore across every suspended continuation, prefix edge cases (including ED/CB/index combinations), and fail-closed integration outside explicitly authorized device profiles. SMS1 remains IM1-only; generic core IM0 coverage does not widen SMS1 authorization.

### 07E exact-HEAD checkpoint — 26/12/2026

Functional candidate now under validation: `e5b32e16e3446683ce72d3c0212f5cea1cb53c86` on PR #2138.

The previous candidate `df02f26924921315de9733be1026801e8df96962` compiled the expanded prefix tests, and five of the six IM0 tests passed, including injected CB, ED, DD/FD and repeated index-prefix cases. The remaining immediate-operand test exposed an owner/generation mismatch in its test fixture: the continuation memory read belongs to the same bus owner/generation as the originating INTACK transaction. The test now uses the corresponding transaction key for WAIT and data samples, and restores the snapshot between T-states.

This is a test-fixture correction, not evidence of a production decoder defect. The latest candidate's exact-HEAD CI has not completed; 07E remains **IMPLEMENTED candidate / VALIDATED PENDING / MERGED NO**. Release build remains skipped in the applicable CI path and is not counted as PASS.

### 07E validation checkpoint — tested subset PASS (26/12/2026)

**Exact functional HEAD:** `e5b32e16e3446683ce72d3c0212f5cea1cb53c86` — PR #2138 OPEN/Draft; not merged.

**Validated subset on this exact HEAD:**
- Injected NOP: PC unchanged; INTACK refresh increment occurs once.
- Injected `LD A,n`: operand read begins at the original PC, uses the INTACK owner/generation, survives snapshot restore between T-states, loads the operand and advances PC once.
- Injected `CB`: terminal opcode fetched from memory and `RLC B` executed.
- Injected `ED`: terminal opcode fetched from memory and decoded by the ED path.
- Injected `DD` and `FD`: terminal `JP (IX)/(IY)` fetched from memory and dispatched through the correct index register.
- Injected `DD` followed by memory-fetched `FD`: last-prefix precedence verified.

**Exact-HEAD validation:**
- Windows targeted SMS component regression: PASS. `sun-z80-core`: 203 unit tests passed; opcode matrix: 4 passed; workload fixture: 8 passed. VDP, PSG, SMS memory, CHRONOS bridge and SMS machine package tests also passed.
- Windows Rust workspace regression: PASS.
- Linux A08-5 canonical byte/digest regression: PASS.
- Documentation patch hygiene: PASS.
- R3 exact-SHA source package: PASS.
- R4 bus adversarial probes: PASS.
- Release build: SKIPPED (not counted as PASS).
- Format and Clippy substeps in the selective component/workspace jobs: SKIPPED (not counted as PASS); full final gates remain deferred until the Z80 batch is complete, as operationally directed.
- Rust quality and unit regression status: PASS (`160787656903`) on the exact functional SHA.

**Scope decision:** The cases above are validated; 07E is not closed. Remaining: injected RST with stack return address/vector verification; injected multi-byte control-flow instruction(s) end-to-end; WAIT assertion/release and snapshot/restore at every suspended continuation; remaining mixed-prefix edge cases; explicit proof that generic IM0 does not widen SMS1 IM1-only authorization. Keep these as pending until tests and exact-HEAD CI pass.

**Status:** IMPLEMENTED + VALIDATED for the listed subset / 07E closure PENDING / MERGED NO.

Exact-HEAD CI for `e5b32e16e3446683ce72d3c0212f5cea1cb53c86` completed successfully: SUN V2 CI run `52002781276` SUCCESS and R4 bus adversarial probes run `52002781298` SUCCESS. Rust quality/unit regression status `160787656903` also completed SUCCESS. This validates the listed IM0 subset on this SHA; it does not close the remaining 07E coverage items.

### 07E next discriminating batch — RST and waited control flow (26/12/2026)

New functional candidate: `069cd00e99cd9d7b76d9abe98da2d8aed3e17a0a` on PR #2138; exact-HEAD CI pending at this checkpoint.

Added:
- Injected `RST 08h` (`0xCF`): completes the internal T-state, pushes the original PC high/low to the stack using the INTACK transaction lineage, and jumps to the device-selected vector `0008h`.
- Injected `JP nn` (`0xC3`): fetches both little-endian target bytes starting at the original PC; the low-byte read is held for two WAIT T-states; snapshot/restore is performed at every continuation T-state; the target PC is committed only after the high byte is sampled.

These tests extend the previously validated subset; they do not yet make the new candidate VALIDATED. The prior exact SHA `e5b32e16e3446683ce72d3c0212f5cea1cb53c86` remains validated for its listed subset with SUN V2 CI and R4 SUCCESS. The new SHA must pass its own targeted Z80 tests and exact-HEAD CI before these two cases are promoted to VALIDATED.

### 07E exact-HEAD validation — RST/JP batch PASS (26/12/2026)

Functional PR #2138 HEAD `069cd00e99cd9d7b76d9abe98da2d8aed3e17a0a` passed the applicable validation:
- R4 bus adversarial probes: PASS (`52003238450`).
- Change-impact classification and `git diff --check`: PASS.
- Windows targeted SMS component regression: PASS. `sun-z80-core`: 205 unit tests; opcode matrix: 4 tests; workload fixture: 8 tests. VDP, PSG, SMS memory, CHRONOS bridge and SMS machine package tests: PASS.
- Windows Rust workspace regression: PASS.
- Linux A08-5 canonical byte/digest regression: PASS.
- Documentation patch hygiene and R3 exact-SHA source package: PASS.
- Rust quality/unit status publisher: QUEUED at this checkpoint.
- Release build, fmt and Clippy selective substeps: SKIPPED; not counted as PASS.

All eight IM0-specific tests passed on this SHA: injected NOP; injected `LD A,n` operand continuation; injected `RST 08h`; injected waited `JP nn`; injected CB and ED; injected DD and FD; repeated DD→FD precedence. The JP low operand is held through two WAIT T-states and snapshot/restore is exercised at every memory-read T-state. RST verifies the original return PC stack bytes and device-selected vector.

**Status:** IMPLEMENTED + VALIDATED for the tested subset / 07E closure PENDING / MERGED NO. Remaining: exhaustive suspended-phase snapshot/restore and WAIT boundary matrix; mixed/repeated prefix edge combinations not yet covered; explicit negative integration proving unauthorized/unknown devices cannot activate IM0; final audit of INTACK→prefix/operand transaction identity and refresh invariants. SMS1 remains IM1-only.

### 07E SMS1 authorization boundary regression — pending exact-HEAD validation (26/12/2026)

Functional candidate: `7fcc1ec58ab14b12e882e534395365711e7705ef` on PR #2138.

Added an SMS machine integration regression for the compatibility profile `SMS1_NTSC_JAPAN`: after an external INT is accepted while the CPU is configured for IM0, the machine must return `BlockUnresolved(InterruptAcknowledgeAuthorizationMissing)` at INTACK T1, before CHRONOS grants a T-state. The test asserts virtual time and the complete CPU snapshot remain unchanged and the pending action remains IM0 INTACK T1.

This is an explicit negative authorization test. It does not authorize IM0 for SMS1; the SMS1 software compatibility capability remains IM1-only. Generic Z80 core IM0 behavior remains separate from the admitted SMS1 device profile.

The new functional SHA must pass the exact-HEAD SMS machine, Z80 and workspace tests before this negative integration case is marked VALIDATED.

### 07E SMS1 fail-closed integration — exact-HEAD test PASS (26/12/2026)

Functional PR #2138 HEAD `7fcc1ec58ab14b12e882e534395365711e7705ef` passed:
- R4 bus adversarial probes: PASS (`52003623426`).
- Windows targeted SMS component regression: PASS. Z80 core: 205 tests; opcode matrix: 4; workload fixture: 8; SMS machine: 125 tests. The new `sms1_profile_blocks_im0_intack_before_chronos_grant_without_mutation` test passed.
- Windows Rust workspace regression: PASS.
- Linux A08-5 canonical byte/digest regression: PASS.
- Documentation patch hygiene and R3 exact-SHA source package: PASS.
- Rust quality/unit status publisher: QUEUED at this checkpoint.
- Release build, fmt and Clippy selective substeps: SKIPPED; not counted as PASS.

The new SMS1 integration test raises the INT line with CPU IM0 selected, reaches INTACK T1, and verifies that the SMS1 compatibility profile returns `InterruptAcknowledgeAuthorizationMissing` before CHRONOS grants time. It asserts both the CPU snapshot and virtual machine time are unchanged, and the blocked action remains IM0 INTACK T1. This is negative evidence of fail-closed enforcement; it does not authorize IM0 on SMS1.

**Status:** IMPLEMENTED + VALIDATED for the tested subset / 07E closure PENDING / MERGED NO. Remaining: complete snapshot/restore and WAIT edge matrix for all suspended IM0 continuations; broaden mixed/repeated prefix combinations; final review of IM0 generic authorization semantics outside SMS1; and reconcile the full opcode matrix before E7 closure.

### 07E mixed-prefix continuation batch — pending exact-HEAD validation (26/12/2026)

New functional candidate: `0c7b3ffc6776a35539913f2221954534fa2a9482` on PR #2138.

Expanded mixed-prefix tests:
- Both repeated index-prefix orders are now exercised: injected `DD` then memory `FD` selects IY; injected `FD` then memory `DD` selects IX.
- Injected `DD` followed by memory-fetched `ED 44` verifies ED overrides the pending index prefix and executes NEG, rather than decoding the terminal opcode as an indexed instruction.

The previous exact HEAD `7fcc1ec58ab14b12e882e534395365711e7705ef` passed the SMS1 IM0 fail-closed integration test and all applicable validation. The new mixed-prefix cases remain IMPLEMENTED candidate / VALIDATED PENDING until CI for `0c7b3...` completes.

### 07E mixed-prefix validation — exact-HEAD PASS (26/12/2026)

Functional PR #2138 HEAD `0c7b3ffc6776a35539913f2221954534fa2a9482` passed:
- R4 bus adversarial probes: PASS (`52003969876`).
- Windows targeted SMS component regression: PASS. Z80 core: 206 unit tests; opcode matrix: 4; workload fixture: 8; SMS machine: 125 tests. All nine IM0-specific tests passed.
- Windows Rust workspace regression: PASS.
- Linux A08-5 canonical byte/digest regression: PASS.
- Documentation patch hygiene and R3 exact-SHA source package: PASS.
- Rust quality and unit regression: PASS.
- Release build, fmt and Clippy selective substeps: SKIPPED; not counted as PASS.

The ninth IM0-specific test verifies both DD→FD and FD→DD replacement order, plus injected DD overridden by memory-fetched ED 44 (NEG). The final A register, PC and refresh register are asserted.

**Status:** IMPLEMENTED + VALIDATED for the listed subset / 07E closure PENDING / MERGED NO. Remaining work is to exercise indexed-CB continuation from an injected index prefix, close the full WAIT/snapshot matrix for every suspended IM0 continuation, and audit the generic authorization boundary separately from SMS1's negative test.

### 07E indexed-CB continuation from injected DD — pending exact-HEAD validation (26/12/2026)

Functional candidate: `08b9342f8c51188745bc89c9d41ba5d83d6d773b` on PR #2138.

Added a full `DD CB d op` continuation case with DD supplied by INTACK:
- CB prefix is fetched from memory at the original PC.
- Displacement and indexed-CB subopcode are fetched from the next two memory addresses, using the same INTACK transaction owner/generation.
- The indexed effective read uses IX plus signed displacement, followed by the indexed-CB internal T-states and memory write.
- Snapshot/restore is exercised at every memory-read and internal continuation T-state.
- Final PC, R, IX, WZ, effective address and transformed memory byte are asserted.

The previous exact HEAD `0c7b3ffc6776a35539913f2221954534fa2a9482` passed its listed tests and applicable CI, including Rust quality/unit regression. The new indexed-CB case remains IMPLEMENTED candidate / VALIDATED PENDING until exact-HEAD CI completes.

### 07E injected indexed-CB continuation — targeted tests PASS (26/12/2026)

Functional PR #2138 exact HEAD `08b9342f8c51188745bc89c9d41ba5d83d6d773b`:
- R4 bus adversarial probes: PASS (`52004341405`).
- Windows targeted SMS component regression: PASS. Z80 core: 207 unit tests; opcode matrix: 4; workload fixture: 8; SMS machine: 125 tests. Ten IM0-specific tests passed, including `im0_injected_index_prefix_continues_through_memory_fetched_indexed_cb`.
- Linux A08-5 canonical byte/digest regression: PASS.
- Documentation patch hygiene and R3 exact-SHA source package: PASS.
- Windows Rust workspace regression: PASS.
- Rust quality and unit regression: PASS.
- Release build, fmt and Clippy selective substeps: SKIPPED; not counted as PASS.

The new `DD CB d op` test supplies DD through INTACK, fetches CB from memory, then reads displacement and terminal subopcode from memory, executes the indexed effective read/internal T-states/write, and asserts PC, R, IX, WZ and memory result. Snapshot/restore is exercised at each suspended memory/internal continuation.

**Status:** IMPLEMENTED + VALIDATED for the ten listed IM0 cases / 07E closure PENDING / MERGED NO. Remaining: audit snapshot/replay equivalence across all suspended IM0 states; check INTACK WAIT asserted/released boundaries; review generic IM0 authorization separately from SMS1 fail-closed behavior; reconcile final opcode/prefix matrix before E7 closure.

Exact-HEAD SUN V2 CI run `52004341388` completed SUCCESS on `08b9342f8c51188745bc89c9d41ba5d83d6d773b`; R4 run `52004341405` also completed SUCCESS. Rust quality/unit regression job `160792605286` completed SUCCESS. All eleven listed IM0 cases are validated on this exact SHA. Release build, fmt and Clippy remain SKIPPED in the selective workflow and are not counted as PASS.

### 07E INTACK WAIT continuation — pending exact-HEAD validation (26/12/2026)

Functional candidate: `fc697bc3be85fadc211ed90bc843151458e06d1e` on PR #2138.

Added an IM0-specific INTACK test with two WAIT extension states. The test restores the Z80 snapshot after each suspended INTACK T-state, then verifies the injected NOP reaches the instruction boundary, PC remains unchanged, and refresh R increments exactly once. This supplements the already validated WAIT test on the subsequent `JP nn` operand read.

The previous exact HEAD `08b9342f8c51188745bc89c9d41ba5d83d6d773b` passed all ten IM0 tests, including injected indexed-CB continuation, plus targeted package and workspace regression. The new INTACK WAIT case remains pending until exact-HEAD CI completes.

### 07E INTACK WAIT exact-HEAD test results (26/12/2026)

Functional HEAD `fc697bc3be85fadc211ed90bc843151458e06d1e`:
- R4 bus adversarial probes: PASS (`52004735872`).
- Windows targeted SMS component regression: PASS; Z80 core 208 tests, opcode matrix 4, workload fixture 8, SMS machine 125 tests.
- All eleven IM0-specific tests passed, including two INTACK WAIT extension states with snapshot restore after each suspended T-state.
- Windows Rust workspace regression: PASS.
- Linux A08-5, documentation hygiene and R3 exact-SHA package: PASS.
- Rust quality and unit regression: PASS (`160793766885`) on the exact functional SHA.
- Release build, fmt and Clippy selective substeps: SKIPPED; not counted as PASS.

**Status:** IMPLEMENTED + VALIDATED for eleven IM0 cases / 07E closure PENDING / MERGED NO. Snapshot/replay partition equivalence remains a distinct next gate (08A/08B), not inferred from the per-T-state restore tests.

## Z80-08A — bridge-level composite snapshot (partial scope; pending validation)

Functional candidate: `7c2b4af510c9762afdeea2236bd81920b89fb503` on PR #2138.

Implemented candidate API in `z80-chronos-bridge`:
- Versioned opaque `Z80ChronosBridgeSnapshot` captures the common `ClockDomainSnapshot`, `Z80Snapshot`, `Z80BusAdapterSnapshot`, next grant ID, pending grant, pending `AdvancePlan`, pending endpoint (including retained opaque device authorizations), identity-validation state and faulted state.
- Restore reconstructs all three owned participants before publishing a bridge and validates schema, CPU/adapter owner+generation, pending grant/plan pairing, grant/action/time consistency, endpoint/action/time consistency, and pending adapter transaction identity/operation.
- Invalid or mismatched snapshots fail closed as `SnapshotIncompatible`; the source bridge is never mutated.
- Snapshot explicitly documents its boundary: it is a **bridge-level CPU+adapter+clock snapshot**, not a complete SMS machine/BUS-A06 snapshot. SMS memory, mapper, VDP, PSG, external device event sources and owner-level replay log/cursor remain outside this payload and must be composed by the machine owner.

Added tests for idle round-trip, in-flight T-state grant with adapter transaction, pending adapter transaction between T-states, retained endpoint without double clock advancement, and rejection of wrong schema/mismatched identity/inconsistent grant-plan state.

The first exact-HEAD CI attempt (`263599c6244df5e37903121d02d0a302f824f2cd`) failed at Rust compilation because the `IoReadPins` and `IoWritePins` variants were combined in one pattern arm despite being distinct types. This was corrected by separate match arms in `7c2b4af...`. The corrected candidate remains **IMPLEMENTED / VALIDATED PENDING** until its exact-HEAD CI completes. Do not mark BUS-A06 or a full machine snapshot closed from this bridge-local work.

### 08A compile correction — snapshot version test visibility (26/12/2026)

The first bridge-snapshot candidate `263599c6244df5e37903121d02d0a302f824f2cd` exposed an I/O pin-type mismatch, corrected in `7c2b4af...`. The next CI run compiled the library and all dependent SMS packages but the bridge test module failed because it referenced the private snapshot-version constant without importing it. The test now asserts the public version value and uses a mismatched literal to verify rejection.

Corrected candidate: `d4ae207a9f9012e94ad1655e7549f3673741951b`; exact-HEAD CI pending. The prior failures are test/compiler integration issues; no bridge snapshot behavior is marked VALIDATED yet.

### 08A snapshot restore cross-ledger correction — pending exact-HEAD validation

The previous candidate `d4ae207a9f9012e94ad1655e7549f3673741951b` compiled, but three bridge snapshot round-trip tests failed with `SnapshotIncompatible`. The failures exposed two incorrect validation assumptions:
- A bridge snapshot taken before `begin_instruction` legitimately contains `Z80ExecutionSnapshot::Ready`; restore must accept the idle state when no grant, endpoint or adapter transaction is pending.
- An M1 action is recorded by the adapter as `BusOperation::OpcodeFetch`, not `MemoryRead`; the snapshot cross-ledger check now distinguishes these operations.

Corrected candidate: `c3752fc2bb5cb38f1591fb77ebe771812700d7cb`. Exact-HEAD CI pending. The endpoint snapshot and corrupted-snapshot tests passed on the preceding candidate; idle/pending-grant/pending-adapter round trips must pass on this corrected SHA before the bridge snapshot is promoted.

### 08A snapshot test harness compile correction (26/12/2026)

Candidate `c3752fc2bb5cb38f1591fb77ebe771812700d7cb` reached the targeted build but the temporary component-isolation assertion in the test module referenced `Z80BusAdapter` without qualifying the type. This is now fully qualified through `sun_z80_bus_adapter::Z80BusAdapter`.

Corrected candidate: `4cd85048659d40d36d897ccb6999915fa9263514`; exact-HEAD CI pending. The bridge snapshot round-trip tests have not yet passed on a complete exact SHA.

### 08A bridge-owned composite snapshot — implementation candidate (26/12/2026)

Functional PR #2138 HEAD `4cd85048659d40d36d897ccb6999915fa9263514` adds a versioned `Z80ChronosBridgeSnapshot` containing:
- exact `ClockDomainSnapshot`;
- `Z80Snapshot` and `Z80BusAdapterSnapshot`;
- next grant identity, pending T-state grant and matching advance plan;
- pending endpoint/action and bridge identity/fault state.

Restore reconstructs participants before returning a new bridge and rejects schema mismatch, inconsistent grant/plan pairing, endpoint overlap, owner/generation mismatch, transaction/action mismatch, and operation mismatch. Quiescent `Execution::Ready` is allowed without demanding a nonexistent next CPU action. M1 maps to the adapter's `OpcodeFetch` ledger operation, not `MemoryRead`.

Discriminating bridge tests cover idle round-trip, pending grant, between-T-state adapter transaction, retained endpoint without double-advancing CHRONOS, and corrupted snapshot identity/version. A first CI attempt exposed a test-only import qualification error; the test now uses the fully qualified adapter type. Exact-HEAD targeted Windows SMS component regression for `4cd85048659d40d36d897ccb6999915fa9263514`: PASS. Z80 core 208 tests; bridge package 22 tests; SMS memory 37 unit + 20 integration tests; SMS integration package 125 tests; VDP and PSG package tests also PASS. R4 adversarial probes, Linux A08-5 canonical byte/digest regression, documentation patch hygiene and R3 source package: PASS. Windows Rust workspace regression: PASS. Rust quality/unit regression: QUEUED at this checkpoint. Release build, fmt and Clippy are SKIPPED by this selective workflow and are not counted as PASS. Do not mark 08A VALIDATED until workspace regression and the full machine-composition obligations pass.

**Scope boundary:** this is the bridge-owned CPU/adapter/clock snapshot layer, not yet a complete SMS machine snapshot. Memory/mapper, VDP, PSG/audio, interrupt sources, device event queues and replay cursor remain external owner responsibilities. 08A overall remains PENDING until the machine composition and participant cross-invariants are covered.

### 08A bridge-level composite snapshot — targeted PASS (26/12/2026)

Functional PR #2138 exact HEAD `4cd85048659d40d36d897ccb6999915fa9263514` passed the targeted component regression:
- Z80 core: 208 tests; opcode matrix: 4; workload fixture: 8.
- CHRONOS bridge: 22 tests, including all five new snapshot cases: idle round-trip, pending T-state grant, pending adapter transaction between T-states, retained endpoint without double clock advancement, and rejection of wrong version/identity/inconsistent grant-plan state.
- SMS machine: 125 tests.
- VDP, PSG and SMS memory packages: PASS.
- R4 bus probes: PASS.
- Windows Rust workspace regression: IN PROGRESS at this checkpoint.
- Rust quality/unit regression: pending.
- Release build, fmt and Clippy selective substeps: SKIPPED; not counted as PASS.

The idle snapshot now restores `Z80ExecutionSnapshot::Ready`; M1 transactions are checked against the adapter's actual `OpcodeFetch` ledger operation. The snapshot round-trip tests pass on this SHA.

**08A scope boundary remains explicit:** this is a Z80 CHRONOS bridge snapshot (clock + CPU + bus adapter + bridge-owned pending state), not a full SMS machine/BUS-A06 snapshot. It does not include external memory, mapper, VDP, PSG, interrupt/event sources owned by devices, or a replay log/cursor. Do not mark the full machine snapshot contract closed from this bridge-level payload alone.

The exact-HEAD Windows Rust workspace regression for `4cd85048659d40d36d897ccb6999915fa9263514` has now completed PASS (run `52006813159`). Rust quality/unit regression is queued as job `160800433834`; final run conclusion is still pending.

Exact-HEAD validation for bridge snapshot candidate `4cd85048659d40d36d897ccb6999915fa9263514` completed:
- SUN V2 CI run `52006813159`: SUCCESS.
- R4 bus adversarial probes run `52006813186`: SUCCESS.
- Windows targeted component tests: PASS (Z80 208, opcode matrix 4, workload fixture 8, bridge 22, SMS machine 125; VDP/PSG/SMS memory packages passed).
- Windows Rust workspace regression: PASS.
- Linux A08-5 canonical byte/digest regression: PASS.
- R3 exact-SHA source package and documentation patch hygiene: PASS.
- Rust quality/unit regression: PASS (`160800433834`).
- Release build, fmt and Clippy selective substeps: SKIPPED; not counted as PASS.

**08A bridge-level scope status:** IMPLEMENTED + VALIDATED for the captured bridge-owned participant set. Full machine/BUS-A06 snapshot remains OPEN because external device state and replay log/cursor are intentionally not part of this API.

### 08B T-state partition/replay equivalence — initial discriminating case added (26/12/2026)

Functional PR #2138 adds `bridge_snapshot_restore_preserves_tstate_partition_for_nop`: an uninterrupted NOP execution is compared against a second execution restored from the composed bridge snapshot after each of its four M1 T-states. The test compares the complete bridge snapshot after every cut and again after instruction-boundary acknowledgement. This is a targeted deterministic partition-equivalence case, not yet proof for all instruction families or external SMS devices.

Candidate SHA: `4f853061eda378da2d95f937979dceaab6163214`. Exact-HEAD validation pending. Broader 08B coverage remains required for memory/I/O transactions, WAIT, INT/IM0, prefix continuation, device event ordering, and owner-level replay cursor.

### 08A endpoint plus active adapter ledger — pending exact-HEAD validation

New functional candidate: `9bcc4d924c8080b7578ac6b71c3c619a72fb147f`.

Added a stronger causal-cut test where an external deadline stops the bridge at M1 T3 while the same M1 opcode-fetch transaction remains open in the bus adapter. The snapshot must preserve both the pending endpoint and active adapter ledger; restore must release the retained edge without advancing CHRONOS twice, complete M1 T3, and retain the transaction for T4.

This supplements the previously validated endpoint-at-T1 and adapter-pending-between-T-states cases. The new combined state remains pending until exact-HEAD CI passes.

### 08A/08B additional edge cases — pending exact-HEAD validation (26/12/2026)

The functional branch adds a second endpoint case that snapshots while the M1 adapter transaction remains open, with the shared clock edge already consumed. It verifies restoration retains the pending endpoint and open transaction, re-presenting the endpoint does not advance CHRONOS twice, and releasing it resumes the same M1 T3 grant. The test was moved inside the bridge test module before validation.

The NOP T-state partition test also compares uninterrupted and snapshot-restored bridge state after each of four M1 T-states, then after instruction-boundary acknowledgement.

Current candidate after these additions: `650ffa1f62f41eced49ca99a591ff4b9a9d5fde5`. The earlier bridge snapshot suite (22 tests) and full workspace suite passed on `4cd85048659d40d36d897ccb6999915fa9263514`; the new endpoint-open-ledger and NOP partition tests require validation on the new exact SHA.

## Z80-08B — bridge snapshot T-state partition invariance (candidate; pending validation)

Functional candidate: `650ffa1f62f41eced49ca99a591ff4b9a9d5fde5` on PR #2138.

The bridge tests now include `bridge_snapshot_restore_preserves_tstate_partition_for_nop`: two identical bridges execute NOP; one runs uninterrupted, while the other is snapshotted and restored after every granted T-state. After each cut, the complete bridge snapshots are compared, including clock, CPU, adapter ledger, grant cursor and pending state. Both paths must reach the same instruction boundary and remain identical after boundary acknowledgement.

This is a focused single-instruction partition-invariance test. It does not claim a general replay log/cursor or multi-instruction deterministic replay facility; those remain outside the bridge-local snapshot scope. Exact-HEAD CI for `650ffa...` is in progress.

The first 08B NOP partition run found a test-fixture issue, not a snapshot restore defect: the helper was incorrectly advancing the WAIT sample identity on each T-state, producing `Adapter(Ledger(InvalidWaitBoundary))`. The fixture now keeps the wait-sample identity stable for the same M1 transaction. This correction is pending exact-HEAD CI on `4e56b7d687299d09962bd03b486da6926b819cd4`.

### 08B WAIT sample identity correction (26/12/2026)

The first partition-replay candidate `650ffa1f62f41eced49ca99a591ff4b9a9d5fde5` passed all bridge snapshot tests except the new NOP partition case. That test incorrectly advanced the WAIT sample ID on each M-cycle T-state; the M1 T2 observation belongs to sample index zero for that transaction. The replay harness now resets the WAIT sample index to zero for each grant/transaction.

Corrected functional candidate: `4e56b7d687299d09962bd03b486da6926b819cd4`; exact-HEAD CI pending. The bridge snapshot round-trip cases all passed on `650ffa...`; the partition-replay case is pending revalidation on the corrected SHA.

### 08A/08B exact-HEAD validation — bridge snapshot and NOP partition replay PASS

Functional PR #2138 HEAD `4e56b7d687299d09962bd03b486da6926b819cd4` passed:
- R4 bus adversarial probes: PASS (`52007475705`).
- Windows targeted SMS component regression: PASS. Z80 core: 208 tests; opcode matrix: 4; workload fixture: 8; CHRONOS bridge: 24 tests; SMS machine: 125 tests. VDP, PSG and SMS memory packages: PASS.
- Windows Rust workspace regression: PASS.
- Linux A08-5 canonical byte/digest regression: PASS.
- R3 exact-SHA source package and documentation patch hygiene: PASS.
- Rust quality and unit regression: PASS (`160802615320`) on the exact functional SHA.
- Release build, fmt and Clippy selective substeps: SKIPPED; not counted as PASS.

All seven bridge snapshot tests passed, including the combined pending-endpoint + active-adapter transaction case. The NOP T-state partition test passed: the restored bridge snapshot matched the uninterrupted bridge after each T-state and after instruction-boundary acknowledgement.

**08A status:** VALIDATED for bridge-owned clock/CPU/adapter/pending state. **08B status:** VALIDATED for single-NOP T-state partition invariance only. Neither result closes the full SMS machine/BUS-A06 snapshot or general multi-instruction replay contract; external device state and replay log/cursor remain unimplemented in this bridge-level API.

Exact-HEAD validation for `4e56b7d687299d09962bd03b486da6926b819cd4` is now fully complete: SUN V2 CI run `52007475645` SUCCESS; R4 run `52007475705` SUCCESS; targeted SMS component regression, full Windows workspace regression, Linux A08-5, R3 audit package, documentation hygiene and Rust quality/unit regression all PASS. Release build, fmt and Clippy remain SKIPPED in this selective workflow and are not counted as PASS.


## Integração do primeiro marco funcional — PR #2138 (26/12/2026)

- **Estado:** MERGED em `main` por squash.
- **Merge commit:** `99c3c852d6a0a90efd4504c0986c24ca64edd717`.
- **Base documental reconciliada:** a PR #2137 foi atualizada para a base `main` no merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717`; o diff documental não deve revalidar os arquivos funcionais já integrados.
- **HEAD funcional validado:** `8254e254f46431cc236ddbafd946dc28b1bbf312`.
- **SUN V2 CI:** run `52009174481` SUCCESS; workspace regression, targeted SMS component regression, Rust quality/unit regression, Linux A08-5, R3 source package e documentation patch hygiene PASS.
- **R4 bus adversarial probes:** run `52009174482` SUCCESS.
- **SKIPPED:** release build, fmt e Clippy no caminho seletivo; não contar como PASS. Gates finais reservados continuam para o encerramento integral do Z80.
- **Escopo integrado:** 07B, 07C, 07D IM1/IM2 genérico; subconjunto testado de 07E; snapshot bridge-owned (parte de 08A); invariância de partição para NOP (parte de 08B).
- **Não concluído:** 07E integral, snapshot completo da máquina SMS, replay geral, RESET V2 (CI/merge pendentes), modularização, E8/ZEXDOC/ZEXALL e BUSREQ/BUSACK. E7 está fechado para o perfil SMS1.
- **Próxima PR funcional:** concluir RESET V2 (#2146), validar no SHA exato e integrar; depois avançar para modularização/integração restante do Z80.


---

## Addendum — IM0 com rastreabilidade direta da V1 (26/12/2026)

A implementação V1 do SUN foi consultada como fonte direta de comportamento para acelerar a conclusão de 07E, preservando a regra de que `legacy/v1/` não é compilado, importado nem usado como dependência do V2.

- Rastreabilidade detalhada: [Z80_IM0_V1_TRACEABILITY_20261226.md](Z80_IM0_V1_TRACEABILITY_20261226.md).
- A referência V1 confirma o modelo de opcode fornecido pelo dispositivo e operandos posteriores lidos em PC; o V2 mantém um único decoder e não cria um caminho paralelo para IM0.
- A PR candidata acrescenta round-trip de snapshot depois do T4 do INTACK (handoff `InterruptAcknowledgeComplete`) e um caso FDCB com prefixo FD injetado, operandos/prefixos subsequentes obtidos da memória, operação IY+d e write-back.
- A candidata também compara execução IM0 contínua contra restore/continuação particionada para `JP nn`, com WAIT no INTACK e no primeiro operand fetch; exige igualdade de snapshots completos e estado final.
- A V1 síncrona e seu microsequenciador apresentam uma diferença interna de estágio em IM0. A rastreabilidade classifica isso como OBSERVATION de implementações de software; não adicionar T-state físico por cópia mecânica de uma fase legada.
- **IMPLEMENTED (candidate):** testes e documentação na branch `feat/z80-07e-im0-v1-differential-20261226`.
- **VALIDATED (código IM0):** PASS no SHA `76dcd632b860431be6701fccc9305407c0fde82a` — SUN V2 CI run `52012811258` SUCCESS e R4 run `52012811257` SUCCESS. A extensão do validador de matriz para a sequência IM0 foi adicionada depois; o HEAD atualizado aguarda nova validação exata. No SHA `05cd214d75a432df12c867cef9fba46a18f37ed7`, 210 testes unitários Z80 passaram, mas o teste `repeated_prefix_matrix_records_precedence_and_exceptions` falhou porque ainda não reconhecia a linha IM0. O validador foi corrigido no commit subsequente e a nova CI permanece PENDING. Format/Clippy seletivos e release build ficaram SKIPPED e não são PASS.
- **MERGED:** PENDING até a integração squash e confirmação do CI pós-merge.
- SMS1 permanece IM1-only; nenhuma autorização IM0 foi concedida ao perfil SMS1. UNKNOWNs e caminhos não suportados continuam fail-closed.


### Atualização documental do lote 07E IM0 — PR #2139

- A matriz `Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv` agora inclui a sequência observada/testada `IM0: FD CB d 00`: FD vem do INTACK; CB, displacement e subopcode são fetches normais em PC; a operação indexada usa IY+d e realiza write-back. A linha não declara T-state adicional nem altera contagens de opcode.
- A auditoria integral recebeu addendum que corrige o estado pós-#2138 e registra os resultados exatos de #2139 sem apagar o baseline histórico.
- `Z80_IM0_V1_TRACEABILITY_20261226.md` registra VALIDATED no SHA exato e mantém MERGED pendente.
- `Z80_OPCODE_MATRIX_20261225.md/.tsv`: contagens de opcode permanecem inalteradas; esta fatia valida um caminho de entrada/continuação IM0 e não adiciona opcode novo ao inventário de 1.792 encodings. A matriz de prefixos, e não a matriz de opcode, é o lugar correto para a nova sequência.
- Contratos INTACK e snapshot não mudaram nesta PR: #2139 adiciona testes de handoff/restore sobre os contratos já integrados em #2138. A documentação de contrato permanece válida e não foi artificialmente versionada.
- Estado do marco: IMPLEMENTED = PASS; VALIDATED = PENDING para o HEAD atualizado após a extensão do validador da matriz; MERGED = PENDING.


### E7.1 — Q latch de admissão ED e preservação fora do escopo (26/12/2026)

- **IMPLEMENTED (candidate):** as quatro famílias ED modeladas (RRD/RLD, transferência em bloco, comparação em bloco e I/O em bloco) capturam Q de entrada em Q-previous e iniciam Q=0 na admissão do opcode ED.
- **IMPLEMENTED (candidate):** a execução das famílias ED atualiza Q quando a operação produz novas flags; aliases ED 70/71 preservam Q e Q-previous conforme o contrato já existente.
- **Regra histórica supersedida por E7.6:** a admissão normal de instrução (incluindo o M1 comum) desloca Q para Q-previous e limpa Q; INTACK não passa pela admissão normal e preserva os latches. Prefixos DD/FD aplicam a exceção observada `Q_previous=0, Q=0`.
- **TESTS ADDED:** admissão normal captura/limpa Q; INTACK preserva; testes ED cobrem captura, atualização e preservação por família, incluindo snapshots/WAIT.
- **MERGED:** PR #2140, squash `9d081c7ec4268bb74a03cbec25705586967d6293`.
- **Limite:** F3/F5 em SCF/CCF quando Q-previous permanece UNKNOWN no estado sintético inicial não é resolvido por este lote; UNKNOWN não é convertido em zero.


### E7.2 — WZ/MEMPTR em controle de fluxo e serviço de interrupção (26/12/2026)

- **IMPLEMENTED (candidate):** WZ recebe o destino em JP nn/JP cc, inclusive quando a condição não é satisfeita; CALL nn/CALL cc, inclusive no caminho não tomado; JR/JR cc e DJNZ somente quando tomados; RET/RET cc/RETN/RETI recebem o endereço desempilhado; RST/NMI recebem o vetor após o commit da escrita low; IM2 recebe o destino lido da tabela.
- **Evidência:** regras preservadas como **OBSERVATION** de compatibilidade V1, conforme a matriz histórica F-023. Não são regras documentadas pelo manual ZiLOG nem afirmações universais sobre silício.
- **Preservação:** caminhos não tomados de JR/DJNZ/RET cc preservam WZ; IM1 permanece sem mutação de WZ. `None` continua UNKNOWN e não é substituído por zero.
- **Snapshot:** nenhuma mudança de schema prevista; as transições ocorrem em fronteiras de conclusão já serializadas e WZ já integra o snapshot versionado.
- **TESTS ADDED/EXTENDED:** destinos JP/CALL/RET/RST/NMI/IM2 e caminhos tomados/não tomados de JR/DJNZ; CI do HEAD exato ainda determinará VALIDATED.
- **MERGED:** PR #2141, squash `4b171d1ea25f5767633b87a1fc2c36ff7beed3af`.


### E7.3 — WZ/MEMPTR em transferências indiretas e absolutas (26/12/2026)

- **IMPLEMENTED (candidate):** `LD A,(BC/DE)` atualiza WZ para endereço efetivo + 1; `LD (BC/DE),A` usa `(A << 8) | ((addr + 1) & 0x00FF)`; `LD A,(nn)` usa `nn + 1`; `LD (nn),A` usa `(A << 8) | ((nn + 1) & 0x00FF)`; BASE `LD (nn),HL`/`LD HL,(nn)` e ED `LD (nn),rr`/`LD rr,(nn)` usam `nn + 1` com wrap de 16 bits.
- **Evidência:** OBSERVATION da matriz histórica F-023 (famílias F-002/F-003/F-004), derivada de comportamento V1 e vetores internos/comparativos; não atribuir ao manual ZiLOG nem a prova física.
- **Cobertura adicionada:** asserts para BC/DE load/store, wrap `BC=FFFF` em load, fórmula de store com byte baixo `FF`, quatro transferências absolutas BASE, wrap `nn=FFFF` para load/store e todos os pares ED em `FFFE`/`FFFF`.
- **Snapshot:** sem mudança de schema; mutações apenas nas conclusões de acesso já serializadas.
- **MERGED:** PR #2142, squash `ec3a59221a3e41db2182116a2b885a0e42cea5e1`.


### E7.4 — WZ/MEMPTR em aritmética de 16 bits (26/12/2026)

- **IMPLEMENTED (candidate):** `ADD HL,rr`, `ADD IX/IY,rr` e `ADC/SBC HL,rr` atualizam WZ para o valor antigo do par de destino + 1, com wrap de 16 bits.
- **Commit temporal:** WZ só muda no T-state final, junto do resultado/flags; snapshots intermediários mantêm o WZ anterior.
- **Evidência:** OBSERVATION da matriz histórica F-023 e compatibilidade V1; não é regra documentada pelo manual ZiLOG nem prova física universal.
- **Testes adicionados:** todos os pares BASE/ED/IX/IY, carry/borrow e wrap `FFFF → 0000`; assertions de preservação pré-final e atualização no commit final.
- **Snapshot:** sem alteração de schema; a transição ocorre na conclusão da instrução existente.
- **MERGED:** PR #2143, squash `7735a27fb5df9328e92e4a1331ab3f2e79bc4934`.


### E7.5 — WZ/MEMPTR em I/O imediato e endereçado por BC (26/12/2026)

- **IMPLEMENTED (candidate):** `IN A,(n)` define WZ como o endereço completo da porta original + 1; `OUT (n),A` incrementa somente o byte baixo, preservando o byte alto original.
- **IMPLEMENTED (candidate):** `IN r,(C)` e `OUT (C),r` definem WZ como BC original + 1, inclusive quando o registrador destino é B/C e altera BC.
- **Preservação:** ED 70/71 mantêm seus caminhos já existentes; nenhuma regra de flags, Q, tempo, WAIT, transação ou autorização de I/O foi alterada.
- **Commit:** WZ só é atualizado na conclusão do SAMPLE/COMMIT de I/O; estados pendentes permanecem com o WZ anterior.
- **Evidência:** OBSERVATION de compatibilidade V1/F-023; não é especificação ZiLOG nem prova universal de silício.
- **Testes adicionados:** IN imediato; OUT imediato com wrap de byte baixo `FF → 00`; sete destinos de IN por C; sete fontes de OUT por C; wrap de BC `FFFF → 0000`; WAIT e restore exercitados pelos helpers de I/O.
- **VALIDATED / MERGED:** PR #2144 squash `e573f3acaed62819c13b03584c4515260df41d23`; CI pós-merge `52023953241` SUCCESS.


### E7.6 — Q/previous-Q em instruções BASE/CB e flags SCF/CCF (26/12/2026)

- **IMPLEMENTED (candidate):** na admissão normal de instrução, Q é deslocado para Q-previous e Q passa a `Some(0)`; a entrada direta no ciclo INTACK preserva os latches. Prefixos DD/FD aplicam a exceção observada `Q_previous=0, Q=0`.
- **IMPLEMENTED (candidate):** caminhos suportados que escrevem F também atualizam Q para o F resultante. Instruções sem escrita de flags deixam Q em zero; CB RES/SET não são classificados como escritores de F.
- **IMPLEMENTED:** SCF/CCF calculam F3/F5 por `(A | (Q_previous ^ F)) & 0x28` quando Q-previous é conhecido. Se Q-previous for UNKNOWN, F3/F5 permanecem preservados; UNKNOWN não é convertido em zero.
- **Preservação:** Q-previous é propagado aos contextos ED já modelados; RRD/RLD, block transfer/compare/I/O e ED 70 mantêm seus commits e snapshots existentes. ED 71 permanece sem escrita de flags.
- **Evidência:** OBSERVATION da implementação histórica V1 (entrada de instrução, `set_flags`, SCF/CCF e prefixos indexados). Não é prova universal de silício nem substitui a documentação ZiLOG para flags documentadas.
- **Testes adicionados:** captura/clear de Q na admissão; Q após ALU BASE; Q/previous-Q e F3/F5 em SCF/CCF com Q conhecido; CB rotate/shift versus RES/SET; regressões existentes de ED e snapshots.
- **VALIDATED / MERGED:** PR #2145, HEAD validado `a5d1b87f5177d607481121b97a7dea05ff24d676`, squash `a25ac9e99ba2dbd016648072c7f5c75dac4b4921`; CI pré-merge `52026064836` SUCCESS; CI pós-merge `52026439316` SUCCESS.


### E7 — fechamento do modelo de compatibilidade SMS1 (26/12/2026)

- **Gate E7: CLOSED** para o perfil de software admitido `SMS1_NTSC_JAPAN`. PRs #2140–#2145 integram Q/previous-Q, WZ/MEMPTR em controle de fluxo, transferências indiretas/absolutas, aritmética de 16 bits e I/O.
- O E7.6 generaliza a captura Q para toda admissão normal de instrução e Q para todos os caminhos suportados que escrevem F; SCF/CCF consomem Q-previous conhecido; CB RES/SET não são escritores de F.
- As transições WZ da matriz F-023 continuam classificadas como **OBSERVATION** de compatibilidade V1. Isso fecha o contrato de software, não uma alegação universal de silício.
- WZ/Q não especificados permanecem `None` / **UNKNOWN**; não foram preenchidos por analogia nem por valores sintéticos.
- E8 ainda não foi iniciado: segue sequenciado após RESET V2 e modularização/integração restante do Z80. A reconciliação final dos sete espaços de opcode continua pendente e independente do fechamento do contrato E7.


---

## Addendum — modularização do decoder CB (27/12/2026)

- Base confirmada: `main` SHA `d9104e3960cbebd75ba483ff66efb06d65d6a068`; RESET V2 integrado (#2146/#2147), IM0 07E integrado (#2139), E7 fechado para SMS1.
- Esta fatia move somente decodificação pura de campos CB/indexed-CB e helpers de resultado/flags para `crates/z80-core/src/cb_decode.rs`. O sequenciador, as transações de memória, os T-states, WAIT, snapshots e efeitos de barramento permanecem em `lib.rs` sem alteração de contrato.
- A API pública e os enums/structs de snapshot não mudam; os símbolos extraídos ficam privados ao crate via `pub(super)`.
- Os testes existentes permanecem como oráculo de regressão; o CI da PR deverá validar equivalência no HEAD exato. Nenhum resultado de teste é antecipadamente declarado PASS.
- **Estado:** IMPLEMENTED (candidate); VALIDATED e MERGED pendentes do CI/merge desta PR.

- **Correção CI (27/12/2026):** o primeiro CI do HEAD `8a8db16a65bca6fc3ea635d6cdb2b6e2abbe5679` encontrou três imports não utilizados no bloco de `cb_decode` de `lib.rs` (`CbRotateShiftOperation`, `cb_bit_res_set_kind`, `cb_rotate_shift_kind`). Removidos sem alterar implementação ou contrato. Correção no commit `da8471825e70aab67882245bba775856a305baad`; nova validação exata pendente.


---

## Checkpoint incremental — 2026-12-27

- **PR #2148 — CB decode module: MERGED.** Helpers puros de decodificação/resultado CB e indexed-CB foram extraídos para `crates/z80-core/src/cb_decode.rs`. Sequenciamento, microestado, T-states, transações de barramento e snapshots permaneceram em `lib.rs`. CI pós-merge `52051781356` no SHA `f5a5893abf4afcbae8772f0cd3d9472004fe6011`: SUCCESS em todos os jobs aplicáveis; jobs condicionais SKIPPED não são PASS.
- **Próxima fatia — ED decode module: IMPLEMENTATION IN PROGRESS.** Extração estrutural de classificadores de opcode ED e cálculos puros associados (carga de registradores especiais, NEG aliases, modo de interrupção, IN register, block-I/O direction/repeat e ADC/SBC HL). Não mover sequenciador ED, validação de microestado, fases internas, transações, WAIT, snapshots ou efeitos de barramento.
- **Contrato de preservação:** nenhuma alteração intencional de opcode suportado, resultado de flags, WZ/MEMPTR, Q, timing, ordem de transações, API pública ou serialização. F3/F5 e comportamentos derivados de V1 continuam classificados conforme os comentários/evidências existentes; a extração não eleva OBSERVATION/UNKNOWN a FACT.
- **Estado do workspace:** `main` baseline `f5a5893abf4afcbae8772f0cd3d9472004fe6011`. PR #2134 permanece draft/pausada (FM) e PR #2054 permanece pesquisa; nenhuma delas é PR funcional de produção concorrente.


### Correção de CI — PR #2149 (27/12/2026)

- Primeiro ciclo de CI no HEAD `5ed0b3fd493cbcd653c0b86c33a7d454df5a35c6`: **FAIL** exclusivamente por formatação Rust detectada por `cargo fmt --all -- --check`, reproduzida nos jobs de workspace e SMS component. Não houve evidência de falha semântica de testes ou compilação; Release build, A08-5, R3, documentação, classificação de impacto e R4 probes passaram.
- Correção aplicada na mesma branch: ordenação/agrupamento de imports e módulos conforme rustfmt, quebra de linha da assinatura longa em `ed_decode.rs` e remoção de linhas vazias excedentes deixadas pela extração.
- Novo HEAD após correção: aguarda CI integral no SHA exato. O resultado anterior permanece FAIL e não é promovido a PASS; merge bloqueado até a nova execução concluir com sucesso.
- Segundo ciclo no HEAD `b3d87dd90b40bc80ab4d29c5f93b4b8c40e1b1e8`: **FAIL** novamente por ordem dos módulos em `lib.rs` (`architectural_state` deve preceder `cb_decode` segundo rustfmt). Os jobs workspace e pacote Z80 falharam somente em `cargo fmt`; Release build, A08-5, R3, documentação e R4 probes passaram. Correção adicional aplicada na mesma branch, reordenando os módulos; CI do novo HEAD permanece pendente.
- Terceiro ciclo no HEAD `6dad743693d162d44e18112e11cb17daa7da0b71`: **FAIL** em Clippy, não em Rustfmt. A extração deixou dois doc comments sem função associada em `lib.rs` (linhas 1177 e 1250), acionando `clippy::empty_line_after_doc_comments` nos jobs workspace e Z80. Release build, A08-5, R3, documentação e R4 probes passaram. Correção: remover os comentários órfãos e associar a documentação RRD/RLD diretamente ao helper em `ed_decode.rs`; o comentário de block-I/O era inadequado à função restante e foi removido. Novo CI pendente.


### Checkpoint incremental — 2026-12-27 — BASE decode extraction

- **PR #2149 — ED decode module: MERGED.** Merge SHA `0296a01f1370798e1213a8386c5119f860a48da2`; pós-merge CI `52055381096`: SUCCESS em todos os gates aplicáveis, incluindo Rustfmt, Clippy, testes completos do workspace Windows, regressões direcionadas SMS, release build, A08-5, R3, documentação e gate agregador. Jobs condicionais SKIPPED permanecem fora da classificação PASS.
- **PR seguinte — BASE decode module: IMPLEMENTATION IN PROGRESS.** Branch `refactor/z80-base-decode-module-20261227`, baseada no SHA acima. Extraídos para `crates/z80-core/src/base_decode.rs` 12 helpers puros: condições de salto absoluto/relativo, classificação das operações ALU8 (imediato, (HL) e registradores), INC/DEC de pares e registradores, ADD HL/pares, cálculo de flags e campos de transferência entre registradores.
- **Fronteira preservada:** `lib.rs` continua proprietário da execução das instruções, fases internas, T-states, microestados, WAIT, transações de barramento, snapshots e efeitos arquiteturais. Helpers de indexação/DD/FD não foram movidos nesta fatia; `alu8.rs`, `cb_decode.rs` e `ed_decode.rs` mantêm seus contratos.
- **Contrato de preservação:** nenhuma alteração intencional de opcodes admitidos, resultados, flags, WZ/MEMPTR, Q, timing, sequência de transações, WAIT, snapshots ou API. Extração estrutural sem promoção de OBSERVATION/UNKNOWN a FACT.
- **Validação:** pendente no HEAD da PR; não declarar IMPLEMENTED/VALIDATED/MERGED antes do CI exato concluir.

- **Cobertura discriminante adicionada:** testes unitários em `base_decode.rs` exercitam as oito condições de salto (incluindo JR e famílias JP/CALL/RET), todas as classes ALU8 e rejeição de `(HL)` no decoder de registradores, campos de transferência (incluindo HALT/memória), INC/DEC de registradores e pares, ADD HL/indexado e preservação de flags/carry. Expectativas foram revisadas antes da nova execução; CI do HEAD atualizado ainda pendente.

### Correção de CI — PR #2150

- Primeiro ciclo completo de qualidade no HEAD `c49bcadff11e7fc45cef8b048631f508d039d63b`: **FAIL** em `cargo fmt --all -- --check`, exclusivamente por quebras de linha/ordenação de imports nos testes novos de `base_decode.rs`. A execução não indicou falha semântica; Clippy e testes dependentes foram bloqueados pelo gate de formatação. A08-5, R3, documentação e classificação de impacto passaram.
- Correção aplicada na mesma branch: alinhamento exato das quatro diferenças reportadas pelo rustfmt. O CI do novo HEAD será a evidência válida; a execução anterior permanece FAIL.

# R5 — inventário de escopo SMS1 caracterizado e restrito

**Data:** 2026-12-14
**Estado:** INVENTÁRIO DE APOIO — FOTOGRAFIA PRÉ-DECISÃO; decisão R5 vigente no closeout de 14/12/2026
**Baseline:** `main` `5a763cccd021435a2e4dbe02f1dbfb8ef0505d48`
**Gate na data deste inventário:** R0–R4 aprovados; R5 ainda em deliberação. Esse status foi supersedido pelo closeout R5 vigente.
**Produção CHRONOS/V2:** permanece condicionada à publicação dos documentos revisados e ao PASS dos checks aplicáveis no SHA final.

## 1. Finalidade e autoridade

Este inventário reúne, sem criar nova evidência, os limites software-visíveis aceitos para R4-N02 e as precondições vinculantes da matriz R5. Ele não declara uma lista final de compatibilidade de jogos, não atribui semântica a fronteiras físicas desconhecidas e não seleciona arquitetura temporal. Seus limites técnicos permanecem como evidência de apoio; seu status de gate é histórico.

A autoridade continua sendo [`R4_R5_PRECONDITIONS_MATRIX_20261214.md`](R4_R5_PRECONDITIONS_MATRIX_20261214.md), complementada pela [`R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md`](R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md) e pela matriz histórica de fronteiras [`R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md`](R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md). Se este resumo divergir delas, prevalecem os documentos de autoridade.

“Caracterizado” nesta tabela significa apenas que há evidência software-visível delimitada para a operação indicada. Não significa que a operação tenha implementação integrada ou esteja habilitada em produção.

## 2. Subconjunto de evidência delimitada

| Operação | Perfil/estímulo coberto | Evidência e classe | Limite que permanece |
|---|---|---|---|
| PSG integrado, volume latch seguido de DATA | SMS1; sequência diagnóstica 12T; portas `$7E` e `$7F` | OBSERVATION documentada e diferencial de software. Gearsystem 3.9.27 e Mesen2 2.1.1: 12/12; ares v148: 6/12, divergência explicada pela implementação de volume-DATA | Não generaliza a outros registradores, aliases, saídas analógicas ou edge físico do 315-5124 |
| VDP readback, cinco fixtures | ROMs nomeadas na disposição N02, cadência específica e três cold starts por cenário | OBSERVATION reproduzida em Mesen2 2.1.1 e ares v148; resultados esperados correspondentes | Não cobre flags ativos, clear destrutivo em condição ativa, read-ahead exaustivo, fase/cadência geral ou edge físico de escrita |
| RAM comum, write envelope Z80 | Ciclo de escrita coberto pelo contrato do Z80 | FACT sobre o envelope do barramento Z80 segundo a documentação citada na matriz de fronteiras | Não demonstra aceitação interna universal do chip RAM nem composição do adapter |
| INT acknowledge do Z80 | Ciclo CPU-side descrito no manual do Z80 | FACT para os sinais/ciclo Z80 descritos; efeito device-side não estabelecido | Vetor SAMPLE e efeito do dispositivo são distintos; efeito por dispositivo/perfil UNKNOWN |

As versões, hashes, ROMs, execuções e referências individuais permanecem nos documentos de autoridade. A tabela não substitui os manifestos ou logs originais.

### 2.1 Matriz de operação × dispositivo × perfil × fronteira

**Perfil de referência dos diagnósticos:** SMS1 NTSC-U / Export, preferência de modelo Master System I; VDP integrado identificado como 315-5124 no escopo documental. A revisão física específica de placa/ASIC não está determinada. Os diagnósticos são ROMs de teste, não jogos de compatibilidade.

| Operação | Dispositivo / identidade | Perfil e estímulo reprodutível | Evento de compatibilidade admissível para R5 | Classe e estado | Restrição |
|---|---|---|---|---|---|
| PSG volume latch + DATA continuation | PSG integrado ao VDP 315-5124 | ROM SHA-256 `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`; OUT-start spacing 12T; portas `$7E/$7F`; Gearsystem 3.9.27 commit `7babc530c30b5bfd06f300a899e44074f8cadcbc` 12/12; Mesen2 2.1.1 commit `137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1` 12/12; ares v148 commit `0aafd85789215e84e1e43415c07d4c88461b7899` 6/12 | Uma escrita I/O concluída é tratada como uma operação de compatibilidade atômica; DATA continua atualizando o registrador de volume selecionado no caso testado | OBSERVATION documentada e diferencial limitado; aceite R4-N02 | Não generaliza a outros registradores/aliases; edge físico de latch/commit e fase interna permanecem UNKNOWN |
| VDP data write | VDP 315-5124 | Cinco fixtures N02: VRAM back-to-back readback, write-status-write-readback, one-byte control read/write address e write-then-read; ROM hashes registrados na disposição N02; Mesen2 `b9fa69ddc6d0a331fb103fdb5eef6904305703c2` e ares `0aafd85789215e84e1e43415c07d4c88461b7899`; três cold starts por cenário; cadence 29T OUT-start | Escrita I/O concluída como evento de compatibilidade local; não inserir slot/phase intermediário | OBSERVATION para os cinco resultados de readback | Não cobre stress abaixo de 29T, fase de display, edge físico, comportamento fora das cadências nem universalidade |
| VDP control write | VDP 315-5124 | Fixtures one-byte control read-address e write-address; mesmos commits e campanha N02 | Preservar a transição de estado parcial do comando de controle na fronteira da operação; status-read interaction permanece separada | OBSERVATION delimitada | Toggle/reset completo e todos os estados de controle não foram testados |
| VDP data read | VDP 315-5124 | Fixture write-then-read; mesma campanha N02 | Retornar o valor buffered corrente e aplicar transição de buffer/endereço como uma operação determinística | OBSERVATION delimitada | Read-ahead multi-byte exaustivo e ordem interna SAMPLE/efeito permanecem UNKNOWN |
| VDP status read | VDP 315-5124 | Fixture write-status-write-readback; status flags ativos não foram levantados antes da leitura | Uma leitura destrutiva retorna o status pré-clear e aplica o clear documentado como uma única operação; sem estado intermediário inventado | FACT documental para o efeito de leitura; OBSERVATION apenas para interleaving/readback da fixture | Clear de flags ativos não foi executado no diferencial; instante interno SAMPLE/clear UNKNOWN |
| RAM comum write | RAM principal; identidade de chip/revisão não especificada | Envelope de escrita Z80 coberto pelo contrato R1 e documentação Zilog UM008011-0816 | COMMIT no envelope WR definido em R1; não confundir com aceitação interna do chip | FACT para o envelope Z80 | Aceitação interna universal da RAM e composição com o adapter não demonstradas |
| INT acknowledge CPU-side | Z80; dispositivo respondente não identificado | Ciclo M1/IORQ especial e dois TW automáticos conforme Zilog UM008011-0816 | Preservar vetor SAMPLE separado de qualquer efeito device-side | FACT para o ciclo CPU-side; UNKNOWN para efeito/commit do dispositivo | Não declarar ausência de efeito; não inventar vetor SAMPLE edge nem ACK_DEVICE_COMMIT |
| Mapper/SRAM writes | Mapper/cartucho ainda não selecionado | Nenhum jogo, mapper, revisão ou ROM SHA selecionado | Nenhum evento universal selecionado | UNKNOWN / BlockUnresolved | Exige jogo e mapper identificados e fixture diferencial própria |
| Controller/peripheral latch e TH/TR | Dispositivo/periférico não selecionado | Apenas interface básica documentada; sem fixture avançada neste pacote | Nenhum evento universal selecionado | UNKNOWN / BlockUnresolved | Light Phaser, Sports Pad, TH/TR e periféricos avançados permanecem fora do escopo |
| External WAIT | Fonte externa/cartucho não identificada | Nenhum perfil de fonte WAIT estabelecido | Não presumir WAIT inativo nem inserir TW externo | UNKNOWN / BlockUnresolved | TW automático Z80 e WAIT de fixture continuam separados de WAIT externo |

**Proveniência e limite comum:** a campanha VDP usa Mesen2/ares em commits fixados e três cold starts; a campanha PSG usa Gearsystem/Mesen2/ares em commits fixados. São OBSERVATION de implementação/software, não votação sobre hardware físico. O perfil não herda automaticamente boundary entre revisão de placa, dispositivo ou operação. A(E) permanece global e separada dos eventos locais acima.

## 3. Restrições obrigatórias por operação

- **BUS-A01/A04:** violações do candidate adapter confirmadas e não corrigidas. Operações dependentes de transações multi-marker e retry terminal ambíguo ficam em `BlockUnresolved` até a correção e validação do candidato autorizadas em fase posterior.
- **BUS-A02/A03/A05/A06/A07/A08:** modelos/documentos de apoio não estabelecem conformidade do adapter de produção. Efeitos parciais, irreversibilidade, recovery, snapshot composto, proveniência e admissão global A(E) seguem sujeitos aos critérios específicos da matriz R5.
- **W05/W08/W09:** W05 PARTIAL; W08 requer validação própria de ledger/capacidade/efeitos; W09 é candidate-local. Nenhum snapshot integral de máquina SMS está demonstrado.
- **W06/W07:** UNKNOWN / UNKNOWN-BLOCKED para casos não comparáveis. Não atribuir precedência a eventos não comutativos por ordem de inserção, enum, thread ou prioridade de software.
- **WAIT/TW:** manter TW automático Z80, WAIT externo e WAIT de fixture separados. WAIT externo por dispositivo/perfil permanece UNKNOWN quando não caracterizado; desconhecido não significa inativo.
- **VDP/PSG:** não mapear evento de compatibilidade a T3, WR, slot interno ou edge de silício sem evidência. A fronteira física permanece UNKNOWN onde assim classificada na disposição N02.
- **Mapper e periféricos:** sem identidade de jogo, mapper, revisão e operação, não herdar boundary de outro dispositivo. Mapper, Light Phaser, Sports Pad, linhas TH/TR e periféricos avançados não caracterizados ficam restritos.

`BlockUnresolved` é local à operação/perfil. Ele não deve bloquear operações distintas cuja semântica esteja caracterizada e validada.

## 3.1 Regra de validação comparativa

**É proibido planejar ou exigir testes comparativos com hardware físico.** A validação comparativa do SUN será exclusivamente contra outros emuladores. Não serão usados consoles reais, placas/chips físicos, analisadores lógicos, osciloscópios ou captura elétrica como oracle experimental.

Para cada comparação, fixar e registrar: emulador e versão/commit; ROM/fixture e SHA-256; perfil/região; estado inicial; sequência de inputs; configuração; cenário; resultado e traces disponíveis. Divergência entre emuladores não será resolvida por maioria: registrar OBSERVATION/UNKNOWN e manter `BlockUnresolved` apenas na operação/perfil afetado.

Manuais, esquemas e documentos técnicos continuam admissíveis como **fontes documentais**. Uma afirmação FACT derivada de documentação deve ser identificada como tal, sem alegar medição física executada pelo projeto. UNKNOWN sobre uma fronteira física não cria uma obrigação futura de testar hardware; significa apenas que o projeto não fará afirmação além do que os documentos e a comparação entre emuladores sustentam.

## 4. Evidência necessária para ampliar o escopo

A ampliação requer selecionar um jogo e perfil de hardware relevantes à meta de compatibilidade; listar as operações usadas pelo cenário; vincular cada operação a contrato, dispositivo e fonte; e usar fixtures discriminantes com identidade reprodutível em comparação diferencial exclusivamente entre emuladores quando a semântica software-visível estiver em disputa. Registrar ROM SHA-256, build/commit das referências, configuração, estado inicial, traces brutos, resultado e limitações.

Uma comparação entre emuladores pode sustentar OBSERVATION de software ou uma decisão de compatibilidade delimitada. Ela não prova isoladamente o comportamento elétrico do console original; não haverá votação entre emuladores nem teste comparativo com hardware físico. Se a evidência não distinguir os casos, manter UNKNOWN e bloquear somente a operação/perfil dependente.

## 5. Estado de gate

Este inventário não satisfaz sozinho as precondições R5, não corrige BUS-A01/A04, não encerra BUS-A02..A08 e não autoriza operações em `BlockUnresolved`. A matriz R5 continua sendo o critério técnico de aceite; o closeout vigente registra F como arquitetura semântica aprovada. A produção permanece condicionada à publicação dos documentos revisados e ao PASS dos checks aplicáveis.

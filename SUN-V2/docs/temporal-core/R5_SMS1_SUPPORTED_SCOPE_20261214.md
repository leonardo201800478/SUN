# R5 — inventário de escopo SMS1 caracterizado e restrito

**Data:** 2026-12-14
**Estado:** DOCUMENTO DE APOIO À DELIBERAÇÃO — NÃO É APROVAÇÃO DE R5
**Baseline:** `main` `5a763cccd021435a2e4dbe02f1dbfb8ef0505d48`
**Gate:** R0–R4 aprovados conforme autoridade atual; R5 IN PROGRESS — NOT APPROVED
**Produção CHRONOS/V2:** não autorizada antes da aprovação formal de R5.

## 1. Finalidade e autoridade

Este inventário reúne, sem criar nova evidência, os limites software-visíveis aceitos para R4-N02 e as precondições vinculantes da matriz R5. Ele não declara uma lista final de compatibilidade de jogos, não atribui semântica a fronteiras físicas desconhecidas e não seleciona arquitetura temporal.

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

## 3. Restrições obrigatórias por operação

- **BUS-A01/A04:** violações do candidate adapter confirmadas e não corrigidas. Operações dependentes de transações multi-marker e retry terminal ambíguo ficam em `BlockUnresolved` até a correção e validação do candidato autorizadas em fase posterior.
- **BUS-A02/A03/A05/A06/A07/A08:** modelos/documentos de apoio não estabelecem conformidade do adapter de produção. Efeitos parciais, irreversibilidade, recovery, snapshot composto, proveniência e admissão global A(E) seguem sujeitos aos critérios específicos da matriz R5.
- **W05/W08/W09:** W05 PARTIAL; W08 requer validação própria de ledger/capacidade/efeitos; W09 é candidate-local. Nenhum snapshot integral de máquina SMS está demonstrado.
- **W06/W07:** UNKNOWN / UNKNOWN-BLOCKED para casos não comparáveis. Não atribuir precedência a eventos não comutativos por ordem de inserção, enum, thread ou prioridade de software.
- **WAIT/TW:** manter TW automático Z80, WAIT externo e WAIT de fixture separados. WAIT externo por dispositivo/perfil permanece UNKNOWN quando não caracterizado; desconhecido não significa inativo.
- **VDP/PSG:** não mapear evento de compatibilidade a T3, WR, slot interno ou edge de silício sem evidência. A fronteira física permanece UNKNOWN onde assim classificada na disposição N02.
- **Mapper e periféricos:** sem identidade de jogo, mapper, revisão e operação, não herdar boundary de outro dispositivo. Mapper, Light Phaser, Sports Pad, linhas TH/TR e periféricos avançados não caracterizados ficam restritos.

`BlockUnresolved` é local à operação/perfil. Ele não deve bloquear operações distintas cuja semântica esteja caracterizada e validada.

## 4. Evidência necessária para ampliar o escopo

A ampliação requer selecionar um jogo e perfil de hardware relevantes à meta de compatibilidade; listar as operações usadas pelo cenário; vincular cada operação a contrato, dispositivo e fonte; e usar fixtures discriminantes com identidade reprodutível quando a semântica software-visível estiver em disputa. Registrar ROM SHA-256, build/commit das referências, configuração, estado inicial, traces brutos, resultado e limitações.

Uma comparação entre emuladores pode sustentar OBSERVATION de software ou uma decisão de compatibilidade delimitada. Ela não resolve por votação uma fronteira física. Se a evidência não distinguir os casos, manter UNKNOWN e bloquear somente a operação/perfil dependente.

## 5. Estado de gate

Este inventário não satisfaz sozinho as precondições R5, não corrige BUS-A01/A04, não encerra BUS-A02..A08, não escolhe candidato temporal e não autoriza código de produção. A matriz R5 continua sendo o critério de aceite. R5 permanece IN PROGRESS — NOT APPROVED e não existe candidato selecionado.

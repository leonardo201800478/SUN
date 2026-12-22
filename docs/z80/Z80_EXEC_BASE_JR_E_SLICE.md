# Z80-EXEC-BASE — JR e

**Status:** MERGED via PR #1842; merge SHA `49642c229a9d491113b249c4f0c95170ceb428e7`; HEAD validado `72b9edaa5cc97c054a1e917ba53c6a53a2543e6d`.
**Scope:** somente o opcode base, não prefixado, `JR e` (`0x18`).

## Contrato documentado

- **Opcode:** `18`.
- **Bytes:** `18 displacement`; o segundo byte é um deslocamento assinado de 8 bits em complemento de dois.
- **Operação:** `PC ← PC + e`, conforme a descrição do ZiLOG. No fluxo de execução, o displacement é somado ao PC já incrementado após os dois bytes: `target = (instruction_address + 2) + sign_extend(displacement)`, com wrapping de 16 bits.
- **Timing:** 3 M-cycles / 12 T-states, distribuídos como `(4, 3, 5)`.
- **Flags afetadas:** nenhuma.

Referência primária: [ZiLOG Z80 CPU User Manual UM008011-0816, “JR e”](https://www.zilog.com/docs/z80/um0080.pdf#page=279), página 265 na numeração impressa.

O displacement codificado cobre −128…+127. Como o PC avança pelos dois bytes antes do desvio, a faixa do destino medida a partir do endereço do opcode é −126…+129 bytes. O exemplo oficial `JR $+5` usa bytes `18 03`.

## Classificação da evidência

- **FACT — ZiLOG UM008011-0816:** opcode `18`; deslocamento relativo assinado; operação de adição ao PC; 3 M-cycles e 12 T-states `(4,3,5)`; nenhuma flag afetada.
- **FACT — representação do displacement:** o operando é um byte em complemento de dois. O endereço efetivo corresponde ao PC após o fetch do opcode e do operando mais esse deslocamento.
- **INFERENCE — leitura no modelo V2:** o byte do displacement é capturado pela fronteira de software `MemoryReadT3` já usada pelo caminho genérico de leitura. A fonte de instrução confirma o total de ciclos, mas não é usada aqui para alegar uma edge elétrica específica de amostragem.
- **INFERENCE — decomposição temporal V2:** após o M1 de quatro T-states e a leitura de memória de três T-states, cinco obrigações CPU-locais representam os cinco T-states restantes. São expostas uma a uma ao CHRONOS; não publicam transações ou pinos adicionais no bus adapter.
- **INFERENCE — commit arquitetural:** o modelo atribui o destino ao PC ao completar a última obrigação local, identificada como T12, e então emite `InstructionBoundary`. Esse é um limite determinístico do modelo de software, não uma alegação sobre a edge física de latch do PC.
- **UNKNOWN:** pinos externos e microtiming elétrico durante o ciclo interno de cinco T-states; instante físico de latch do PC; WZ/MEMPTR e demais efeitos internos não documentados pela evidência usada. Nenhum desses valores é inventado ou promovido.

## Contrato de execução

1. Aceitar somente o opcode base não prefixado `0x18`; nenhuma família de branch condicional é habilitada.
2. Executar o M1 existente (T1/T2/Tw/T3/T4). O PC avança para o endereço do byte de displacement e R segue a progressão normal de um único M1.
3. Ler o displacement no endereço sequencial por uma transação de memória própria, com o caminho existente T1/T2/Tw/T3. WAIT externo pode suspender essa leitura sem perder a continuação.
4. No sample T3, interpretar o byte como `i8`, avançar o PC para depois do operando e calcular o destino com extensão de sinal e wrapping de 16 bits.
5. Expor cinco obrigações CPU-locais consecutivas (T8, T9, T10, T11 e T12) por `next_action`; cada uma progride somente após um T-state concedido pelo CHRONOS.
6. Ao completar T12, atribuir o destino ao PC e emitir `InstructionBoundary { opcode: 0x18 }`.
7. Preservar integralmente F e os demais registradores não envolvidos. Não criar leitura adicional, escrita, operação I/O ou efeito de dispositivo.
8. A CPU não possui relógio e não avança o tempo comum. O CHRONOS continua sendo a autoridade temporal única.

## Snapshot e retomada

- A versão do snapshot local do Z80 passa a **v9** para representar a continuação relativa suspensível. Versões v1–v8 são rejeitadas; não existe migração implícita.
- Durante a leitura do displacement, o snapshot mantém a finalidade, endereço, fase, ID da transação do operando, vínculo com o M1 e valor de refresh associado.
- Após a leitura, `RelativeJumpSnapshot` mantém ID do M1, endereço da instrução, displacement assinado, destino calculado, F anterior, R após M1 e fase T8–T12.
- Restore valida relação entre IDs, PC sequencial, destino recalculado, F, R e fase permitida. O destino não é aceito como valor independente do displacement.
- O snapshot CPU não representa, por si só, persistência composta CPU+adapter nem fecha o gate G5.

## Testes direcionados

- Deslocamentos positivos e negativos: `+3`, `-2`, `+127` e `-128`.
- PC de destino calculado a partir do PC após os dois bytes; casos de wrapping no fetch do operando e no destino.
- Exatamente 12 T-states nominais, decomposição `4+3+5`, R incrementado uma vez e F inalterado.
- Snapshot/restore na leitura do displacement em T1, T2 e WAIT; retomada equivalente após liberação do WAIT.
- Snapshot/restore em cada fase T8–T12 e no boundary.
- Rejeição de snapshots adulterados em destino, displacement, F anterior, refresh e fase.
- Integração SMS/CHRONOS: 12 grants, PC/R/F esperados, boundary explícito e nenhuma transação pendente no adapter.

## Exclusões explícitas

Não implementar `JR cc`, `DJNZ`, `CALL`, `RET`, `RST`, stack, interrupções, HALT, prefixos DD/FD, WZ/MEMPTR ou outras famílias. Não alterar produção CHRONOS, bus adapter, memória, VDP, PSG, autorização de I/O ou perfis de hardware. `IoRead`/`IoWrite` permanecem `BlockUnresolved`; UNKNOWNs permanecem UNKNOWN. Nenhuma ROM/BIOS é adicionada.

Esta fatia não declara CPU completa, runtime SMS jogável, fechamento de G1–G7 ou estabilização do SMS.

## Validação

- **SUN V2 CI PR #50320437420 — SUCCESS** no HEAD exato `72b9edaa5cc97c054a1e917ba53c6a53a2543e6d`: Windows x64 format, Clippy `-D warnings`, testes completos do workspace, Release, documentation patch hygiene, change-impact classification, R3 exact-source package e quality/unit aggregate PASS.
- **R4 bus adversarial probes #50320437433 — SUCCESS** no HEAD da PR.
- **CI pós-merge #50320822937 — SUCCESS** no merge SHA `49642c229a9d491113b249c4f0c95170ceb428e7`.
- Revisão técnica COMMENT vinculada ao HEAD da PR, sem findings bloqueantes; não é revisão humana independente.
- Jobs condicionais SKIPPED permanecem SKIPPED e não são contados como PASS. Nenhum desses resultados promove G1/G2/G3 nem substitui validação física ou gameplay.
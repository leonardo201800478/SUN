Fatia executável atual: fetch M1, NOP, instruções BASE e CB inventariadas na matriz, HALT, transferências de dados, ALU-8, controle de fluxo e pilha; operações de I/O imediatas e ED IN/OUT; ED LD (nn),rr/LD rr,(nn), RRD/RLD, LD I/R,A e A,I/R, aliases RETN/RETI e NEG/IM; famílias ED block transfer (LDI/LDD/LDIR/LDDR), block compare (CPI/CPD/CPIR/CPDR), block I/O (INI/IND/INIR/INDR/OUTI/OUTD/OTIR/OTDR) e aliases ED 70/71. A matriz `docs/z80/Z80_OPCODE_MATRIX_20261225.tsv` é a fonte de verdade por encoding no baseline main `4cbd45fc3a9d919420a78665f2caa14c0b6500a3`: BASE 252, CB 256 e ED 78 implementados; 178 ED encodings permanecem undefined/reserved. ED 70 (`IN (C)`) e ED 71 (`OUT (C),0`) são aliases não documentados, implementados com evidência OBSERVATION da V1; isso não prova comportamento físico. DD/FD/DDCB/FDCB permanecem ausentes. Cobertura do harness não significa fechamento semântico, timing físico ou compatibilidade com jogos. HALT repete M1/refresh sem avançar PC; saída por INT/NMI permanece reservada para a família de interrupções.

Fatia executável atual: fetch M1, NOP, instruções BASE e CB inventariadas na matriz, HALT, transferências de dados, ALU-8, controle de fluxo e pilha; operações de I/O imediatas e ED IN/OUT; ED LD (nn),rr/LD rr,(nn), RRD/RLD, LD I/R,A e A,I/R, aliases RETN/RETI e NEG/IM; famílias ED block transfer (LDI/LDD/LDIR/LDDR), block compare (CPI/CPD/CPIR/CPDR) e block I/O (INI/IND/INIR/INDR/OUTI/OUTD/OTIR/OTDR). A matriz `docs/z80/Z80_OPCODE_MATRIX_20261225.tsv` é a fonte de verdade do status por encoding: BASE 252, CB 256 e ED 78 implementados no candidato desta PR; ED 70 (`IN (C)`) e ED 71 (`OUT (C),0`) são aliases não documentados marcados OBSERVATION; DD/FD/DDCB/FDCB permanecem ausentes. Cobertura do harness não significa fechamento semântico, timing físico ou compatibilidade com jogos. HALT repete M1/refresh sem avançar PC; saída por INT/NMI permanece reservada para a família de interrupções. CALL cc/RET cc, RST e famílias indexadas ainda não estão implementadas.


- ED RETN/RETI (45/4D e aliases 55/5D/65/6D/75/7D): dois M1 e duas leituras de stack, 14T nominais; PC/SP são atualizados após os samples e IFF1 recebe IFF2. A sinalização de daisy-chain do RETI permanece responsabilidade de integração periférica.

## Ownership temporal

O crate não possui relógio, scheduler, agenda, domínio de clock nem API para avançar o tempo comum. O coordenador CHRONOS concede um T-state local por chamada a `complete_m1_tstate`, `complete_memory_read_tstate`, `complete_io_write_tstate` ou `complete_internal_tstate`. A CPU expõe sua próxima obrigação por `next_action` e só progride após a concessão externa.

A CPU retém a identidade lógica da operação (`transaction_id`) e a fase da microsequência. A chave completa de barramento é `TransactionKey { owner, id, generation }`, obtida por `transaction_key(id)`. O ledger e o adaptador do barramento permanecem fora do estado da CPU.

## Integração com sun-bus-core

`Z80TStateInput` não aceita mais um booleano WAIT nem um byte cru. Ele consome:

- `WaitObservation`: token imutável emitido por `PendingBusTransaction::record_wait_sample`, com chave, sequência, origem (External/Fixture) e fronteira (T2/Tw falling).
- `BusSample`: token imutável emitido por `PendingBusTransaction::sample`, com chave, marker, fronteira e valor capturado.
- `CommitReceipt`: token imutável emitido por `commit_with` após o efeito do dispositivo ser aplicado no marco declarado; retry idempotente devolve o mesmo receipt sem reaplicar o efeito.

Os campos dos tokens são privados; o consumidor usa getters. O Z80 valida owner/ID/generation, marker e fronteira esperada antes de alterar o estado arquitetural. TW automático não pode ser enviado como WAIT externo. A CPU não mantém contador de WAIT: sequência, origem e histórico de amostras pertencem ao ledger do barramento e são preservados no snapshot desse ledger. Para escrita, o ledger aplica o efeito exactly-once em WR deactivation e emite `CommitReceipt`; a CPU só encerra o M-cycle ao consumir esse receipt.

O crate `sun-z80-bus-adapter` cria e mantém cada `PendingBusTransaction`, registra WAIT/sample/commit e emite os tokens tipados. O Z80 não constrói nem possui o ledger. O chamador ainda fornece os efeitos dos dispositivos, controla complete/cancel e compõe o snapshot do adapter com o snapshot da CPU.

## Escopo implementado

- Fetch M1 T1/T2/Tw/T3/T4, refresh I:R' e incremento de R.
- I/O M-cycle T1/T2/TwAutomatic/TwExternal/T3, com um TW automático obrigatório e WAIT externo amostrado em T2 e no TW automático/externo.
- IN A,(n) (0xDB): captura A como byte alto do endereço de porto, busca n como byte baixo, amostra a entrada em T3 e atualiza A sem alterar flags.
- OUT (n),A (0xD3): captura endereço A:n e payload A, exige commit DeviceSpecific do periférico e só conclui T3 após CommitReceipt.
- IN r,(C) (ED 40/48/50/58/60/68/78): usa dois M1 de 4T e um ciclo I/O de 4T (T1/T2/TW automático/T3), total nominal de 12 T-states; captura BC como endereço de porto antes da leitura e só atualiza B/C/D/E/H/L/A no sample T3. Flags S/Z/PV, H=0, N=0 e C preservado seguem ZiLOG; F3/F5 copiados do byte lido são OBSERVATION da V1, não FACT de silício. WAIT externo suspende o ciclo, e snapshot/restore preserva destino, endereço e F anterior até a amostragem. A implementação não autoriza I/O de produção nem altera o registry SMS.
- ED 70 `IN (C)` (alias não documentado): usa o mesmo ciclo I/O de leitura, descarta o byte amostrado, preserva A/BC/DE/HL e atualiza S/Z/PV/H/N/C no sample T3; F3/F5, WZ=BC+1 e Q/previous-Q são OBSERVATIONS delimitadas da V1. WAIT, snapshot/restore e validação de endereço/flags/latches são cobertos; não autoriza I/O de produção.
- ED NEG aliases (4C/54/5C/64/6C/74/7C) and IM aliases (4E/66/6E/76/7E): reuse the canonical ED 44/46/56/5E behavior with two M1 cycles (8T). The alias mapping is OBSERVATION from the V1 sequencer and remains distinct from ZiLOG-documented canonical opcodes.
- ED 47/4F `LD I,A` / `LD R,A`: dois M1 de 4T seguidos de um T5 interno, total nominal de 9 T-states; I ou R recebe A no fechamento do T5. Flags e o outro registrador especial permanecem preservados. O avanço de R nos dois M1 ocorre antes de `LD R,A` sobrescrevê-lo. A fase de commit em T5 é OBSERVATION da V1; a operação, o total de 9T e as flags inalteradas seguem ZiLOG.
- ED 57/5F `LD A,I` / `LD A,R`: dois M1 e T5 interno (9T). A recebe I ou o R já incrementado pelos dois M1; S/Z e F3/F5 seguem o valor carregado, H/N são zerados, C é preservado e P/V recebe IFF2. A V2 ainda não representa o latch de interrupção de uma instrução após LD A,I/R observado na V1; a correção desse edge case depende da integração de interrupções.
- ED LD (nn),rr / LD rr,(nn) (ED 43/4B/53/5B/63/6B/73/7B): transfere BC/DE/HL/SP em little-endian com dois M1, duas leituras dos bytes de endereço e duas leituras/escritas de dados; total nominal de 20 T-states. O endereço do segundo byte usa wrapping de 16 bits; flags e o par não destino permanecem preservados. WAIT externo e snapshot/restore cobrem cada ciclo de memória; o par de destino só muda após a leitura do byte alto, e stores só avançam após cada receipt de escrita.
- ED RRD/RLD (ED 67/6F): 18 T-states nominais — dois M1, leitura de (HL), quatro T-states internos e escrita de (HL). A e memória recebem a rotação de nibbles; S/Z/PV seguem A resultante, H/N são limpos e C é preservado conforme ZiLOG. F3/F5 vindos de A e WZ=HL+1 são OBSERVATION da V1, não FACT físico. WAIT, snapshot/restore em leitura, cada T-state interno e escrita, além de restauração por T-state, são cobertos. Q recebe o F resultante e previous-Q captura o Q de entrada como OBSERVATION específica da V1; outras transições Q permanecem UNKNOWN.
- OUT (C),r (ED 41/49/51/59/61/69/79): busca o prefixo ED e o subopcode em dois M1 distintos, incrementando R em cada fetch; captura o endereço completo BC e o byte do registrador B/C/D/E/H/L/A, depois executa o ciclo I/O T1/T2/TW automático/T3 com WAIT externo suspensível. Sem WAIT externo, a sequência nominal é 12 T-states (4+4+4). O commit continua exigindo o receipt de `IoWriteOperationCompletion`; esse rendezvous de software não é uma edge física do PSG nem um T3 de latch demonstrado. Snapshot/restore preserva prefixo e fonte do dado e valida endereço BC/payload.
- ED 71 `OUT (C),0` (alias não documentado): captura BC e emite um ciclo I/O de escrita de 12T nominais com payload constante zero; flags são preservadas e WZ=BC+1 é OBSERVATION da V1. A escrita só conclui após o receipt exactly-once; WAIT e snapshot/restore validam endereço, zero payload e latches anteriores. Não autoriza I/O de produção.

- ED block transfer — LDI/LDD/LDIR/LDDR (A0/A8/B0/B8): leitura de (HL) e escrita em (DE) como transações independentes; cauda interna após a escrita e cinco T-states adicionais para repetição. Atualiza HL/DE/BC e flags conforme ZiLOG; F3/F5, Q e WZ seguem observações delimitadas da V1. WAIT, snapshots retomáveis, restore, validação de estados e equivalência de execução contínua/particionada são cobertos.
- ED block compare — CPI/CPD/CPIR/CPDR (A1/A9/B1/B9): uma leitura de (HL), cinco T-states internos e, nas formas repetitivas, cinco T-states adicionais quando BC decrementado não é zero e a comparação não é igual; PC é recuado apenas nesse caso. Flags documentadas seguem ZiLOG; X/Y, WZ e Q seguem a classificação de evidência registrada na implementação. WAIT, snapshot/restore e particionamento determinístico são cobertos.
- ED block I/O — INI/IND/INIR/INDR (A2/AA/B2/BA) e OUTI/OUTD/OTIR/OTDR (A3/AB/B3/BB): estado interno inicial T9, transações independentes de I/O e memória e cinco T-states adicionais nas formas repetitivas. IN captura BC original e escreve em HL original; OUT lê HL original e escreve no porto formado pelo B decrementado e C. B decrementa antes da operação; HL atualiza após a transferência; repetição exige B decrementado diferente de zero. WAIT, identidade de transação, snapshot/restore e particionamento determinístico são cobertos. F-021 é separado de F-022.
- O snapshot CPU-local atual usa schema v32 nesta candidata. Não há migração implícita de snapshots de versões anteriores. Não há migração implícita de snapshots de versões anteriores.
- Opcode amostrado no ponto T3 por token de barramento.
- NOP (0x00).
- ALU-8 register-source, immediate e fonte (HL): ADD/ADC/SUB/SBC/AND/XOR/OR/CP. Formas register-source concluem no M1 T4; immediate e (HL) usam M1 + uma leitura de memória T1/T2/T3 (7 T-states nominais), com atualização de A/F somente no sample T3. WAIT externo suspende a leitura existente. INC/DEC de 8 bits cobre B/C/D/E/H/L/A e (HL); INC/DEC de pares cobre BC/DE/HL/SP. Para INC/DEC ss, S/Z/PV/C são documentados como não afetados; H/N são undefined no Data Book e o modelo preserva o byte F por política determinística sem alegar estado físico. F3/F5 permanecem UNKNOWN.
- LD B,n (0x06), LD C,n (0x0E), LD D,n (0x16), LD E,n (0x1E), LD H,n (0x26), LD L,n (0x2E) e LD A,n (0x3E), com ciclo separado de leitura de memória T1/T2/Tw/T3 e commit do registrador de destino somente na amostragem T3.
- LD (HL),n (0x36), com M1 + leitura do operando + escrita de memória, usando IDs de transação distintos; o byte é capturado na leitura T3 e escrito no ciclo subsequente. A [referência Zilog UM008001-1000](https://www.zilog.com/docs/z80/z80cpu_um.pdf), seção `LD (HL), n` (p. 89), especifica 10 T-states (4,3,3); a fixture sintética não injeta WAIT.
- LD BC,nn (0x01), LD DE,nn (0x11), LD HL,nn (0x21) e LD SP,nn (0x31), com duas leituras de operandos em little-endian; cada par é atualizado somente no sample T3 do byte alto. SP agora integra o estado arquitetural e o snapshot da CPU. A [referência Zilog UM008001-1000](https://www.zilog.com/docs/z80/z80cpu_um.pdf), seção `LD dd, nn` (p. 102), especifica 10 T-states (4,3,3).
- LD HL,(nn) (0x2A), com leitura dos dois bytes do endereço em little-endian e duas leituras consecutivas de dados; HL só é atualizado após a amostragem T3 do byte alto. O incremento do endereço de dados usa wrapping de 16 bits. A referência Zilog UM008001-1000, seção `LD HL,(nn)`, especifica 16 T-states (4,3,3,3,3); a fixture sintética não injeta WAIT.
- LD (nn),HL (0x22), captura HL antes dos operandos, lê o endereço em little-endian e realiza duas escritas consecutivas (byte baixo no endereço e byte alto no endereço+1, com wrapping de 16 bits). Cada escrita possui transação/commit próprio; a instrução termina somente após o segundo receipt WR deactivation. A referência Zilog UM008001-1000, seção `LD (nn),HL`, especifica 16 T-states (4,3,3,3,3); a fixture sintética não injeta WAIT.
- LD A,(nn) (0x3A), com leitura dos dois bytes do endereço em little-endian e uma terceira transação de leitura para o dado; A só é atualizado no sample T3 do acesso final. A referência Zilog UM008001-1000, seção `LD A,(nn)`, especifica 13 T-states (4,3,3,3); a fixture sintética não injeta WAIT.
- JP nn (0xC3) e JP cc,nn (C2/CA/D2/DA/E2/EA/F2/FA), com duas leituras de operandos little-endian em transações distintas; JP cc avalia NZ/Z/NC/C/PO/PE/P/M sem alterar flags e consome os operandos nos dois resultados. PC recebe o alvo se tomado; caso contrário segue após o byte alto. Ambos totalizam 10 T-states nominais (4,3,3), com WAIT e snapshot/restore preservados.
- LD (nn),A (0x32), com leitura dos dois bytes do endereço em little-endian seguida de ciclo de escrita; o valor de A é capturado antes dos operandos e o efeito é aplicado exactly-once pelo ledger em WR deactivation. A referência Zilog UM008001-1000, seção `LD (nn),A`, especifica 13 T-states (4,3,3,3); a fixture sintética não injeta WAIT.
- LD (HL),B/C/D/E/H/L (0x70–0x75), com ciclo de escrita T1/T2/Tw/T3, captura do byte fonte antes do ciclo e snapshot validando fonte/endereço.
- LD B/C/D/E/H/L,(HL) (0x46/0x4E/0x56/0x5E/0x66/0x6E), com o ciclo de leitura de memória já existente; LD A,(HL) (0x7E) permanece no caminho anterior.
- LD r,r' (0x40–0x7F com ambos os campos diferentes de 110): todas as 49 transferências entre A/B/C/D/E/H/L, incluindo as sete operações `LD r,r`; executa pelo M1 existente, sem novo ciclo de memória, atualiza PC/R em T4, não altera flags e lê a origem antes de escrever o destino (necessário para H/L). A referência ZiLOG UM008001-1000, seção LD r,r' (p. 81), especifica um M-cycle e 4 T-states nominais.
- A tabela de temporização da seção `LD r,(HL)` (p. 83) na referência Zilog UM008001-1000 contém `7 (4,6)`, cuja soma não corresponde a 7. O total permanece UNKNOWN nesta fatia; não inferir Tw ou estado adicional.
- LD (BC),A (0x02), LD (DE),A (0x12) e LD (HL),A (0x77), com ciclo de escrita T1/T2/Tw/T3 e commit exactly-once do ledger em WR deactivation; snapshots validam o par de origem do endereço pendente.
- A [referência Zilog UM008001-1000](https://www.zilog.com/docs/z80/z80cpu_um.pdf), seção `LD (HL), r` (p. 86), especifica 7 T-states (4,3); a fixture sintética não injeta WAIT.
- IDs M1/primeiro operando reservados antes do primeiro grant; ciclos posteriores alocam IDs monotônicos no sample do operando precedente. WAIT suspensível; snapshot/restore da continuação CPU.
- Fronteira de instrução explícita após execução.

## Atualização de cobertura — 19/12/2026

PR #1858 integrou JR cc (0x20/0x28/0x30/0x38). Condição avaliada sobre Z/C sem alterar F; displacement é lido em ciclo de memória próprio; 7T nominal quando não tomado e 12T quando tomado. Snapshot v10 preserva opcode e flags da continuação.

DJNZ (0x10) decrementa B em ambos os caminhos e preserva F. Conforme ZiLOG UM008001-1000, M1=5T e M2=3T totalizam 8T; quando B!=0, M3 acrescenta 5T (13T). A implementação representa o quinto T-state de M1 como obrigação interna T5, a leitura do displacement como M2 e o caminho tomado como T9–T13. B é decrementado e PC avança para o endereço sequencial na conclusão de M2 T1, antes da amostragem do displacement; essa fronteira reproduz a observação do traço de netlist citado na slice, sem afirmar uma edge elétrica física. Snapshot v11 preserva as continuações suspensas.

## Z80-EXEC-BASE — CALL nn / RET

- Implementados somente CALL nn (0xCD) e RET (0xC9), sem as formas condicionais.
- CALL nn executa cinco M-cycles / 17 T-states: M1=4, leitura do endereço baixo=3, leitura do endereço alto=4, escrita do byte alto do PC de retorno=3 e escrita do byte baixo=3. O quarto T-state da leitura do endereço alto é representado como continuação sem transação de barramento; não afirma pinos ativos nesse T-state.
- CALL lê o destino em little-endian e empilha o PC sequencial (endereço da instrução + 3), primeiro byte alto em SP-1 e depois byte baixo em SP-2. SP é decrementado nas fronteiras de transação que iniciam cada escrita; isso é a fronteira determinística do modelo, não uma edge elétrica alegada.
- RET executa três M-cycles / 10 T-states (4,3,3), lê byte baixo em [SP], byte alto em [SP+1], incrementa SP após cada amostragem T3 e forma PC em little-endian.
- CALL/RET preservam F e incrementam R somente no M1. WAIT nas leituras/escritas permanece suspensível; snapshots v13 validam endereço, payload, SP, PC, flags, R e IDs das continuações. Versões 1–12 são rejeitadas sem migração.
- A integração `sms-machine` executa CALL→RET sobre RAM de sistema (`CFFF/CFFE`) através do bridge CHRONOS e do adapter; não habilita mapper writes ou I/O.
- Evidência de temporização e semântica: ZiLOG UM008001-1000, seções `CALL nn` e `RET` ([manual oficial](https://www.zilog.com/docs/z80/z80cpu_um.pdf)). A fronteira SP/commit usada pelo modelo é explicitamente uma convenção de software compatível com a ordem documentada, não uma afirmação de edge física.
- WZ/MEMPTR e comportamento de interrupção entre ciclos permanecem UNKNOWN / fora de escopo. CALL cc, RET cc, RST e HALT não são implementados.


## Z80-EXEC-BASE — PUSH/POP qq

- Implementados PUSH BC/DE/HL/AF (C5/D5/E5/F5) e POP BC/DE/HL/AF (C1/D1/E1/F1).
- PUSH usa 11 T-states em três M-cycles (5,3,3); o modelo representa o quinto T do primeiro M-cycle como uma obrigação CPU-local T5 após o fetch M1 de quatro T. Em seguida grava high em SP-1 e low em SP-2, cada escrita com seu próprio transaction ID e receipt.
- POP usa 10 T-states em três M-cycles (4,3,3); lê low em [SP] e high em [SP+1], incrementando SP após cada amostragem T3.
- AF é A no byte alto e F no byte baixo. PUSH AF preserva F; POP AF restaura F do byte baixo. POP BC/DE/HL não altera flags.
- SP usa wrapping de 16 bits. WAIT e snapshot/restore são preservados em T5, ambas as escritas e ambas as leituras; snapshots v13 validam par, payload, SP, endereço, PC/R, flags e IDs. Versões 1–12 são rejeitadas sem migração.
- A integração SMS exercita PUSH BC seguido de POP DE pela RAM de sistema e CHRONOS, sem habilitar I/O ou mapper.
- Evidência e limites: [Z80_EXEC_BASE_PUSH_POP_SLICE.md](../../docs/z80/Z80_EXEC_BASE_PUSH_POP_SLICE.md). O T5 de PUSH é decomposição de software, não afirmação de pinagem/edge física.

## Limitações

- Implementa somente os ciclos de escrita necessários a LD (BC/DE/HL),A, LD (HL),n e INC/DEC (HL), além do ciclo de I/O para IN A,(n)/OUT (n),A. Os ciclos CPU-locais explícitos cobrem INC/DEC ss (dois T-states), ADD HL,ss (sete T-states após M1) e JR e (cinco T-states após a leitura do displacement), DJNZ (T5 + M2 e M3 condicional); JP nn usa duas leituras de operando. Outros opcodes, HALT, IRQ/NMI e barramento SMS completo permanecem fora do escopo.
- OUT (n),A fica bloqueado antes de T1 quando o periférico não fornece uma fronteira DeviceSpecific suportada. A fronteira atual precisa ser representável no T3 grant; não se inferem fases sub-T-state.
- O subconjunto ED implementado cobre 60/256 encodings: aliases NEG/IM, LD I,A, LD R,A, LD A,I/R, RRD/RLD, aliases RETN/RETI, LD (nn),rr / LD rr,(nn) para BC/DE/HL/SP, IN B/C/D/E/H/L/A,(C) e OUT (C),B/C/D/E/H/L/A. Permanecem 18 encodings ED documentados/aliases ainda não portados; os restantes são indefinidos/fora do escopo. O prefixo CB permanece em 256/256 encodings: rotações/shifts em registradores e (HL), SLL observado na V1, BIT/RES/SET em registradores, BIT (HL) somente leitura e 24 formas (HL) read-modify-write. CB RMW executa dois M1, leitura de memória de 4T (incluindo T4 de fechamento) e escrita de memória de 3T: 15 T-states nominais, com WAIT externo extensível e transações distintas. Flags de rotações são comprometidas no T4 de fechamento da leitura; RES/SET preservam todas as flags. F3/F5 de CB continuam UNKNOWN e preservados; SLL permanece undocumented/OBSERVATION da V1. Snapshot v28 valida e retoma as fases de leitura, T4 pendente e escrita, transfers ED, LD A,I/R, RRD/RLD (leitura, quatro T-states internos e escrita) e demais continuações já integradas. DD/FD e os 18 ED documentados/aliases restantes permanecem fora da cobertura. HALT base e M1/refresh repetido estão implementados; a saída por INT/NMI segue reservada para Z80-07. OUT (C),0 continua pendente. A implementação CPU não habilita decode ou commit I/O de produção na máquina SMS; estes continuam sujeitos à autorização e ao gate do dispositivo/perfil.
- IN A,(n) aceita um byte totalmente resolvido; máscara de dados parcialmente dirigidos/open bus ainda não está modelada.
- A fronteira T3 de leitura padrão não-M1 está classificada como INFERENCE no R1; ainda não declara compatibilidade de perfil SMS.
- Não possui coordenador CHRONOS nem agenda; recebe concessões do coordenador futuro.
- O conjunto LD r,r' cobre somente registradores A/B/C/D/E/H/L; os 15 códigos com campo (HL) e HALT permanecem sujeitos aos caminhos existentes ou não suportados. Não declara CPU completa.
- O adapter transacional existe, mas ainda não há mapa/decode SMS, integração com dispositivos nem snapshot composto CPU+adapter.
- Não declara compatibilidade geral Z80/SMS, precisão elétrica, performance ou frame pacing.

Este é um corte incremental da primeira fatia vertical, não uma CPU completa.

## Contrato do adaptador

O contrato de ownership, WAIT, amostragem, commit e snapshot está em [Z80_BUS_ADAPTER_CONTRACT.md](../../docs/z80/Z80_BUS_ADAPTER_CONTRACT.md). O próximo incremento é integrar `sun-z80-bus-adapter` à SMS temporal machine, implementar decode de endereço e compor snapshots CPU+adapter.

## Incremento Z80-IO-001

A semântica e os limites do primeiro suporte a I/O estão registrados em [Z80_IO_001.md](../../docs/z80/Z80_IO_001.md). O incremento não implementa decode SMS nem habilita escrita no VDP: o commit edge do periférico permanece UNKNOWN até evidência específica.

## Z80-ARCH-001 — estado arquitetural e snapshot

O estado-base existente (Z80Registers) é complementado por Z80ArchitecturalState, que preserva:

- F primário e banco alternativo AF'/BC'/DE'/HL';
- IX e IY;
- IFF1/IFF2 e IM 0/1/2;
- estado HALT e indicador explícito de EI inhibition para a instrução seguinte;
- níveis INT/NMI e borda NMI pendente.

Z80Snapshot inclui version (Z80_SNAPSHOT_VERSION) e o estado arquitetural complementar. A versão 27 preserva os carriers opcionais WZ/MEMPTR, Q e previous-Q, além das continuações ED RRD/RLD. Restore rejeita versões 1–26 e versões desconhecidas; não há migração. Os testes cobrem round-trip em Ready, M1 ativo, WAIT, leitura pendente, quatro T-states internos e escrita pendente.

**Limites deliberados desta entrega:**

- Os carriers wz: Option<u16>, q: Option<u8> e q_previous: Option<u8> preservam UNKNOWN. A única transição WZ adicionada por esta fatia é RRD/RLD: WZ=HL+1 como OBSERVATION da V1, documentada em Z80_ARCH_002_RRD_RLD_WZ_EVIDENCE.md. Q/previous-Q e demais transições permanecem UNKNOWN.
- O modelo atual de instruções não atualiza WZ/Q/previous-Q. Não há alegação de comportamento por opcode, reset físico ou equivalência NMOS/CMOS.
- Z80ArchitecturalState::synthetic_zeroed() deixa WZ/Q/previous-Q em `None`; os construtores de fixture não representam power-on/reset físico do Z80/SMS.
- A máquina SMS recebe e preserva o DTO completo via new_with_architectural_state; não calcula WZ/Q.
- ALU/flags, HALT, EI/DI e aceitação/acknowledge de interrupções continuam fora do escopo desta unidade.
- Nenhuma instrução, ciclo, T-state, WAIT ou fronteira de barramento foi alterada.

## Z80-EXEC-BASE — ALU-8 (register-source e immediate)

- Implementados: ADD/ADC/SUB/SBC/AND/XOR/OR/CP com fonte em B/C/D/E/H/L/A; INC/DEC nesses registradores; e as oito formas imediatas (C6/CE/D6/DE/E6/EE/F6/FE).
- Formas register-source concluem no M1 T4 (4 T-states). Formas imediatas executam M1 + uma leitura de operando em memória (4+3 = 7 T-states nominais); WAIT externo suspende a leitura sem criar um novo contrato de barramento.
- O snapshot v2 preserva a finalidade/opcode da leitura imediata e a fase WAIT; restore foi testado durante WAIT e após InstructionBoundary. Snapshots v1 são rejeitados; não há migração entre versões nem contrato de persistência G5.
- Somente S/Z/H/PV/N/C são atualizadas. F bits 3 e 5 são preservados verbatim como UNKNOWN; isso não afirma comportamento de silício não documentado. CP não grava A; ADC/SBC consomem C; INC/DEC preservam C.
- Permanecem fora do escopo: ADC/SBC de 16 bits, IX/IY indexados, DAA/NEG, demais aritméticas de 16 bits, rotate/shift, IRQ/NMI e HALT/EI/DI. ADD HL,ss é uma fatia parcial da aritmética de 16 bits. A família ALU-8 segue parcial até a cobertura de read-modify-write e demais formas documentadas.
- Evidência: ZiLOG UM008001-1000, seção 8-Bit Arithmetic Group (pp. 140–160), flags (pp. 76–78). Ver também [Z80_EXEC_BASE_ALU8_REGISTER_SLICE.md](../../docs/z80/Z80_EXEC_BASE_ALU8_REGISTER_SLICE.md), [Z80_EXEC_BASE_ALU8_IMMEDIATE_SLICE.md](../../docs/z80/Z80_EXEC_BASE_ALU8_IMMEDIATE_SLICE.md) e [Z80_EXEC_BASE_ALU8_HL_SLICE.md](../../docs/z80/Z80_EXEC_BASE_ALU8_HL_SLICE.md).


## Z80-EXEC-BASE — ALU-8 (HL) source slice

- Implemented: ADD/ADC/SUB/SBC/AND/XOR/OR/CP with the memory byte at the address held in HL (opcodes 86/8E/96/9E/A6/AE/B6/BE).
- Execution is M1 T1/T2/T3/T4 followed by the existing MemoryRead T1/T2/T3 path. The read address is captured from HL at M1 T4; A/F change only at the MemoryRead T3 sample. Nominal total: 7 T-states (4+3), excluding externally asserted WAIT extension.
- Snapshot v3 adds the Alu8IndirectHl pending purpose and validates opcode/address against the captured architectural state. Versions 1 and 2 are rejected; no cross-version migration or G5 persistence contract is implied.
- The shared ALU primitive preserves CP/ADC/SBC and documented flag behavior; F3/F5 remain preserved as UNKNOWN.
- INC/DEC (HL) remains unsupported because it requires a separate read-modify-write microsequence and commit/receipt lifecycle. No write was added by this slice.
- Evidence and boundaries: [Z80_EXEC_BASE_ALU8_HL_SLICE.md](../../docs/z80/Z80_EXEC_BASE_ALU8_HL_SLICE.md).


## Z80-EXEC-BASE — JP nn / JP cc,nn

- Implemented unprefixed JP nn (C3) and JP cc,nn (C2/CA/D2/DA/E2/EA/F2/FA). Operand bytes are fetched low then high; PC changes to the target only after the high-byte sample when the condition is true. A false condition continues at the byte after the high operand.
- Timing is 10 T-states in three M-cycles (4,3,3) for both outcomes. The two operand reads use separate transaction IDs, the standard memory-read T1/T2/T3 path and WAIT suspension; each sample advances PC with 16-bit wrapping.
- Conditions NZ/Z/NC/C/PO/PE/P/M inspect Z/C/PV/S respectively. Flags remain unchanged. Snapshot v8 validates opcode, condition result and low/high continuation; versions 1–7 are rejected without migration.
- Scope, evidence classification and validation boundaries: [Z80_EXEC_BASE_JP_CC_NN_SLICE.md](../../docs/z80/Z80_EXEC_BASE_JP_CC_NN_SLICE.md).

## Z80-EXEC-BASE — JR e

- Implementado somente o opcode não prefixado `JR e` (`0x18`). O byte de deslocamento é lido como `i8` em complemento de dois; o destino é `PC_after_operand + displacement`, com wrapping de 16 bits.
- A referência ZiLOG UM008001-1000 documenta 3 M-cycles / 12 T-states (`4,3,5`) e nenhuma flag afetada. O modelo executa M1 (4T), MemoryRead do displacement (3T) e cinco obrigações CPU-locais (5T). O ciclo interno é representação de software; não afirma pinos ou edges físicas.
- WAIT externo e snapshot/restore são preservados na leitura do displacement. Snapshot da CPU passa a v9 e registra a continuação relativa; versões 1–8 são rejeitadas sem migração.
- A atualização de PC para o destino ocorre ao completar a última obrigação interna T12 como fronteira determinística do modelo, não como afirmação de edge física de latch. R avança uma vez no M1; flags permanecem inalteradas.
- Evidência, classificação FACT/INFERENCE/UNKNOWN e limites: [Z80_EXEC_BASE_JR_E_SLICE.md](../../docs/z80/Z80_EXEC_BASE_JR_E_SLICE.md).

## Z80-EXEC-BASE — INC/DEC 16-bit register pairs

- Implemented unprefixed `INC ss` / `DEC ss` for BC, DE, HL and SP (03/13/23/33 and 0B/1B/2B/3B).
- Implemented unprefixed `ADD HL,ss` for BC, DE, HL and SP (09/19/29/39).
- INC/DEC ss remains 6 T-states; ADD HL,ss is 11 T-states in three M-cycles (4,4,3). After the existing four-T M1 fetch, the model schedules CPU-local internal T-state actions. For ADD HL,ss, the seven-T local continuation reflects the documented remaining 4+3 T-state lengths; it does not assert physical bus pins or a silicon register-write edge.
- The CHRONOS bridge grants CPU-local internal T-states without opening a bus-adapter transaction. SMS machine stepping advances common time without memory or I/O effects.
- ADD HL,ss updates H from carry out of bit 11, resets N and updates C from carry out of bit 15; S/Z/PV are unaffected. F3/F5 remain UNKNOWN and are preserved deterministically, not claimed as silicon behavior.
- INC/DEC ss leaves documented S/Z/PV/C unchanged; H/N are undefined in the source table. The model preserves the stored F byte deterministically, without claiming physical H/N behavior.
- Snapshot v6 records and validates both continuations; versions 1–5 are rejected.
- Scope, evidence classification and validation boundaries: [Z80_EXEC_BASE_ADD_HL_SS_SLICE.md](../../docs/z80/Z80_EXEC_BASE_ADD_HL_SS_SLICE.md) and [Z80_EXEC_BASE_INC_DEC_RR_SLICE.md](../../docs/z80/Z80_EXEC_BASE_INC_DEC_RR_SLICE.md).

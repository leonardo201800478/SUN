# Z80-07C — contrato do ciclo Interrupt Acknowledge (INTACK)

**Estado:** MERGED pela PR #2138 (merge SHA `99c3c852d6a0a90efd4504c0986c24ca64edd717`); HEAD validado `8254e254f46431cc236ddbafd946dc28b1bbf312`; SUN V2 CI `52009174481` e R4 `52009174482` SUCCESS. Seis-T INTACK com T4 refresh tail e serviços IM1/IM2 genérico integrados.
**Política de continuação:** uma única PR funcional aberta por vez; a próxima fecha 07E IM0. SMS1 continua IM1-only.
**Dependência:** Z80-07B validada no SHA `5f890dc77e82b02f19471787fa1814f49ad5d4bd`.
**Fonte primária:** ZiLOG, *Z80 CPU User Manual*, UM008011-0816, Figure 9, pp. 12–13; WAIT rule, p. 7; CPU Response, pp. 19–20.
**Fontes complementares:** ZiLOG, *Z80 CPU Product Specification* 03-0027-02; *Z80 Family CPU Peripherals User Manual* UM0081; SMS Power, *SMS Official Docs*.

## 1. Separação de responsabilidades

O ciclo preserva quatro efeitos distintos:

1. **Aceitação CPU:** 07B decide no boundary e persiste `int_accept_pending`.
2. **INTACK bus cycle:** CPU emite M1 especial com IORQ; não é OpcodeFetch, IoRead nem MemoryRead.
3. **Vector SAMPLE:** necessário quando o modo consome o byte (IM0/IM2); IM1 ignora o byte.
4. **Device acknowledge effect:** estado do dispositivo reconhecedor é independente do byte amostrado e exige declaração explícita `NONE | COMMIT(plan) | UNKNOWN`.

O adapter só admite INTACK com autorização opaca vinculada a profile, dispositivo, operação e generation. `UNKNOWN`, token ausente ou perfil não admitido continua bloqueado antes de mutação.

## 2. Forma temporal e sinais

**FACT — UM008011-0816, Figure 9:** INT é amostrada na borda de subida do clock final da instrução. Se aceita, a CPU gera M1 especial; IORQ é ativado em lugar do MREQ normal para o dispositivo colocar um vetor de 8 bits no barramento. Dois TW automáticos são adicionados ao ciclo.

| Ordem | Estado | Obrigação |
|---:|---|---|
| 1 | T1 | Início do M1 especial; endereço PC; M1 ativo; IORQ inativo |
| 2 | T2 | PC mantido; M1 ativo; observar WAIT na borda aplicável |
| 3 | TW1 automático | Primeiro TW obrigatório; IORQ ativo para acknowledge; observar WAIT |
| 4 | TW2 automático | Segundo TW obrigatório; manter acknowledge; observar WAIT |
| 5 | T3 | Janela de SAMPLE do vetor quando o modo exigir; M1/IORQ ativos; PC não incrementa; R ainda não atualiza |\n| 6 | T4 | Refresh tail; M1/IORQ liberados, MREQ/RFSH ativos; refresh_address expõe I:R; R incrementa uma vez; ledger termina; PC não incrementa |

A representação V2 contém seis T-states: T1, T2, TW1, TW2, T3 e T4. Os dois TW automáticos são obrigatórios. T3 mantém a janela de SAMPLE; T4 representa o refresh tail, com endereço I:R separado do endereço de identidade do INTACK. A subdivisão T3/T4 é INFERENCE apoiada pela contagem total ZiLOG e trace independente, não afirmação de sub-edge físico.

Sinais esperados na granularidade do grant:
- M1 e IORQ estão ativos na janela de SAMPLE representada pelo grant T3; são liberados no T4.
- IORQ ativo durante TW1/TW2 e no início da janela T3.
- RD e WR inativos durante INTACK.
- MREQ não é usado como leitura comum para acknowledge. No T4, MREQ/RFSH são expostos ativos e `refresh_address` carrega I:R; `address` permanece PC para identidade do transaction descriptor. Não é criada uma transação de leitura de memória Refresh.
- PC permanece no endereço da próxima instrução; não incrementa durante INTACK.
- R incrementa uma vez na conclusão do T4; PC não incrementa.

**Limite de evidência e representação:** a figura oficial mostra a janela do vetor em torno de T3 e a transição de PC para refresh, mas não descreve em prosa uma borda sub-T-state universal de SAMPLE nem o commit interno de todo periférico. O boundary V2 `InterruptVectorT3` é `HYPOTHESIS/INFERENCE`, não FACT. A bridge concede T-states inteiros: no T4, `refresh_address` expõe I:R, MREQ/RFSH são ativos e o incremento arquitetural de R ocorre; o campo `address` permanece no PC para identidade estável do transaction descriptor. Não é emitida uma transição sub-T-state independente dentro de T3/T4; essa borda física permanece `UNKNOWN`.

### 2.1 Cross-check of the Gemini research report against the primary manual

The attached report attributes a six-state sequence to Figure 12 and says WAIT is sampled only at TW2. The Figure 12 attribution is wrong, but the six-clock total is corroborated by the CPU response timing:

- **UM008011-0816 Figure 9, p. 13** is the Interrupt Request/Acknowledge Cycle. It labels `Last T State → T1 → T2 → TW* → TW* → T3`; the final T3 segment does not explicitly subdivide the refresh tail in its label.
- **UM008011-0816 Figure 12, p. 14** is Power-Down Acknowledge, not INTACK. The report's Figure 12 reference is misattributed.
- **UM008011-0816 WAIT State, p. 7** samples WAIT on the falling edge of T2 and each subsequent automatic TW. V2 retains observations at T2, TW1 and TW2.
- **CPU Response, p. 19** says IM1 takes two clocks more than NMI; p. 20 decomposes IM2 as 19 clocks (7 acknowledge/vector + 6 stack + 6 table fetch).
- **OBSERVATION:** floooh's cycle-stepped Z80 netlist trace shows six acknowledge T-states, one extra internal clock and two 3T stack writes for 13T IM1. Its author warns that the netlist may be Z8400-derived; this is corroboration, not silicon identity.
- **INFERENCE adopted:** V2 splits the final segment into T3 vector SAMPLE and T4 refresh tail. The physical sub-edge within the printed Figure 9 T3 label remains UNKNOWN.

**Implementation disposition:** six states T1/T2/TW1/TW2/T3/T4; WAIT observations T2/TW1/TW2. The two automatic TW states remain mandatory; external TW repeats only while WAIT remains asserted at each sample.
## 3. WAIT

**FACT — UM008011-0816, seção WAIT State, p. 7:** WAIT é observado na borda de descida de T2 e em cada estado automático TW subsequente.

Contrato V2:
- emitir observações tipadas em T2, TW1 e TW2;
- os dois TW automáticos sempre acontecem;
- se WAIT permanecer assertado após os dois TW obrigatórios, inserir TW externo adicional, repetindo a observação em cada TW externo até desassertar;
- registrar fonte `External`, `SoftwareProfile` ou `Fixture` sem confundir fixture com pino físico;
- manter endereço, sinais e identidade de transação estáveis durante a extensão;
- nunca permitir que grant ou amostra sejam consumidos duas vezes.

O contrato de falling-edge do manual é FACT. A interpretação de que os dois TW obrigatórios satisfazem pedidos de WAIT observados antes do TW2, adicionando TW externo somente se WAIT continuar ativo no sample de TW2, é HYPOTHESIS/INFERENCE e está coberta por testes discriminantes do ledger. A afirmação Gemini de WAIT somente em TW2 é incompleta. V1 confirma o total de três T-states-base + dois TW automáticos (5T), mas é usado apenas como referência comportamental; não copiar sua arquitetura.

## 4. Vector SAMPLE e modo

- IM0: byte fornecido é o primeiro opcode; operandos posteriores seguem decoder/PC conforme 07E.
- IM1: byte ignorado pela CPU; o ciclo INTACK ainda ocorre.
- IM2: byte é o vetor baixo usado para formar o endereço da tabela; serviço e leituras pertencem a 07D.
- Descritor do adapter permite SAMPLE opcional somente quando o modo exigir; ausência de SAMPLE em IM1 não pode ser confundida com transação sem contrato.
- Quando SAMPLE é exigido, deve ser exactly-once, associado à mesma transaction key e boundary declarado.

**FACT — UM008011-0816:** o dispositivo pode colocar vetor de 8 bits no barramento durante M1 especial. O manual descreve sete bits + LSB zero como convenção para entradas da tabela IM2 de periféricos da família Z80; isso não autoriza truncar o byte recebido pelo core. A composição do endereço fica em 07D.

## 5. Efeito do dispositivo (separado do SAMPLE)

A autorização declara explicitamente:
- `NONE`: acknowledge não altera estado do dispositivo;
- `COMMIT(plan)`: dispositivo aplica efeito nomeado exatamente uma vez no boundary próprio do contrato daquele dispositivo;
- `UNKNOWN`: operação bloqueada.

A referência V1 usa `Z80_INT_ACK_BASE_TSTATES = 3` e `Z80_INT_ACK_AUTOMATIC_WAIT_TSTATES = 2`, totalizando 5T antes de WAIT externo; testes V1 confirmam o total e o incremento único de R. Isso é corroborativo de software, não prova física nem arquitetura a copiar. O manual de periféricos UM0081 descreve periféricos daisy-chain que colocam vetor e entram em estado *under service* durante M1+IORQ. Esse comportamento é device-specific; não generalizar sua borda de COMMIT para qualquer periférico.

**SMS1 software-compatibility profile:**
- SMS Official Docs documenta IM1 como modo usado pelo SMS/Mk3 e descreve leitura do status VDP no port `$BF` como operação que limpa a solicitação de interrupção.
- Não há evidência de que M1+IORQ sozinho limpe estado IRQ do VDP.
- Para `sms1-ntsc-japan`, contrato de software adotado: `device_effect = NONE` no INTACK; nível INT continua pertencendo ao VDP e só muda quando o próprio estado/enable do VDP determinar (por exemplo, leitura do status).
- Classificação: `HYPOTHESIS/INFERENCE` / software-compatibility contract; não prova silício nem identidade física.
- Daisy-chain ou outros perfis sem autorização explícita permanecem `UNKNOWN/BLOCKED`.

## 6. Integração Rust/CHRONOS

1. Consumir `int_accept_pending` somente ao iniciar INTACK real; não reservar IDs de opcode/operandos normais.
2. Criar execução retomável `InterruptAcknowledge` com fase, contador de TW, transaction ID, modo, PC, refresh address e estado de SAMPLE.
3. Expor `Z80Action::InterruptAcknowledge` com sinais M1/IORQ/MREQ/RD/WR/RFSH, WAIT sample e vector sample.
4. Admitir `BusOperation::InterruptAcknowledge` no adapter somente com autorização opaca válida.
5. Manter SAMPLE e COMMIT separados no ledger; efeito device-side não pode ser inferido da presença de sample.
6. CHRONOS concede cada T-state; CPU/adapter/bridge não avançam tempo por conta própria.
7. Persistir fase no snapshot CPU-local e marcadores/grant/plan/endpoint na bridge/adapter; até 08A, declarar limites de snapshot composto sem fingir atomicidade.
8. Falha, autorização inválida, transação obsoleta ou replay ambíguo falham sem duplicar SAMPLE/COMMIT.

## 7. Testes discriminantes obrigatórios

- Sequência base exata de seis T-states (T1, T2, TW1, TW2, T3, T4), incluindo dois TW automáticos e refresh tail.
- M1 + IORQ ativos na janela; RD/WR inativos; sem leitura comum de memória/I/O.
- PC não incrementa; T3 amostra vetor; T4 expõe refresh_address=I:R e R incrementa exatamente uma vez.
- WAIT inativo: sem TW externo adicional.
- WAIT assertado em T2/TW1/TW2 e persistente: retenção/extensão determinística conforme falling-edge; WAIT liberado: conclusão correta.
- IM1 não exige vector SAMPLE; IM0/IM2 exigem quando autorizados.
- Vector SAMPLE ausente/duplicado/trocado/stale rejeitado sem mutação.
- SMS1: device effect NONE; INT permanece nível externo e não é limpo pelo INTACK.
- Daisy-chain sem token ou com efeito UNKNOWN: bloqueado antes de avançar tempo/mutar estado.
- COMMIT device-side (fixture autorizado) exactly-once, separado de SAMPLE; retry/replay não duplica efeito.
- Snapshot/restore em T1, T2, TW1, TW2, T3 e T4; equivalência com execução contínua e partições diferentes de grants.
- A saída de trace deve distinguir `refresh_address` (metadado de CPU) da forma de pinos do refresh; não emitir uma leitura de memória `Refresh`; manter transaction address estável e refresh_address separado.
- Erro CHRONOS/adapter preserva corte causal sem consumir T-state duas vezes.

## 8. Continuação de serviço IM1 (07D)

**Estado:** IMPLEMENTED candidate na PR #2138; aguarda CI/R4 no HEAD 846c0c666fafb408467274ddcdca1c8966ed92c5.

- Ao concluir INTACK T4 em IM1, o core entra diretamente na continuação de serviço RST 38h. Não há fetch de opcode, não há SAMPLE de vetor e o PC permanece como endereço de retorno.
- A continuação reutiliza o sequenciador de stack-entry já validado: um T5 interno após os seis T-states INTACK, escrita do byte alto do PC em `SP-1`, depois byte baixo em `SP-2`; cada escrita tem transação/ledger próprios, WAIT em T2, COMMIT em `MemoryWriteWrDeassert` e snapshot/restore retomável.
- O PC muda para `0038h` somente após o commit da escrita low. SP usa wrapping de 16 bits. Flags e WZ não recebem mutações inventadas; WZ permanece como estava/UNKNOWN.
- O estado sintético RST é metadado da continuação de serviço, não um opcode lido do barramento. Snapshot CPU-local sobe para v45; snapshot Mode1 no estado antigo `InterruptAcknowledgeComplete` é rejeitado.
- Testes adicionados no core percorrem INTACK, snapshot em cada fase, T5 e ambas as escritas, incluindo wrap de SP `0000h → FFFFh → FFFEh`. Teste de SMS machine executa a mesma sequência através do bus path com stack em system RAM.

### 8.1 Reconciliação de timing — software model VALIDATED; sub-edge físico INFERENCE

- FACT (ZiLOG UM008011-0816, CPU Response pp. 19–20): IM1 consome dois clocks a mais que NMI; IM2 é descrito como 19 clocks: 7 acknowledge/vector + 6 stack + 6 table fetch.
- OBSERVATION (floooh, cycle-stepped Z80 netlist trace): a tabela IM1 mostra seis T-states de acknowledge, um clock interno adicional e duas escritas de três T-states cada (13 no total). O autor alerta que o netlist pode derivar de Z8400 e conter diferenças undocumented; serve como corroboration de timing, não identidade de silício.
- INFERENCE adotada no V2: INTACK é modelado como T1/T2/TW1/TW2/T3(vector SAMPLE)/T4(refresh tail). O T3 mantém a amostra de vetor; T4 conduz endereço I:R, MREQ/RFSH, incrementa R e encerra o ledger. IM1 fica 6T INTACK + T5 interno + 6T stack = 13T. IM2 poderá compor 6T INTACK + T5 + 6T stack + 6T table = 19T.
- O diagrama ZiLOG Figure 9 (p. 13) rotula o segmento final como T3 sem explicitar a subdivisão; a interpretação T3/T4 é uma inferência coerente com a prosa, a contagem total e o trace independente. O software model foi validado no CI/R4 acima; manter a subdivisão física sub-edge de T3/T4 como INFERENCE, sem afirmar identidade de silício.
- O snapshot v45 persiste o byte bruto amostrado entre T3 e T4. O core não mascara nem normaliza o vetor.

## 9. Itens fora de 07C/07D IM1

- Serviço IM2 (tabela, vetor bruto, wrap, WAIT e stack): permanece em 07D.
- Opcode injetado e prefixos IM0: 07E.
- Snapshot composto atômico CPU + adapter + bridge + CHRONOS: 08A.
- BUSREQ/BUSACK: etapa própria obrigatória antes de declarar Z80 genericamente completo. UM008011-0816 diz que BUSREQ ativo impede aceitação INT e que NMI/INT não são aceitas durante bus grant. SMS normal pode não exercer esse caminho, mas CPU genérica deve representá-lo.
- Reset, E7, modularização e E8: etapas do plano-mestre #2137.

## 10. Referências

1. ZiLOG, *Z80 CPU User Manual*, UM008011-0816, Figure 9, pp. 12–13; WAIT State, p. 7; Interrupt Response, pp. 19–20: https://www.zilog.com/docs/z80/um0080.pdf
2. ZiLOG, *Z80 CPU Product Specification*, 03-0027-02 (Mar. 1978), Timing Waveforms, INTACK: https://bitsavers.trailing-edge.com/components/zilog/z80/03-0027-02_Z80_CPU_Product_Specification_Mar78.pdf
3. ZiLOG, *Z80 Family CPU Peripherals User Manual*, UM0081, Interrupt Acknowledge Cycle: https://www.z80.info/zip/um0081.pdf
4. SMS Power, *SMS Official Docs*, INT / VDP status: https://www.smspower.org/Development/SMSOfficialDocs
5. Relatório de pesquisa Gemini anexado ao projeto — fonte complementar; não substitui manuais primários nem altera a classificação de evidência.


## 9. Continuação IM2 genérica — VALIDATED, autorização não ampliada

O sample bruto de T3 é consumido pela continuação IM2 após o T4 refresh tail. O core forma (I << 8) | raw_vector sem normalizar nem aplicar máscara genérica. A convenção ZiLOG de vetor de periférico com sete bits e LSB zero pertence ao dispositivo/perfil e não altera o byte bruto preservado pelo bus contract.

Sequência validada: T1/T2/TW1/TW2/T3 sample/T4 refresh → T5 interno → escrita de PC high em SP-1 → escrita de PC low em SP-2 → leitura de vetor low → leitura de vetor high → InstructionBoundary. As leituras usam wrap u16, inclusive FFFFh→0000h. WAIT e cada ponto de suspensão têm snapshot/restore. O total do modelo é 19T.

A validação de contexto não congela linhas de entrada: INT pode desassertar e NMI pode gerar edge pendente durante o serviço; ambos permanecem no estado arquitetural externo. O contexto verifica somente os campos internos que devem permanecer invariantes.

Fail-closed permanece: o core genérico IM2 não cria autorização para SMS1 nem qualquer outro dispositivo. SMS1 continua IM1-only. Nenhuma capability IM2 foi concedida. WZ/MEMPTR não recebe valor novo sem evidência.

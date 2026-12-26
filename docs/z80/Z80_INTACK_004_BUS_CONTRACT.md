# Z80-07C — contrato do ciclo Interrupt Acknowledge (INTACK)

**Estado:** contrato de implementação; código 07C em andamento na PR funcional-mestre #2138.
**PR funcional-mestre:** #2138 — Draft; merge bloqueado até fechamento integral do Z80.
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
| 5 | T3 | Grant representa a janela de SAMPLE do vetor; SAMPLE quando o modo exigir; release de M1/IORQ e refresh tail ocorrem próximo/ao final de T3, sem subfase elétrica separada; incrementar R uma vez; PC não incrementa |

A representação V2 contém cinco T-states: T1, T2, TW1, TW2 e T3 (três estados-base + dois TW automáticos). A Figura 9 não autoriza um T4 adicional. O refresh ocorre no trecho final do ciclo especial, representado dentro do T3; os dois TW automáticos não podem ser substituídos por WAIT de fixture nem eliminados quando WAIT externo está inativo.

Sinais esperados na granularidade do grant:
- M1 e IORQ estão ativos na janela de SAMPLE representada pelo grant T3; o manual indica que ambos retornam próximos de T3, mas a ordem/borda intra-T3 não é exposta pelo modelo atual.
- IORQ ativo durante TW1/TW2 e no início da janela T3.
- RD e WR inativos durante INTACK.
- MREQ não é usado como leitura de memória para acknowledge; o manual mostra MREQ/RFSH no refresh próximo ao final de T3. O modelo atual não emite esse pulso sub-T-state: `refresh_address` é metadado e o R arquitetural atualiza na conclusão de T3, sem criar um T-state adicional.
- PC permanece no endereço da próxima instrução; não incrementa durante INTACK.
- R incrementa uma vez no refresh tail do ciclo (no T3); PC não incrementa.

**Limite de evidência e representação:** a figura oficial mostra a janela do vetor em torno de T3 e a transição de PC para refresh, mas não descreve em prosa uma borda sub-T-state universal de SAMPLE nem o commit interno de todo periférico. O boundary V2 `InterruptVectorT3` é `HYPOTHESIS/INFERENCE`, não FACT. A bridge atual concede T-states inteiros: `refresh_address` é exposto como metadado de trace e o incremento arquitetural de R ocorre na conclusão de T3; não é emitida uma transição sub-T-state independente de MREQ/RFSH para o refresh tail. Não alegar que a forma elétrica completa do refresh está modelada. A modelagem física desse trecho permanece `UNKNOWN` até a bridge suportar e validar a granularidade necessária.

### 2.1 Cross-check of the Gemini research report against the primary manual

The attached report `Pesquisa Técnica — Fechamento Integral do Z80 (SUN Emulator V2).md` attributes a six-state INTACK sequence (T1/T2/TW1/TW2/T3/T4/T4) to UM008011-0816 Figure 12 and claims WAIT is sampled only at TW2. This attribution is not supported by the cited manual:

- **UM008011-0816 Figure 9, p. 13** is the Interrupt Request/Acknowledge Cycle. It labels exactly `Last T State → T1 → T2 → TW* → TW* → T3`; the special cycle has five T-states and two automatic TW states. There is no INTACK T4.
- **UM008011-0816 Figure 12, p. 14** is the Power-Down Acknowledge cycle, not INTACK. The report's Figure 12 reference is therefore misattributed.
- **UM008011-0816 Timing / WAIT State, p. 7** says WAIT is sampled on the falling edge of T2 and every subsequent automatic TW; when active, another WAIT state is entered in the following cycle. With the two mandatory INTACK TW states, the modeled observation points are T2, TW1 and TW2.
- Figure 9 places M1/IORQ release and the refresh-address/MREQ transition near T3, while the data bus is marked `In` near T3. It does not specify a universal sub-T-state SAMPLE/COMMIT edge. The T3 action is therefore anchored to the vector-sample window; release/refresh sub-edges remain `HYPOTHESIS/INFERENCE` or `UNKNOWN` and are not presented as physical pin-level completion.

**Implementation disposition:** retain the five-state sequence and T2/TW1/TW2 WAIT observations. The interpretation that the two mandatory TW states satisfy WAIT requests observed earlier, with an extra external TW only when WAIT remains active at the TW2 sample, is an explicit `HYPOTHESIS/INFERENCE` tested by the bus ledger; it is not promoted to a physical FACT without a discriminating hardware trace.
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

- Sequência base exata de cinco T-states (T1, T2, TW1, TW2, T3), incluindo dois TW automáticos.
- M1 + IORQ ativos na janela; RD/WR inativos; sem leitura comum de memória/I/O.
- PC não incrementa; refresh address usa I:R no tail de T3; R incrementa exatamente uma vez.
- WAIT inativo: sem TW externo adicional.
- WAIT assertado em T2/TW1/TW2 e persistente: retenção/extensão determinística conforme falling-edge; WAIT liberado: conclusão correta.
- IM1 não exige vector SAMPLE; IM0/IM2 exigem quando autorizados.
- Vector SAMPLE ausente/duplicado/trocado/stale rejeitado sem mutação.
- SMS1: device effect NONE; INT permanece nível externo e não é limpo pelo INTACK.
- Daisy-chain sem token ou com efeito UNKNOWN: bloqueado antes de avançar tempo/mutar estado.
- COMMIT device-side (fixture autorizado) exactly-once, separado de SAMPLE; retry/replay não duplica efeito.
- Snapshot/restore em T1, T2, TW1, TW2 e T3; equivalência com execução contínua e partições diferentes de grants.
- A saída de trace deve distinguir `refresh_address` (metadado de CPU) da forma de pinos do refresh; não contabilizar um sexto T-state nem emitir uma leitura de memória `Refresh`.
- Erro CHRONOS/adapter preserva corte causal sem consumir T-state duas vezes.

## 8. Continuação de serviço IM1 (07D)

**Estado:** IMPLEMENTED candidate na PR #2138; aguarda CI/R4 no HEAD `8c4a8440e24dee54865fb1d1a6d2d4255df29309`.

- Ao concluir INTACK T3 em IM1, o core entra diretamente na continuação de serviço RST 38h. Não há fetch de opcode, não há SAMPLE de vetor e o PC permanece como endereço de retorno.
- A continuação reutiliza o sequenciador de stack-entry já validado: um T5 interno, escrita do byte alto do PC em `SP-1`, depois byte baixo em `SP-2`; cada escrita tem transação/ledger próprios, WAIT em T2, COMMIT em `MemoryWriteWrDeassert` e snapshot/restore retomável.
- O PC muda para `0038h` somente após o commit da escrita low. SP usa wrapping de 16 bits. Flags e WZ não recebem mutações inventadas; WZ permanece como estava/UNKNOWN.
- O estado sintético RST é metadado da continuação de serviço, não um opcode lido do barramento. Snapshot CPU-local sobe para v44; snapshot Mode1 no estado antigo `InterruptAcknowledgeComplete` é rejeitado.
- Testes adicionados no core percorrem INTACK, snapshot em cada fase, T5 e ambas as escritas, incluindo wrap de SP `0000h → FFFFh → FFFEh`. Teste de SMS machine executa a mesma sequência através do bus path com stack em system RAM.

### 8.1 Reconciliação de timing — modelo adotado como INFERENCE, validação pendente

- FACT (ZiLOG UM008011-0816, CPU Response pp. 19–20): IM1 consome dois clocks a mais que NMI; IM2 é descrito como 19 clocks: 7 acknowledge/vector + 6 stack + 6 table fetch.
- OBSERVATION (floooh, cycle-stepped Z80 netlist trace): a tabela IM1 mostra seis T-states de acknowledge, um clock interno adicional e duas escritas de três T-states cada (13 no total). O autor alerta que o netlist pode derivar de Z8400 e conter diferenças undocumented; serve como corroboration de timing, não identidade de silício.
- INFERENCE adotada no V2: INTACK é modelado como T1/T2/TW1/TW2/T3(vector SAMPLE)/T4(refresh tail). O T3 mantém a amostra de vetor; T4 conduz endereço I:R, MREQ/RFSH, incrementa R e encerra o ledger. IM1 fica 6T INTACK + T5 interno + 6T stack = 13T. IM2 poderá compor 6T INTACK + T5 + 6T stack + 6T table = 19T.
- O diagrama ZiLOG Figure 9 (p. 13) rotula o segmento final como T3 sem explicitar a subdivisão; a interpretação T3/T4 é uma inferência coerente com a prosa, a contagem total e o trace independente. Manter como INFERENCE até validação automatizada e nova evidência primária; não afirmar sub-edge físico dentro de T3/T4.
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

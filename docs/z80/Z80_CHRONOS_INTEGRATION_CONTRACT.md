> **Atualização de estado — 30/12/2026:** a PR #2223 fechou a primeira fatia F1 de execução direta e composição real Z80/CHRONOS/Bus/SMS, preservando os contratos descritos. Isso não significa conclusão de F2, cobertura integral do Z80, snapshot persistente do coordinator CHRONOS ou gameplay geral. Os detalhes de integração e os checkpoints antigos permanecem evidência vinculada aos seus SHAs; consulte [OPERATIONAL_STATE_20261230.md](../../OPERATIONAL_STATE_20261230.md) para status corrente.

---

> **Estado vigente — 27/12/2026:** o corpo deste contrato conserva a decisão arquitetural original e os detalhes de causalidade. Status de tarefas, SHAs e frases PENDING de seções históricas descrevem o baseline quando foram registradas; para o estado operacional, use `Z80_COMPLETION_TRACKING_PLAN_20261226.md` e `OPERATIONAL_STATE_20261227.md`.

# Z80 V2 — contrato de integração com CHRONOS

**Projeto:** SUN V2
**Sistema prioritário:** Sega Master System (SMS)
**Baseline de evidência V1:** `207ccc4cebbc4f8c0aed45c68262eae963491689`
**Base histórica:** PR #1368; atualizações de estado e limites em 27/12/2026
**Fundação CHRONOS:** PR #1368 (histórico); evolução posterior registrada nos contratos INTACK, RESET e snapshot composto
**Status atualizado (27/12/2026):** bridge Z80/CHRONOS, adapter transacional, interrupções 07A–07E, RESET V2 e snapshot bridge-owned integrados. PR #2153 compõe o estado bridge-owned na máquina/runtime SMS; o snapshot global do coordinator CHRONOS e replay externo/persistente continuam fora do escopo.

## 1. Decisão de arquitetura

O Z80 será um **dispositivo temporal participante do CHRONOS**. Ele não será implementado dentro do crate `chronos-time`.

A separação de ownership é obrigatória:

| Responsabilidade | Proprietário |
|---|---|
| Tempo virtual comum, avanço limitado, horizonte seguro e coordenação causal | CHRONOS |
| Clock domain do perfil e conversão exata entre ciclos locais e tempo comum | CHRONOS |
| Estado arquitetural e microestado do Z80 | Z80 |
| Decode, semântica de instruções, flags, prefixos e interrupções | Z80 |
| Intenção de ciclo de barramento e ponto de suspensão da CPU | Z80 |
| Transação pendente, WAIT externo, amostragem e commit do efeito | Barramento/dispositivo conforme contrato |
| GUI, pacing, áudio e vídeo de apresentação | Host; sem autoridade temporal |

O crate futuro do Z80 deve depender da API temporal V2 necessária, mas CHRONOS não deve depender do Z80. O crate de tempo não deve conhecer opcodes, registradores, flags ou detalhes de instrução.

**Regra:** CPU não mantém um relógio de máquina independente, não avança o tempo comum e não chama um scheduler próprio. CHRONOS concede/progride tempo; o Z80 consome a progressão e expõe a próxima obrigação causal.

## 2. Modelo de execução

A execução é uma máquina de estados retomável, não uma chamada atômica que soma T-states ao final da instrução.

Em cada ponto de continuação, o Z80 deve poder produzir uma intenção tipada, conceitualmente:

- `BusCycle(request)`: operação de memória, I/O, opcode fetch, refresh ou acknowledge, com identidade e atributos necessários ao contrato;
- `InternalCycles(count, kind)`: ciclos internos sem efeito externo de barramento;
- `InstructionBoundary`: fronteira semântica em que o contrato permite observar interrupções/estado;
- `Halted`: estado HALT aguardando condição de saída definida pelo Z80.

Esses nomes são conceituais; não congelam enumeração ou API Rust.

O fluxo causal é:

1. CHRONOS estabelece o horizonte seguro e o instante comum corrente.
2. O coordenador solicita ao Z80 o próximo passo executável.
3. O Z80 retorna uma intenção e preserva seu microestado antes de qualquer suspensão.
4. Para um ciclo de barramento, o barramento admite uma transação identificada; amostragem e commit são marcos independentes.
5. CHRONOS avança até a próxima fronteira causal/deadline permitida, sem ultrapassar o horizonte seguro.
6. O barramento conclui ou mantém a transação aguardando WAIT/dependência; cada efeito é aplicado exactly-once.
7. A conclusão é entregue ao Z80 pela identidade da transação; o Z80 retoma da fase salva.
8. O ciclo continua até o próximo limite observável ou o alvo coarse-grained do host.

O host continua limitado às operações coarse-grained já definidas. Não haverá callback de GUI por instrução, M-cycle ou T-state.

## 3. Granularidade temporal e M1

A granularidade será a menor fronteira necessária para preservar um comportamento observável, não um evento global por T-state por princípio.

- M1 não pode ser colapsado em um fetch atômico se isso apagar amostragem do opcode, refresh, WAIT, acknowledge ou outra fronteira observável.
- Ciclos internos contíguos podem ser agrupados somente quando a matriz de evidências demonstrar que nenhum ponto intermediário precisa ser observado.
- O instante de início da instrução, amostragem do dado, commit do efeito e conclusão do ciclo são distintos e não intercambiáveis.
- Fases elétricas e precedência física não podem ser inferidas da ordem de inserção de eventos.
- A estrutura física da agenda CHRONOS permanece fora deste contrato e será escolhida por benchmark.

A redução de dispatches M1 observada como oportunidade na V1 não está autorizada por este documento. Qualquer agregação futura exige equivalência de traces para opcode sampling, refresh, WAIT, interrupções, snapshot e efeitos de barramento.

## 4. WAIT e transações

A integração deve manter três conceitos separados:

1. **TW automático do Z80:** parte da semântica temporal do ciclo/instrução, conforme a classe de operação e a documentação Zilog.
2. **WAIT externo:** condição amostrada nos pontos definidos pelo contrato Z80; pode suspender e prolongar uma transação.
3. **WAIT de fixture:** mecanismo de teste, nunca evidência de sinal físico conectado ao SMS.

Uma transação deve preservar, no mínimo:

- owner/dispositivo e identidade estável;
- geração ou mecanismo equivalente de fencing;
- operação, endereço, dados e classe de ciclo;
- instante de início e próxima fronteira requerida;
- progresso temporal consumido;
- estado/origem de WAIT e próxima amostragem;
- marcadores independentes de sample e commit;
- resultado ou erro terminal;
- estado necessário para snapshot e retomada.

A admissão de uma transação não aplica o efeito. O efeito de escrita/acknowledge só ocorre na fronteira de commit declarada e uma única vez. Cancelamento não desfaz efeito irreversível. Reset/cancelamento deve invalidar gerações antigas para que nenhuma conclusão obsoleta retome a CPU.

Não inserir WAIT físico de VDP/PSG por conveniência. A fonte física de WAIT do perfil SMS continua sujeita à evidência identificada no inventário.

## 5. Interrupções e fronteiras de observação

O Z80 mantém a semântica de INT, NMI, IFF1/IFF2, EI delay, DI, HALT e IM 0/1/2. CHRONOS coordena quando as linhas dos dispositivos se tornam observáveis pela CPU; não decide a semântica da CPU.

A implementação deve distinguir:

- publicação/alteração da linha INT ou NMI pelo dispositivo;
- ponto de amostragem da CPU;
- início do acknowledge;
- amostragem do vetor, quando aplicável;
- eventual efeito de acknowledge no dispositivo e seu commit.

A fronteira exata de cada comportamento deve vir do contrato R1 e da fonte aplicável. Se presença ou fronteira de commit do efeito de acknowledge permanecer UNKNOWN, snapshots nesse intervalo devem respeitar a limitação de snapshot não suportado; não inventar replay ou supressão.

**API de captura e aceitação — candidato Z80-07B:** `Z80::set_interrupt_lines(int_active, nmi_active)` recebe níveis lógicos (true = pino físico ativo-baixo assertado), atualiza o nível INT/NMI e latches `nmi_edge_pending` em uma transição NMI inativo→ativo. O coordenador publica a mudança na fronteira causal CHRONOS. No boundary de instrução reconhecido pelo coordenador, o core aceita INT quando `int_level && iff1 && !ei_delay` e não existe borda NMI pendente. A aceitação é persistida separadamente em `int_accept_pending`, limpa IFF1/IFF2 e encerra HALT; a linha INT externa permanece sob propriedade do dispositivo e pode desassertar sem cancelar uma decisão já aceita. EI posterga aceitação até a instrução completa seguinte; DI limpa ambos IFFs e o atraso. NMI permanece prioritária e segue o caminho de borda já integrado pela #2136. Snapshot CPU-local candidato avança para v45 com a continuação de serviço IM1. `begin_instruction` consome `int_accept_pending` e inicia a sequência INTACK de seis T-states (T1, T2, TW1, TW2, T3 vector sample, T4 refresh tail), sem fetch normal nem IDs de opcode/operandos. O adapter/bridge exigem capability opaca por profile/device/operação; no perfil SMS1 admitido, somente IM1 recebe autorização, sem vector SAMPLE e com efeito de dispositivo NONE. O T3 captura o vetor bruto (quando autorizado); T4 expõe I:R em refresh_address, aplica refresh/R e fecha o ledger. O address de identidade do transaction descriptor permanece no PC para manter o ledger estável. Após T4, IM1 entra diretamente na continuação de restart 0038h: um T5 interno seguido do push high/low do PC em duas transações de memória independentes, com WAIT/commit e snapshot/restore. O serviço não inventa um opcode fetch; a reutilização do sequenciador RST é metadado interno. Esse IM1 é VALIDATED no HEAD exato `846c0c666fafb408467274ddcdca1c8966ed92c5`. IM2 permanece pendente em 07D e IM0 em 07E; ambos continuam fail-closed. Ver [Z80-07B acceptance contract](Z80_INT_003_ACCEPTANCE_CONTRACT.md) e [INTACK bus contract](Z80_INTACK_004_BUS_CONTRACT.md).

### 5.1 Regressão integrada Road Rash — Pause/NMI não é mecanismo de progresso

Road Rash SMS é um caso P0 de aceitação integrada. A V1 registrou o sintoma de animação de título sem progresso visual enquanto a música continuava, com avanço em passos após pressionamentos repetidos de Pause. A V1 também possui o contrato de entrada Pause dedicada por borda, encaminhada ao NMI do Z80 (PRs #284/#295; commit `d8c65544f7ac126e7c2ff0cac991d51de194790a`).

Separadamente, MAME MT09493 foi corrigido em `video/315_5124.cpp` por alteração do callback de display associado ao reload do line counter (HPos 2 → 12, PR #15837). Esse diff não altera NMI. Não presumir que o sintoma de V1 e o caso MAME têm a mesma causa.

Requisitos de regressão V2:

- O jogo deve avançar sua tela de título sem qualquer entrada Pause/NMI e sem F5; depender de Pause para destravar é FAIL.
- A linha NMI, a amostragem/aceitação pela CPU e o estado do VDP devem ser registrados como eventos/boundaries distintos.
- O teste separado de Pause deve provar uma NMI por borda de pressionamento, sem retrigger enquanto mantido, e rearmamento após liberação.
- Um pulso de Pause não pode mascarar atraso, perda, duplicação ou fase incorreta do callback de reload do VDP.
- A ordem entre callback VDP e observação NMI/CPU deve seguir o contrato CHRONOS. Empate sem evidência física permanece UNKNOWN; ordem de chamada não é precedência.
- O cenário completo está especificado em [SMS_GAME_COMPATIBILITY_REGRESSIONS.md](../testing/SMS_GAME_COMPATIBILITY_REGRESSIONS.md). A execução permanece BLOCKED até a máquina SMS V2 integrada.

### 5.2 Entrada NMI — resposta equivalente a RST

**FACT — fontes primárias Zilog:** UM008011-0816, *Nonmaskable Interrupt Response* e *CPU Response*, descreve a leitura cujo byte é ignorado, gravação do PC na pilha e restart para `0066h`; a instrução RST tem 11 T-states (`5,3,3`). O *Z80 Family Product Specifications Handbook* (Feb. 1984), seção CPU Timing, Fig. 9, mostra o M1 da resposta NMI com T1–T5. Com dois writes de memória padrão de 3T, a sequência 5+3+3=11T decorre do contrato documentado de restart. NMI não depende de IFF1; a aceitação limpa IFF1 e preserva IFF2. Fontes: [UM008011-0816](https://www.zilog.com/docs/z80/um0080.pdf), [Z80 Family Product Specifications Handbook, Fig. 9](https://bitsavers.computerhistory.org/components/zilog/z80/Z80_Family_Product_Specifications_Handbook_Feb84.pdf).

**OBSERVATION — corroboration documental independente:** [redcode/Z80](https://github.com/redcode/Z80/wiki/Interrupts) e [CPCWiki](https://www.cpcwiki.eu/index.php/Z80) também registram M1=5T e dois memory writes=3T; não são captura física de um SMS.

**OBSERVATION — implementação Z80 V2:** em uma fronteira normal, uma pendência NMI tem prioridade sobre fetch normal e nível INT: `begin_instruction` consome `nmi_edge_pending`, limpa IFF1 e inicia M1 com propósito `NmiAcknowledge`. Durante HALT, a pendência é amostrada no T4 do M1 repetido; esse T4 atualiza R e encerra `halted`, mantendo a pendência até o acknowledge começar depois da fronteira. O byte amostrado em T3 é ignorado e PC não incrementa. T4 do acknowledge atualiza R; um T-state interno `NmiInternalTState(T5)` completa o primeiro M-cycle de 5T; seguem writes de PC alto e baixo (3T cada), SP decrementado duas vezes e PC definido para `0066h`. Total: 11 T-states. IFF2 e flags permanecem. O caminho não gera uma fronteira de instrução comum; o próximo fetch começa no vetor.

**CHRONOS e limites:** cada T-state, inclusive `NmiInternalTState`, continua sendo concedido pelo CHRONOS; o Z80 não avança tempo global. A publicação da linha deve ocorrer na fronteira causal CHRONOS. A saída de HALT por NMI no T4 está implementada e coberta por teste CPU-local; aceitação INT e ciclo INTACK estão implementados como candidato 07B/07C; serviço IM0/IM1/IM2, BUSREQ/BUSACK, integração completa DI/EI com IRQ e regressão integrada Pause→NMI→RETN/VDP continuam pendentes. Snapshot CPU-local schema v43 persiste propósito M1, fases de stack-entry NMI e o novo sequenciador INTACK, inclusive suas fases T1/T2/TW1/TW2/T3.

## 6. Snapshot, restore e replay

O snapshot da máquina deve combinar, em um mesmo corte causal:

- estado arquitetural Z80;
- microestado/etapa de decode e execução;
- prefixos e bytes já consumidos;
- M-cycle/T-state/progresso interno necessário à retomada;
- transação de barramento pendente e identidade/geração;
- estado de WAIT e próxima amostragem;
- marcadores e resultados de sample/commit;
- estado CHRONOS: tempo comum, clock-domain phase/remainder, deadlines e obrigações pendentes;
- estado dos dispositivos envolvidos na causalidade.

O snapshot temporal do CHRONOS não substitui o snapshot do Z80 ou do barramento. Restore seguido de replay deve produzir a mesma continuação que execução contínua para todos os cortes declarados suportados. Cortes ambíguos devem falhar sem artefato e sem mutação parcial.

## 7. O que preservar da V1

A V1 congelada já possui um caminho temporal real: `Z80MicroSequencer` é usado por `SmsTemporalMachine`; o barramento mantém request pendente, identidade, WAIT acumulado e conclusão coordenada pelo scheduler. Isso é evidência estrutural, não autorização para copiar código.

Preservar como requisitos e reimplementar independentemente:

- estado arquitetural e registradores alternativos;
- flags documentadas e não documentadas quando observáveis;
- semântica BASE, CB, ED, DD/FD e DDCB/FDCB necessária aos jogos/testes;
- comportamento de R, WZ/MEMPTR, HALT, EI/DI e interrupções;
- requests de barramento e separação entre ciclo interno e ciclo externo;
- suspensão/retomada e atomicidade de transações;
- snapshots em safe points suportados;
- casos discriminantes já validados e limitações explicitamente aceitas.

O executor atômico `Z80::step` da V1 pode servir como comparador semântico em harnesses, mas não como arquitetura temporal V2 nem como dependência de runtime.

Não copiar automaticamente módulos V1 nem criar dependência de path da V2 para crates legados.

## 8. Limites de evidência

| Afirmação | Classificação | Consequência |
|---|---|---|
| A V1 tem `Z80MicroSequencer` retomável integrado à máquina SMS temporal | FACT de implementação no SHA congelado | Usar traces e contratos como evidência de migração |
| O barramento V1 mantém transação pendente e WAIT acumulado | FACT de implementação | Preservar o conceito; reimplementar com contrato V2 |
| WAIT de fixture prova WAIT físico SMS | UNKNOWN / não sustentado | Não assumir ligação física |
| Todo opcode exige evento por T-state | HYPOTHESIS não demonstrada | Granularidade por fronteira observável |
| Quatro transições M1 podem ser agregadas sem diferença | UNKNOWN | Não agregar sem prova diferencial |
| Estado do scheduler sozinho basta para snapshot de CPU | FALSO por contrato | Snapshot composto da máquina |
| O executor atômico e o sequenciador V1 têm semântica integralmente equivalente | UNKNOWN até crosswalk por classe | Testar instruções e traces separadamente |

Referências primárias internas:

- `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`
- `SUN-V2/docs/temporal-core/R2_REFERENCE_MODEL.md`
- `SUN-V2/docs/architecture/V1_TO_V2_INVENTORY.md`
- `SUN-V2/docs/architecture/V1_BASELINE_EVIDENCE_MATRIX.md`
- V1 baseline `207ccc4cebbc4f8c0aed45c68262eae963491689`
- CHRONOS time foundation publicada em #1368; merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`

## 9. Sequência de implementação

### Z0 — Fundação de tempo exato (publicada; validação de perfil ainda aberta)

- **Concluído como fatia técnica:** `sun-chronos-time` foi publicado pela #1368 e validado contra 96 vetores diferenciais R2 no CI da PR.
- **Ainda aberto:** provar as faixas/limites do perfil SMS antes de congelar a codificação concreta.
- **Ainda aberto:** definir o contrato mínimo do coordenador CHRONOS que concede avanço e entrega conclusões; não antecipar a estrutura da agenda.

### Z1 — Crates Z80 V2 independentes (fatia inicial publicada)

Os crates próprios `sun-z80-core`, `sun-bus-core` e `sun-z80-bus-adapter` estão publicados em `SUN-V2/crates/`, sem dependência de path para V1. A CPU não possui API para avançar o tempo comum. A separação de decoder/semântica ainda é mínima e não representa cobertura geral do Z80.

### Z2 — Primeira fatia executável discriminante (parcialmente concluída)

**Publicado:** fetch M1, NOP, leitura imediata LD A,n e escrita LD (HL),A; WAIT tipado, sample e commit exactly-once no adapter. **Pendente:** operação I/O com TW automático, WAIT externo integrado à máquina SMS, HALT e interrupção com acknowledge. Não declarar cobertura geral do Z80.

### Z3 — Equivalência e preservação

Comparar estado final, flags, bytes consumidos, requests, fronteiras de sample/commit, duração local e traces entre casos V1 congelados, modelo de execução V2 e testes independentes aplicáveis. R2 é oráculo temporal/causal, não oráculo de semântica de opcode.

### Z4 — Expansão orientada por SMS

Expandir famílias BASE/CB/ED/DD/FD/DDCB/FDCB conforme matriz de migração e testes discriminantes. Preservar somente comportamento validado ou necessário; corrigir apenas defeitos comprovados.

### Z5 — Performance

Estabelecer baseline antes de otimizar. Medir dispatch, cópias/clones transacionais, alocações, locality e latência p50/p95/p99. Separar throughput headless de frame pacing real. Nenhuma agregação M1 ou remoção de atomicidade será aceita apenas por aparência.

## 10. Critérios de aceite da integração

- CHRONOS é a única autoridade temporal comum.
- Z80 não contém scheduler/relógio de máquina independente.
- Toda suspensão preserva microestado e transação retomável.
- Sample e commit são distintos e exactly-once quando aplicável.
- TW automático, WAIT externo e WAIT de fixture permanecem distintos.
- M1, IRQ/NMI, HALT e acknowledge obedecem às fronteiras documentadas.
- Snapshot/restore/replay preservam pendências suportadas.
- Sem dependência de execução da V1.
- Sem callbacks por instrução no host.
- Testes diferenciais e CI vinculados ao SHA exato.
- Compatibilidade SMS e 60 FPS não são declarados sem validação correspondente.

**Não faz parte deste aceite:** SG-1000, YM2413, DMA/arbitragem não demonstrados, precisão elétrica universal, ZEXDOC/ZEXALL antes dos pré-requisitos semânticos, nem congelamento prematuro da agenda CHRONOS.

## 11. Refresh M1 — identidade transacional e fase de barramento (decisão de integração V2 delimitada)

### FACT — referência Zilog

O manual Zilog Z80 CPU User Manual UM008011-0816, seção **Instruction Fetch** e Figura 5 (página impressa 9), estabelece que:

- o opcode é amostrado na borda de subida de T3;
- T3/T4 do fetch são usados para refresh;
- durante a fase de refresh, o endereço no barramento muda para o endereço de refresh;
- RFSH e MREQ identificam a operação de refresh;
- RD não é gerado durante essa fase.

Fonte primária: https://www.zilog.com/docs/z80/um0080.pdf#page=22

O manual descreve essas fases dentro do mesmo ciclo de máquina M1. Isso não transforma o refresh em uma segunda leitura de opcode.

### OBSERVATION — implementação publicada

Na implementação publicada pela PR #1368:

- o Z80 mantém `refresh_address` no microestado M1;
- `Z80Snapshot` serializa esse endereço;
- `Z80::restore()` recalcula o valor esperado a partir de I/R e valida a fase;
- o adapter reutiliza o mesmo `TransactionKey` em T4;
- o descriptor `OpcodeFetch` conserva o endereço do PC, sem emitir outro sample ou commit.

### INFERENCE — interpretação adotada para esta fatia

A identidade estável deve representar o **M-cycle M1**. O refresh é uma subfase de barramento distinta, com endereço e sinais próprios, mas não uma segunda transação de leitura de opcode nem um novo M-cycle.

O adapter atual é um ledger de efeitos/sample/commit, não um trace completo de todos os níveis dos pinos. O endereço de refresh pertence ao microestado Z80 e deve permanecer preservado no snapshot composto CPU + adapter.

Se um dispositivo futuro precisar consumir a fase de refresh como observação explícita, ela deverá ser representada como subfase associada ao mesmo `TransactionKey`, sem duplicar sample/commit.

### UNKNOWN / limite contratual

R1 define a amostragem do opcode M1 em T3, mas não especifica a representação interna do refresh no ledger do adapter. Portanto, esta interpretação é uma decisão de integração V2 delimitada a esta fatia, não uma alteração normativa de R1 nem uma afirmação de precisão elétrica universal.

### Critérios restantes para a integração SMS completa

- provar que T4 mantém a identidade M1 sem repetir a leitura ou o commit;
- provar que o endereço de refresh é preservado pelo snapshot CPU e pela restauração;
- provar que o snapshot composto CPU + adapter retoma a fase correta;
- manter explícita a diferença entre identidade M1, endereço do opcode e endereço de refresh.

## 12. Publicação e validação

A fatia descrita foi merged pela PR #1368 em `df79727ae3b55ad375567b198df72c950d3e15e1`. A CI #46552335496 no HEAD pré-merge `97a87c2c67935b7c12fca75fc104720013c060fc` passou nos jobs Rust workspace regression, Rust quality, workflow validation, R2 independente Linux, R2 Python Windows, change impact e higiene documental. O job Z80 focused legado foi SKIPPED por filtro de paths; a validação Rust workspace executou os crates V2. VDP, PSG, R3, frame pacing e desktop também foram SKIPPED e não contam como PASS.

CI pós-merge: run [#46561137759](https://github.com/leonardo201800478/SUN/actions/runs/46561137759) no merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1` = SUCCESS. Rust workspace regression, Rust quality/unit regression, workflow validation, R2 independente Linux, R2 Python Windows, change impact e higiene documental PASS. Jobs VDP, PSG, YM2413, R3, frame pacing, desktop, input e Z80 focused legado SKIPPED; não contam como PASS.

O merge não valida a integração SMS completa, snapshot composto, hardware, jogos ou frame pacing. Os próximos critérios são: (1) coordenador CHRONOS; (2) mapa/decode e memória/cartucho SMS; (3) snapshot composto CPU+adapter+CHRONOS; (4) testes de replay e geração obsoleta no caminho integrado; (5) VDP SMS1 e PSG SN76489 na máquina vertical.


## 13. Handshake de obrigação exatamente na próxima borda Z80

**Status:** refresh publicado na PR #1414 (draft) sobre a main pós-OBS-01. CI #46712229145 = SUCCESS no HEAD `4fd55cbd7fb9a5b2dbad4d336a68e2925ed6fea7`: Rustfmt, Clippy, testes workspace Windows x64, Release build, isolamento V1, tooling PowerShell, change classification e docs hygiene PASS. R2, R3 e workflow validation ficaram SKIPPED e não contam como PASS. A PR #1406 é a origem histórica do patch, mas não é a branch candidata para merge; a PR #1414 é a candidata atual.

O modelo independente de handshake (PR #1404) separa duas condições que não podem ser colapsadas:

1. alcançar a coordenada temporal da próxima borda T-state;
2. conceder à CPU o direito de consumir esse T-state.

Quando deadline, fronteira externa ou limite causal coincide exatamente com a próxima borda:

- CHRONOS pode avançar o relógio comum até a coordenada da borda;
- o Z80 não recebe grant e seu microestado permanece inalterado;
- nenhuma transação de barramento é admitida antes da resolução da obrigação;
- todas as identidades/fontes empatadas permanecem no plano, sem precedência física inferida;
- chamadas repetidas enquanto a obrigação persistir não avançam o relógio novamente;
- após o proprietário remover/resolver a obrigação, a bridge libera a mesma borda, sem novo avanço temporal;
- o T-state seguinte só poderá ser calculado após a conclusão exactly-once do grant liberado.

A API candidate-local `grant_next_tstate_with_constraints(AdvanceConstraints)` aceita limites já convertidos para a linha temporal comum. A entrada anterior `grant_next_tstate(safe_horizon)` permanece como wrapper compatível para os testes/consumidores que ainda fornecem somente horizonte seguro. O estado de endpoint pendente é mantido pela bridge; não é uma agenda global nem um mecanismo de dispatch.

Uma fronteira anterior à próxima borda interrompe o avanço sem consumir ciclo local. A bridge retorna o plano e as identidades da fronteira para o coordenador externo resolver. O motivo selecionado em `StoppedAt` é apenas diagnóstico estável; o conjunto completo de limites empatados continua disponível em `AdvancePlan` e não representa ordem física.

**Limites desta fatia:** não implementa lifecycle de deadlines, watermark/admission, conjunto de participantes, resolução de fase, microsteps, IRQ/NMI, I/O, snapshot composto ou máquina SMS. O caller continua responsável por entregar constraints atualizadas após processar cada obrigação. O contrato R1 não foi alterado.



## Addendum Z80-IO-001 — immediate accumulator I/O

A bridge increment now exposes the Z80 I/O M-cycle for `IN A,(n)` and `OUT (n),A` only. The cycle is T1, T2, one mandatory automatic TW, T3, plus external TW states when WAIT remains asserted at the automatic-TW sample. WAIT sampled at T2 is recorded independently; the mandatory TW satisfies that request if WAIT is released by its own sample.

- I/O reads are sampled at `IoReadT3Inference`, as bounded by approved R1 v0.3.18 §7.5.
- I/O writes require a peripheral-owned `DeviceSpecific` commit plan before T1. Without a plan the bridge returns `BlockedIoWriteBoundary` without advancing virtual time.
- This increment supports commit only at the current T3 grant boundary; sub-T-state device commit edges remain unsupported.
- The bridge routes I/O WAIT samples and records the automatic TW before recording its WAIT sample.
- No SMS port decoder, VDP/PSG integration, IRQ acknowledge, or partial data-bus resolution is introduced.

See [Z80_IO_001.md](Z80_IO_001.md) for evidence classification, test matrix, and limitations. R1/R2/R5 remain unchanged.


## Addendum — DD/FD E4B indexed ALU (26/12/2026)

E4B mantém integralmente o ownership definido neste contrato: CHRONOS concede cada T-state; o Z80 conserva somente o microestado local e declara a próxima obrigação. A execução usa duas transações de leitura de memória separadas (displacement e endereço efetivo), cinco T-states internos e WAIT suspensível. A ALU é aplicada apenas após o sample da leitura efetiva. Nenhum contador temporal, clock, scheduler ou avanço de ciclos é transferido para a CPU ou GUI. A continuação pendente e o acumulador capturado pertencem ao snapshot CPU-local v38; o estado transacional/WAIT do barramento permanece no adapter/ledger conforme seu contrato.

## Addendum — DD/FD E4C indexed INC/DEC (26/12/2026)

E4C keeps CHRONOS as the sole temporal authority. After the indexed displacement read, the Z80 requests five serial internal T-states; it then requests the effective-address read (three bus T-states), one CPU-local read T4, and a separate effective-address write (three bus T-states). The flags are committed at the read T4 transition, and the instruction boundary is not exposed until the write transaction completes. The nominal sequence with one prefix is 23 T-states / six M-cycles (4,4,3,5,4,3); each additional DD/FD prefix adds four T-states. WAIT suspends only the external M1/read/write transactions. Snapshot v39 retains the indexed read, pending T4 result and write continuation; CHRONOS and bus-adapter snapshots remain separate components of the machine snapshot. No CPU/GUI clock, scheduler or cycle advancement is introduced.


### 5.3 INT acknowledge — 07C implementation candidate

**Estado:** implementação em andamento na PR funcional-mestre #2138; ainda não VALIDATED/MERGED no HEAD atual.

- `Z80::begin_instruction` inicia `Execution::InterruptAcknowledge` ao consumir `int_accept_pending`; o ciclo é retomável e reserva uma única identidade de transação.
- A sequência candidata é T1 → T2 → TW1 → TW2 → T3: três T-states-base e dois TW automáticos. WAIT é observado em T2, TW1 e TW2; WAIT ainda assertado após TW2 mantém TW externo até release. Não existe T4 adicional.
- `BusOperation::InterruptAcknowledge` possui descriptor próprio, authorization token opaco e ledger de WAIT. A bridge faz preflight da capability antes de conceder CHRONOS; ausência/mismatch bloqueia sem avanço temporal.
- O perfil de software `sms1-ntsc-japan` autoriza apenas IM1: vector ignorado e efeito VDP NONE. Isso é software-compatibility contract/OBSERVATION, não identidade física. IM0/IM2, vector source de periférico e COMMIT device-side permanecem sem token e `BLOCKED`.
- O boundary `InterruptVectorT3` para futuro vector SAMPLE é `HYPOTHESIS/INFERENCE`; o código atual não o usa no perfil SMS1 IM1. A bridge concede T-states inteiros: T4 expõe refresh_address=I:R, MREQ/RFSH e atualiza R; a subfase elétrica dentro de T3/T4 não é alegada como modelada.
- Snapshot CPU-local schema v43 inclui fases INTACK e latch de WAIT. Snapshot composto bridge/adapter/CHRONOS permanece para 08A.
### 5.3 INT acknowledge — 07C evidence update

ZiLOG UM008011-0816, Figure 9 (pp. 12–13), establishes a special M1 acknowledge cycle, IORQ in place of normal MREQ for vector transfer, two automatic TW states, and an incoming data byte during the acknowledge. The timing diagram shows PC on the address bus and a refresh address near the end. WAIT is sampled at the falling edge of T2 and every subsequent automatic TW per the general timing rule. The exact sample edge for the incoming vector and device-side acknowledge COMMIT are distinct contract points; do not treat a textual diagram summary as proof of a universal electrical edge.

The Z80 peripheral manual UM0081 describes daisy-chain devices setting in-service state when M1+IORQ acknowledge is active. That effect is owned by the specific device. For the admitted SMS1 software-compatibility profile, SMS Official Docs identify status-port read `$BF` as the VDP interrupt clear operation; no VDP mutation is attributed to INTACK. This is a software compatibility contract/inference, not a physical silicon identity claim. Unregistered device effects remain fail-closed.

The Zilog CPU manual also says BUSREQ prevents interrupt acceptance and that interrupts are not accepted while bus ownership is yielded. BUSREQ/BUSACK is therefore a required completion stage and cannot be silently omitted from a generic Z80 completeness claim.


## 11. Continuação de interrupção IM1/IM2 — integrada pela PR #2138

- 07D IM1: após INTACK, o serviço reutiliza o sequenciador de pilha RST, empilhando PC high/low em transações de memória separadas e transferindo PC para 0038h. Modelo validado: 6T INTACK + T5 interno + 6T writes = 13T.
- 07D IM2 genérico: o byte bruto amostrado em INTACK é preservado. O core forma (I << 8) | raw_vector sem máscara genérica, empilha PC high/low, lê tabela low/high e só então altera PC. Wrap de 16 bits é explícito; teste cobre FFFFh→0000h. Modelo validado: 6T INTACK + T5 interno + 6T stack + 6T table = 19T.
- WAIT, transações separadas, snapshots e restore são preservados em todas as fases. Snapshot CPU schema v46 persiste contexto IM2 e estados de continuação. Linhas externas INT/NMI não são congeladas no contexto; uma borda NMI pode ser latched enquanto o serviço IM2 prossegue.
- O contexto preserva WZ/Q/flags e demais estado arquitetural não alterado; WZ não recebe valor inventado.
- Autorização separada: implementação genérica do core não autoriza um dispositivo. SMS1 permanece IM1-only; o adapter exige capability opaca específica para qualquer modo/perfil. O fixture de teste não emite capability.
- Evidência temporal: ZiLOG UM008011-0816, CPU Response, pp. 19–20, descreve IM2 em 19 clocks (7 acknowledge/vector + 6 save PC + 6 table fetch). T3 sample/T4 refresh é a decomposição do modelo de software validado; não promove bordas físicas sub-T-state a FACT.
- Código validado no HEAD `8254e254f46431cc236ddbafd946dc28b1bbf312`; PR #2138 MERGED em `99c3c852d6a0a90efd4504c0986c24ca64edd717`; SUN V2 CI `52009174481` e R4 `52009174482` SUCCESS.


## 12. Estado de integração por marcos — 26/12/2026

Estado atual: PR #2138 e PR #2139 estão integradas; 07B–07E e serviços genéricos IM0/IM1/IM2 estão MERGED. RESET V2 e snapshot bridge-owned estão integrados. PR #2153 compõe o estado SMS machine/runtime e está MERGED; replay persistente e snapshot global do coordinator CHRONOS continuam fora do escopo. SMS1 permanece IM1-only.

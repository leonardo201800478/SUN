# SUN V2 — contrato do adaptador de barramento Z80/CHRONOS

**Status atualizado (30/12/2026):** bridge/adapter, transações/WAIT e snapshot bridge-owned integrados; `SmsMachineSnapshotV1` foi integrado pela PR #2152. A PR #2223 fechou a fatia F1 limitada de execução direta. I/O é admitido seletivamente por registries de software-compatibility; o registry de hardware físico permanece vazio. Snapshot global do coordinator/replay externo continua fora do escopo.
**Base normativa:** R1 temporal contracts, §§7.3–7.6, 8, 11, 12.1, 16.7 e 16.8; Zilog Z80 CPU User Manual UM008011-0816, pp. 8–12.
**Relação:** complementa `Z80_CHRONOS_INTEGRATION_CONTRACT.md` e a fatia executável M1/LD A,n/LD (HL),A.

## 1. Objetivo e separação de autoridade

A integração deve separar três responsabilidades sem introduzir um segundo relógio:

| Componente | Responsabilidade | Não pode fazer |
|---|---|---|
| CHRONOS / coordenador | Autoridade de tempo comum; concede avanço limitado; sincroniza participantes até fronteiras causais seguras; coordena deadlines e dependências | Executar semântica de opcode, inventar fases físicas ou permitir avanço do host |
| Z80 | Estado arquitetural, decode, semântica de instruções, microsequência e intenção do ciclo; declara a próxima obrigação temporal e os pontos em que precisa observar resultado do barramento | Possuir agenda global, avançar MachineTime, reaplicar efeito do barramento ou assumir o nível de WAIT |
| Barramento / dispositivo | Admissão e ciclo de vida da transação pendente, decode de endereço, origem de WAIT, amostragem de leitura e ledger de commits | Avançar o relógio comum, executar opcode ou decidir precedência temporal global |
| Host / GUI | Controles coarse-grained, input, apresentação, logs e persistência de configuração | Receber callbacks por instrução/T-state ou executar ciclos de hardware |

A CPU pode manter a fase da sua microsequência e a identidade da intenção pendente. O estado transacional do barramento — condição de espera, resultado amostrado, marcadores de commit e efeitos parciais — pertence ao adaptador/barramento.

## 2. Identidade e descritor da transação

Toda transação pendente deve ser identificável por uma chave estável, conceitualmente:

- **owner:** participante que originou a operação (por exemplo, instância/perfil da CPU Z80);
- **transaction_id:** identidade monotônica dentro do owner;
- **generation:** geração que invalida referências obsoletas após substituição/reconfiguração.

O descritor imutável da transação declara, no mínimo:

- operação: opcode fetch, memória read/write, I/O read/write, refresh ou INT acknowledge;
- endereço e, para escrita, payload;
- perfil e contexto de barramento aplicáveis;
- marcos exigidos: início, amostragem, um ou mais commits e conclusão;
- classe de ciclo Z80 e fonte/condição de WAIT permitida.

O mesmo owner/ID/generation com descritor idêntico é retry idempotente: devolve o estado/resultado registrado sem avançar nem repetir efeito. A mesma chave com descritor diferente é InvalidInput antes de mutação. Uma referência de geração obsoleta não pode concluir nem comprometer a transação atual.

A estratégia concreta de alocação de IDs e a estrutura interna de armazenamento continuam abertas. A chave lógica não pode ser reduzida a um endereço de memória, timestamp ou posição de vetor.

## 3. Ciclo de vida e marcadores ortogonais

O ciclo de vida de controle deve representar, no mínimo:

1. **Criada:** requisição admitida; nenhum ciclo/efeito consumido.
2. **Em andamento:** ciclo iniciou e progresso temporal foi registrado.
3. **Aguardando:** depende de WAIT externo, TW automático ainda devido ou condição explicitamente identificada.
4. **Pronta:** fronteira necessária alcançada; marco pendente pode ser aplicado.
5. **Concluída:** todos os marcos obrigatórios e efeitos foram resolvidos.
6. **Cancelada:** cancelamento causalmente admitido antes de qualquer efeito irreversível.
7. **Falha:** erro preservado com conjunto exato de efeitos já aplicados e ainda pendentes.

Amostragem e commit são marcadores monotônicos independentes do estado de controle; não são estados mutuamente exclusivos. Uma transação pode ter amostra registrada e ainda possuir commit pendente, ou vários subefeitos com commits independentes.

### 3.1 Amostragem

- Cada marco de leitura/acknowledge tem identidade e fronteira próprias.
- No marco, o barramento captura o valor/condição uma única vez e registra o resultado.
- Retry, suspensão ou restore reutiliza o valor capturado; não consulta novamente o barramento para o mesmo marco.
- Uma leitura amostrada não implica automaticamente que a janela de cancelamento terminou; irreversibilidade depende do contrato da operação.

### 3.2 Commit

- Cada efeito de escrita/acknowledge/subefeito tem identidade e fronteira próprias.
- O efeito e seu marcador de commit devem pertencer ao mesmo corte atômico.
- Um efeito aplicado não volta a pendente e não pode ser reaplicado.
- Se o destino possuir múltiplos efeitos, cada um recebe marcador próprio, salvo prova de atomicidade de um único efeito.
- Falha após efeitos irreversíveis preserva o ledger parcial; não simula rollback.

## 4. WAIT: três fontes não intercambiáveis

| Fonte | Autoridade | Regra |
|---|---|---|
| TW automático Z80 | Semântica do ciclo CPU | É parte da duração do ciclo específico; não é sinal externo e não é criado genericamente pelo CHRONOS |
| WAIT externo | Entrada de barramento/perfil | Sinal ativo baixo, amostrado na borda de descida durante T2 e em cada TW subsequente; fonte física do cartridge SMS permanece UNKNOWN sem esquema/medição |
| WAIT de fixture | Harness de teste | Entrada determinística identificada como fixture; não constitui evidência de hardware |

O barramento deve informar a origem da condição de espera e preservar essa origem em snapshot/replay. WAIT externo ativo prolonga o ciclo; cada TW consome tempo virtual e exige nova amostragem no ponto documentado. Se o sinal não puder ser determinado no ponto de amostragem, a operação fica Blocked com dependência identificada; não se presume nível inativo.

Casos documentados que o perfil deve preservar:
- I/O do Z80 possui um TW automático;
- INT acknowledge possui dois TW automáticos;
- esses TW automáticos não são somados como WAIT externo nem como fixture WAIT.

## 5. Mapeamento dos marcos de barramento

| Operação | Marco exigido | Fronteira | Classificação e limite |
|---|---|---|---|
| M1 opcode fetch | Amostragem do opcode | Borda de subida do clock em T3 | FACT — Zilog UM008011-0816, p. 9 |
| Leitura padrão não-M1 | Amostragem do dado | T3 após WAITs | INFERENCE delimitada — R1, Figura 6 e indicação MREQ/RD; não extrapolar para ciclos especiais |
| WAIT externo | Amostragem de WAIT | Borda de descida durante T2 e cada TW subsequente | FACT — Zilog; fonte física no SMS permanece UNKNOWN |
| Memória write | Commit do pulso | Borda de desativação de WR, que fecha o pulso com dado estável | FACT — Zilog p. 9; latch interno do destino é específico do dispositivo se não documentado |
| I/O read | Amostragem | RD habilita o dispositivo; captura após TW automático em T3 | T3 é INFERENCE delimitada; a fronteira de cada periférico precisa de sua especificação |
| I/O write | Commit | WR usado como clock do porto | FACT quanto ao papel de WR; borda de captura do periférico pode permanecer UNKNOWN |
| INT | Amostragem da linha | Borda de subida do último clock ao fim da instrução | FACT — Zilog |
| INT acknowledge | Amostra do vetor | Ciclo M1/IORQ especial com dois TW automáticos; fronteira exata de captura permanece UNKNOWN até evidência específica | FACT para ciclo e TW; UNKNOWN para a borda exata do vetor |
| INT acknowledge — efeito do dispositivo | Commit do efeito | Fronteira nomeada por perfil/dispositivo; declarar NONE apenas com evidência de ausência de efeito | R0 não estabelece se M1+IORQ consome estado pendente nem a borda; UNKNOWN bloqueia alegação temporal/snapshot no intervalo ambíguo |

Nenhuma fase intermediária ou latch interno pode ser inventado para preencher uma fronteira UNKNOWN. O contrato semântico do marco permanece explícito mesmo quando a coordenada física ainda limita o perfil.

## 6. Interface conceitual CPU–CHRONOS–barramento

A API concreta será definida na implementação do adaptador, mas deve preservar este fluxo:

1. Z80 expõe uma intenção identificada e sua próxima obrigação (início de ciclo, T-state, observação de WAIT, sample ou commit).
2. CHRONOS escolhe um avanço que não ultrapasse o horizonte seguro e concede a oportunidade temporal correspondente.
3. Barramento/dispositivo processa a obrigação no marco declarado e devolve uma observação/resultado associado à mesma chave e geração.
4. Z80 consome o resultado uma única vez e avança sua microsequência; se houver espera, permanece suspenso na mesma transação.
5. A conclusão só ocorre quando todos os marcos obrigatórios foram registrados.

A chamada repetida para consultar a intenção não inicia outra transação. O barramento não pode criar um novo ID a cada T-state de uma mesma operação. O coordenador não pode converter a resposta de WAIT em avanço de instrução nem aplicar amostra/commit fora do marco declarado.

O adaptador deve permitir suspensão/retomada entre quaisquer dois marcos suportados. Não exige que cada T-state seja publicado como evento global na agenda: CHRONOS pode avançar o participante até a próxima fronteira segura e sincronizar sob demanda. A escolha entre eventos autônomos e avanço limitado pertence ao coordenador, não ao barramento nem à CPU.

## 7. Snapshot, restore e replay

Snapshot suportado preserva, no mínimo:

- chave owner/transaction_id/generation e descritor imutável;
- estado de controle e próxima fronteira;
- progresso temporal consumido e TWs já aplicados;
- origem/condição de WAIT e próxima observação exigida;
- marcadores de amostragem e valores capturados;
- ledger de commits por efeito/subefeito;
- conjunto exato de efeitos pendentes;
- estado terminal/erro, se houver.

Restore:
- não reinicia duração já consumida;
- não reamostra dado/linha já capturada;
- não reaplica efeito comprometido;
- não transforma WAIT desconhecido em inativo;
- não reabre transação Cancelada/Concluída nem geração obsoleta;
- preserva Falha e não executa retry automático.

Se o corte for ambíguo ou não serializável, retornar UnsupportedSnapshot sem artefato e sem mutação. Em particular, presença ou fronteira UNKNOWN do efeito de dispositivo no INT acknowledge mantém a restrição de R1; não se escolhe repetir ou suprimir especulativamente.

## 8. Erros e idempotência

- Chave repetida com descritor idêntico: retornar estado/resultado já registrado, sem avanço ou reaplicação.
- Chave repetida com descritor diferente: InvalidInput antes de mutação.
- ID/generation incompatível: rejeitar conclusão e preservar a transação original.
- Sample repetido: retornar resultado amostrado; nunca reler.
- Commit repetido: retornar registro do commit; nunca reaplicar.
- Cancelamento após efeito irreversível ou fora da fronteira causal A(E): LateInput sem rollback.
- Falha antes de efeito: preservar estado anterior e registrar erro.
- Falha após efeito: preservar ledger parcial e pendências; recuperação explícita do proprietário retoma somente marcos pendentes.
- Ausência de condição para liberar espera: Blocked com dependência identificada, sem busy-wait e sem timeout de parede.

## 9. Relação com os protótipos atuais

O crate `sun-bus-core` em `SUN-V2/crates/bus-core` agora fornece um ledger isolado de transação: chave owner/ID/generation, ciclo de vida, até quatro marcadores de sample e quatro de commit em armazenamento fixo, WAIT externo/fixture separado de TW automático, validação de evidência e snapshot/restore. O commit é registrado por `commit_with`, cujo closure de efeito deve ser atômico.

O ledger é uma primitiva de estado, não um barramento completo: não possui mapa de memória, dispositivos, clock, agenda, decode de endereço ou coordenador. A integração inicial com a CPU foi realizada no nível dos contratos de observação:

- `PendingBusTransaction::record_wait_sample` retorna um `WaitObservation` imutável com chave, sequência, fonte e fronteira; o token só pode ser emitido após validação e registro no ledger.
- `PendingBusTransaction::sample` retorna um `BusSample` imutável com chave, marker, fronteira e valor capturado; retry idempotente devolve o mesmo resultado registrado.
- `PendingBusTransaction::commit_with` aplica o efeito do dispositivo no marco declarado e retorna um `CommitReceipt` imutável. Retry com o mesmo effect ID retorna o mesmo receipt sem reaplicar o efeito.
- Os campos dos tokens são privados e expostos por getters. O Z80 valida owner/ID/generation, origem WAIT permitida, fronteira T2/Tw, marker e fronteira do sample antes de consumir a observação.
- `Z80TStateInput` não recebe booleano WAIT nem byte cru. Para escrita de memória, recebe o `CommitReceipt` após o efeito aplicado no limite WR deactivation. Para I/O write, recebe o receipt da fronteira software-visible `IoWriteOperationCompletion` no rendezvous CPU/bridge; isso não declara a edge física do periférico.
- O Z80 não mantém contador ou histórico de WAIT; o ledger é o proprietário da sequência/origem de WAIT, da amostra capturada e do commit exactly-once.
- O Z80 mantém somente sua fase de microsequência e a identidade numérica da intenção. `transaction_key(id)` compõe owner/ID/generation para que o adaptador crie o descritor correspondente.

A fatia executável agora cobre M1, NOP, LD A,n e LD (HL),A. O crate `sun-z80-bus-adapter` admite as ações da CPU, cria/gerencia um ledger pendente por M-cycle, emite WAIT/sample/commit tokens e oferece complete/cancel/snapshot/restore. O ciclo de escrita mantém MREQ/WR ativos em T2/Tw/T3 e consome o `CommitReceipt` em WR deactivation após T3. O teste restaura CPU e ledger separadamente, reemite o receipt por retry idempotente e prova que o efeito não é reaplicado. Isso valida a camada transacional; ainda faltam mapa/decode SMS, integração com dispositivos, orquestração do ciclo de vida no SMS temporal machine e snapshot composto CPU+adapter. CHRONOS permanece o único proprietário do avanço comum. Não transportar a API de teste diretamente para o runtime nem criar dependência de path para crates V1.

## 10. Sequência de implementação e critérios de aceitação

1. Contrato de ownership e fronteiras documentado.
2. Ledger isolado implementado como primitiva candidata em sun-bus-core; ainda não é o adaptador do SMS.
3. **Concluído:** M1, leitura de LD A,n e escrita de LD (HL),A consomem tokens tipados WAIT/sample/commit emitidos pelo ledger; o contador/histórico WAIT foi removido da CPU.
4. Integrar `sun-z80-bus-adapter` à SMS temporal machine; implementar mapa/decode de endereço e composição de snapshots CPU+adapter. Não inferir latch interno além do marco WR deactivation.
5. Integrar o ledger com snapshot composto e testar retry idempotente, mesmo ID/descritor divergente, geração obsoleta, WAIT externo/automático/fixture, sample/commit exactly-once e falha parcial.
6. Comparar traces com os contratos R1 e baseline V1 congelada, sem dependência de runtime para crates V1.
7. Só depois expandir I/O, HALT, IRQ/NMI e integração com VDP/PSG.

Aceitação mínima: nenhum avanço de tempo pelo barramento/CPU; nenhum efeito repetido; nenhuma amostra repetida; transação pendente retomável; WAIT com origem preservada; snapshot válido ou explicitamente UnsupportedSnapshot; mesma entrada/replay produz mesmo trace. Compilar e passar testes unitários não equivale a compatibilidade SMS nem a frame pacing PASS.

## 11. Estado da implementação publicada

A fundação do ledger e o adapter transacional descritos neste contrato foram publicados pela PR #1368 (merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`). O CI da PR #46552335496 no HEAD `97a87c2c67935b7c12fca75fc104720013c060fc` aprovou o workspace Rust V2, incluindo fmt, Clippy e testes unitários/de integração.

A implementação ainda não é o barramento SMS completo. Permanecem fora do escopo: mapa/decode de endereço, memória/cartucho, dispositivos reais, coordenador CHRONOS, snapshot composto CPU+adapter+CHRONOS e validação com VDP/PSG. A publicação não implica precisão elétrica nem compatibilidade de jogos.

## 12. CI pós-merge

A CI pós-merge #46561137759 no merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1` terminou SUCCESS. Rust workspace regression, Rust quality/unit regression, workflow validation, R2 independente Linux, R2 Python Windows, change impact e higiene documental PASS. VDP/PSG/YM2413/R3/frame pacing/desktop/input e Z80 focused legado SKIPPED; nenhum desses resultados é declarado PASS.



## Addendum Z80-IO-001 — I/O transaction descriptors

The adapter admits `IoRead` and `IoWrite` actions. IoRead has the first-slice sample boundary `IoReadT3Inference`; IoWrite requires an opaque `IoCommitAuthorization` in its `CommitPlan`, with marker 0 and `IoWriteOperationCompletion`. The token binds exact profile/device/operation/port/evidence/owner claims and is retained in the transaction descriptor, retry identity, terminal ledger and snapshots. The bridge checks the owner and port before advancing virtual time. The operation-local `CpuBridgeCompletion` rendezvous is not a physical T3 or WR edge. The physical-hardware registry remains empty. A separate software-compatibility registry admits bounded SMS1_NTSC_JAPAN PSG/VDP/memory/control operations; this is not physical hardware admission and does not generalize to other profiles.

Every I/O M-cycle records one mandatory automatic TW separately from external WAIT. The T2 sample and automatic-TW sample are distinct; the automatic TW satisfies a T2 wait request if WAIT is released by the automatic-TW sample. WAIT still asserted at that sample requests an external TW, repeated until release. Sample/commit is rejected until the mandatory TW and its WAIT sample are recorded.

The bridge, not this adapter, blocks an OUT T1 before virtual-time advancement when the opaque I/O authorization is absent or its owner/port binding does not match. The ledger independently requires the same token in the transaction descriptor. This does not provide SMS I/O decode or establish a VDP physical write edge. See [Z80_IO_001.md](Z80_IO_001.md). R1/R2/R5 are unchanged.


Para I/O writes, a fronteira operation-local de conclusão no software não substitui a especificação elétrica do dispositivo. Enquanto a edge física de aceitação do periférico não for FACT/OBSERVATION aceita e vinculada a perfil/dispositivo/operação, ela permanece UNKNOWN; a autorização não habilita o dispositivo por si só.

## Addendum — DD/FD E4B indexed ALU (26/12/2026)

E4B não introduz um tipo novo de ciclo físico ou regra de commit no adapter. O fetch do prefixo/opcode, a leitura do displacement e a leitura do operando em `IX/IY+d` continuam usando transações de memória ordinárias e independentes. A CPU mantém a finalidade `IndexedAlu` e o acumulador capturado no snapshot local enquanto a leitura efetiva está pendente; WAIT/sample e identidade da transação continuam sob o ledger/adaptador. O resultado A/F só é aplicado quando a amostra da leitura efetiva é aceita. Não há escrita de memória nem efeito de dispositivo nesta família.

## Addendum — DD/FD E4C indexed INC/DEC (26/12/2026)

E4C uses ordinary, independent bus transactions for prefix/opcode fetch, displacement read, effective-address read and effective-address write. The CPU-local read-modify-write continuation is represented by `MemoryReadPurpose::IndexedIncDec`, `MemoryReadPurpose::IndexedIncDecPendingWrite` and `MemoryWritePurpose::IndexedIncDec`; the adapter does not infer a new electrical cycle or merge the read and write transactions. The effective read has the normal memory-read sample/commit and is followed by one CPU-local T4 before the write transaction is opened. Flags commit at that T4 boundary; the write still requires its own sample/commit receipt at the adapter's declared completion boundary. WAIT remains attached only to the external M1/read/write transactions; the five post-displacement internal T-states and read T4 are CPU-local. Snapshot v39 preserves the CPU continuation, while the adapter snapshot preserves the independent pending bus transaction and WAIT/sample/commit ledger. This does not claim a physical pin-level T4/WR relationship beyond the existing bus contract.


## Operational addendum — 27/12/2026: SMS machine snapshot composition

PR #2153 MERGED a consumer of the bridge-owned bus-adapter snapshot through `SmsMachineSnapshotV1`. It preserves the active adapter transaction key/operation/address/data, pending WAIT sample/cursor and associated pending I/O or mapper authorization. Restore validates that these transaction identities still match before committing the staged bridge/device state; pending mapper writes are re-authorized by SmsMemory under a new generation.

This composes the bridge-owned adapter state only. It does not serialize the global CHRONOS coordinator's deadline/watermark ledger or external replay/input queues and does not close the broader R1/G5 snapshot contract. PR #2153 MERGED; CI pós-merge #52097172726 SUCCESS no merge SHA `7bae1c6d96201fe186d1c8823490d45b684fde56`. O snapshot composto permanece in-memory/process-local e não inclui o ledger global de deadlines/watermarks nem filas externas.

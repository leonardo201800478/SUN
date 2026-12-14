# R4-N02 — matriz de fronteiras COMMIT/irreversibilidade

**Nota de supersessão de estado — 14/12/2026:** o cabeçalho OPEN — HIGH abaixo registra o estado histórico desta análise em 12/12. A disposição vigente é R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS e R5 IN PROGRESS — NOT APPROVED, conforme [R4_R5_PRECONDITIONS_MATRIX_20261214.md](R4_R5_PRECONDITIONS_MATRIX_20261214.md). A aceitação de R4 não declara todas as operações conformes: os casos não aceitos permanecem UNKNOWN, NOT RUN ou BLOCKED e foram transferidos como precondições vinculantes para R5. Este documento continua válido como análise histórica dos discriminantes de irreversibilidade, mas não é a autoridade atual de status do gate.


**Estado:** OPEN — HIGH; deve ser resolvido antes da aprovação de R5.
**Base:** R1 v0.3.22, R2 v0.3.22, R3 transaction core no snapshot main `1c87a6595d30a834fa50a9d0f086a66ec5ca0905`.
**Natureza:** revisão semântica de protótipos descartáveis; nenhuma decisão de produção.

## 1. Termos que não podem ser confundidos

- **COMMIT marker:** fronteira em que um efeito de write/acknowledge é aplicado exatamente uma vez e registrado no ledger.
- **Irreversibility boundary:** instante definido pelo contrato da operação a partir do qual o cancelamento não pode mais ser aceito sem violar o efeito já irreversível.
- **A(E):** fronteira global de admissão da entrada/cancelamento, calculada a partir de W (se existir) e do progresso convertido de todos os domínios participantes. Não é a fronteira de irreversibilidade da operação.
- **C:** timestamp da solicitação de cancelamento. A regra global de R1 exige C>A(E); C<=A(E) é LateInput antes de mutação. Separadamente, a operação só admite cancelamento antes do primeiro efeito que seu contrato marcou irreversível.

O cálculo global de A(E) exige conjunto completo e conversões válidas; conjunto incompleto resulta Blocked, conversão inválida resulta IndeterminateCausalOrder. Não usar máximo parcial.

## 2. Evidência atual

### R1 v0.3.22

- §7.3 separa SAMPLE, COMMIT e classificação de irreversibilidade pelo contrato da operação.
- §7.5 mapeia o commit de write ao limite WR de desativação e exige associar o aceite interno do destino ao perfil/dispositivo.
- §16.7 exige aplicação exatamente uma vez e preservação dos efeitos já aplicados.
- §16.12 define A(E) e a admissão global de entradas/cancelamentos.

R1 não estabelece que todo COMMIT seja automaticamente irreversível, nem que toda fronteira de irreversibilidade tenha de ser estritamente posterior ao COMMIT. Essa relação deve ser definida pelo contrato da operação e sustentada pela evidência do perfil.

### R2 e P-A

- R2 `transaction_reference.py::cancel()` rejeita quando existe qualquer COMMIT no ledger.
- P-A `p_a_transactions.py::cancel()` segue a mesma regra.
- O teste R2 `test_cancel_after_irreversible_commit_is_late_without_rollback` espera LateInput após COMMIT.

Essa é uma interpretação conservadora de COMMIT como irreversível; não representa o caso de COMMIT reversível até uma fronteira posterior.

### P-D/P-E compartilhado

- `r3_transaction_core.py::_validate_spec()` exige boundary.at_common > target_effect.at_common; igualdade é InvalidInput.
- Um COMMIT pode ser registrado sem boundary aplicada; cancelamento antes da fronteira posterior preserva o prefixo COMMIT e cancela apenas o sufixo.
- Uma boundary pendente no frontier atual faz `cancel()` retornar Blocked até a resolução; após aplicar a boundary, cancelamento retorna LateInput.
- `cancel()` é local ao TransactionBook e não calcula A(E) com todos os participantes; não usar o protótipo como validação da regra global de admissão.

Testes discriminantes existentes em `test_r4_010_explicit_boundaries.py`:
- `test_applied_effect_remains_cancellable_before_boundary`
- `test_boundary_is_separate_exact_ledger_and_blocks_cancel`
- `test_boundary_descriptor_must_be_strictly_after_target_effect`
- `test_cancel_at_unresolved_boundary_instant_is_blocked_until_resolution`
- `test_marker_at_boundary_instant_remains_reachable_before_boundary_apply`
- `test_snapshot_roundtrip_preserves_pending_boundary_at_exact_progress`

Execução local no snapshot R3: 20/20 testes passaram. Isso comprova o comportamento atual do candidato, não sua conformidade final com todo perfil SMS.

## 3. Matriz de casos discriminantes

| Caso | Contrato da operação | Resultado esperado | Situação do candidato atual |
|---|---|---|---|
| A. COMMIT reversível, sem boundary irreversível | Efeito aplicado, mas ainda cancelável pelo contrato | Cancelar depois do COMMIT preserva o efeito aplicado e cancela somente o sufixo | P-D/P-E suportam; R2/P-A não representam esse caso |
| B. COMMIT e irreversibilidade coincidentes | Efeito torna-se irreversível no próprio instante do COMMIT | COMMIT e boundary devem ser co-atômicos; não pode existir estado observável entre ambos; cancelamento após a fronteira é LateInput | **Não representável:** o validador rejeita boundary.at == effect.at |
| C. Boundary posterior | Efeito é reversível no COMMIT; torna-se irreversível em instante posterior declarado | Cancelamento antes da boundary preserva prefixo; após a boundary, LateInput | P-D/P-E suportam; boundary pendente no frontier atual exige resolução explícita |
| D. SAMPLE reversível | Amostragem não encerra a janela de cancelamento | Cancelamento pode prosseguir enquanto não houver outro efeito irreversível | Deve depender do contrato; R1 permite |
| E. SAMPLE irreversível | Contrato marca a amostragem como irreversível | Boundary coincide com o ponto de amostragem ou segue o instante declarado pelo dispositivo; cancelamento após o corte é LateInput | Exige mapping explícito; não presumir por ser SAMPLE |
| F. Cancelamento global em C<=A(E) | Conjunto completo de participantes e conversões conhecido | LateInput antes de mutação, independentemente de microstep ou ordem incidental | Fora do escopo do TransactionBook isolado; precisa ser validado no coordenador global |
| G. Participante/conversão desconhecida | A(E) não pode ser calculado integralmente | Blocked ou IndeterminateCausalOrder conforme a causa; nunca usar máximo parcial | Exige integração com o coordenador e R1 |

## 4. Perguntas que R4 precisa fechar antes de R5

1. Para cada operação SMS suportada, o COMMIT é por si só irreversível, reversível até outro evento ou depende do destino?
2. O contrato pode declarar boundary no mesmo instante do COMMIT? Se sim, a aplicação deve ser atômica e não expor estado intermediário.
3. Quais operações realmente têm uma fronteira posterior ao COMMIT? Identificar por perfil/dispositivo, sem generalizar.
4. A API de cancelamento deve receber C explicitamente ou o coordenador fornece a fronteira temporal completa? A implementação deve avaliar A(E) antes da mutação.
5. Como um cancelamento no mesmo instante da boundary é serializado sem depender da ordem de inserção/dispatch?
6. Como snapshot/restore/replay representa um efeito já aplicado com boundary coincidente ou posterior pendente, sem duplicação, rollback ou avanço parcial?

## 5. Critérios de resolução

R4-N02 só pode ser fechado quando:
- houver mapping por operação/dispositivo para COMMIT e irreversibilidade;
- boundary coincidente e posterior forem representáveis, ou houver prova de que nenhum perfil suportado exige boundary coincidente;
- a regra global C>A(E) estiver separada da regra local de irreversibilidade;
- cancelamento e boundary no mesmo instante não dependerem da ordem incidental de processamento;
- testes discriminantes cobrirem todos os casos aplicáveis, incluindo atomicidade e snapshot/restore;
- R2 permanecer imutável e a divergência candidate-local estiver explicitamente documentada.

**R5 precondition:** nenhuma decisão arquitetural final nem código de produção de transações/barramento pode ser aprovado enquanto R4-N02 estiver OPEN/HIGH. Não solicitar inspeção externa no meio de R4; resolver internamente e reavaliar somente no fechamento da fase se restar questão material.


## 6. Discriminante de representação — fronteira coincidente (12/12/2026)

**Status:** protótipo candidate-local ampliado; finding permanece OPEN — HIGH.

Na branch `r4/n02-coincident-boundary-20261212`, o protótipo descartável R3 foi estendido para representar uma boundary coincidente com o marker-alvo, sem publicar um estado intermediário entre a aplicação do efeito e a irreversibilidade:

- `_validate_spec()` aceita `boundary.at_common == target.at_common`, mas rejeita fronteira anterior.
- Para fronteira coincidente, o descritor rejeita outro marker da mesma transação no mesmo instante. Sem relação causal adicional, não se inventa ordem entre esse marker e o par efeito/boundary.
- `commit_effect()` registra COMMIT e boundary coincidente na mesma substituição imutável de `Transaction`.
- `sample_marker()` aplica a mesma regra para SAMPLE explicitamente classificado como irreversível.
- Retry idêntico é idempotente; cancelamento posterior retorna `LateInput`; falha/recovery preserva os dois ledgers.
- Snapshot candidate-local antes do marker e depois do par atômico foi exercitado. Não existe snapshot intermediário COMMIT-only para a operação coincidente.

### Classificação da evidência

- **FACT (software/protótipo):** a API imutável retorna um único novo estado com ambos os ledgers ou mantém o estado anterior; testes verificam retry, cancelamento, recuperação e round-trip W09 P-D.
- **OBSERVATION (candidate-local):** a restrição de marker concorrente no mesmo instante evita que a nova representação atribua precedência a eventos não ordenados.
- **UNKNOWN (hardware/perfil):** ainda não há mapping completo, por operação/dispositivo, que prove quais operações SMS exigem fronteira coincidente, posterior ou SAMPLE irreversível. Em particular, a aceitação interna de memória, a borda de captura de I/O e o efeito de INT acknowledge continuam dependentes de destino/perfil ou UNKNOWN conforme R1 §7.5.
- **LIMITATION:** a atomicidade testada é atomicidade de transição no modelo imutável Python, não atomicidade física, concorrência real, runtime Rust ou barramento SMS.

### Separação obrigatória de A(E)

O TransactionBook continua sem calcular a fronteira global. A admissão C>A(E) deve ocorrer antes da chamada local de cancelamento, com todos os participantes da classe `deadline_cancel` e conversões exatas válidas. A(E) incompleto não pode ser substituído por máximo parcial. Os testes R2/P-A de frontier permanecem a evidência aplicável para esse contrato global; os novos testes de boundary não os substituem nem importam R2 como dependência de runtime.

### Resultado provisório

A lacuna de representação para COMMIT/irreversibilidade coincidentes é **tecnicamente representável no protótipo** para um efeito indivisível sem marker concorrente no mesmo instante. Isso não fecha N02: falta mapear as operações SMS suportadas e integrar a admissão global com a regra local, inclusive cancelamento com C igual/antes/depois de A(E) e snapshot/restore de transações retomáveis. Nenhuma alteração em R1/R2 ou código de produção CHRONOS/V2 foi feita.

## 7. Mapping preliminar por operação e dispositivo — SMS1

Esta matriz confronta R1 §7.5 com a documentação de interface SMS1 atualmente publicada. Ela é um inventário de evidência e bloqueios, não uma declaração de que todas as operações já estão implementadas no V2.

| Operação/dispositivo | Fronteira de SAMPLE/COMMIT | Classificação atual da irreversibilidade | Decisão R4-N02 |
|---|---|---|---|
| M1 opcode fetch / memória ROM | SAMPLE em T3 do M1 | Sem efeito de escrita identificado; irreversibilidade não atribuída ao SAMPLE de leitura | FACT para T3 conforme Zilog/R1; manter marcador de leitura sem boundary local, salvo dispositivo que declare efeito |
| Leitura padrão de memória (RAM/ROM) | SAMPLE em T3 | Não há efeito destrutivo geral documentado para leitura comum; comportamento especial do destino não pode ser generalizado | INFERENCE delimitada para T3 não-M1; sem boundary universal |
| Escrita em memória (RAM, janela de cartucho ou mapper) | COMMIT no WR deactivation | A borda de aceitação interna é específica do destino; o conjunto de fontes auditado não fornece mapping completo por chip/mapper/perfil | FACT para a desativação do pulso WR; irreversibilidade local ainda UNKNOWN por destino. Não inferir boundary coincidente apenas do COMMIT |
| Leitura VDP status `$BF` | I/O SAMPLE T3 após TW automático é INFERENCE delimitada | A leitura limpa status/IRQ segundo a interface/documentação; a borda exata em que o efeito é aplicado não está demonstrada | Efeito destrutivo documentado, mas SAMPLE irreversível coincidente permanece UNKNOWN até localizar a fronteira compatível |
| Leitura VDP data `$BE` | I/O SAMPLE T3 é INFERENCE delimitada | Efeito de prefetch/read-buffer existe; relação da amostragem com alteração interna precisa de contrato de operação | Não generalizar boundary; mapear separadamente por operação de leitura |
| Escrita VDP data/control `$BE/$BF` | I/O COMMIT periférico específico | Captura física interna do 315-5124 permanece UNKNOWN; integração VDP write continua BLOCKED | Sem boundary local aprovada; não conceder I/O write commit plan |
| Escrita PSG SMS1 `$40-$7F` | I/O COMMIT periférico específico | Endereço de escrita é OBSERVATION bem corroborada; latch edge interno do 315-5124 permanece UNKNOWN | Requer diferencial de emuladores com versões/commits fixados para escolher evento de compatibilidade; não inferir T3/WR edge |
| Escrita I/O control `$3E/$3F` (315-5216/315-5237, conforme revisão de placa) | WR do ciclo I/O como envelope; captura interna específica do periférico | O manual define a função software-visível; a borda interna de aceitação não foi estabelecida no conjunto auditado | UNKNOWN por dispositivo/perfil; não atribuir boundary universal |
| Leitura controller `$DC/$DD`, counter/gun `$7E/$7F` | I/O SAMPLE T3 é INFERENCE delimitada | Nenhum efeito destrutivo comum foi demonstrado nesta auditoria; latch/strobe e diferenças regionais permanecem por perfil | Sem boundary universal; exigir mapping se um periférico tiver efeito destrutivo |
| INT acknowledge — vetor Z80 | Ciclo M1/IORQ especial com dois TW automáticos; borda exata de captura do vetor UNKNOWN | A amostragem do vetor não implica o commit do dispositivo | Manter marcadores separados; não classificar vetor como boundary do efeito periférico |
| INT acknowledge — efeito de dispositivo | `ACK_DEVICE_COMMIT(profile, device)` | Presença e fronteira do efeito interno permanecem UNKNOWN no R0/R1 para VDP/dispositivo | `NONE` exige evidência; se efeito existir, precisa de boundary própria; snapshot na janela ambígua continua UnsupportedSnapshot |
| YM2413 Japanese SMS `$F0-$F2` | Fora do conjunto de operações suportadas nesta fase | Ports/roteamento são OBSERVATION; integração e edge não aprovados | Não incluir na matriz de suporte atual nem usar para fechar N02 |

### Fontes e limites da matriz

- R1 v0.3.22 §7.3–§7.6: marcadores independentes, WR deactivation, I/O write device-specific, INT acknowledge e restore.
- `SMS_IO_DECODE_EVIDENCE.md`: manual Mark III para as funções software-visíveis; read de status VDP limpa a requisição de interrupção; borda de write VDP permanece UNKNOWN/BLOCKED.
- `VDP_SMS1_001.md`: clear de flags/status read é OBSERVATION; edge físico de captura de escrita VDP UNKNOWN.
- `PSG_SMS1_WRITE_ACCEPTANCE_001.md`: endereço PSG $40-$7F é OBSERVATION corroborada; latch edge interno UNKNOWN; integração depende de comparação de referências fixadas.
- `Z80_BUS_ADAPTER_CONTRACT.md` e `Z80_IO_001.md`: o adaptador exige plano DeviceSpecific não-UNKNOWN para I/O write; sem plano bloqueia antes de avançar tempo.

### Disposição

A matriz mostra que o COMMIT de memória possui uma fronteira externa nomeada, mas a irreversibilidade interna ainda depende do destino; VDP/PSG/315-5216 e ACK de dispositivo têm fronteiras não resolvidas; status read tem efeito de estado documentado, mas a coincidência física com T3 não está estabelecida. Portanto, não há mapping suficiente para encerrar N02 como PASS. As operações com fronteira UNKNOWN devem continuar bloqueadas ou explicitamente fora do perfil executável até existir evento de compatibilidade sustentado por evidência. Isso não autoriza reduzir o escopo de gameplay por uma suposição silenciosa.

A evidência A(E) permanece global e separada: R2 `test_cancel_frontier_includes_every_participant_progress`, `test_cancel_frontier_blocks_on_incomplete_participants`, `test_cancel_frontier_rejects_invalid_clock_conversion_without_mutation`, `test_cancel_frontier_accepts_exact_rational_participant_conversions` e `test_cancel_at_or_before_admission_frontier_is_late` são a referência normativa independente; os crosswalks P-A/R2 em R3 só valem para os casos explicitamente nomeados. O TransactionBook local não substitui esse cálculo.

## 8. Cross-check do ledger Rust candidato existente — sem alteração

A revisão estática de `SUN-V2/crates/bus-core/src/lib.rs`, `z80-bus-adapter/src/lib.rs` e `z80-chronos-bridge/src/lib.rs` encontrou uma segunda manifestação da divergência. Esses crates são uma fatia de integração candidata, não uma máquina SMS integrada nem prova de hardware.

- `TransactionDescriptor` representa `cancellable_after_sample: bool`, uma propriedade da transação inteira, não uma classificação por SAMPLE marker.
- Os construtores atuais `opcode_fetch()`, `memory_read()` e `io_read()` passam `false`; portanto, `PendingBusTransaction::cancel()` rejeita cancelamento após qualquer SAMPLE desses descritores. A R1 permite que SAMPLE encerre a janela somente quando a operação o classifica como irreversível; não foi localizada evidência/matriz por destino que justifique essa classificação universal.
- `PendingBusTransaction::cancel()` rejeita sempre que existe qualquer COMMIT no ledger (`commits.iter().any(Option::is_some)`), sem ledger separado de irreversibility boundary. Assim, o candidato Rust também não representa COMMIT reversível nem fronteira posterior.
- `commit_with()` executa o closure do dispositivo e depois registra o CommitRecord dentro da mesma chamada mutável. A documentação exige closure atômico em caso de erro, mas o ledger não registra uma boundary de irreversibilidade separada.
- `sample_with()` aplica o efeito de leitura e registra SampleRecord no mesmo método; o contrato exige closure infalível e corte composto com o estado do dispositivo. O adapter não implementa snapshot composto de CPU+ledger+dispositivo.
- `memory_write()` usa `MemoryWriteWrDeassert` com EvidenceClass::Fact; `io_write()` exige `DeviceSpecific` não-UNKNOWN; o bridge bloqueia I/O write sem plano válido antes de avançar tempo. A documentação SMS mantém VDP e PSG writes bloqueados por edge desconhecido.

**Classificação:** FACT sobre a estrutura/código atual do candidato Rust; UNKNOWN sobre se cada SAMPLE é irreversível e sobre as boundaries internas de dispositivos SMS. Não foi feita alteração nesses crates, pois N02 está em R4 e produção CHRONOS/V2 permanece vedada até R5.

**Implicação para R5:** não selecionar nem integrar o ledger Rust sem revisar a semântica de `cancellable_after_sample`, separar efeito COMMIT de irreversibilidade e fornecer mapping por marker/operação/dispositivo/perfil. O limite de quatro markers e a ausência de snapshot composto são questões de capacidade/integração, não justificativa para inventar fases físicas.

## 9. Evidência PSG já existente — PR #1551, limite para N02

A pesquisa paralela `research/psg-pcm-001-capture` foi inspecionada para evitar duplicar campanhas. PR [#1551](https://github.com/leonardo201800478/SUN/pull/1551) permanece OPEN e não integrada; o HEAD da PR é `c54d9698cf6a686f70b58709c4db75fc530a0368`, enquanto a execução documentada #47341748807 validou o snapshot `76a9249dab6303a9b460d1c026980c408fa1de50`.

- Ares v148 é fixado em `0aafd85789215e84e1e43415c07d4c88461b7899`; MAME source-only em `20d278a27f121c8ef0ca561622267775fa9cab9d`; Gearsystem continua non-authoritative.
- O instrumentador Ares registra `psg_write_before/after` dentro de `SN76489::write()` com o contador de PSG ticks atual. Isso prova a ordem interna da chamada na implementação Ares, mas o tick registrado é o domínio do PSG, não um timestamp Z80/CHRONOS nem uma medição da borda de I/O.
- Ares `CPU::out()` encaminha a classe `$40-$7F` para `psg.write(data)`. MAME `sms.cpp` encaminha a mesma classe ao callback `sega315_5124_device::psg_w`; a auditoria MAME do plano é source-only, sem build/runtime trace no SMS1.
- O trabalho de PR #1551 discrimina estado/output do SN76489 (pré-shift, latch, mute, rewrite e reset) e PCM PSG-only. Não mede o ponto de commit do barramento entre Z80 OUT e a aceitação interna do PSG.
- A própria documentação de `PSG_SMS1_WRITE_ACCEPTANCE_001.md` mantém o silicon edge UNKNOWN e exige comparação runtime de duas implementações com ROM, trace de I/O e ordem de efeitos fixados antes de escolher um evento de compatibilidade.

**Classificação:** FACT sobre os pontos de chamada e traces das implementações fixadas; OBSERVATION sobre as saídas capturadas; UNKNOWN sobre a borda física e sobre a equivalência de timestamp Z80 do callback. A evidência existente reduz a lacuna de estado interno do PSG, mas não fecha o mapping COMMIT/irreversibilidade para I/O write.

**Ação sem duplicação:** não reexecutar PCM/latch/reset da PR #1551 como se fossem evidência de commit. O próximo discriminante específico de N02 precisa instrumentar, no mesmo fixture e em dois runtimes independentes, o evento CPU I/O-cycle/OUT, callback de dispositivo, clock-domain conversion e primeiro efeito observável. Até isso existir, PSG I/O write permanece BLOCKED para integração temporal e N02 permanece OPEN.

## 10. Adversarial regression — cancellation at the coincident frontier

A primeira execução da suíte completa no HEAD `056309f6fe9547623ad435d5d4ef3aac45324542` encontrou um contraexemplo: `cancel()` aceitava a solicitação no instante exato da fronteira coincidente quando o marker-alvo ainda estava Ready, porque o guard exigia que o efeito já estivesse no conjunto de markers concluídos. Resultado: 2 falhas dirigidas (COMMIT e SAMPLE); a suíte não foi aprovada nesse SHA.

Correção em `r3_transaction_core.py`: o cancelamento agora bloqueia quando existe qualquer boundary não resolvida com `boundary.at_common <= progress_common`, sem exigir que o efeito já tenha sido aplicado. Assim, o instante coincidente não ganha precedência pela ordem de dispatch: antes da resolução do efeito, cancelamento é BLOCKED; a transição de efeito registra boundary atomicamente; depois dela, cancelamento é LATE_INPUT.

Teste: `test_cancel_at_coincident_boundary_frontier_is_blocked_until_atomic_effect` cobre COMMIT e SAMPLE, verifica não mutação no bloqueio e rejeição tardia após a transição atômica. `test_validator_rejects_commit_only_or_sample_only_coincident_intermediate` também rejeita estado intermediário forjado no validador global.

**Status de validação (snapshot histórico da primeira correção):** no momento da redação desta seção, a validação completa estava pendente. Esse estado foi supersedido pela execução e publicação registradas na §11: HEAD PR `d94ab573296292b7244928633685dec02aabe908`, CI #48934644166 SUCCESS, 550/550 testes PASS. O resultado FAIL do SHA `056309f6fe9547623ad435d5d4ef3aac45324542` permanece associado somente ao SHA antigo. N02 continua OPEN/HIGH porque o mapping físico por operação/dispositivo/perfil permanece incompleto.

## 11. Validação e publicação do incremento R4-N02 — 12/12/2026

- Esta alteração é uma extensão de pesquisa R4 sobre o protótipo descartável em `benchmarks/r3/`; não reabre nem reaprova o gate R3, cujo closeout permanece vinculado ao baseline `96facb4635fd0b4a7f014df153633d1a9df88de1` / HEAD validado `1dce14e51407ff74855a020784a139cd29817b9b`.
- PR [#1667](https://github.com/leonardo201800478/SUN/pull/1667) integrada por squash; merge SHA `2dd0c140d6f8e824ddb20c0a07ec3e0c6308cb52`.
- HEAD validado da PR: `d94ab573296292b7244928633685dec02aabe908`.
- CI [#48934644166](https://github.com/leonardo201800478/SUN/actions/runs/48934644166): SUCCESS no HEAD exato. Windows Server 2025 x64, Python 3.14.10; suíte R3/R4 completa 550/550 PASS, 0 falhas, 0 erros; relatório `overall=PASS`; change-impact, source package exact SHA, documentation patch hygiene, P-A/P-D/P-E benchmark matrices e quality/unit aggregation SUCCESS.
- R1/R2 protected content hashes unchanged; R2 independent runner e Rust workspace regression SKIPPED por path applicability, não PASS. Nenhum código Rust de produção foi alterado.
- CI de push da `main` [#48934826609](https://github.com/leonardo201800478/SUN/actions/runs/48934826609) é uma execução separada vinculada ao merge SHA; seu resultado deve ser lido do GitHub, não inferido da CI da PR.

**Disposição:** o incremento de representação candidate-local foi integrado e validado. Isso não resolve o mapping físico por operação/dispositivo/perfil; R4-N02 permanece OPEN/HIGH e R5 permanece BLOCKED. A execução 056309... FAIL permanece registrada como contraexemplo histórico, não como resultado do HEAD validado.


## 12. Auditoria comparativa Mesen2 — 12/12/2026

A inspeção estática do Mesen2 foi publicada em [R4_MESEN2_COMPARATIVE_AUDIT.md](R4_MESEN2_COMPARATIVE_AUDIT.md), fixada no commit `b9fa69ddc6d0a331fb103fdb5eef6904305703c2` (04/06/2026). O repositório declara ser um arquivo da linha Mesen 2.1.1; a auditoria não usa um branch móvel como identidade de evidência.

**OBSERVATIONS úteis para cobertura de testes:**
- `SmsVdp::ReadPort()` limpa flags de status/IRQ/sprite; `ReadPort(data)` faz prefetch e incrementa o endereço.
- Escritas de dados VDP são marcadas como pendentes e aplicadas em slots disponíveis pelo loop do VDP.
- `SmsPsg::Write()` avança o PSG antes de alterar o registrador e reinicia o LFSR em escrita de controle de ruído.
- `$3E` atualiza mapeamentos/enable bits; `$3F` pode solicitar latch do HCounter após transição TH.
- Os mappers inspecionados têm janelas de registradores distintas; SRAM/cart RAM usa o caminho de memória mapeada, enquanto persistência de bateria é operação separada.
- O caminho IRQ/NMI examinado não expõe uma transação independente de INT acknowledge com commit por dispositivo.

**Limite decisivo:** as posições das chamadas C++ e dos efeitos no estado Mesen2 são OBSERVATIONS de software. Não estabelecem bordas elétricas, aceitação física, irreversibilidade ou fase comum de dispositivos SMS1. O commit não foi compilado nem executado nesta auditoria; nenhum teste de ROM ou medição física foi realizado.

**Decisões:** ADAPT para novos fixtures diferenciais de software; REJECT para usar ordem de chamada como timing físico; INSUFFICIENT EVIDENCE para boundaries físicas. Nenhuma boundary física foi promovida a FACT e nenhuma linha do mapping SMS1 foi encerrada apenas por Mesen2.

A(E) permanece independente e global conforme R1 §§16.1/16.12. O Mesen2 auditado não demonstra admissão causal com conjunto completo de participantes/conversões; não substitui R2 nem os testes R2/P-A existentes.

**Estado:** N02 OPEN/HIGH; R4 BLOCKED/NOT APPROVED; R5 BLOCKED; nenhum candidato selecionado.


## 13. SN76489AN versus SMS integrated PSG — 12/12/2026

A follow-up source cross-check is recorded in [R4_MESEN2_COMPARATIVE_AUDIT.md](R4_MESEN2_COMPARATIVE_AUDIT.md), §15.

- **FACT (chip-specific):** TI's SN76489AN data sheet defines active-low CE/WE, READY, and an approximately 32-chip-clock transfer for that discrete device.
- **FACT (board-specific):** the inspected Sega PAL VA1 service-manual board lists IC4=315-5216 and IC5=315-5124, with no separate SN76489AN package in the board inventory.
- **OBSERVATION/HYPOTHESIS:** SMS Power discussion differentiates the discrete SG-1000-style SN76489A wait path from the Sega integrated VDP/PSG and leaves SMS-specific timing unresolved.
- **UNKNOWN:** whether the SMS 315-5124 integrated PSG has 32-clock latency, READY/WAIT coupling, internal buffering or a different acceptance mechanism.

Do not import discrete SN76489AN READY/WAIT semantics into SMS1. Mesen2's software `Run()`-then-register-write order does not prove the SMS physical acceptance edge. N02 remains OPEN/HIGH.


## 14. Revisão do perfil de I/O por placa — 12/12/2026

A matriz da seção 7 deve identificar a revisão da placa e o gate array, não apenas NTSC/PAL. A auditoria Mesen2 §16 registra duas evidências com escopos diferentes:

- **FACT (placa específica):** o service manual Sega para a placa PAL VA1 lista IC4=315-5216 (alternativa 315-5204) e IC5=315-5124.
- **OBSERVATION (relato de reverse engineering):** a discussão SMS Power “315-5216 Deep Dive” relata substituição do 315-5216 por 315-5237 em sistemas PAL posteriores, mantendo 315-5216 em NTSC.
- **HYPOTHESIS:** a divergência pode refletir revisões/épocas diferentes de placas PAL.
- **UNKNOWN:** população exata por revisão/serial e qualquer diferença elétrica/temporal em $3E/$3F, controllers, /KILLGA ou IRQ.

Consequência: não generalizar 315-5216 para todo PAL nem 315-5237 para todo PAL. Registrar região + PCB revision + gate-array part/revision + VDP part/revision quando identificados. A fronteira de I/O permanece UNKNOWN por placa. N02 OPEN/HIGH.


## 15. Auditoria estática do ledger Rust candidato — 12/12/2026

A auditoria de código foi consolidada em [R4_MESEN2_COMPARATIVE_AUDIT.md](R4_MESEN2_COMPARATIVE_AUDIT.md), §17. Os arquivos examinados são `bus-core/src/lib.rs`, `z80-bus-adapter/src/lib.rs` e `z80-chronos-bridge/src/lib.rs`, na base main `bb667e3826e5874aefa320203716c067e0a8d40d`.

**FACT sobre o candidato:**
- `TransactionDescriptor` não contém profile nem identidade tipada de destino/dispositivo; `DeviceSpecific(u16)` é token opaco e não há registry ligando token a operação/endereço/device/profile/proveniência.
- `MAX_MARKERS=4` limita cada array; a suficiência para todas as operações/perfis não foi demonstrada.
- `cancellable_after_sample` é um booleano transacional, não classificação por SAMPLE marker.
- `cancel()` rejeita após qualquer COMMIT; não existe ledger separado de irreversibilidade.
- `InterruptAcknowledge` exige SAMPLE, mas o descritor genérico não exige disposição explícita do efeito do dispositivo nem COMMIT próprio.
- O bridge só aceita a boundary DeviceSpecific representável no grant T3; sub-T-state permanece sem suporte e não é aproximado.

**Implicação:** o ledger Rust candidato não representa ainda COMMIT reversível, boundary coincidente/posterior, irreversibilidade por marcador nem ACK_DEVICE_EFFECT por perfil. Isso não é defeito de hardware nem código de produção; é uma limitação estrutural da fatia candidata que impede seleção arquitetural sem revisão R5.

Nenhum código Rust foi alterado. N02 OPEN/HIGH.


## 16. Limite de identidade de perfil no Mesen2 — 12/12/2026

A auditoria Mesen2 §18 confirmou que a seleção observada distingue `SmsModel`, região e `SmsRevision`, mas não identifica explicitamente revisão de PCB nem part number do gate array 315-5216/315-5237. A região PAL/NTSC define constantes de clock no código e é encaminhada ao VDP/PSG; isso é OBSERVATION da implementação, não medição física.

Portanto, Mesen2 não resolve a divergência de população de I/O ASIC documentada na seção 14. A matriz SUN deve registrar model + region + console revision + PCB revision + gate-array part/revision + VDP part/revision quando disponíveis. O mapeamento exato continua UNKNOWN; não atribuir validade física ao perfil genérico de Mesen2.


## 17. Modelo independente de composição A(E) + boundary local — 12/12/2026

Foi criado o pacote descartável `SUN-V2/verification/r4_n02/`:

- `model.py`: implementação independente da fronteira global A(E) por conversões racionais exatas e do cancelamento local por marcador/boundary.
- `test_model.py`: testes determinísticos, permutações de participantes e comparação diferencial de A(E) com `verification/r2_reference/deadline_reference.py::_cancellation_admission_frontier`. O oracle R2 é importado somente pelos testes; o modelo não depende de R2/R3 em runtime.
- `README.md`: semântica, escopo e limites.
- `.github/workflows/ci.yml`: job Windows x64 `windows-r4-n02-composition`, acionado por path filter próprio e incluído no quality gate.

**Semântica testada:**
1. A(E) exige todos os participantes declarados, inclui W e cada progresso convertido exatamente; participante faltante bloqueia sem produzir máximo parcial.
2. Conversão inválida/discordante não muta o estado local.
3. C<=A(E) é LateInput antes de consultar a boundary local.
4. Depois da admissão global, C<B pode cancelar o sufixo e preservar SAMPLE/COMMIT já aplicado; C=B não resolvido bloqueia; C>B é LateInput mesmo se o dispatcher ainda não aplicou B.
5. Boundary coincidente com SAMPLE/COMMIT é aplicada atomicamente, sem snapshot intermediário.
6. UNKNOWN em efeito já aplicado bloqueia cancelamento; não é tratado como ausência de boundary.
7. Marcadores simultâneos sem relação causal explícita não recebem precedência por inserção.
8. Invariantes estruturais preexistentes são validados antes da admissão temporal; após essa validação, A(E) precede a classificação de boundary/lifecycle local, preservando R1 §16.12.

**Limites:** todos os tempos/dispositivos são fixtures sintéticas. A suíte prova apenas consistência abstrata e comparação da projeção A(E) nomeada com R2; não prova timings SMS1, fronteiras físicas, irreversibilidade de hardware, integração de máquina, snapshot completo, performance ou escolha de arquitetura. Identidade/deduplicação de requisições de cancelamento está fora deste modelo. Nenhum código de produção ou fonte R1/R2 foi alterado.

**Validação final após revisão adversarial:** PR [#1671](https://github.com/leonardo201800478/SUN/pull/1671) merged by squash. PR HEAD validado `7abf5cf165d0796e5f4424ac49247ac9dcaaff69`; merge commit `f0daef193785fe21f3d79f8728f01ea416283481`. PR CI [#48937761665](https://github.com/leonardo201800478/SUN/actions/runs/48937761665) SUCCESS no HEAD exato; main push CI [#48937949248](https://github.com/leonardo201800478/SUN/actions/runs/48937949248) SUCCESS no merge SHA exato. Em ambos: 27/27 testes PASS em Windows x64 e 27/27 em Ubuntu 24.04, Python 3.14.4. Inclui regressão para invariantes preexistentes antes de C<=A(E). Change impact, documentation patch hygiene, workflow validation, V1 isolation, R3 source package e quality aggregation PASS. R2/R3 executáveis, Rust workspace, PSG generator e PowerShell SKIPPED por escopo. Findings P1 (horizonte sintético no adaptador R2) e P2 (precedência de InvariantViolation) foram corrigidos, testados e resolvidos. O modelo abstrato fica PASS WITH LIMITATION; N02 global continua OPEN/HIGH, R4 BLOCKED/NOT APPROVED e R5 BLOCKED.


## 11. Addendum — matriz física SMS1 por operação/dispositivo/perfil (12/12/2026)

A matriz detalhada foi publicada em [R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md](R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md).

A matriz amplia a §7 sem substituir o modelo abstrato N02. Ela registra, para cada operação, dispositivo e perfil: SAMPLE, COMMIT, aceitação interna, cancelabilidade, efeitos já aplicados, consequência para snapshot/replay, fonte/revisão e limitações.

Resultado desta inspeção:
- Zilog estabelece fronteiras do Z80 (M1 T3, TW, WAIT, WR e ciclos de I/O) dentro do escopo do manual; isso não estabelece automaticamente a borda interna do dispositivo.
- O manual Sega PAL VA1 identifica a topologia da placa 171-5534 com 315-5216/315-5204 e 315-5124, mas não define seus edges internos de aceitação.
- VDP status/data reads têm efeitos software-visíveis documentados/observados; a coincidência física entre SAMPLE T3 e a alteração interna permanece UNKNOWN.
- VDP write, PSG write, gate-array write, mapper/SRAM write, latches de periféricos e INT acknowledge device-side permanecem sem fronteira física suficiente.
- Perfis PAL VA1, PAL VA3, Japanese SMS1 e export NTSC não podem ser colapsados por região apenas.
- O protocolo de differential PSG já existente é o próximo experimento descartável; seu resultado só pode ser OBSERVATION de compatibilidade entre implementações, não prova do edge físico.

**Disposição:** inventário documental PARTIAL; R4-N02 permanece OPEN/HIGH; R4 permanece BLOCKED / NOT APPROVED; R5 BLOCKED. Nenhuma produção CHRONOS/V2, alteração R1/R2 ou seleção arquitetural é autorizada.

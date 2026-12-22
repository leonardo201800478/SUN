# SUN V2 — auditoria de revalidação R2 contra R1 v0.3.21


> **ATUALIZAÇÃO VIGENTE — 2026-12-07:** R2 permanece BLOCKED / NÃO APROVADO. Correções AUD-001 (#1582), AUD-003 (#1584), AUD-004 (#1585), AUD-005/006 (#1586) e AUD-007 (#1587) foram integradas após CI PASS. AUD-002 (#1583) foi integrado após CI #47868687909 SUCCESS (397/397 testes; 58/58 mutantes KILLED); AUD-008 (#1588) foi integrado no merge SHA `516d5c8737d3d03a1ff2aebd08647698d3785183`, CI #47870554968 SUCCESS. A auditoria independente, closeout e aprovação explícita continuam pendentes. Consulte [R2_AUDIT_2026-12-07_CORRECTIONS.md](R2_AUDIT_2026-12-07_CORRECTIONS.md).


**Data:** 2026-12-05
**Estado vigente:** R2 **BLOCKED — NÃO APROVADO**. A candidata publicada na main pela PR #1580 passou na CI pós-merge #47833816043 no SHA executável `ff187dd4b59b93593282bd7698078c4faf8df3ea`. A revisão operacional de 07/12 identificou os achados R2-AUD-001–007. AUD-001, AUD-003, AUD-004, AUD-005/006 e AUD-007 foram integrados após CI PASS; AUD-002 foi integrado pela PR #1583 após CI #47868687909 SUCCESS (397/397 testes; 58/58 mutantes KILLED). A auditoria independente, closeout e aprovação explícita continuam pendentes. Nenhum gate foi promovido.
**Baseline normativa vigente:** R1 v0.3.21 APROVADO pela PR #1572, merge commit SHA `8315d78acb2105be9b02a005d5a2eebb12e2b81a`; conteúdo normativo aprovado blob SHA `052187cb417d51fd9c3a3b91541a66621f19156e`. O blob atual `090f9b271f36e59933e645f7c16d1c30862bf64a` corresponde à atualização administrativa após PR #1573; comparação de conteúdo indica apenas mudanças de status/governança, sem alteração de cláusulas normativas.
**Baseline de repositório inspecionada:** `main` HEAD `fbbf77b356b9ebd8a74ff5a2a47513c31b94e42c`.
**Escopo:** somente R2 — modelo de referência independente. Nenhum código de produção CHRONOS/V2 foi alterado ou autorizado.

## 1. Conclusão executiva

A revalidação confirma que os artefatos R2 históricos são úteis e preservam uma base ampla de propriedades, mas **não demonstram conformidade integral com R1 v0.3.21**. As lacunas já registradas nas auditorias R1-AUD-006 a R1-AUD-019 continuam presentes no modelo versionado em `verification/r2_reference/`.

O README do oráculo enumera 302 testes em 17 módulos. Essa contagem é inventário de cobertura declarado, não resultado de execução no HEAD atual nem prova de conformidade com R1 v0.3.21. A CI #10798 e os closeouts antigos pertencem à sequência anterior e à baseline R1 v0.3.18. Não foram promovidos a evidência atual.

**Resultado do gate:** R2 permanece **BLOCKED / NÃO APROVADO**. Há incompatibilidades estáticas com requisitos normativos atuais e a suíte direcionada ainda precisa ser ampliada e executada no SHA exato. Não iniciar R3, R4, R5 ou produção por causa deste relatório.

## 2. Evidências inspecionadas

| Artefato | Evidência |
|---|---|
| `R1_TEMPORAL_CONTRACTS.md` | R1 v0.3.21 aprovado; §16.10.9–16.10.13 e §16.11.9–16.11.10 definem payloads, WAIT/TW, IRQ/NMI, log/cursor, restore lineage e lote atômico |
| `R2_REFERENCE_MODEL.md` | Especificação histórica do oráculo; portada originalmente contra R1 v0.3.18 |
| `R2_TRACEABILITY.md` | Matriz histórica T01–T15; precisa de revisão contra a matriz R1 atual |
| `R2_CLOSEOUT.md` | Preserva aprovação histórica #1283, mas declara R2 vigente NÃO APROVADO após reset de governança |
| `verification/r2_reference/replay_reference.py` | Admissão/replay; lote e cursor ainda não compõem a semântica atual |
| `verification/r2_reference/snapshot_reference.py` | Snapshot composto incompleto em relação ao R1 vigente |
| `verification/r2_reference/deadline_reference.py` | Publicação valida participantes, mas a fronteira de progresso dos não proprietários não está demonstrada |
| `verification/r2_reference/wait_reference.py` e `irq_reference.py` | Modelos auxiliares T09/T10 existem, porém não são integralmente serializados no T11 |
| `verification/r2_reference/README.md` | Status executivo ainda contém afirmações antigas de R2 aprovado e R3/R4/R5 fechados |
| `WORK_STATE.md` e `R1_GAP_AUDIT_002.md` | Registram as lacunas AUD-006 a AUD-019 e suas consequências esperadas para R2 |

## 3. Findings da revalidação

### R2-S1-001 — deadline publication ignora progresso de participante não proprietário

**Classificação:** FIXED IN CANDIDATE — validação CI pendente. A branch candidata agora rejeita D<=P_d de qualquer participante não proprietário e adiciona casos discriminantes para P_d=D e P_d<D.
**Evidência:** `publish_deadline()` valida a presença do conjunto de participantes, mas a auditoria histórica identifica comparação somente com o progresso do proprietário e W. O helper `machine()` de `test_deadlines.py` atribui progresso igual aos participantes, não discriminando a fronteira exigida.

**Correção/teste exigido:** construir casos com D=P_owner, microstep explícito, e P_d não proprietário igual ou maior que D; também D<P_d não proprietário. Exigir `LateInput`, estado idêntico e ausência de claim/efeito. Preservar casos positivos quando todos os não proprietários estão estritamente antes de D e W está ausente ou W<D.

### R2-S1-002 — `accept_batch()` não prova lote atômico

**Classificação:** FIXED IN CANDIDATE — validação CI pendente. A branch candidata pré-valida duplicidade intra-lote, exige retry integral idêntico ou nenhuma identidade preexistente, simula a admissão antes de publicar e retorna o estado pré-lote em qualquer rejeição. Foram adicionados testes para falha posterior, duplicidade, retry parcial, retry integral e correspondência exata da fronteira de lote. O estado R2 registra os grupos aceitos para impedir que um retry de subconjunto seja confundido com retry integral.
**Evidência:** o modelo histórico processa itens por chamadas sequenciais de `accept_input()`; a auditoria R1-AUD-015 registra possibilidade de prefixo durável quando um item posterior falha. R1 v0.3.21 exige pré-validação integral e publicação única.

**Correção/teste exigido:** pré-validar o lote inteiro sem publicar; testar falha no primeiro, intermediário e último item, duplicidade intra-lote, descritor divergente, sobreposição parcial de retry e retry integral idêntico. Qualquer rejeição deve retornar `InvalidInput` (ou a classe temporal normativa aplicável) com igualdade exata do estado pré/pós-lote. Retry integral idêntico deve ser idempotente.

### R2-S1-003 — `input_cursor` não está ligado ao log consumido

**Classificação:** FIXED IN CANDIDATE — CI pendente. `MachineState` agora referencia log imutável/versionado e digest SHA-256 canônico; o snapshot preserva replay_id, causal_line_id, cursor e ledger consumido. A validação exige cursor dentro de `[0, accepted_count]`, ledger igual ao prefixo one-based consumido e um registro de efeito por entrada consumida. Cada registro prova efeito comprometido ou transação pendente presente no mesmo corte. Testes cobrem cursor 123, cursor fora do intervalo, prefixo divergente, digest/identidade divergentes, log ausente, artifact/log divergentes e efeito ausente/pending transaction representada.
**Evidência:** o snapshot guarda um inteiro `input_cursor`, mas não o valida contra log, digest e ledger; o replay mantém sequência aceita e `applied_ids`, sem cursor composto. O teste histórico que round-tripa cursor isolado não prova a correspondência causal.

**Correção/teste exigido:** compor log imutável/versionado, digest, identidade do replay, estado inicial, perfil/ROM/contrato, cursor e ledger. Provar `0 <= cursor <= accepted_count`, prefixo consumido exatamente `1..cursor`, próxima sequência `cursor+1`, preservação das entradas aceitas ainda não consumidas e cursor avançando somente quando a entrega/efeito (inclusive transação pendente iniciada) está representado no estado composto. Cursor fora do intervalo, prefixo divergente e digest/identidade incompatíveis devem rejeitar antes de mutação.

### R2-S1-004 — restore não modela identidade de operação e bifurcação causal

**Classificação:** FIXED IN CANDIDATE — CI pendente. `restore()` agora exige `restore_operation_id` e `parent_causal_line_id`, registra fingerprint imutável do snapshot, torna retry idempotente para a mesma identidade/snapshot/pai e cria `causal_line_id` filho distinto para cada ID de operação novo. Tokens são validados contra a linha que os emitiu; tokens do pai/irmã são rejeitados. Testes cobrem retry, ID divergente, forks irmãos, imutabilidade do snapshot e fencing.
**Evidência:** o snapshot/replay histórico não compõe `restore_operation_id` e `causal_line_id`; não demonstra retry idempotente versus fork nem fencing de tokens entre linhas.

**Correção/teste exigido:** mesmo ID + mesmo snapshot imutável + mesma linha pai = retry idempotente; mesmo ID com conteúdo/linha pai divergente = `InvalidInput` sem mutação; ID distinto = nova linha causal distinta. Tokens, deadlines, transações e entradas devem ser escopados à linha. O snapshot de origem permanece reutilizável e imutável.

### R2-S1-005 — payload de WAIT/TW é perdido no snapshot composto

**Classificação:** FIXED IN CANDIDATE — CI pendente. `TransactionRecord` agora preserva payload tipado/versionado de WAIT/TW: fonte automática/externa/fixture/UNKNOWN, orçamento e consumo de TW automático, TWs externos consumidos, amostras com identidade/ponto/instante/nível, estado WAITING/RUNNING, próximo ponto, token e progresso. UNKNOWN permanece `None`; fonte textual isolada é rejeitada. Testes cobrem TW automático, WAIT externo, UNKNOWN, orçamento inválido e round-trip.
**Evidência:** T09 modela `WaitCycle` com fonte, orçamento/consumo de TW, amostras, estado, próximo ponto e token; `TransactionRecord` do T11 guarda apenas `wait_source` textual, amostras genéricas, progresso e marcador.

**Correção/teste exigido:** integrar payload WAIT/TW tipado e versionado ao snapshot da transação; round-trip em T2 pendente, WAIT ativo entre TWs, liberação com TW automático ainda pendente e fonte UNKNOWN. Provar que restore não repete TW/amostragem nem inventa nível inativo.

### R2-S1-006 — estado IRQ/NMI serializado incompleto

**Classificação:** FIXED IN CANDIDATE — CI pendente. `InterruptRecord` agora preserva IFF1/IFF2, EI delay, transições futuras/aplicadas com identidade/linha/nível/instante, última fronteira de amostragem, borda NMI pendente, interrupção aceita, acknowledge_started/active, vetor e ledger de efeitos por dispositivo. O modelo valida transições em relação à fronteira, exige INT para acknowledge/vetor e rejeita ledger agregado PRESENT sem efeitos por dispositivo. UNKNOWN em presença/commit/fronteira no intervalo de acknowledge produz `UnsupportedSnapshot`. Testes cobrem round-trip, combinações inválidas, efeitos parciais por dispositivo e UNKNOWN.
**Evidência:** T10 não inclui IFF2; `InterruptRecord` do T11 não preserva IFF1/IFF2, EI delay, transições futuras/aplicadas e identidades, nem última fronteira de amostragem. O modelo auxiliar IRQ não está composto no snapshot.

**Correção/teste exigido:** compor estado IRQ/NMI integral, incluindo os campos normativos, e testar restore de INT/NMI, borda NMI, EI delay, acknowledge, vetor e ledger de efeito. Combinações inalcançáveis devem resultar em `IncompatibleSnapshot`; presença/commit UNKNOWN deve resultar em `UnsupportedSnapshot`, sem artefato e sem mutação.

### R2-S1-007 — snapshot de deadline perde proprietário e semântica causal

**Classificação:** FIXED IN CANDIDATE — CI pendente. `DeadlineRecord` agora preserva owner, identidade do efeito, comutatividade, phase_order/evidence e microstep; o snapshot também preserva cancelamentos pendentes com owner/geração/instante/microstep/fase. A validação permite histórico da mesma identidade em gerações diferentes quando gerações antigas são terminais, rejeita gerações antigas ainda vivas e impede W de fechar através de deadline com cancelamento supressor ainda pendente. Testes cobrem round-trip de metadados/cancelamento, gerações e fechamento de W.
**Evidência:** T06 `Deadline` contém owner, efeito, comutatividade, fase/evidência e microstep; T11 `DeadlineRecord` preserva apenas identidade, geração, instante, estado e ledger/erro.

**Correção/teste exigido:** compor o descritor T06 completo nos estados Scheduled, Claimed, Dispatched e Failed, incluindo owner, identidade/descritor do efeito, relação de fase/evidência, comutatividade e microstep. Restore/dispatch deve preservar arbitragem, geração e ledger sem repetir efeitos.

### R2-S1-008 — payloads tipados/versionados de componentes obrigatórios ausentes

**Classificação:** FIXED IN CANDIDATE — CI pendente. `MachineState` declara a lista explícita de componentes obrigatórios por perfil e inclui payloads opacos em bytes, cada um com identidade, tipo, profile/revision, versão de schema e SHA-256. O snapshot exige todos os componentes requeridos, valida digest, versão e compatibilidade de profile revision; payload ausente resulta em `UnsupportedSnapshot`, payload malformado/incompatível impede captura e restore incompatível não substitui o estado ativo. O modelo não inventa campos físicos.
**Evidência:** o estado de máquina de referência não demonstra payloads abstratos tipados/versionados e validação atômica de CPU/microsequência, barramento, VDP, PSG e demais componentes obrigatórios do perfil.

**Correção/teste exigido:** usar payloads abstratos/versionados independentes de runtime, com identidade do componente, perfil/revisão e validação no mesmo corte. Não copiar estruturas V1/V2 nem inventar campos físicos. Componente ausente/incompatível deve impedir a publicação do snapshot.

### R2-S1-009 — T15 não fecha atomicidade transversal dos novos contratos

**Classificação:** FIXED IN CANDIDATE — CI pendente. `test_atomicity.py` agora contém uma matriz cross-subsystem de rejeição de snapshot/restore cobrindo log/digest inválido, componente obrigatório ausente e corte IRQ UNKNOWN. Cada caso comprova ausência de artefato, preservação do estado ativo e imutabilidade do RestoreRegistry. Os testes T06/T12/T11 também verificam rejeição sem mutação em suas fronteiras próprias.
**Evidência:** os testes históricos de atomicidade não podem cobrir invariantes que não estão representados no estado T11/T12. A matriz T15 precisa incorporar os casos dos findings 001–008, incluindo falha antes/depois de cada marco, captura/restore rejeitados e igualdade de estado pré/pós-operação.

**Correção/teste exigido:** teste discriminante por fronteira de validação e falha parcial; confirmar precedência estrutural antes da temporal, ausência de mutação em rejeições e ledger exatamente correspondente aos efeitos já comprometidos.

## 4. Reuso de candidatos e limites

- `verification/r2b_candidate/` é candidato experimental não normativo, derivado de baseline R2 anterior. Seus módulos podem servir como referência comparativa, mas não serão copiados automaticamente para `r2_reference/`.
- Os protótipos e closeouts R3, inclusive W06/W07, não substituem o oráculo R2 nem resolvem automaticamente a aderência ao R1 atual.
- A implementação Python continua sendo artefato de verificação isolado; não é backend, runtime ou dependência de produção.
- Nenhuma conclusão de fase física, WAIT externo ou commit físico UNKNOWN será inventada para fazer os testes passarem.

## 5. Estado de execução

| Item | Estado |
|---|---|
| Inspeção estática de R1 v0.3.21 e artefatos R2 | PASS — escopo documental indicado neste relatório |
| Findings R2-S1-001 a 009 | FIXED IN CANDIDATE — todas as correções estão na branch; CI final pendente |
| Baseline histórica de 302 testes no HEAD `fbbf77b...` | NOT RUN nesta auditoria; não é o candidato atual |
| Inventário atual do candidato | 342 testes declarados em 17 módulos; inventário não é PASS |
| CI #47520290951 no SHA `ed884f51d0def9b6ab381cfc8d406ce1fbe36df0` | FAIL — 339 testes, 61 errors (imports de fixture), 1 falha T15 (registry não preservado); mutation_status FAIL |
| Correções pós-FAIL | commits `0c958bcb89b07d4d551016ff1993f8f300811cfa` e `990faca7f7c9c844807cb944030d1c6122763df4`; import e registry corrigidos |
| CI #47520554599 no SHA `3e8973f3b0b94426eb1b2f2ec2ec2de9618fa2dc` | FAIL — 339 testes, 0 errors, 1 falha de expectativa de `causal_line_id`; corrigida em `549ed3bdd616c0a6f1d6210333932b4ff2b10891` |
| CI #47521279530 no SHA `da1dd0edfc78b1d9f910c6b8b6aec6fec331190a` | 339/339 testes PASS; mutation suite FAIL: 38 KILLED, 2 SURVIVED, 3 BLOCKED |
| Correção dos 5 mutantes não KILLED | commit `d5fd9b436c68202c33f014030aa5c4f9ef4b8ab7`: alvos realinhados ao restore tipado, ledger por dispositivo, acknowledge_started e budget TW composto |
| CI #47521561108 no SHA `0624384f912c434b9f8cd3210b86a0cc16ebfaa0` | 339/339 testes PASS; mutation suite 41 KILLED, 2 SURVIVED, 0 BLOCKED |
| Correção dos dois mutantes sobreviventes | commit `566231468242bef93cdae7d97abdbd08d713c9e7`: ledger por dispositivo é autoridade; campos agregados não duplicam checagem temporal |
| CI #47521802638 no SHA `47fd6cc6668f589867c1c008d2ca676af4f8ebc8` | 339/339 PASS; 43/43 mutantes KILLED; P_d/H_d PASS; R2-B first_divergence=None e 23/23 mutantes KILLED |
| Extensão pós-CI | `pending_microsteps` em `MachineState`, renovação da linha no restore, +3 testes e +3 mutantes; novo inventário 342 testes / 46 mutantes |
| CI #47522344517 no SHA `c9ff8d0b66ccf0cdeb93b4f9d92042734f821dc6` | 342/342 PASS; mutation suite 44 KILLED, 0 SURVIVED, 2 BLOCKED |
| Correções dos mutantes pending_microsteps | commits `7c3d043d87edb12fd992704e113eeb21a053201f` e `f948bf38a0acd78563df2b35236547db09a8fcb5`: âncora de restore atualizada; executor aceita múltiplos testes-alvo e teste verifica preservação antes de indexar |
| CI #47522591325 no SHA `6356da92a753b38b47b02bbdda37a5d070334984` | 342/342 PASS; mutation suite 41 KILLED, 0 SURVIVED, 5 BLOCKED (targets principais falharam por AssertionError, mas havia falhas adicionais da mesma invariável) |
| Correção de múltiplos alvos | commit `99caa27f4171dda5d3c4928627059294c674c1c7`: cinco mutantes agora declaram todos os testes discriminantes relacionados; exige AssertionError em todos e zero falhas alheias |
| CI #47522859339 no SHA `a23fd2670e446f07a9e02f6f0518d84f8d2e7737` | 342/342 PASS; 46/46 mutantes KILLED; P_d/H_d PASS; R2-B first_divergence=None e 23/23 mutantes KILLED |
| Runner + unittest + mutation suite no HEAD validado | PASS — inclui pending_microsteps, renovação de linha no restore e matriz T15 |
| Linux executable suites | NOT RUN — política do workflow reserva Linux para path classification/docs/workflow lint/status; testes executáveis são Windows x64 |
| Execução Linux/Windows vinculada ao SHA final | PENDING CI |
| Aprovação do gate R2 | BLOCKED — não aprovar |

A CI #47518363357 validou T06/T12 no SHA anterior `f54b7562805ea44124bd54fb53822621f14854a2`; foi explicitamente limitada a essas correções e não cobre a composição T11/T15 posterior. A CI #47520290951 falhou no SHA `ed884f51d0def9b6ab381cfc8d406ce1fbe36df0`: 61 errors decorreram de imports ausentes no fixture; a falha T15 revelou que `restore()` não preservava o registry em rejeições antecipadas. Corrigido em `0c958bcb...` e `990faca7...`. A CI #47520554599 no SHA `3e8973f3...` executou 339 testes, com 0 errors e 1 falha: a expectativa do round-trip de transações não considerava a linha causal filha gerada por restore. Corrigida em `549ed3bdd616c0a6f1d6210333932b4ff2b10891`. Na mesma execução, a mutation suite revelou que o mutante de cancelamento atingia tanto T11 quanto o caso repetido em T15; o cenário de cancelamento foi removido da matriz T15 para manter o teste-alvo discriminante, permanecendo coberto pelo teste T11 dedicado. Não promover evidência histórica para o SHA atual.

## 6. Plano de fechamento R2

1. **Concluído na branch, aguardando CI:** corrigir T06 e adicionar testes de fronteira para progresso dos participantes não proprietários.
2. **Concluído na branch, aguardando CI:** tornar `accept_batch()` atômico, registrar fronteiras de lote aceitas e cobrir falha posterior, duplicidade intra-lote, retry parcial, retry integral e retry de subconjunto; permanece pendente vincular cursor ao log/digest/ledger.
3. **Concluído na candidata:** definir replay identity/log/digest/cursor/causal_line_id, ledger de efeitos consumidos, restore lineage/fork/token fencing, WAIT/TW tipado, IRQ/NMI completo, descritores/gerações/cancelamentos de deadline e payloads opacos/versionados dos componentes obrigatórios.
4. **Concluído na candidata, aguardando CI:** T11 valida/captura/restaura replay log + cursor + ledger de efeitos + identidade de restore/linha causal + WAIT/TW + IRQ/NMI + deadlines/cancelamentos + payloads opacos/versionados dos componentes obrigatórios.
5. **Concluído na candidata:** T15 e mutation tests ampliados para rejeições sem mutação e composição cross-subsystem (log/digest, componente obrigatório, IRQ UNKNOWN); cancelamento/W permanece coberto por T11 específico e seu mutante discriminante.
6. **Concluído documentalmente na candidata:** `R2_REFERENCE_MODEL.md`, `R2_TRACEABILITY.md`, README, ROADMAP, WORK_STATE e este relatório agora distinguem R1 v0.3.21 de evidência histórica R1 v0.3.18.
7. **Pendente:** executar runner determinístico duas vezes, unittest, mutation suite e checks CI em Linux/Windows no mesmo SHA; registrar hashes, ambiente, contagem, resultados e artefatos.
8. Fazer revisão adversarial do diff e resolver todos os findings; executar mutation suite, runner determinístico duas vezes e checks Linux/Windows no mesmo SHA; só então emitir closeout R2 e solicitar/aplicar aprovação explícita.

**Disposição:** este relatório fecha a primeira auditoria direcionada de R2 da Sprint S1, mas **não fecha o gate R2**. O gate só poderá ser aprovado após os findings serem corrigidos, os testes executados e a evidência vinculada ao SHA final.


---

## 7. Revisão adversarial complementar — replay log e identidade de máquina (2026-12-05)

### R2-S1-010 — snapshot aceita entradas simultâneas sem ordem causal validada

**Classificação:** FIXED IN CANDIDATE — execução no novo SHA pendente.

A validação de ReplayLog verificava sequência contígua, identidade única, digest e timestamps não decrescentes, mas não validava a relação lógica entre entradas no mesmo instante. Assim, um log com duas entradas não comutativas em mesmo timestamp e sem logical_order, com ordem duplicada ou em sequência lógica invertida podia ser capturado se seu digest fosse recalculado.

**Contrato afetado:** R1 §§6, 16.6, 16.10.11 e 16.11(3); propriedades R2-T07/T11/T12.

**Correção candidata:** _validate_replay_log() agora agrupa entradas por instante. Para grupos não comutativos exige logical_order presente, único e crescente; para grupos integralmente comutativos exige ordem canônica por (logical_order, identity). A validação não atribui fase física nem resolve UNKNOWN.

**Regressão:** test_replay_log_rejects_ambiguous_or_noncanonical_same_time_order, incluindo ausência, duplicidade e inversão de ordem não comutativa, mais ordenação não canônica de grupo comutativo. Mutante correspondente adicionado ao mutation runner.

### R2-S1-011 — identidade ROM/estado inicial/contrato não vinculada à máquina ativa

**Classificação:** FIXED IN CANDIDATE — execução no novo SHA pendente.

O ReplayLog continha rom_sha256, initial_state_sha256 e contract_version, mas MachineState não mantinha esses identificadores como identidade esperada. A validação comparava log com perfil/modelo/replay_id, sem comparar ROM, estado inicial ou versão de contrato. restore() também não comparava esses campos entre a máquina ativa e o snapshot. Isso permitia que um log internamente íntegro, mas pertencente a outra ROM ou contrato, passasse pela validação do snapshot/restore sob o mesmo perfil e model version.

**Contrato afetado:** R1 §§11, 16.10.8–13 e 16.11.9; propriedades R2-T11/T12/T15.

**Correção candidata:** MachineState agora preserva ROM SHA-256, hash do estado inicial e contract version; _validate_replay_log() exige igualdade exata com esses campos. restore() rejeita atomicamente snapshot cuja identidade ROM/estado inicial/contrato diverge da máquina ativa.

**Regressões:** test_replay_log_identity_must_match_machine_rom_initial_state_and_contract e test_restore_rejects_active_machine_with_different_replay_identity. Mutantes de bypass de ROM identity e restore cross-ROM adicionados.

### Evidência e estado

- Baseline anterior: HEAD 2ca0ab92742b7669522f17f7b3be64c74153af07, CI #47523151843 SUCCESS; R2 Python Windows, P_d/H_d, R2-B, Windows Rust workspace, Clippy/quality, PowerShell, isolamento V1 e higiene documental passaram. R3 prototype tests e workflow validation foram SKIPPED.
- Alterações R2-S1-010/011: snapshot oracle, três testes direcionados e três mutantes. Inventário candidato declarado: 345 testes / 49 mutantes; contagem não é resultado de execução.
- Novo HEAD após os patches de código: 1c2eb6d9560ecc6bfdeeac995162e8e6ce4fad67. CI/runner/mutation suite nesse SHA: NOT RUN / sem execução associada localizada. Não promover os resultados de #47523151843 para este SHA.
- R2 permanece BLOCKED / NÃO APROVADO. A revisão adversarial complementar identificou e corrigiu estes dois gaps candidatos; ainda é necessária execução integral no SHA final, revisão adversarial do diff completo e closeout formal. R3–R5 continuam não aprovados; produção CHRONOS/V2 permanece bloqueada até R5.


## 8. Resultado da CI integral e correção de fixture T15 — 2026-12-05

### Execução #47525801536 — FAIL no HEAD `14261dcc83bb993b2db7a319a7a6dd3170e28256`

- A suíte executou **345 testes**; 343 passaram e 2 falharam, ambos em `test_atomicity.py`: `test_cross_subsystem_snapshot_restore_rejection_matrix_is_atomic` e `test_incompatible_snapshot_restore_does_not_partially_replace_active_state`.
- A causa foi uma fixture `snapshot_state()` construída posicionalmente em `test_atomicity.py`. A inclusão dos campos `rom_sha256`, `initial_state_sha256` e `contract_version` em `MachineState` deslocou os argumentos posicionais antigos: o campo de hash ROM recebia `()`, o hash inicial recebia a profile revision e a contract version recebia o tuple de componentes. A nova validação corretamente rejeitou a fixture como `InvalidInput` antes de exercitar os cenários T15 pretendidos.
- Os novos testes R2-S1-010/011 passaram nesta execução. A mutation suite também iniciou, mas foi marcada FAIL/BLOCKED devido às duas falhas não relacionadas de T15, contaminando os alvos discriminantes. Não classificar mutantes como sobreviventes ou KILLED nessa execução.
- Rust workspace regression, PowerShell, isolamento V1 e higiene documental: PASS. O agregador final falhou corretamente porque R2 Windows x64 falhou.

### Correção candidata

- `test_atomicity.py::snapshot_state()` foi convertida para argumentos nomeados em todos os campos após `replay_log`, explicitando os hashes ROM/estado inicial e `contract_version` idênticos aos do ReplayLog, além de `profile_revision`, `required_components` e `component_payloads`.
- Isso corrige a fixture sem relaxar a validação de identidade nem modificar o contrato de produção/oráculo.
- Commit de correção: `30bae6892ad6338bda7e8397e2147eb505578b8b`.
- CI #47526986748 foi cancelada durante setup-python antes do runner R2; não constitui PASS nem FAIL funcional. A execução válida posterior está registrada na seção 9 abaixo.


---

## 9. CI integral da candidata e disposição automatizada — 2026-12-05

### CI #47527021757 — SUCCESS

- **SHA validado:** `5fa3ee235b646b36cc5fab47a59c88de0f3e5b30` (HEAD da PR #1575 no momento da execução).
- **Run:** 13107 — https://github.com/leonardo201800478/SUN/actions/runs/47527021757.
- **Ambiente R2:** Windows Server 2025 x64, Python 3.14.4, `PYTHONHASHSEED=0`.
- **R2 runner:** duas execuções determinísticas PASS, cada uma com 345/345 testes; execução plain `python -m unittest -v`: 345/345 PASS; mutation suite: 49/49 KILLED, zero SURVIVED/BLOCKED; `first_divergence=null`; worktree CLEAN.
- **P_d/H_d:** 62/62 PASS, worktree CLEAN.
- **R2-B isolado:** 384/384 PASS; 23/23 mutantes KILLED; `first_divergence=null`; worktree CLEAN.
- **Demais checks:** Windows Rust workspace `fmt`, Clippy, testes e build Release PASS; PowerShell PASS; V1 legacy isolation PASS; documentation patch hygiene PASS; quality/unit regression agregada PASS.
- **SKIPPED, não PASS:** R3 disposable prototype tests, SMS1 PSG diagnostic ROM generator tests e GitHub Actions workflow validation. Linux executável NOT RUN; o workflow limita Linux a path classification, documentação, workflow lint e status aggregation.

### Revisão e estado do gate

A revisão dirigida dos caminhos de alteração em T06/T11/T12/T15 e sua correspondência com R1 v0.3.21 não confirmou finding adicional nesta passagem. Isso não substitui uma revisão adversarial independente do diff integral. R2-S1-001..011 permanecem classificados como **FIXED IN CANDIDATE**, agora com validação automatizada no SHA acima.

**Disposição:** R2 permanece **BLOCKED / NÃO APROVADO** até revisão adversarial independente, closeout formal e aprovação explícita. R3–R5 não são promovidos. Nenhum código de produção CHRONOS/V2 foi alterado ou autorizado; a restrição de não implementar produção antes de R5 permanece integral.

## 10. Auditoria adversarial complementar AUD-001–AUD-007 — PR #1575 (05/12/2026)

### Estado remoto e evidência vinculada

- Repositório: `leonardo201800478/SUN`.
- PR #1575: OPEN, branch `audit/r2-r1-v0-3-21-revalidation`, não merged, mergeable no último estado consultado. Nenhuma aprovação formal ou comentário inline de review foi registrado; o comentário automatizado de review disponível informou limite de uso.
- Código HEAD validado: `464450ea9aa285503b2431db9f036775ce2d46ac`.
- CI integral: [#47590977317](https://github.com/leonardo201800478/SUN/actions/runs/47590977317), conclusão SUCCESS no SHA exato.
- Nenhum arquivo de produção CHRONOS/V2 ou runtime Rust foi alterado. O escopo permaneceu no modelo de referência Python, testes e documentação de verificação.

### AUD-001 — ReplayLog owner ausente dos participantes

- **Classificação:** `CONFIRMED_DEFECT`.
- **Arquivo/função:** `snapshot_reference.py`, validação estrutural de `ReplayLogEntry` durante captura/restore.
- **Reprodução:** entrada cujo `owner` não pertence ao conjunto declarado em `participants`.
- **Impacto:** snapshot poderia aceitar log com proprietário sem participação declarada.
- **Correção:** manter a validação estrutural `owner ∈ participants`. A igualdade exata da matriz de contrato é verificada separadamente; a checagem redundante de owner no contrato foi removida para preservar a discriminação independente do mutante.
- **Teste:** `test_replay_log_owner_must_be_a_declared_participant`.
- **Mutante:** `B_snapshot_accepts_replay_owner_outside_participants` — KILLED com fragmento `R2-MUTATION` específico.
- **Status:** IMPLEMENTADO e VALIDADO na CI #47590977317.

### AUD-002 — Snapshot sem validação da matriz de contratos de input

- **Classificação:** `CONTRACT_GAP`.
- **Arquivo/funções:** `snapshot_reference.py`, validação de `MachineState.input_contracts`, validação do replay log e `restore()`.
- **Reprodução:** classe de input desconhecida, conjunto de participantes subconjunto/superconjunto do contrato, ou restore com matriz de contratos diferente da máquina ativa.
- **Impacto:** snapshot poderia restaurar um log sob contrato de input incompatível com o perfil/máquina ativa.
- **Correção:** `MachineState` carrega `input_contracts`; a captura valida classe conhecida e igualdade exata do conjunto de participantes; o restore exige compatibilidade da matriz de contratos. O campo tem default compatível com construtores existentes, mas log não vazio sem contrato correspondente é rejeitado.
- **Testes:** `test_replay_log_entries_must_match_profile_input_contract_exactly`; `test_restore_rejects_profile_input_contract_drift_atomically`.
- **Mutantes:** `B_snapshot_accepts_replay_participant_set_mismatch` e `B_snapshot_restore_ignores_profile_input_contract_drift` — ambos KILLED com fragmentos específicos.
- **Status:** IMPLEMENTADO e VALIDADO na CI #47590977317. A matriz `cpu`/`vdp` dos fixtures é dado abstrato do modelo, não declaração de participantes físicos universais.

### AUD-003 — Mutation runner aceita `AssertionError` genérico

- **Classificação:** `FALSE_POSITIVE_RISK`.
- **Arquivo/funções:** `run_mutation_tests.py`, resolução do ID integral do teste, extração de blocos de falha e `_classify_mutation_output()`; `test_mutation_runner.py`.
- **Reprodução de falso positivo:** uma falha incidental dentro do método-alvo pode ser confundida com a propriedade que o mutante deveria violar.
- **Impacto:** contagem KILLED pode superestimar discriminação se a asserção errada do método falhar.
- **Mitigações implementadas:** identificação integral `module.Class.test_method`; normalização de sufixo de subTest; separação entre falha-alvo, falha não relacionada, ERROR e INVALID; `target_failure_excerpt`; suporte a `expected_failure_fragment`; fragmento esperado obrigatório para oito mutantes críticos; anchor de mutação inválido passa a `INVALID`.
- **Testes:** `test_failure_id_is_fully_qualified`; `test_subtest_suffix_does_not_change_failure_id`; `test_target_assertion_is_killed`; `test_assertion_from_another_test_is_blocked`; `test_target_error_is_error_not_killed`; `test_unexpected_failure_outside_target_blocks_kill`; `test_zero_exit_means_survived`; `test_expected_failure_fragment_must_match_when_configured`.
- **Evidência:** 55/55 mutantes KILLED na CI #47590977317; oito mutantes exigem fragmento de asserção específico.
- **Risco residual:** 47/55 ainda não declaram fragmento específico. Para eles, a combinação de teste-alvo integral e `AssertionError` reduz, mas não elimina, o risco de falha incidental.
- **Status:** MITIGAÇÃO PARCIAL IMPLEMENTADA e VALIDADA; finding permanece ABERTO.

### AUD-004 — `phase_order` com `phase_evidence` distintas

- **Classificação:** `CONFIRMED_DEFECT`.
- **Arquivo/função:** `deadline_reference.py`, `_causal_order_is_known()`.
- **Reprodução:** eventos no mesmo nível possuem evidências de fase diferentes, mas valores de `phase_order` comparáveis.
- **Impacto:** a referência poderia inferir precedência causal sem uma base de evidência comum.
- **Correção:** ordenação por `phase_order` só é considerada quando todos os eventos do mesmo nível compartilham exatamente uma `phase_evidence`.
- **Teste:** `test_phase_order_with_distinct_evidence_does_not_close_watermark`.
- **Mutante:** `B_deadline_orders_distinct_phase_evidence` — KILLED com fragmento específico.
- **Status:** IMPLEMENTADO e VALIDADO. A evidência sintética não é evidência de fase física do SMS.

### AUD-005 — `ResourceLedger` não integrado a `accept_batch()`

- **Classificação:** `TEST_GAP`.
- **Arquivo/funções:** `replay_reference.py`, `accept_batch()`, `_batch_reservation_identity()` e `_resource_reservation_present()`; integração com `resource_reference.reserve()`.
- **Reprodução:** lote válido excede capacidade abstrata, lote contém input posterior inválido, reserva divergente em retry ou lote aceito sem reserva tenta ser associado retroativamente.
- **Impacto:** sem composição explícita, a referência não demonstrava que falha de recurso/pré-commit rejeitava o lote inteiro sem estado ou reserva parcial.
- **Correção:** validação do lote antes da reserva; identidade determinística vinculada ao perfil e descritor completo; reserva em uma única operação; retorno conjunto de estado e ledger; falha preserva ambos; retry exige reserva correspondente; commit permanece separado.
- **Testes:** `test_batch_resource_exhaustion_rejects_whole_batch_atomically`; `test_batch_resource_precommit_failure_preserves_state_and_ledger`; `test_batch_resource_invalid_reservation_is_precommit_atomic`; `test_batch_resource_reservation_is_atomic_and_retry_is_idempotent`; `test_batch_resource_retry_rejects_divergent_reservation_without_mutation`; `test_batch_accepted_without_reservation_cannot_be_bound_retroactively`; `test_batch_resource_reservation_is_bound_to_profile_and_descriptor`.
- **Mutantes:** `B_replay_batch_ignores_resource_exhaustion` e `B_replay_publishes_prefix_after_later_batch_failure` — KILLED com fragmentos específicos.
- **Limite:** `resource_amount` é parâmetro abstrato do modelo. Nenhuma capacidade física foi inferida. A admissão reserva efeitos pendentes, mas não executa commit irreversível.
- **Status:** IMPLEMENTADO e VALIDADO na CI #47590977317.

### AUD-006 — deadlines CANCELLED/SUPERSEDED com efeitos comprometidos

- **Classificação:** `CONFIRMED_DEFECT`.
- **Arquivo/função:** `snapshot_reference.py`, validação de deadlines.
- **Reprodução:** deadline `CANCELLED` ou `SUPERSEDED` contém `committed_effects`.
- **Impacto:** estado terminal poderia declarar efeitos já comprometidos, contradizendo cancelamento/supersessão.
- **Correção:** rejeitar atomicamente `committed_effects` nesses estados; preservar `pending_effects` como ledger suprimido não executável.
- **Teste:** `test_cancelled_and_superseded_deadlines_reject_committed_effects_atomically`.
- **Mutante:** `B_snapshot_allows_committed_effects_in_cancelled_deadline` — KILLED com fragmento específico.
- **Status:** IMPLEMENTADO e VALIDADO.

### AUD-007 — transações CANCELLED com efeitos comprometidos

- **Classificação:** `CONFIRMED_DEFECT`.
- **Arquivo/função:** `snapshot_reference.py`, validação de transações.
- **Reprodução:** transação `CANCELLED` contém `committed_effects`.
- **Impacto:** snapshot poderia aceitar efeitos comprometidos em transação cancelada.
- **Correção:** rejeitar `committed_effects` atomicamente; preservar `pending_effects` como ledger suprimido e não executável.
- **Testes:** `test_cancelled_transaction_rejects_committed_effects_atomically`; `test_cancelled_transaction_preserves_suppressed_pending_effect_ledger`.
- **Mutante:** `B_snapshot_allows_committed_effects_in_cancelled_transaction` — KILLED com fragmento específico.
- **Status:** IMPLEMENTADO e VALIDADO.

### Resultado de validação vinculado ao SHA

| Verificação | Resultado em `464450ea` |
|---|---:|
| R2 reference | 367/367 PASS |
| Mutation checks R2 | 55/55 KILLED |
| Mutantes com fragmento de asserção específico | 8/55 |
| P_d/H_d | PASS |
| R2-B dispatch/restore | 384/384 PASS |
| Mutation checks R2-B | 23/23 KILLED |
| Change impact classification | PASS |
| Windows Rust workspace regression | PASS |
| V1 legacy isolation guard | PASS |
| Windows PowerShell tooling | PASS |
| Documentation patch hygiene | PASS |
| GitHub Actions workflow validation | SKIPPED |
| CHRONOS R3 disposable prototype tests | SKIPPED |
| SMS1 PSG diagnostic ROM generator tests | SKIPPED |

`cargo fmt --check`, `cargo clippy` e testes Rust do workspace: PASS. Nenhum teste SKIPPED foi contado como PASS.

### Decisão arquitetural

**R2 NÃO deve ser submetido à aprovação formal nesta rodada.** A execução técnica do modelo de referência e R2-B está PASS, mas AUD-003 mantém risco residual mensurável: 47 dos 55 mutantes não exigem ainda uma asserção discriminante específica. A aprovação formal exige tratar esse risco ou obter disposição explícita e documentada do reviewer autorizado.

R0 permanece aprovado; R1 v0.3.21 permanece aprovado. R2 permanece em auditoria e NÃO APROVADO. R3, R4 e R5 permanecem NÃO APROVADOS. Não houve merge nem alteração de código de produção CHRONOS/V2. Não criar `R2_CLOSEOUT.md` enquanto AUD-003 permanecer aberto.

---

## 11. Revisão adversarial adicional — AUD-005 / ResourceLedger (2026-12-05)

### Finding AUD-005-R1 — reservas sem correspondência integral no ledger de efeitos

**Classificação:** CONFIRMED_DEFECT na candidata anteriormente validada; correção em nova candidata, CI pendente.

**Arquivos:** verification/r2_reference/resource_reference.py, replay_reference.py, test_resource.py, test_replay.py e run_mutation_tests.py.

**Reprodução:** ResourceLedger podia conter uma reserva cujo efeito não aparecia em pending_effects nem em committed_effects; também podia repetir o mesmo efeito em reservas distintas. A validação anterior conferia o total de capacidade, IDs de reserva e duplicidade dentro de cada reserva, mas não a partição global entre efeitos reservados e efeitos representados.

**Impacto:** reserve() podia aceitar uma nova reserva sobre um ledger estruturalmente inconsistente. Como accept_batch() delega a reserva ao ResourceLedger, o lote poderia ser admitido enquanto efeitos de reservas anteriores permaneciam órfãos ou duplicados.

**Correção candidata:**
- Adicionada _reservation_effects_consistent().
- Cada efeito reservado deve aparecer exatamente uma vez na união de pending_effects e committed_effects.
- Efeitos duplicados entre reservas, efeitos reservados ausentes e efeitos sem reserva são rejeitados como InvalidInput.
- A verificação ocorre dentro de _validate(), antes de qualquer reserva/commit.
- A semântica de commit parcial e recovery permanece inalterada.

**Testes adicionados:**
- test_reserved_effects_must_match_pending_and_committed_ledger: cobre efeito reservado ausente, efeito órfão e duplicidade entre reservas.
- test_batch_rejects_malformed_resource_effect_ledger_atomically: prova que accept_batch() rejeita o ledger inválido e preserva exatamente ReplayState e ResourceLedger.

**Mutation test adicionado:** B_replay_accept_batch_accepts_malformed_resource_effect_ledger, com fragmento específico "R2-MUTATION: reservation effects must be represented exactly once".

**Commits candidatos:**
- 51ee62e3094ff0d0a2f9e7b3bd8a1c051ce2d94a — validação da correspondência de efeitos.
- fe7801295c70644133f15ad408ddaaa69c4d19b0 — testes de integridade do ResourceLedger.
- c65fb1a228537a491268bec13fb33c3e5edd5edb — teste de integração com accept_batch().
- f3b2cc0bbe441fe19901314d6f897c050eec6f4a — extração do predicado de integridade.
- 86ea0ec81f7b0095445ad5c78aa6b9d5491729ba — mutation test.
- HEAD candidato após correções de AUD-005/AUD-003: edc734fb3527908191499ce57947ad5d3ca326c1.

**Validação:** NOT RUN neste novo HEAD. A CI #47590977317 valida somente o SHA anterior 464450ea; não transferir seus resultados para 6903195b. AUD-005 permanece FIXED IN CANDIDATE — VALIDATION PENDING.

### Estado dos próximos itens

- AUD-002: revisão estática adicional sem novo defeito identificado nesta passagem; a evidência automatizada anterior permanece vinculada a 464450ea.
- AUD-005: correção candidata acima; aguarda execução no SHA atual.
- AUD-003: correção candidata implementada; todos os 56 mutantes declaram fragmento específico, o runner rejeita configuração sem fragmento como INVALID e o classificador não permite KILLED por AssertionError genérico. CI ainda pendente; não declarar o finding encerrado antes da execução.
- R2: BLOCKED / NÃO APROVADO. Não criar closeout nem promover R3/R4/R5.
- Nenhum código de produção CHRONOS/V2 foi alterado ou autorizado.


---

## 12. AUD-003 — fragmento discriminante obrigatório em todos os mutantes (2026-12-05)

**Classificação:** FIXED IN CANDIDATE — VALIDATION PENDING.

A revisão do runner confirmou que o classificador anterior aceitava um AssertionError genérico no método-alvo quando o mutante não declarava expected_failure_fragment. Isso deixava espaço para falso positivo por falha incidental dentro do mesmo método.

**Correção candidata:**
- Os 56 mutantes atuais declaram expected_failure_fragment; nenhum permanece sem fragmento.
- Os fragmentos foram cruzados com os métodos-alvo. Para cada mutante, o marcador está presente na asserção discriminante do teste correspondente; em testes compartilhados, o marcador identifica o subcaso correto.
- run_mutant() retorna INVALID quando o fragmento está ausente ou vazio.
- _classify_mutation_output() não classifica AssertionError como KILLED sem fragmento configurado e presente em cada bloco de falha-alvo.
- test_mutation_runner.py adiciona regressão provando que uma falha-alvo genérica sem fragmento resulta em BLOCKED; o teste positivo de KILLED agora fornece marcador explícito.

**Inventário candidato:** 56 mutantes / 56 expected_failure_fragment configurados. Isso é inspeção estática da configuração, não resultado de execução.

**Commits relevantes:**
- b1431d01b7f0151533bc8947f3fa50333955d2a3 — fragmentos discriminantes nos 56 mutantes.
- ed82f65d799412060cd6404e18c612601911d315 — fragmento obrigatório no runner/classificador.
- 9bb633d38de8ec63db72b094980441731a328188 — teste negativo para fragmento ausente.
- edc734fb3527908191499ce57947ad5d3ca326c1 — teste positivo de KILLED com fragmento explícito.

**Validação:** NOT RUN no HEAD edc734fb3527908191499ce57947ad5d3ca326c1. A evidência 55/55 KILLED da CI #47590977317 pertence ao SHA anterior e não valida o novo classificador nem o 56º mutante de ResourceLedger.

**Disposição:** AUD-003 permanece aberto até executar a suíte de classificação, os 56 mutantes e o runner determinístico no SHA atual. R2 continua BLOCKED / NÃO APROVADO; nenhum closeout ou promoção de gate é permitido.

---

## 13. AUD-008 — RestoreRegistry aceita linha filha forjada (2026-12-06)

**Classificação:** CONFIRMED_DEFECT — correção candidata implementada; CI pendente.

**Reprodução estática:** `_validate_restore_registry()` validava formato, unicidade do `restore_operation_id`, fingerprint hexadecimal e prefixo `line-`, mas não verificava se `restored_causal_line_id` era a identidade determinística derivada de `restore_operation_id`, `parent_causal_line_id` e `snapshot_fingerprint`. Um registry forjado podia reutilizar um operation ID válido e fazer o caminho idempotente de `restore()` devolver uma linha filha arbitrária.

**Correção candidata:**
- Recalcular a linha filha esperada com `_restored_line_id()` para cada registro do RestoreRegistry.
- Rejeitar linha divergente e identidade filha duplicada antes de qualquer restore.
- Preservar active_state e registry originais em rejeição.

**Regressão e mutação:**
- `test_restore_rejects_forged_registry_child_line_atomically` injeta uma linha filha forjada para um operation ID previamente válido e exige `INVALID_INPUT`, sem mutação.
- Mutante `B_restore_accepts_forged_registry_child_line` remove a validação de derivação e exige a falha discriminante correspondente.
- O runner exige o ID fully-qualified do teste-alvo e o marcador específico.

**Commits candidatos:** `b4aae79d` (validação), `e0bc60d5` (teste), `5189bfbe` (mutante). A CI #47672973587 validou apenas o predecessor documental `0d2f6be29278703a8db15de60aca07f7ec71c045`; não cobre esta correção. Nova CI obrigatória no HEAD atualizado.

**Disposição:** AUD-008 FIXED IN CANDIDATE — VALIDATION PENDING. R2 permanece BLOCKED / NÃO APROVADO; não criar closeout nem promover R3–R5. Nenhum código de produção CHRONOS/V2 foi alterado.


## Revalidação do executor R2-B — isolamento de testes-alvo (2026-12-07)

- **Finding:** a campanha de mutação executava a suíte unittest completa para cada mutante. Falhas colaterais não relacionadas ao contrato-alvo contaminavam o resultado e produziam status BLOCKED.
- **Correção:** o subprocesso estruturado passou a carregar somente os IDs fully-qualified declarados pelo mutante. A suíte funcional integral permanece executada separadamente. O classificador não foi relaxado: exige falha AssertionError no alvo e o marcador discriminante exato; erros, skips, falhas alheias e ausência do alvo não são aceitos como KILLED.
- **Regressão:** teste temporário com um alvo válido e um teste alheio que falha se executado. A fixture de newline foi corrigida no commit `09fd9d1554e6b01cb2fe80ceab02da37bd0783f8` após a primeira execução detectar 1 falha no próprio teste de regressão.
- **PR de correção:** #1578 merged na branch `audit/r2-r1-v0-3-21-revalidation`; merge SHA `d9eb58fc7fc8b74ab955e8043e795828aee12294`. Não houve merge na main.
- **CI #47830273489 / run 13168:** SUCCESS no SHA de código `09fd9d1554e6b01cb2fe80ceab02da37bd0783f8`. R2: 378/378 testes, 57/57 mutantes KILLED; R2-B: 401/401 testes, 23/23 mutantes KILLED; P_d/H_d PASS; zero falhas/erros; `first_divergence=null`; worktree CLEAN. Windows Rust fmt/Clippy/tests/Release build, PowerShell, isolamento V1, change-impact e agregador PASS. PSG, R3, workflow validation e docs hygiene SKIPPED (não são PASS).
- **Integridade de evidência:** os relatórios JSON registram o SHA exato `09fd9d1...`, oráculo R2 SHA-256 `3e27b3d387b0af3fa30fd78626e8fd3cc00e1ef289e7b68192c5b3d838a494fb`, runner R2 SHA-256 `84af62a621f27b03dc6670acafb37b740f29282f379eaed0eb0b6296235f0445`; R2-B oracle SHA-256 `a2bb28f3cdfaba81cfad38d4ea17e61794fca948bbdbd00a677d47f1fbb51ae3`, runner SHA-256 `3b9c93719e35659777badc7b1067d7cf2fe17f1879d984f7654775af6ab32e0e`.
- **Disposição do finding do executor:** FIXED AND AUTOMATED VALIDATION PASS. A validação será repetida no HEAD final da PR #1575 após sincronização documental.
- **Disposição do gate R2:** continua BLOCKED / NÃO APROVADO. Não há review adversarial independente submetido; a tentativa anterior de Codex Review falhou por limite de uso. Closeout e aprovação explícita R2 permanecem pendentes. R3–R5 e código de produção CHRONOS/V2 continuam bloqueados.


## Addendum — achados R2-AUD-001–008 (07/12/2026)

A publicação #1580 e sua CI pós-merge não encerraram os achados adicionais da rechecagem. As seis PRs funcionais #1582–#1587 foram integradas após CI PASS; AUD-002 (#1583) passou em 397/397 testes e 58/58 mutantes KILLED. AUD-008 (#1588) reconcilia a governança documental e os hashes do contrato R1, preservando R1 v0.3.21 sem alterações. A matriz operacional está em [R2_AUDIT_2026-12-07_CORRECTIONS.md](R2_AUDIT_2026-12-07_CORRECTIONS.md). R2 permanece BLOCKED / NÃO APROVADO; auditoria independente e aprovação explícita continuam obrigatórias.


## Addendum — publicação das correções 07/12/2026

Seis PRs de correção foram integradas após execução de CI nos SHAs exatos: #1587 (mutation runner), #1582 (deadline generation), #1583 (replay/resource preflight), #1584 (replay horizon), #1585 (participant taxonomy) e #1586 (snapshot invariants). AUD-002 (#1583) passou em 397/397 testes e 58/58 mutantes KILLED. AUD-008 (#1588) reconciliou os registros documentais e foi integrado. Esses merges não aprovam R2. O gate permanece BLOCKED até auditoria adversarial independente, closeout e aprovação explícita do responsável.


## Addendum — fechamento dos findings funcionais (07/12/2026)

AUD-001–007 foram integrados pelas PRs #1582–#1587. A última correção funcional, AUD-002 (#1583), passou em 397/397 testes e 58/58 mutantes KILLED na CI #47868687909 e foi integrada no merge SHA `27137db560cb8c933a6db2034f7b464d195daf0a`. AUD-008 (#1588) atualiza a documentação. Isso não fecha nem aprova o gate R2: auditoria independente, closeout formal e aprovação explícita permanecem obrigatórios.


## Addendum — AUD-008 integrada (07/12/2026)

A PR #1588 foi integrada na main, merge SHA `516d5c8737d3d03a1ff2aebd08647698d3785183`; CI #47870554968 SUCCESS. Todas as correções AUD-001–008 estão publicadas. R2 não está aprovado: permanecem obrigatórios a auditoria independente Antigravity no SHA final, o closeout formal e a aprovação explícita do responsável.


## Addendum — sincronização documental final (07/12/2026)

PR #1589 foi integrada no SHA `3b5b639ea2dc71f3529f789df9da5bb4e10f5eb1`, CI #47871410288 SUCCESS. Os resumos agora refletem AUD-001–008 integrados. O gate R2 continua BLOCKED / NÃO APROVADO até revisão independente Antigravity no SHA final, closeout formal e aprovação explícita do responsável.

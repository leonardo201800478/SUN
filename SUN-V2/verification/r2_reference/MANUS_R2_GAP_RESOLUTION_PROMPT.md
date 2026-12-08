# MANUS — resolução das lacunas finais da auditoria CHRONOS R2

> **PROMPT HISTÓRICO — NÃO EXECUTAR COMO TAREFA ATIVA:** as disposições técnicas de R2-RA-001 e R2-RA-006 foram registradas pela PR #1610 em `R2_RA_001_006_RESOLUTION_2026-12-08.md`. R1 v0.3.22 é a baseline de trabalho e Gate R1 permanece NÃO APROVADO. Este prompt não autoriza reabrir ou validar R2; qualquer revisão independente é uma atividade separada, após a sequência de gates aplicável e autorização explícita.

## Missão

Atue como engenheiro de verificação e auditor técnico do SUN V2. Sua missão é **confirmar e tentar resolver as lacunas técnicas finais da auditoria R2**, trabalhando em branch isolada e entregando uma PR revisável. Não basta produzir um parecer: quando a lacuna for confirmada e a correção puder ser feita sem violar a governança, implemente o menor ajuste necessário no modelo de referência/test harness R2, acrescente testes discriminantes e mutações e valide tudo no SHA exato.

Não declare R2 aprovado. Não faça merge. Não altere `main` diretamente.

## 1. Autoridade, baseline e governança obrigatória

Repositório: `leonardo201800478/SUN`.

Antes de qualquer ação, obtenha o HEAD live de `main`, registre `git rev-parse HEAD`, `git status --short`, parent SHA, tree SHA e os blobs SHA-256 dos arquivos relevantes. O último marco publicado conhecido é PR #1607, merge SHA `ffd6af37454b978cfc16376dc48e37985699ee14`; a CI #48058902866 terminou SUCCESS no HEAD exato `a6ea15bded08d5a7732a655bce405402c6cf1ff7`. Confirme se `main` avançou antes de assumir essa baseline.

Leia primeiro, na versão live de `main`:
- `SUN-V2/PROJECT_INSTRUCTIONS.md`
- `SUN-V2/README.md`
- `SUN-V2/ROADMAP.md`
- `SUN-V2/WORK_STATE.md`
- `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`
- `SUN-V2/docs/temporal-core/R2_REFERENCE_MODEL.md`
- `SUN-V2/docs/temporal-core/R2_TRACEABILITY.md`
- `SUN-V2/docs/temporal-core/R2_AUDIT_2026-12-07_CORRECTIONS.md`
- `SUN-V2/docs/temporal-core/R2_REAUDIT_PRECHECK_2026-12-08.md`
- `SUN-V2/verification/r2_reference/README.md`
- `SUN-V2/verification/r2_reference/ANTIGRAVITY_AUDIT_BRIEF.md`
- `SUN-V2/verification/r2b_candidate/README.md`

Estado de governança que não pode ser alterado por inferência:
- R0: APROVADO.
- R1 v0.3.21: baseline de trabalho; Gate R1 **NÃO APROVADO**.
- R2: **BLOCKED / NÃO APROVADO** até reauditoria independente, disposição dos findings, closeout formal e aprovação explícita do responsável.
- R3, R4 e R5: **NÃO APROVADOS**.
- Nenhum código de produção CHRONOS/V2 antes de R5 vigente.
- R2 primário é o **único oracle independente**.
- R2-B é candidato derivado, não um segundo oracle. Não transferir PASS, mutation score ou CI entre as árvores/SHAs.

### AUD-005 — decisão do responsável já ratificada

Em 08/12/2026 o responsável ratificou explicitamente que R2 é o único oracle independente. R2-B fica excluído da equivalência diferencial integral de snapshot/replay T11/T12. **Não alegar paridade de snapshot/replay** por igualdade de cursor, round-trip candidate-local ou presença de campos reduzidos. Comparações por projeção comum só são admissíveis campo a campo, quando a semântica for realmente equivalente e fixtures pareadas demonstrarem o mesmo perfil, versão de modelo e corte causal. A ratificação resolve o limite de escopo, não aprova R2.

## 2. Escopo permitido e proibições

Você pode alterar somente o modelo de referência independente R2, seus testes, fixtures, mutation inventory/runners e documentação de verificação necessária, dentro de `SUN-V2/verification/r2_reference/` e documentação de auditoria. Alterações em `SUN-V2/docs/temporal-core/` devem ser estritamente rastreáveis e não podem mudar o conteúdo normativo do contrato R1.

Proibido:
- alterar `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md` normativamente ou reabrir a baseline R1 sem autorização explícita;
- alterar código de produção CHRONOS/V2, crates runtime, CPU, barramento, VDP, PSG ou GUI;
- começar R3/R4/R5 ou adicionar protótipos de produção;
- promover R2-B a oracle independente ou ampliar sua alegação de paridade integral;
- mudar `model_version` histórico de fixtures apenas para fazê-las coincidir;
- inventar identidade de ROM, estado inicial, contrato, perfil, efeito ou causalidade ausente;
- usar CI verde ou mutation score como substituto de auditoria independente;
- fazer commit direto em `main`, mergear a própria PR ou marcar R2 como aprovado.

Trabalhe em branch nova criada do HEAD live de `main`. Abra uma PR Draft (ou Ready for review apenas após a validação completa), vinculada ao finding. Não faça merge.

## 3. Finding prioritário R2-RA-001 — composição T11/T12 no próprio R2

**Severidade preliminar:** HIGH. **Classificação inicial:** OBSERVATION / HYPOTHESIS, não defeito confirmado. Você deve tentar refutar ou confirmar adversarialmente.

Arquivos e pontos de partida conhecidos no HEAD publicado:
- `SUN-V2/verification/r2_reference/replay_reference.py`: `ReplayState` próximo à linha 57; `accept_batch()` próximo à 515; `replay()` próximo à 663.
- `SUN-V2/verification/r2_reference/snapshot_reference.py`: `ReplayLog` próximo à linha 229; `MachineState` próximo à 479; `capture()` próximo à 1217; `restore()` próximo à 1265.
- `SUN-V2/verification/r2_reference/test_replay.py`: `test_replay_preserves_accepted_order_after_snapshot_restore()` próximo à linha 135.
- `SUN-V2/verification/r2_reference/test_snapshot.py`: fixtures e testes de ReplayLog/snapshot/restore.

A inspeção preliminar encontrou que `ReplayState` e `MachineState` são modelos distintos. O teste nomeado `test_replay_preserves_accepted_order_after_snapshot_restore()` aceita entradas e chama `replay()` sobre estado aceito, mas não chama `capture()` nem `restore()`. Os testes de snapshot constroem `ReplayLog` diretamente. Isso sugere que a composição end-to-end pode não estar demonstrada, mas **não conclua ausência antes de pesquisar todo o repositório e os helpers/imports relevantes**.

### Trabalho obrigatório

1. Pesquise toda a árvore R2 e os documentos normativos para determinar se T11/T12 exigem composição causal entre replay executado e snapshot/restore, ou se os contratos permitem modelos/testes separados. Cite cláusulas exatas de R1 v0.3.21 e linhas T11/T12.
2. Procure qualquer bridge, adapter, serializer, replay cursor binding ou teste integrado fora dos arquivos inicialmente inspecionados. Verifique imports, runners e descoberta de testes. Não baseie conclusão em nomes de teste isolados.
3. Se a composição for exigida e estiver ausente, implemente o menor bridge explícito e determinístico entre o estado real do replay e a representação snapshot. Não misture as duas autoridades: R2 continua sendo o único modelo independente; o bridge deve ser uma transformação verificável, não um segundo motor.
4. O bridge deve falhar fechado quando não houver metadados necessários. Não fabrique `replay_id`, digest, ROM SHA-256, initial-state SHA-256, profile, contract/model version ou causal identity. A origem desses valores deve ser explícita e validada.
5. Faça o estado capturado derivar do estado efetivamente admitido/aplicado pelo `ReplayState`, preservando sequência de entradas aceitas, identidade e payload, cursor/prefixo consumido, efeitos efetivamente aplicados, efeitos pendentes, obrigações e identidade do replay. Defina com precisão se o cursor representa entradas aceitas, consumidas ou aplicadas; não assuma que são a mesma coisa.
6. Execute o cenário discriminante: admitir uma sequência de inputs; aplicar somente um prefixo; materializar/capturar o snapshot a partir do mesmo estado real; restaurar em uma linha causal derivada; retomar o sufixo; comparar com replay contínuo desde o mesmo estado inicial.
7. Compare, no mínimo, accepted sequence/order, replay identity/digest, cursor, consumed input IDs, consumed effects, applied IDs, virtual effects, pending obligations, watermark/progress, pending transactions/resources e estado final. Inclua os campos adicionais exigidos pelo contrato. A comparação deve ser semântica e exata, não apenas igualdade de um subconjunto conveniente.
8. Verifique atomicidade: falha de capture/restore não pode alterar o estado ativo, o ledger, o cursor ou os efeitos. Restore retry idempotente não duplica efeitos; fork gera identidade causal própria e mantém o snapshot fonte imutável.

### Testes discriminantes/mutações obrigatórios

Adicione testes que falhem antes da correção e passem depois, se a lacuna for confirmada. Inclua mutações independentes para:
- cursor deslocado em ±1;
- entrada aceita omitida ou duplicada;
- sufixo omitido, reordenado ou reaplicado;
- payload/identity/sequence alterado após captura;
- digest ou replay identity incorreto;
- consumed ID/effect ausente, extra ou duplicado;
- cursor não vinculado ao ReplayLog;
- snapshot com ROM/initial-state/contract/profile/model identity divergente;
- pending obligation/transaction/resource reservation perdido ou aplicado duas vezes;
- restore retry com mesmo operation ID e conteúdo divergente;
- fork em linha causal errada ou token stale;
- falha tardia que deixa estado, ledger ou efeitos parcialmente publicados.

Cada mutação deve ter alvo isolado, marcador de falha esperado, resultado classificado KILLED / SURVIVED / ERROR / SKIPPED e evidência no runner. Não aceite um teste que apenas percorra o código sem observar o invariante.

### Se a composição não for exigida

Não crie adapter desnecessário. Produza uma prova de escopo: cláusula por cláusula, explique por que os modelos separados satisfazem T11/T12; identifique o que cada teste demonstra; adicione somente o menor teste de fronteira necessário para eliminar a ambiguidade; classifique R2-RA-001 como REFUTED / NOT A DEFECT com evidência reproduzível. Não use ausência de teste como prova de ausência de requisito.

## 4. Finding R2-RA-006 — comparabilidade das versões dos fixtures

**Severidade preliminar:** MEDIUM. Os fixtures default de snapshot inspecionados usam `model_version=R1-0.3.21` no R2 primário e `R1-0.3.18` no R2-B. A matriz AUD-005 condiciona comparabilidade à coincidência dos identificadores.

Faça o seguinte:
1. Confirme os valores no HEAD live e identifique exatamente os fixtures e suas origens/histórico.
2. Não altere silenciosamente versões históricas, nem reetiquete R2-B como R1-0.3.21 sem evidência de que a semântica e a proveniência do fixture correspondem.
3. Para cada campo comum de AUD-005, determine se a comparação é válida com as versões atuais.
4. Se houver uma projeção comum realmente comparável, crie fixtures pareadas com o mesmo profile, model-version e causal cut, mantendo explícita a proveniência e sem afirmar equivalência integral de snapshot/replay.
5. Se isso não for tecnicamente legítimo, classifique `model_version` como NOT COMPARABLE para a evidência atual, retire essa dimensão da projeção comum validada e documente a limitação. Não é obrigatório modificar R2-B para forçar comparação.
6. Adicione teste que garanta que fixture de versão incompatível nunca seja contada como diferencial PASS.

## 5. Auditoria adversarial complementar

Enquanto investiga os dois findings, examine a integridade da composição R2 em:
- admission atômica de batches e ResourceLedger: bijeção entre reservas, efeitos pendentes/comprometidos e exatamente-uma-vez;
- deadlines publish/cancel/replace, geração, owner, classe de participante, watermark e precedência temporal;
- conversões racionais exatas, resto/fase, overflow e erros sem mutação;
- causal ordering, simultaneidade, comutatividade e phase evidence profile-owned;
- snapshots: ReplayLog digest/identity, componentes obrigatórios, payloads versionados, profile revision, pending cancellations/microsteps e atomicidade;
- restore: registry, retries, forks, linha causal, fingerprint e token fencing;
- WAIT/TW taxonomy, orçamento, amostras, next-sample e UNKNOWN;
- IRQ/NMI/INT: IFF1/IFF2, EI delay, transições, sample boundaries, acknowledge e efeitos por dispositivo;
- mutation runners: isolamento do alvo, marcador esperado, detecção de survivors, erros e skips;
- independência do oracle: helpers compartilhados, fixtures derivadas, acoplamento entre implementação e expected values.

Use `FACT`, `OBSERVATION`, `HYPOTHESIS/INFERENCE` e `UNKNOWN`. Não atribua comportamento físico ao hardware com base somente em testes Python ou emuladores de referência.

## 6. Validação obrigatória no SHA exato

Antes de abrir/atualizar a PR, rode os comandos oficiais do projeto para documentação/código Python e, quando aplicável, a suíte R2 completa e o mutation runner. Preserve a separação de árvores R2 e R2-B. Para alterações apenas Markdown, testes Rust não são necessários; se tocar qualquer Rust, execute `cargo fmt`, `cargo clippy`, `git diff --check` e testes pertinentes conforme as instruções do projeto.

Registre no relatório:
- branch, HEAD, base SHA, tree SHA, status limpo e blobs SHA-256;
- comandos exatos, ambiente, versões de ferramentas e resultados;
- total de testes por suite, mutantes KILLED/SURVIVED/ERROR/SKIPPED e logs/artifacts;
- CI run IDs e o HEAD exato a que cada resultado pertence;
- alterações por arquivo e justificativa;
- findings novos, resolvidos, refutados ou ainda UNKNOWN.

Não transfira CI #48058902866 ou qualquer resultado de SHA anterior para um HEAD novo.

## 7. Entregáveis

Abra uma PR Draft em branch própria, base `main`, com:
1. correção mínima do modelo/test harness, somente se justificada;
2. testes de integração e mutações discriminantes;
3. atualização de `R2_TRACEABILITY.md` ligando cláusula → implementação → teste → mutação → CI;
4. relatório de resolução de R2-RA-001 e R2-RA-006 com classificação, evidência e limitações;
5. atualização de `WORK_STATE.md` sem promover gate;
6. nenhuma alteração normativa R1 e nenhum código de produção CHRONOS/V2.

### Critério de conclusão da tarefa Manus

A tarefa só pode ser declarada tecnicamente concluída se:
- R2-RA-001 for CONFIRMED AND FIXED com teste integrado discriminante e mutações, ou REFUTED com prova contratual e evidência;
- R2-RA-006 tiver uma decisão explícita e testada: paired fixtures semanticamente válidas ou NOT COMPARABLE documentado;
- testes e mutations passarem no SHA exato da PR;
- nenhum resultado for atribuído ao R2-B como se fosse independente;
- todos os riscos residuais forem registrados.

Se qualquer item não puder ser resolvido sem inventar semântica ou violar o contrato, pare essa parte, mantenha-a BLOCKED e explique exatamente qual evidência/decisão está faltando. **Não force PASS.**

## 8. Separação entre implementação e aprovação

Manus pode investigar, implementar a correção de verificação e preparar a PR. Manus não pode aprovar R2 nem declarar sua própria alteração como auditoria independente final. Após a PR, outro revisor independente deve revisar o finding e a correção; somente depois o responsável pode deliberar closeout e aprovação de R2.

**Resultado esperado:** uma PR pequena, rastreável e tecnicamente demonstrável que resolva o que puder ser resolvido sem ultrapassar os gates; caso contrário, uma disposição BLOCKED fundamentada, sem falsa equivalência nem aprovação prematura.

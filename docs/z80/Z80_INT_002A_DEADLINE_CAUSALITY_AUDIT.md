# Z80-INT-002A — auditoria de lacunas de deadlines, causalidade e fronteiras

**Estado:** auditoria documental concluída; implementação NÃO iniciada.
**Autoridade normativa:** R1 v0.3.18 foi aprovado em 24/11/2026 e publicado pela PR #1281 (merge SHA `88e105d6495f7f5105502e53666a7b0d29f77572`); o conteúdo aprovado está identificado pelo SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`. Esta auditoria é uma comparação histórica das APIs no baseline e SHAs explicitados abaixo; seus rótulos PASS/PARTIAL/NOT IMPLEMENTED descrevem somente a correspondência técnica observada naquele baseline e não promovem nem reabrem qualquer gate.
**Baseline:** `main` em `d8c04c72c7852821600f4d7d3e63f203dfc4c25f`.
**Escopo:** comparar os requisitos propostos no texto de referência R1 com as APIs publicadas de `sun-chronos-coordinator` e `sun-z80-chronos-bridge`.
**Não escopo:** implementar agenda, watermark, dispatcher, nova representação temporal, IRQ/NMI, I/O, VDP, PSG ou snapshot composto.

## 1. Fontes e proveniência

| Fonte | SHA / versão | Uso nesta auditoria |
|---|---|---|
| `docs/temporal-core/R1_TEMPORAL_CONTRACTS.md` | v0.3.18; blob `aa37cb8239f37b9f2a8765b3090a2e40bb37f252` | Contrato R1 v0.3.18 aprovado; blob auditado `aa37cb8239f37b9f2a8765b3090a2e40bb37f252`: §§3.2–3.4, 4–6, 7, 16.1–16.8 |
| `crates/chronos-coordinator/src/lib.rs` | `22c8e923e7fb5566b18a77e43ef6eb738bb80ee0` | Tipos de limite e validação de avanço |
| `crates/z80-chronos-bridge/src/lib.rs` | `f314c542d335c1fabd5bf954d1311f520b72c0b1` | Composição atual de clock, Z80 e adapter |
| `docs/z80/Z80_CHRONOS_INTEGRATION_CONTRACT.md` | blob `31e965408e0989e56e9cf6c3548b144df8fce2be` | Fronteiras Z80/CHRONOS, WAIT, interrupções e snapshot |
| `docs/z80/Z80_INT_001_INTEGRATION_PLAN.md` | blob `aa3e98eff80ac007e2522bc58d86a2ee583189a6` | Escopo e limites publicados de Z80-INT-001 |

**Regra de leitura:** FACT identifica conteúdo diretamente observável no código/documento; OBSERVATION descreve a API publicada; INFERENCE identifica consequência lógica da composição; UNKNOWN identifica informação que as fontes não permitem afirmar.

## 2. Resultado executivo

A integração publicada é uma fatia operacional real, mas ainda não implementa o ciclo de vida temporal completo exigido por R1.

- O coordenador já possui uma primitiva correta e limitada para escolher o menor entre alvo, horizonte seguro, deadline, fronteira externa e limite causal. Também representa empates como conjunto de fontes e valida resultados `Reached`, `StoppedAt`, `Blocked` e `Failed`.
- A bridge Z80 atualmente usa somente o horizonte seguro nessa primitiva. Não encaminha deadlines, fronteiras externas ou limites causais.
- Não existe ainda agenda/lifecycle de deadlines, watermark global, admissão de entradas, registro de participantes, claim/cancel arbitration ou microstep dispatcher.
- A bridge rejeita bordas Z80 fracionárias explicitamente; não arredonda. Portanto, perfis cuja próxima borda CPU não seja representável como `MachineTime` inteiro continuam bloqueados nessa integração.
- Não existe snapshot/restore composto da bridge, nem APIs de IRQ/NMI ou I/O na bridge atual.

**Conclusão:** o próximo passo não é escolher ou implementar uma agenda. É especificar e testar a passagem de obrigações/limites para a bridge, incluindo o caso crítico em que uma obrigação coincide exatamente com a próxima borda Z80. A semântica desse empate não pode ser resolvida por ordem de chamada ou sequência de inserção.

## 3. Matriz de conformidade

| Requisito proposto no texto de referência R1 | Evidência atual | Estado da comparação técnica | Lacuna / consequência |
|---|---|---|---|
| Avançar até o menor limite entre alvo, H_d, deadline, fronteira externa e limite causal (§3.2) | `AdvanceConstraints` contém `safe_horizon`, `next_deadline`, `next_external_boundary` e `causal_limit`; `plan_advance` seleciona o menor e preserva fontes empatadas | **PASS — primitiva isolada** | A bridge só fornece `AdvanceConstraints::new(safe_horizon)`; os outros limites não chegam ao caminho Z80 |
| Distinguir Reached/StoppedAt/Blocked/Failed (§3.2, §16.2) | `AdvanceOutcome` e `validate_outcome` existem no coordenador; testes cobrem endpoint e limites simultâneos | **PASS — contrato do coordenador** | `GrantDecision` da bridge só expõe `Granted` e `StoppedAtHorizon`; não propaga bloqueio/dependência nem razões de deadline/fronteira |
| Não declarar Reached quando existe obrigação no endpoint | `validate_outcome` rejeita `Reached` se deadline, fronteira externa ou causal limita o plano | **PASS — validador** | A bridge atualmente completa cada grant com `Reached`; precisa de handshake de parada/resolução antes de consumir a borda coincidente |
| Deadline com owner, ID, generation e instante (§5, §16.5) | `TemporalIdentity` e `OwnedDeadline` são tipos existentes | **PARTIAL — descriptor apenas** | Não há store, schedule, replace, cancel, claim, dispatch, complete, fail ou restore de deadline |
| Linearização claim × cancel (§16.5) | Nenhuma API de lifecycle na crate coordenadora ou bridge | **NOT IMPLEMENTED** | Sem claim lógico em D, cancelamento causal admitido antes de D e atraso operacional do dispatcher não podem ser arbitrados conforme R1 |
| Fronteira externa e limite causal (§3.2, §16.3) | `OwnedBoundary` e campos correspondentes existem em `AdvanceConstraints` | **PARTIAL — descriptor apenas** | Bridge não recebe nem encaminha tais fronteiras; não existe composição de participantes/observações cross-device |
| Progresso P_d, horizonte H_d e watermark W (§16.1) | Bridge conhece o tempo corrente de seu `ClockDomain`; coordenador recebe tempos inteiros em chamadas | **NOT IMPLEMENTED — estado global** | Não existe estado de W, cálculo de fechamento causal ou conjunto de participantes do perfil |
| Admissão A(E), LateInput e IndeterminateCausalOrder (§16.1) | Nenhuma API de admissão de entradas no coordenador/bridge | **NOT IMPLEMENTED** | Não é possível provar que todas as conversões e todos os participantes foram considerados antes de aceitar entrada/cancelamento |
| Eventos simultâneos e fase UNKNOWN (§6, §16.6) | `LimitSources` preserva conjunto de limites empatados; não impõe precedência | **PASS — não inventa ordem no planner** | Não há arbitragem de eventos, classificação de comutatividade/fase ou bloqueio de conflito não comutativo |
| Microsteps/delta-cycle e limite determinístico (§16.6) | Nenhuma API/estado de microstep no coordenador ou bridge | **NOT IMPLEMENTED** | Não há processamento de eventos no mesmo instante nem detecção de ciclo sem progresso |
| Conversão racional para bordas CPU | `edge_time_after` retorna `RationalInstant`; `exact_machine_time` rejeita numerador fracionário não zero | **PARTIAL — rejeição segura** | Nenhuma política de borda fracionária está integrada ao coordenador; não arredondar nem converter silenciosamente |
| WAIT/sample/commit de memória | Bridge expõe `record_wait_sample`, `sample_read`, `commit_write` e `complete_grant`; os testes da fatia cobrem identidade e exactly-once | **PASS — fatia atual** | Não equivale a I/O, TW automático geral ou acknowledge de interrupção |
| IRQ/NMI e acknowledge (§5 do contrato Z80) | API pública da bridge não expõe publicação de linha, amostragem de IRQ/NMI ou transação de acknowledge | **NOT IMPLEMENTED** | Sem compatibilidade de interrupções declarada |
| Snapshot composto e replay (§7, §16.1) | CPU/adapter possuem estado local, mas a bridge não expõe snapshot/restore; plano e grant pendentes são estado privado | **NOT IMPLEMENTED** | Não há artefato atômico que combine clock, CPU, adapter, grant/plano e futuras obrigações/deadlines |

## 4. Observações de implementação que afetam o próximo desenho

### 4.1 Planner é uma primitiva, não um scheduler

**FACT:** `plan_advance(current, requested_target, constraints)` recebe timestamps já convertidos para a mesma linha temporal comum. Não faz conversão de domínio nem possui estado de máquina.

**FACT:** `AdvancePlan` guarda o limite selecionado, o conjunto de fontes empatadas e as identidades limitantes. `validate_outcome` impede `Reached` quando há obrigação limitante no endpoint.

**FACT:** `sun-chronos-coordinator` não contém agenda, dispatcher, lifecycle de deadline, watermark ou registro de participantes. O comentário do crate declara essas responsabilidades como fora de seu escopo atual.

### 4.2 A bridge só integra safe horizon

**FACT:** `grant_next_tstate(safe_horizon)` calcula a próxima borda via `clock.edge_time_after(1)`, converte-a por `exact_machine_time` e chama `plan_advance` com `AdvanceConstraints::new(safe_horizon)`.

**FACT:** quando o horizonte é anterior à borda, a bridge avança até ele sem consumir ciclo local e devolve `StoppedAtHorizon`. Quando a borda é concedida, `complete_grant` consome a continuação Z80 e valida `Reached`.

**INFERENCE — empate na borda:** simplesmente adicionar deadline/fronteira à chamada de `plan_advance` não basta. Se a obrigação limitar exatamente na próxima borda Z80, a bridge não pode seguir o caminho atual de grant e depois declarar `Reached`, pois o validador rejeita a conclusão com obrigação no endpoint. O desenho precisa representar a coordenada alcançada e a obrigação ainda pendente sem aplicar prematuramente o T-state nem repetir o avanço ao retomar.

### 4.3 Limite racional é explícito

**FACT:** `exact_machine_time` retorna `NonIntegralEdge` quando `RationalInstant::fractional_numerator() != 0`. Não há arredondamento.

**OBSERVATION:** a bridge publicada usa fixtures com razão que produz bordas inteiras. Isso não prova que a próxima borda CPU de todo perfil SMS seja inteira na linha comum atualmente escolhida.

**UNKNOWN:** fase física/reset entre domínios e aplicabilidade universal de qualquer razão PAL/PAL-M permanecem fora da evidência desta auditoria.

### 4.4 O ledger de barramento não fecha o lifecycle de eventos

A bridge cobre uma fatia de M1, leitura de memória, escrita de memória, WAIT tipado, sample e commit. Isso é distinto de:
- publicar e arbitrar linhas IRQ/NMI;
- modelar acknowledge como transação com efeito próprio;
- implementar I/O e TW automático;
- manter deadlines autônomos de VDP/PSG;
- compor snapshots/replay de todos os participantes.

Não promover a cobertura da transação de memória para cobertura geral de barramento ou máquina SMS.

## 5. Decisões de contenção

Até que as lacunas sejam resolvidas:

1. Não adicionar agenda de produção nem escolher SortedVec/BinaryHeap/BTreeMap com base apenas nos microbenchmarks.
2. Não selecionar u64/u128, grade inteira, fase ou razão de perfil a partir da auditoria.
3. Não transformar `MachineTime` inteiro em aproximação de `RationalInstant`.
4. Não interpretar a ordem de inserção/execução como precedência física.
5. Não declarar suporte IRQ/NMI, I/O, VDP, PSG, snapshot composto ou F2.
6. Não usar o scheduler V1 como autoridade temporal V2 nem criar dependência V2→V1.

## 6. Próxima unidade proposta — Z80-INT-002B

**Objetivo:** especificar e provar o handshake de avanço da bridge quando o próximo T-state concorre com um limite/obrigação CHRONOS, sem implementar uma agenda.

**Escopo inicial:**
- definir entrada explícita de constraints já convertidas para a linha comum;
- distinguir limite anterior à borda, limite exatamente na borda e limite posterior;
- preservar `LimitSources` quando vários limites empatam;
- modelar `StoppedAt(B)` com obrigação pendente em B e a retomada depois de sua resolução;
- demonstrar que a borda local não é consumida duas vezes e que o T-state Z80 não é aplicado antes da resolução;
- rejeitar bordas racionais não representáveis sem mutação;
- manter WAIT/sample/commit e a identidade de transação existentes.

**Testes discriminantes mínimos:**
1. safe horizon antes da próxima borda: zero T-state consumido;
2. deadline antes da borda: parada sem grant;
3. fronteira externa antes da borda: parada sem grant;
4. limite causal antes da borda: parada sem grant;
5. deadline exatamente na borda: coordenada atingida, obrigação pendente, sem `Reached` e sem conclusão Z80 prematura;
6. múltiplas fontes no mesmo limite: conjunto preservado, nenhuma precedência inventada;
7. resolver obrigação e retomar: sem avanço duplicado nem perda do grant lógico;
8. limite posterior à borda: grant normal;
9. edge racional fracionário: erro explícito e estado inalterado;
10. token/grant antigo ou repetido: rejeição sem replay temporal.

**Pré-condições para implementação:** revisar o caso de empate com um modelo de referência independente; confirmar que a API pode representar uma borda alcançada mas ainda não consumida pela CPU; definir quais erros são recuperáveis e quais tornam a bridge terminal. Se o modelo não demonstrar isso, manter a implementação BLOCKED e refinar o contrato.

**Não escopo de Z80-INT-002B:** lifecycle de deadlines, W/A(E), microstep dispatcher, fase física, IRQ/NMI, I/O, snapshot composto, VDP/PSG ou agenda de produção. Esses itens exigem tarefas próprias e evidência adicional.

## 7. Estado final da auditoria

- `Z80-INT-002A`: **AUDIT COMPLETE** no conteúdo documental; aguardando CI da PR para higiene/classificação.
- Código de produção: **NO CODE CHANGE**.
- `Z80-INT-001`: permanece **IN PROGRESS**.
- `TIME-REP-002`: permanece **IN PROGRESS**; medição local concluída, horizonte operacional e evidência de perfil/fase continuam abertos.
- `F2-SMS-001`: **BLOCKED / NOT RUN**.


## Atualização de integração da branch — 2026-12-02

- A auditoria documental original permanece vinculada ao baseline e aos SHAs de evidência declarados acima; esta atualização não reinterpreta nem substitui essas fontes.
- A branch foi atualizada preservando o histórico original e incorporando a `main` atual no commit de integração `97aa72b12df23b41f8e51278e95a167c9c34ee80` (main parent: `59336ee3c41386fa9cca0dd2fdf77b71edce89ff`).
- Nenhum código de produção foi alterado. A atualização apenas reconcilia a branch com a base corrente para permitir nova validação.
- CI do novo HEAD é obrigatória; os resultados anteriores não validam este commit.


## Atualização de implementação — bridge atual (26/12/2026)

**Baseline de código:** `main` em `3baf43ebe5bf9865f35c7b49e53f61f5f7a6eba4`.

O diagnóstico deste documento permanece válido para o corte histórico que foi auditado. Ele não descreve integralmente a bridge atual. Desde aquele corte, `Z80ChronosBridge` passou a expor `grant_next_tstate_with_constraints(AdvanceConstraints)` e os resultados `StoppedAtBoundary` / `StoppedAtEndpoint`, retendo a obrigação de endpoint para liberação posterior sem avançar o mesmo edge duas vezes.

**OBSERVATION — testes existentes no código atual:**
- `horizon_before_edge_advances_no_cpu_cycle_and_can_resume`;
- `deadline_at_next_edge_stops_before_cpu_grant_and_releases_same_edge`;
- `tied_endpoint_obligations_are_preserved_without_precedence`;
- `external_boundary_before_edge_stops_without_consuming_cpu_cycle`.

A bridge também expõe preview de ciclos locais e mantém `pending_endpoint` para o mesmo action/instante enquanto a obrigação empatada não é resolvida.

**Limites que permanecem:** esse avanço fecha somente a composição de horizonte/deadline/boundary para grants. Não implementa aceitação INT, saída de HALT, IM0/1/2, InterruptAcknowledge, snapshot/restore público composto da bridge nem prova de gameplay SMS. Não promover esses itens por associação com os testes de causalidade.

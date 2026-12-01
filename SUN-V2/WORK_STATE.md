# SUN V2 — estado de trabalho e continuidade

**Documento operacional canônico:** este arquivo registra o ponto exato do trabalho ativo e permite retomar em outro chat sem depender de memória conversacional.
**Última atualização:** 2026-12-01
**Branch desta atualização documental:** `docs/sun-v2-work-continuity`
**Baseline consultada:** `main` em `7910c9c93dbae965f3a8b37fb28e4ef2a30eefca`
**Regra:** o estado deste documento nunca substitui contratos, ADRs, closeouts, código ou evidências vinculadas a SHA. Em caso de conflito, prevalecem os documentos normativos e o código efetivamente publicado.

---

## 1. Estado executivo

**Fase ativa:** primeira fatia vertical SMS — integração incremental CHRONOS/Z80/barramento.
**Subetapa atual:** validar a primeira bridge operacional entre concessões CHRONOS, continuação Z80 e adapter transacional.
**Estado da subetapa:** `IN PROGRESS` — primeira bridge operacional implementada e validada por CI Linux/Windows no HEAD da PR #1377 (`8d731114812ad2aef27920e2b1ce7da41b504a03`). A tarefa continua aberta pelas limitações de agenda/fronteiras e integração SMS. Tarefa ativa: `Z80-INT-001`.
**Gate F2:** `NOT RUN / BLOCKED`. Não declarar máquina SMS integrada até CPU, barramento/memória/cartucho, VDP SMS e PSG SN76489 estarem conectados sob CHRONOS e validados em conjunto.

### Resumo do que existe

| Área | Estado | Limite explícito |
|---|---|---|
| R0–R5 | `CLOSED` conforme closeouts | R4/R5 têm limitações aceitas; consultar documentos normativos |
| CHRONOS exact-time | `PASS` na fatia publicada | Representação concreta ainda sujeita a prova/testes |
| CHRONOS coordinator | `PASS` na fundação/cross-check delimitado | Sem agenda, dispatch, lifecycle de deadlines ou orquestração de participantes |
| Z80 core | `PASS` na fatia mínima | M1, NOP, LD A,n e LD (HL),A; não é CPU completa |
| Bus ledger/adapter | `PASS` como primitiva transacional | Sem mapa/decode SMS, dispositivos ou integração operacional completa |
| Integração CHRONOS + Z80 + adapter | `IN PROGRESS` | Bridge `sun-z80-chronos-bridge` na PR #1377; CI #46577009881 PASS Linux/Windows no HEAD `a2e958a550dc983e29515cd16e00d90ef82f0786`; limites de agenda/fronteiras e F2 permanecem |
| Mapa/memória/cartucho SMS | `NOT STARTED` | Sem decode, RAM/cartucho integrados |
| Snapshot composto | `NOT STARTED` | CPU, adapter e coordenador ainda não compõem uma máquina restaurável |
| VDP SMS1 / PSG SN76489 | `NOT STARTED` na máquina V2 integrada | Não confundir com subsistemas V1 |
| ZEXDOC / ZEXALL | `NOT RUN` | Não iniciar campanha completa antes dos pré-requisitos semânticos |
| ROMs diagnósticas SMS | `NOT RUN` | ROMs locais; não versionar binários |

---

## 2. Registro de marcos

Os estados são deliberadamente estritos:

- `NOT STARTED`: ainda não iniciado.
- `IN PROGRESS`: trabalho em andamento, sem critérios de saída satisfeitos.
- `PASS`: todos os critérios de aceitação foram verificados e a evidência está registrada no SHA indicado.
- `FAIL`: teste/critério executado e falhou; registrar reprodução e impacto.
- `BLOCKED`: não pode avançar por dependência ou evidência ausente; nomear o bloqueador.
- `NOT RUN`: execução não realizada. Nunca converter em PASS.
- `DEFERRED`: decisão explícita de adiar; registrar justificativa e condição de retomada.

| ID | Marco | Estado | Evidência / condição |
|---|---|---|---|
| `ARCH-R5` | Autorização arquitetural | `PASS` | ADR-0004/0005 e closeout R5; PR #1364 |
| `TIME-001` | Primitivas CHRONOS exact-time | `PASS` | Publicadas pela PR #1368; ver crate `sun-chronos-time` |
| `COORD-001` | Fundação do coordenador | `PASS` delimitado | PRs #1371–#1373; cross-check R2 limitado, sem agenda/dispatch |
| `Z80-001` | Fatia mínima de CPU + M1 | `PASS` delimitado | PR #1368; NOP, LD A,n, LD (HL),A e testes de integração |
| `BUS-001` | Ledger e adapter transacional | `PASS` como primitiva | PR #1368; WAIT tipado, sample, commit exactly-once e snapshots locais |
| `Z80-INT-001` | Integrar concessões CHRONOS ao Z80/adapter | `IN PROGRESS` | PR #1377, HEAD `a2e958a550dc983e29515cd16e00d90ef82f0786`; bridge e testes implementados; CI #46577212418 SUCCESS |
| `SMS-MEM-001` | Mapa/decode, RAM e cartucho SMS | `NOT STARTED` | Depende dos contratos e da integração transacional |
| `SNAP-001` | Snapshot/restore/replay composto | `NOT STARTED` | Deve preservar estado e transações pendentes sem reexecutar efeitos |
| `VDP-SMS1-001` | VDP SMS1 mínimo integrado | `NOT STARTED` | Sob a mesma autoridade temporal |
| `PSG-001` | PSG SN76489 mínimo integrado | `NOT STARTED` | Sob a mesma autoridade temporal |
| `F2-SMS-001` | Primeira máquina SMS vertical validada | `BLOCKED` | Só avaliar após CPU, barramento/memória/cartucho, VDP e PSG integrados |

Os estados PASS acima qualificam apenas o escopo explicitamente descrito. Não implicam compatibilidade geral, precisão elétrica, performance ou conclusão de F2.

---

## 3. Evidência de baseline

### Publicações relevantes

- **R5:** PR #1364, merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`.
- **Primeira fatia CHRONOS/Z80:** PR #1368, merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`.
- **Fundação do coordenador:** PR #1371; cross-check e correções delimitadas nas PRs #1372 e #1373.
- **Baseline main consultada nesta atualização:** `7910c9c93dbae965f3a8b37fb28e4ef2a30eefca`.

### Arquivos de referência do estado atual

- `crates/z80-core/README.md`
- `crates/z80-core/src/lib.rs`
- `crates/bus-core/src/lib.rs`
- `crates/z80-bus-adapter/README.md`
- `crates/z80-bus-adapter/src/lib.rs`
- `crates/z80-bus-adapter/tests/z80_integration.rs`
- `crates/chronos-coordinator/README.md`
- `docs/z80/Z80_CHRONOS_INTEGRATION_CONTRACT.md`
- `docs/z80/Z80_BUS_ADAPTER_CONTRACT.md`
- `docs/z80/Z80_M1_NOP_SLICE.md`
- `docs/temporal-core/CHRONOS_COORDINATOR_FOUNDATION.md`
- `ROADMAP.md`

### Validação conhecida

A PR #1368 registrou três testes de integração da CPU com adapter: NOP via M1, LD A,n via leitura e LD (HL),A com commit exactly-once. Também registrou 96 vetores diferenciais para a fatia CHRONOS/R2. A CI pré-merge indicada na PR teve os jobs aplicáveis PASS; jobs de VDP, PSG, YM2413, R3, frame pacing, desktop e Z80 focused legado ficaram SKIPPED. A CI pós-merge #46561137759 foi registrada como SUCCESS nos jobs aplicáveis. Não extrapolar esses resultados para validação de hardware ou da máquina SMS.

A execução de CI da main consultada em 2026-12-01 (`46568647117`, SHA `7910c9c...`) teve workspace Rust, qualidade, Windows, isolamento V1, tooling e higiene aplicáveis PASS. Jobs R2/R3 condicionais ficaram SKIPPED. A CI da PR de ROMs diagnósticas #1375 não é evidência de execução das ROMs.

---

## 4. Próxima tarefa: Z80-INT-001

**Objetivo:** conectar o coordenador CHRONOS existente às obrigações do Z80 e ao ciclo de vida do `sun-z80-bus-adapter`, sem criar um segundo relógio e sem ampliar desnecessariamente a semântica de opcodes nesta etapa.

**Progresso:** INT-001A e uma primeira fatia INT-001B/001C/001D foram codificadas na PR #1377. A bridge concede um T-state por grant, limita pelo safe horizon, rejeita borda fracionária, mantém um grant pendente, roteia WAIT/sample/commit pelo adapter, valida identidade fora do hot path e não é clonável. Testes cobrem M1/NOP, LD A,n, LD (HL),A exactly-once, WAIT/Tw, identidade, stale grant e safe horizon. CI #46577009881 PASS em Linux/Windows no HEAD exato `a2e958a550dc983e29515cd16e00d90ef82f0786`. Isso valida somente a bridge e o workspace; não conclui Z80-INT-001, F2 ou compatibilidade SMS.

### Escopo incluído

1. Revisão de código e correções solicitadas pela CI da PR #1377, incluindo fmt, Clippy, testes e build Linux/Windows.
2. Revisar a fronteira de concessão e provar que o endpoint safe-horizon não avança um T-state sem grant.
3. Completar testes de integração read/write e WAIT/Tw; ampliar casos negativos de falha e identidade.
4. Decidir como representar limites externos/causais sem introduzir precedência física nem agenda não aprovada.
5. Atualizar o contrato e o plano com o comportamento realmente demonstrado; não declarar snapshot composto, F2 ou compatibilidade SMS.
6. Só depois de CI PASS no HEAD final, revisar diff completo e reavaliar critérios de saída.

### Fora do escopo

- Não adicionar uma agenda física definitiva antes do benchmark exigido.
- Não inventar microsteps, fases elétricas ou fronteiras não documentadas.
- Não introduzir mapa de memória/cartucho, VDP, PSG ou host nesta tarefa.
- Não expandir para todos os opcodes.
- Não executar ZEXDOC/ZEXALL como campanha de compatibilidade.
- Não migrar código V1 para V2.

### Critérios de saída

A tarefa só recebe `PASS` quando:
- o coordenador é a única autoridade que concede avanço comum;
- CPU e adapter não possuem caminho alternativo para avançar tempo;
- operações permanecem suspensíveis/retomáveis nas fronteiras suportadas;
- sample e commit são consumidos exatamente uma vez;
- endpoints não retornam `Reached` enquanto houver obrigação pendente empatada;
- testes negativos cobrem identidade/generation incompatível e entrada inesperada;
- fmt, clippy, diff check e testes pertinentes passam no SHA exato;
- documentação descreve o que foi provado e o que continua UNKNOWN/NOT RUN.

Se a inspeção revelar contrato insuficiente, interromper a implementação e registrar a lacuna como `BLOCKED`; não preencher com suposição.

---

## 5. Protocolo obrigatório por tarefa

Cada unidade de trabalho deve ter um ID estável e conter:

1. **Objetivo:** resultado observável, sem formulação vaga.
2. **Pré-condições:** contratos, marcos e dependências que precisam estar aprovados.
3. **Escopo / não escopo:** o que será e o que não será alterado.
4. **Arquivos previstos:** paths que podem mudar.
5. **Critérios de aceitação:** condições verificáveis para PASS.
6. **Plano de testes:** testes positivos, negativos, regressão e evidência independente aplicável.
7. **Riscos e UNKNOWNs:** hipóteses explicitamente separadas de fatos.
8. **Resultado:** PASS/FAIL/BLOCKED/NOT RUN/DEFERRED, nunca apenas “feito”.
9. **Proveniência:** branch, PR, commit SHA, CI run, comandos, resultados e limitações.

Uma tarefa não pode ser marcada PASS porque compilou, porque um teste foi pulado ou porque outro emulador apresenta o mesmo comportamento.

### Granularidade

- Preferir tarefas pequenas que caibam em uma revisão e tenham um resultado reproduzível.
- Não misturar mudanças de arquitetura, CPU, VDP, PSG e host em uma única tarefa.
- Uma tarefa pode gerar subtarefas; cada uma recebe ID e estado próprio.
- Mudança de escopo exige atualizar critérios antes de continuar.
- Reabrir um marco PASS somente com defeito, regressão ou evidência nova reproduzível; preservar o resultado anterior no histórico.

---

## 6. Protocolo de fechamento de cada sessão/chat

Ao terminar qualquer sessão de trabalho, atualizar este documento na mesma branch/PR ou em uma PR documental própria, registrando:

- **Última sessão:** data, objetivo e tarefa(s) tocada(s).
- **Estado antes/depois:** o que mudou e o que não mudou.
- **Arquivos alterados:** paths e razão.
- **Comandos/testes:** comandos executados e status individual.
- **SHA exato:** commit testado; nunca atribuir resultado a SHA diferente.
- **PR/CI:** links e estados atuais; SKIPPED separado de PASS.
- **Decisões:** decisão tomada e documento/ADR correspondente.
- **Bloqueios/UNKNOWNs:** o que impede avançar e qual evidência falta.
- **Próxima ação única:** ID da tarefa, primeiro passo concreto e pré-condições.

Se nenhuma implementação ocorreu, registrar explicitamente `NO CODE CHANGE`; não deixar a sessão parecer concluída por inferência.

### Modelo de handoff para copiar no fim da sessão

```text
SUN V2 — HANDOFF
Data:
Baseline main SHA:
Branch / PR:
Tarefa(s):
Estado anterior:
Estado final:
Arquivos alterados:
Testes/comandos e resultados:
CI (run + SHA):
Decisões/documentos:
UNKNOWNs/bloqueios:
Próxima tarefa (ID):
Primeiro passo:
Não fazer / fora de escopo:
```

---

## 7. Histórico de sessões

| Data | Tarefa | Resultado | SHA / PR | Próxima ação |
|---|---|---|---|---|
| 2026-12-01 | `TRACK-001` — criar método de continuidade e registrar baseline | `IN PROGRESS` até merge desta documentação | Branch `docs/sun-v2-work-continuity`; base `7910c9c...` | Revisar/mergear PR documental |
| 2026-12-01 | `Z80-INT-001A` — reconstrução de interfaces e plano de integração | `IN PROGRESS`; plano documental | Branch `feat/sun-v2-z80-chronos-bridge`; plano `Z80_INT_001_INTEGRATION_PLAN.md` | Implementar composição CHRONOS/Z80 |
| 2026-12-01 | `Z80-INT-001B/C/D` — bridge T-state, leitura/escrita e WAIT inicial | `IN PROGRESS`; bridge slice CI PASS | PR #1377; HEAD `a2e958a550dc983e29515cd16e00d90ef82f0786`; run #46577212418 SUCCESS | Revisar diff final e planejar extensão causal/agenda; sem merge até autorização explícita |

> Ao atualizar este histórico, não apagar entradas anteriores. Corrigir erros por nova entrada de retificação, preservando a trilha de auditoria.

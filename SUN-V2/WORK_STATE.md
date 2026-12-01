# SUN V2 — estado de trabalho e continuidade

**Documento operacional canônico:** este arquivo registra o ponto exato do trabalho ativo e permite retomar em outro chat sem depender de memória conversacional.
**Última atualização:** 2026-12-01
**Branch desta atualização documental:** `docs/sun-v2-work-continuity-refresh`
**Baseline consultada:** `main` em `a0506fa99730e0a372fdb992e78f5c125706c1be`
**Regra:** o estado deste documento nunca substitui contratos, ADRs, closeouts, código ou evidências vinculadas a SHA. Em caso de conflito, prevalecem os documentos normativos e o código efetivamente publicado.

---

## 1. Estado executivo

**Fase ativa:** primeira fatia vertical SMS — integração incremental CHRONOS/Z80/barramento.
**Subetapa atual:** provar a codificação temporal candidata e ampliar a integração CHRONOS/Z80 sem congelar tipos ou agenda antes das evidências exigidas.
**Estado da subetapa:** `IN PROGRESS` — bridge Z80/CHRONOS publicada pela PR #1377 (merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`). Testes exaustivos em domínio pequeno contra oráculo independente foram publicados pela PR #1382 (merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`; CI #46578541352 SUCCESS no HEAD `cacae00298dfc0614362e86147b32b82298215d7`). A prova de limites, equivalência R2 para casos de borda, cobertura de perfis e benchmark continuam pendentes. Tarefa ativa: `TIME-REP-002`.
**Gate F2:** `NOT RUN / BLOCKED`. Não declarar máquina SMS integrada até CPU, barramento/memória/cartucho, VDP SMS e PSG SN76489 estarem conectados sob CHRONOS e validados em conjunto.

### Resumo do que existe

| Área | Estado | Limite explícito |
|---|---|---|
| R0–R5 | `CLOSED` conforme closeouts | R4/R5 têm limitações aceitas; consultar documentos normativos |
| CHRONOS exact-time | `PASS` na fatia publicada | Representação concreta ainda sujeita a prova/testes |
| CHRONOS coordinator | `PASS` na fundação/cross-check delimitado | Sem agenda, dispatch, lifecycle de deadlines ou orquestração de participantes |
| Z80 core | `PASS` na fatia mínima | M1, NOP, LD A,n e LD (HL),A; não é CPU completa |
| Bus ledger/adapter | `PASS` como primitiva transacional | Sem mapa/decode SMS, dispositivos ou integração operacional completa |
| Integração CHRONOS + Z80 + adapter | `IN PROGRESS` | Bridge `sun-z80-chronos-bridge` publicada pela PR #1377; CI #46577212418 SUCCESS no HEAD `8d731114812ad2aef27920e2b1ce7da41b504a03`; sem agenda/deadline dispatch, fronteiras externas, mapa SMS ou máquina integrada |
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
| `Z80-INT-001` | Integrar concessões CHRONOS ao Z80/adapter | `IN PROGRESS` | Bridge parcial publicada pela PR #1377; merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`; ainda faltam obrigações causais/deadlines e integração à máquina SMS |
| `TIME-REP-001` | Oráculo bounded para conversão exata, chunk invariance, restore e bordas racionais | `PASS` delimitado | PR #1382; merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`; CI #46578541352 SUCCESS no HEAD `cacae00298dfc0614362e86147b32b82298215d7`; domínio pequeno, não prova overflow global nem congela representação |
| `TIME-REP-002` | Prova de limites/overflow e equivalência diferencial da codificação temporal candidata | `IN PROGRESS` | Definir matriz de limites u128/u64, perfis candidatos, serialização/restore e comparação R2 antes de congelar representação |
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
- **Bridge Z80/CHRONOS:** PR #1377, merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`.
- **Oráculo bounded de tempo exato:** PR #1382, merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`.
- **Baseline main consultada nesta atualização:** `a0506fa99730e0a372fdb992e78f5c125706c1be`.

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

## 4. Próxima tarefa: TIME-REP-002

**Objetivo:** completar a evidência da codificação temporal candidata antes de congelar a representação concreta. A PR #1382 adicionou uma comparação exaustiva em domínio pequeno contra um oráculo independente, mas isso não é prova formal nem cobre todo o intervalo u128.

### Evidência já publicada — TIME-REP-001

- Conversão de elapsed comparada com um oráculo por common-tick para todas as razões reduzidas derivadas de numeradores/denominadores 1–9, fases válidas e elapsed 0–48.
- Avanço one-shot comparado com particionamento variável.
- Snapshot/restore verificado nos mesmos casos.
- edge_time_after comparado com a equação racional independente para índices de borda até 32.
- PR #1382 merged; merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`.
- CI #46578541352 SUCCESS no HEAD exato `cacae00298dfc0614362e86147b32b82298215d7`: rustfmt, Clippy, testes e release build Linux/Windows PASS; isolamento V1 e tooling PASS. R2/R3 e workflow lint ficaram SKIPPED, não PASS.

### Escopo seguinte

1. Construir matriz de limites para u64/u128: valores máximos, multiplicações próximas do limite, overflow de ciclos acumulados, edge_time_after e restore inválido.
2. Confrontar os casos de limite com aritmética inteira independente (modelo R2/Python), sem copiar a decomposição de produção.
3. Cobrir razões candidatas dos perfis SMS NTSC/PAL somente onde a unidade comum estiver explicitamente definida; não inferir fase elétrica.
4. Testar chunk invariance, snapshot/restore e serialização canônica em sessões longas e nos limites representáveis.
5. Quantificar custo de conversão/comparação no hot path e documentar margem de overflow para cenários de sessão; benchmark deve ser reproduzível e vinculado ao SHA.
6. Atualizar ADR-0005/WORK_STATE apenas com evidência executada. Não declarar a representação selecionada antes de satisfazer todos os critérios.

### Critérios de saída

- overflow sempre explícito, sem wrap/saturação silenciosa;
- conversões e bordas preservam resto/fase;
- chunking e restore equivalentes à execução contínua nos casos suportados;
- diferencial contra R2 passa nos vetores aplicáveis;
- perfis usados têm razões e unidades comuns documentadas; UNKNOWN de fase permanece UNKNOWN;
- benchmarks e limites de sessão registrados;
- nenhuma escolha de tipo/agenda é congelada por conveniência ou por resultado parcial.

### Próxima integração após TIME-REP-002

Retomar Z80-INT-001 com uma subtarefa própria para obrigações de fronteira causal e deadlines. A bridge atual não possui agenda/dispatch, boundary externo ou snapshot composto. Não iniciar mapa SMS/VDP/PSG até a integração temporal/barramento suportar as fronteiras exigidas pela fatia vertical.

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
| 2026-12-01 | `TRACK-001` — criar método de continuidade e registrar baseline | `IN PROGRESS` até merge desta atualização documental | Branch `docs/sun-v2-work-continuity-refresh`; base `a0506fa...` | Revisar/mergear PR documental |
| 2026-12-01 | `Z80-INT-001A` — reconstrução de interfaces e plano de integração | `IN PROGRESS`; plano documental | Branch `feat/sun-v2-z80-chronos-bridge`; plano `Z80_INT_001_INTEGRATION_PLAN.md` | Implementar composição CHRONOS/Z80 |
| 2026-12-01 | `Z80-INT-001B/C/D` — bridge T-state, leitura/escrita e WAIT inicial | `IN PROGRESS`; bridge parcial publicada | PR #1377; HEAD `8d731114812ad2aef27920e2b1ce7da41b504a03`; merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`; CI #46577212418 SUCCESS | Completar fronteiras causais/deadlines e integração SMS |

| 2026-12-01 | `TIME-REP-001` — oráculo bounded para aritmética exata | `PASS` delimitado; sem congelar representação | PR #1382; HEAD `cacae00298dfc0614362e86147b32b82298215d7`; merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`; CI #46578541352 SUCCESS | Executar `TIME-REP-002`: limites, overflow, R2 diferencial e perfis |

> Ao atualizar este histórico, não apagar entradas anteriores. Corrigir erros por nova entrada de retificação, preservando a trilha de auditoria.
# Índice e governança da documentação SUN V2

**Atualizado em:** 31/12/2026
**Workspace ativo:** raiz do repositório
**Legado:** `legacy/v1/` — somente histórico/referência; não é documentação normativa da V2.

## 1. Ordem de autoridade

Em caso de divergência, aplicar esta ordem:

1. **ADRs aceitas** e contratos normativos de hardware/tempo/segurança para decisões arquiteturais.
2. **`PROJECT_INSTRUCTIONS.md`** para regras permanentes de execução, arquitetura e governança.
3. **`OPERATIONAL_STATE_20261231.md`** para o estado de código confirmado na baseline `4d4b8d6dd92c8f1a57b990bc081f2092822b887c` (PR #2257; SUN 0.3.0-beta.1).
4. **`ROADMAP.md`** para prioridades e sequência futura.
5. **`README.md`** para apresentação e navegação do projeto.
6. Documentos de subsistema, testes, auditorias e sprints para evidências específicas.
7. Checkpoints datados anteriores para histórico, nunca como estado corrente se houver divergência.

Este índice não revoga contratos técnicos. Um resumo operacional não pode alterar silenciosamente uma decisão de ADR.

## 2. Documentos de entrada

| Documento | Finalidade | Manutenção |
|---|---|---|
| `README.md` | Visão geral, estado resumido e navegação | Atualizar quando houver mudança integrada de produto/arquitetura |
| `PROJECT_INSTRUCTIONS.md` | Instruções permanentes e gates | Alterar somente quando decisão permanente mudar; evitar copiar histórico operacional para o topo |
| `ROADMAP.md` | Prioridades, sequência e critérios de conclusão | Atualizar após mudança real de prioridade ou gate |
| `OPERATIONAL_STATE_20261231.md` | Snapshot operacional corrente | Criar novo snapshot datado quando o estado confirmado mudar materialmente |
| `AGENTS.md` | Regras locais para agentes e automação | Manter curto e consistente com as fontes acima |
| `CONTRIBUTING.md` | Política de contribuição/licenciamento | Não misturar política legal com instruções técnicas |

## 3. Documentação técnica por domínio

- `docs/desktop/`: configuração e integração host-side da GUI desktop, incluindo diretórios gerenciados.
- `docs/architecture/`: arquitetura, identidade física, perfis de software, decisões de preservação e limites de hardware. Os documentos SMS regionais e coreanos descrevem perfis e mappers; a matriz de compatibilidade registra evidências por jogo. A auditoria `SMS_SOFTWARE_PROFILE_CONTEXT_AND_CLOCK_AUDIT_20261230.md` permanece evidência histórica e só deve ser tratada como gap atual após revalidação no código corrente.
- `docs/adr/` e `docs/decisions/`: decisões aceitas e contratos globais.
- `docs/temporal-core/`: CHRONOS, gates R0–R5, auditorias e evidências temporais.
- `docs/z80/`: contrato Z80/CHRONOS, matrizes e acompanhamento de cobertura.
- `docs/sms/`: SMS, memória, mapper, VDP, PSG, firmware e contratos específicos.
- `crates/sg1000-machine/`: máquina, memória, VDP TMS9918A, PSG, snapshots e sessão SG-1000.
- `crates/sms-memory/`: memória SMS, detecção de mapper, Korean multi-cart e SRAM.
- `docs/audio/` e `docs/performance/`: política de áudio, pipeline, DSP e medições.
- `docs/sprints/`: planos de execução temporários; status atual deve apontar para o checkpoint operacional vigente.
- `docs/testing/` e `verification/`: estratégia, probes, fixtures e evidência reprodutível.
- `benchmarks/`: harnesses e resultados; cada resultado deve declarar SHA, ambiente, método, workload e limites.

## 4. Política para históricos e superseded

1. Não apagar evidência histórica apenas porque ficou desatualizada.
2. Marcar explicitamente documentos superseded/históricos no início, apontando para o sucessor canônico.
3. Não manter vários arquivos com status atual contraditório. Atualizar os documentos de entrada e apontar para um único checkpoint corrente.
4. Não copiar tabelas de cobertura, métricas, SHAs ou estados de PR sem revalidar a fonte.
5. Não alterar retroativamente resultados de testes, benchmarks ou auditorias. Corrigir por adendo datado, mantendo proveniência.
6. Não mover arquivos de contratos/ADRs apenas para reduzir volume; preservar links estáveis e histórico.
7. Arquivos em `legacy/v1/` devem permanecer claramente identificados como V1 arquivada. Não promovê-los à navegação ativa V2.

## 5. Regras de evidência e redação

- Usar FACT, OBSERVATION, HYPOTHESIS/INFERENCE e UNKNOWN de forma consistente.
- Separar decisão de projeto, comportamento observado, resultado de teste e alegação física.
- Toda medição deve informar SHA exato, configuração, ambiente, workload, unidades e limites.
- PASS deve estar ligado ao SHA e ao gate executado. SKIPPED não é PASS.
- IMPLEMENTED, VALIDATED, MERGED e GAMEPLAY-VALIDATED não são sinônimos.
- Preferir links relativos para arquivos do repositório e caminhos reais existentes.
- Evitar status redundante em README, ROADMAP, PROJECT_INSTRUCTIONS e documentos de subsistema. Resumir e apontar para o checkpoint canônico.

## 6. Checklist de manutenção documental

Antes de concluir uma PR documental:

- [ ] Confirmar SHA-base atual e identificar os documentos canônicos afetados.
- [ ] Atualizar primeiro o checkpoint operacional e depois os resumos/links.
- [ ] Procurar referências a SHAs, PRs, datas, estados e caminhos obsoletos nos documentos alterados.
- [ ] Preservar ADRs, decisões aceitas, UNKNOWNs e evidência histórica.
- [ ] Verificar links relativos e consistência entre README, PROJECT_INSTRUCTIONS e ROADMAP.
- [ ] Executar `git diff --check` e os gates de higiene documental definidos no CI.
- [ ] Relatar validação como PASS/FAIL/BLOCKED/NOT RUN; não afirmar gates que não foram executados.

## 7. Estado da documentação

O checkpoint `OPERATIONAL_STATE_20261231.md` é a referência operacional corrente desta atualização. Os checkpoints anteriores e planos de sprint preservam contexto histórico; não devem ser usados isoladamente para inferir o estado atual da main.

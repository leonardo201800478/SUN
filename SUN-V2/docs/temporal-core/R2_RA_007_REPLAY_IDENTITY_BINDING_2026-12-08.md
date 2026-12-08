# R2-RA-007 — vínculo integral da identidade do replay

**Data:** 08/12/2026  
**Classificação inicial:** OBSERVATION confirmada por inspeção adversarial interna; revisão independente pendente.  
**Severidade:** HIGH até revisão independente.  
**Estado da correção:** implementada como candidata na PR #1617; CI final do HEAD com `profile_revision` ainda pendente.  
**Rastreabilidade:** [Issue #1624](https://github.com/leonardo201800478/SUN/issues/1624) · [PR #1617](https://github.com/leonardo201800478/SUN/pull/1617).

## 1. Observação e contraexemplo

A composição T11/T12 implementada pela PR #1610 provou a passagem do estado de admissão `ReplayState` para `MachineState`, captura/restauração do snapshot e retomada da mesma `replay()`. A revisão adversarial subsequente identificou, porém, que a prova não vinculava a identidade integral do replay:

- `ReplayState` continha profile, participants, contracts, accepted inputs e applied IDs, mas não carregava replay_id, ROM SHA-256, initial-state SHA-256, contract version, model version ou profile revision.
- A ponte `restore_replay_state_from_snapshot` comparava somente os campos disponíveis. Não podia provar que a admissão e o `MachineState` restaurado pertenciam ao mesmo replay/ROM/estado inicial/contrato/modelo/revisão.
- `snapshot_reference.restore()` já comparava perfil, model version, ROM hash, initial-state hash, contract version e profile revision, mas não comparava explicitamente o replay_id do estado ativo com o replay_id do snapshot.

**Contraexemplo discriminante:** um estado de admissão de outro replay, com mesmo perfil, contratos, watermark, progresso, entradas aceitas, cursor e ledger de efeitos, poderia ser apresentado à ponte junto de um snapshot válido sem que a ponte tivesse identificadores suficientes para rejeitar a composição. Separadamente, um snapshot com replay_id distinto poderia passar pelas comparações de identidade que não incluíam esse campo.

## 2. Correção candidata

A PR #1617 introduz `ReplayIdentity` no oráculo R2 primário, com seis campos:

1. `replay_id`;
2. `rom_sha256`;
3. `initial_state_sha256`;
4. `contract_version`;
5. `model_version`;
6. `profile_revision`.

A correção também:

- valida presença e formato dos identificadores;
- exige identidade não nula na ponte T11/T12;
- compara os seis campos com o `MachineState` restaurado;
- faz `restore()` rejeitar replay_id divergente entre máquina ativa e snapshot;
- preserva a validação existente de profile revision no caminho de restauração.

O objeto não incorpora `causal_line_id) neste momento. A revisão independente deve desafiar se a linha causal deve ser vinculada separadamente na ponte ou se a validação de lineage/restore já existente cobre integralmente essa dimensão. Não presumir que os seis campos encerram todas as questões de identidade.

## 3. Testes discriminantes adicionados

- `test_restore_rejects_active_machine_with_different_replay_id`: exige rejeição atômica de snapshot com replay_id diferente.
- `test_restore_bridge_rejects_foreign_admission_identity`: desafia individualmente divergência em replay_id, ROM SHA-256, initial-state SHA-256, contract version, model version e profile revision.

## 4. Evidência e limites

A versão inicial dos testes (cinco campos, antes de incluir profile revision) foi validada no SHA `8e07cb21ca33ff6a0a61d310e02e017f309e8b9f`, CI #48166354653 SUCCESS: R2 421/421 testes, 72/72 mutantes KILLED; R2-B 411/411 testes, 26/26 mutantes KILLED; falhas/erros zero; change-impact e quality/unit PASS. Essa evidência **não é transferida** para a versão atual.

A versão atual acrescenta `profile_revision` à identidade e ao teste discriminante. HEAD atual da PR #1617: `d37f9411f20fb7728c583d7dc309e5c1755a2428`; a CI do HEAD live da PR #1617 ainda deve ser verificada no momento deste registro. O resultado final deve ser atualizado somente após conclusão no SHA exato.

R2-B continua derivado, com escopo não comparável para equivalência diferencial integral de snapshot/replay conforme AUD-005 OWNER-RATIFIED. Nenhuma alegação de paridade é permitida.

## 5. Disposição

- Correção candidata implementada no modelo de referência R2 primário; não é código de produção CHRONOS/V2.
- Revisão independente ainda deve tentar refutar o vínculo, incluindo causal-line identity, profile revision, replay-log digest, cursor, consumed prefix/effects, restore lineage e outras dimensões de R1 §16.10/§16.11.
- R2 permanece **BLOCKED / NOT APPROVED** até CI no HEAD final, revisão adversarial independente, closeout e aprovação explícita.
- Nenhum gate R0–R5 foi promovido. Nenhuma autorização de produção CHRONOS/V2 foi concedida.

# R2-RA-007 — vínculo integral da identidade do replay

**Data:** 08/12/2026
**Classificação inicial:** OBSERVATION confirmada por inspeção adversarial interna; revisão independente pendente.
**Severidade:** HIGH até revisão independente.
**Estado da correção:** candidata de seis campos validada por CI #48169053753 no HEAD `9cde969727a0944640eb8025d4eed46b89271f5e`; revisão adversarial independente ainda pendente.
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

A versão de seis campos (incluindo `profile_revision`) foi validada no HEAD `9cde969727a0944640eb8025d4eed46b89271f5e`, CI #48169053753 SUCCESS: R2 423/423 testes, 81/81 mutantes KILLED; P_d/H_d PASS; R2-B derivado 411/411 testes, 26/26 mutantes KILLED. Jobs Rust workspace, PowerShell, V1 isolation, R3, PSG e workflow validation foram SKIPPED. A evidência é exclusiva desse SHA. R2 permanece BLOCKED / NOT APPROVED até revisão adversarial independente, disposição dos findings, closeout e aprovação explícita.

R2-B continua derivado, com escopo não comparável para equivalência diferencial integral de snapshot/replay conforme AUD-005 OWNER-RATIFIED. Nenhuma alegação de paridade é permitida.

## 5. Disposição

- Correção candidata implementada no modelo de referência R2 primário; não é código de produção CHRONOS/V2.
- Revisão independente ainda deve tentar refutar o vínculo, incluindo causal-line identity, profile revision, replay-log digest, cursor, consumed prefix/effects, restore lineage e outras dimensões de R1 §16.10/§16.11.
- R2 permanece **BLOCKED / NOT APPROVED** até CI no HEAD final, revisão adversarial independente, closeout e aprovação explícita.
- Nenhum gate R0–R5 foi promovido. Nenhuma autorização de produção CHRONOS/V2 foi concedida.


## 6. Validação final da candidata de seis campos — 08/12/2026

- HEAD exato: `9cde969727a0944640eb8025d4eed46b89271f5e`.
- CI #48169053753: **SUCCESS** no SHA exato.
- R2 primário: 423/423 testes, zero failures/errors; 81/81 mutantes KILLED.
- P_d/H_d: PASS.
- R2-B derivado: 411/411 testes, zero failures/errors; 26/26 mutantes KILLED. Isso não cria equivalência integral nem segundo oracle.
- Change-impact, documentação patch hygiene e quality/unit regression: PASS.
- Rust workspace, PowerShell, V1 isolation, R3, PSG e workflow validation: SKIPPED, não PASS.
- Artefatos: R2 Windows SHA-256 `c9a90ac64e2ec97b6e035e43d8de2b9ebcf5c04ded0203809ca550258f6e7509`; R2-B Windows SHA-256 `cefaa227b5afcf43b38ef1dca1d87b46e77f54cade00b19cbf40e1563c992c79`.
- Revisão adversarial independente não concluída; CI não aprova o Gate R2.

## 7. Observação complementar — identidade da linha causal (R2-RA-008 candidato)

A revisão do HEAD `9cde969727a0944640eb8025d4eed46b89271f5e` identificou uma possível lacuna de representação: `ReplayState` não contém `causal_line_id`, enquanto `MachineState` contém e `restore()` gera linhas filhas distintas por `restore_operation_id`. A ponte `restore_replay_state_from_snapshot()` compara identidade de replay, log, cursor e efeitos, mas não recebe a linha de origem nem demonstra que o estado de admissão pertence à linha do snapshot. O fixture `machine_from_admission()` usa `causal_line_id="line-root"` como constante.

A observação foi registrada na [Issue #1624](https://github.com/leonardo201800478/SUN/issues/1624). O contraexemplo a executar deve criar duas restaurações irmãs do mesmo snapshot e desafiar a associação do mesmo estado de admissão a ambas, distinguindo compartilhamento legítimo de log imutável de associação indevida de estado causal. R1 §16.11.9 exige preservar a identidade da linha e escopar entradas/transações à linha.

**Classificação:** OBSERVATION / investigação pendente; não é finding independente nem disposição final. R2 permanece BLOCKED / NOT APPROVED. Não há promoção de gate nem autorização de código de produção.

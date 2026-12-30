> **SNAPSHOT HISTÓRICO — 20261219.** Este arquivo registra o estado da main no corte indicado. Foi supersedido pelo [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md); preservar os registros e SHAs abaixo como evidência histórica, não como status atual.

---

# SUN V2 — Estado operacional consolidado

**Atualizado em:** 2026-12-19
**Baseline exato de `main`:** `b8f110bec8616088736389d3d27c36ac4888cf41`
**PRs integradas nesta sequência:** #1884 (matriz SWL-00..SWL-09), #1885 (fixture SWL-00), #1890 (SWL-04 absolute control flow), #1891 (reconciliação da matriz SWL) e #1892 (WAIT nas duas leituras de operandos JP cc).
**Regra de precedência:** este documento é o índice operacional vigente a partir do baseline acima. Banners anteriores que apontem para baselines anteriores ou descrevam decisões posteriormente rejeitadas são snapshots históricos, não instruções atuais. Não apagar histórico técnico; corrigir referências por meio deste estado e de futuras reconciliações dos cabeçalhos.

## Evidência de integração

### PR #1884 — matriz de workloads sintéticos
- Merge por squash; merge SHA `31bf38c6c260ea7ccede15b8b6da6842b145dd7c`.
- CI pós-merge #15198 / run `50532351117`: SUCCESS no SHA de merge.
- Adicionou `SUN-V2/docs/z80/SMS_Z80_SYNTHETIC_WORKLOAD_MATRIX_20261219.md`, com workloads SWL-00 a SWL-09. A matriz orienta a seleção incremental; não autoriza por si só opcode, I/O ou timing adicional.

### PR #1885 — fixture de replay determinístico SWL-00
- HEAD final validado: `50aace381b7a71b08119ec9c704346870fd10753`.
- Merge por squash; merge SHA: `c5f5615e14ae3d6bdb9191fe913cef2308f8821b`.
- CI da PR #15206 / run `50532858362`: SUCCESS no HEAD exato.
- CI pós-merge #15207 / run `50533333860`: SUCCESS no merge SHA exato.
- Checks aplicáveis do pós-merge: classificação de impacto V2, regressão CHRONOS A08-5 Linux, workspace Rust Windows x64 (fmt, Clippy, testes e build Release), higiene documental, pacote R3 exact-source e quality/unit aggregate = SUCCESS.
- Jobs condicionais ficaram SKIPPED; não foram considerados PASS nem necessários para a conclusão dos checks aplicáveis.

## Atualização após PR #1885 — SWL-01..SWL-04 (19/12/2026)

- **PR #1890** MERGED por squash. Teste integrado SMS/CHRONOS `swl_04_absolute_control_flow_sequence_runs_through_chronos` cobre JP nn, JP NZ tomado, JP (HL) e NOP; 28 T-states sintéticos, estado final PC/HL/R/F, terminal-through do adapter e snapshots VDP/PSG preservados. CI pré-merge #50546723605 SUCCESS no HEAD validado; CI pós-merge #50546723605 SUCCESS no merge SHA `b650728d9015cf2dbf3c268d4cd21a13fb0e663d`.
- **PR #1891** MERGED por squash. Reconciliou a matriz SWL com o merge SHA #1890 e seu CI pós-merge. CI pós-merge #50548047487 SUCCESS no merge SHA `9dbc62ac0f103f06698433bbe0cc538b9fd81e06`.
- **PR #1892** MERGED por squash. Adicionou `swl_04_jp_cc_waits_at_both_operand_reads_through_chronos`: WAIT assert/release em duas transações distintas de leitura de operandos de JP NZ, com verificação de alvo, flags, R, 12 T-states sintéticos e snapshots VDP/PSG inalterados. CI pré-merge #50552849622 SUCCESS no HEAD `d3105dc67203322f0700a4749d31fdd961675488`; CI pós-merge #50552996570 SUCCESS no merge SHA `b8f110bec8616088736389d3d27c36ac4888cf41`.
- Os checks aplicáveis de PR #1892 foram: classificação V2, Linux A08-5, workspace Rust Windows (fmt, Clippy, testes e Release) e quality aggregate; todos SUCCESS. Jobs condicionais SKIPPED não foram contados como PASS.
- **Limite:** a integração de WAIT em ambos os operand reads agora existe; snapshot/restore integrado SMS/CHRONOS durante WAIT continua ausente. Nenhum snapshot composto da máquina foi implementado. Nenhum gate foi promovido; `BlockUnresolved`, nove dimensões BUS-A07/N02 e UNKNOWNs permanecem intactos.

## Estado técnico confirmado

### Execução serial e CHRONOS
- R5 aprovou Modelo F e execução serial. CHRONOS continua a única autoridade temporal.
- `SmsMachine::run_cpu_until` e `SmsMachine::step_instruction` compartilham a continuação de instrução e o tratamento de WAIT já integrado pela PR #1882.
- SWL-00 exercita duas instâncias independentes de `SmsMachine` com os mesmos inputs e contexto sintético. Compara relatórios, snapshots de CPU/adapter, tempo, RAM e snapshots VDP/PSG; verifica parada no horizonte sintético de 64 ticks.
- SWL-00 é evidência de replay determinístico do cenário sintético coberto. Não prova determinismo de gameplay, execução de ROM comercial, compatibilidade geral nem avanço temporal de VDP/PSG.

### Z80 e SMS
- SWL-00 está implementado e integrado. SWL-01 é o próximo workload da matriz, mas só deve ser iniciado após reler a matriz, os contratos atuais e o código relevante.
- Não escolher outra família de opcodes por conveniência nem ampliar a cobertura sem workload/contrato e testes dedicados.
- Não declarar CPU completa, runtime SMS executável ou gameplay compatibility com base nos testes existentes.
- O fixture SWL-00 não altera semântica de runtime.

### BUS-A07, N02 e I/O
- A decisão vigente rejeita a máscara de sete dimensões associada à PR #1802. Nove dimensões de `SmsHardwareProfileIdentity` são obrigatórias, cada uma com evidência Accepted atribuível ao hardware/profile.
- PR #1873 implementou enforcement central fail-closed para as nove dimensões. Os registries de produção continuam vazios.
- Production `IoRead` e `IoWrite` permanecem `BlockUnresolved`. Não há exceção N02 nem autorização implícita.
- N02 aceita somente a sequência software-visible Tone-0 volume-latch/DATA `9F,00,9F,05,9F,0A`, nos aliases completos `0x9F7E/0x9F7F`, com 12 T-states sintéticos entre OUT starts. `CompletedIoWriteOperation` é evento de compatibilidade, não edge física.

### VDP, PSG e relógios
- VDP e PSG não avançam clocks sob o stepper SMS atual.
- Não criar `SMS-TIME-001` nem escolher clock ratio, fase, epoch, reset semantics, edge física ou microtiming por inferência.
- A evidência de perfil físico permanece insuficiente: no dossiê MK-2000, zero dos nove campos de identidade foram aceitos para uma unidade física; silicon revision, clock profile e active BIOS state permanecem UNKNOWN.
- O snapshot VDP device-local não equivale a codec serializado, snapshot composto da máquina, ledger, rollback externo ou prova de replay exactly-once.

## Gates

| Gate | Estado |
|---|---|
| G0 | PASS |
| G1 | DEFERRED até existir runtime SMS executável |
| G2 | PARTIAL / OPEN |
| G3 | IN PROGRESS; ainda não há runtime SMS integrado e executável |
| G4–G7 | NOT RUN |

Nenhum dos merges #1884/#1885 promoveu gate. SG-1000 permanece condicionado à estabilização SMS. ROMs e BIOS nunca devem ser versionadas.

## Próxima sequência autorizada

1. Confirmar este baseline e manter uma única PR de produção por vez.
2. Revisar integralmente `SMS_Z80_SYNTHETIC_WORKLOAD_MATRIX_20261219.md`, identificando o contrato exato de SWL-01, pré-condições, estados observáveis e critérios negativos.
3. Inspecionar os crates e testes atuais que SWL-01 exercita; confirmar que não há dependência de I/O/mapper/clock VDP/PSG ou comportamento ainda `BlockUnresolved`.
4. Implementar somente SWL-01 em branch própria, sem mudar semântica de runtime além do contrato explicitamente coberto.
5. Executar testes pertinentes por subsistema, `fmt`, Clippy, `git diff --check` e checks CI aplicáveis. Registrar evidência no SHA exato; `SKIPPED` não é `PASS`.
6. Fazer revisão técnica final no HEAD exato. Integrar por squash somente quando todos os checks aplicáveis e a revisão estiverem aprovados; depois exigir CI pós-merge SUCCESS no merge SHA antes de abrir a PR seguinte.

## Documentos de referência

- [Instruções permanentes](PROJECT_INSTRUCTIONS.md)
- [Estado operacional e histórico](WORK_STATE.md)
- [Roadmap SMS](ROADMAP.md)
- [README técnico SUN V2](README.md)
- [Matriz de workloads sintéticos Z80/SMS](docs/z80/SMS_Z80_SYNTHETIC_WORKLOAD_MATRIX_20261219.md)
- [ADR de rejeição da máscara de sete dimensões](docs/temporal-core/ADR_BUS_A07_N02_REJECT_SEVEN_FIELD_MASK_20261219.md)

## Convenções de evidência

Classificar cada afirmação como `FACT`, `OBSERVATION`, `HYPOTHESIS` ou `UNKNOWN`. Preservar `BlockUnresolved`; não converter ausência de evidência em default. Separar comportamento software-visible de comportamento elétrico/físico. Compilação isolada não demonstra correção, integração, gameplay ou desempenho.

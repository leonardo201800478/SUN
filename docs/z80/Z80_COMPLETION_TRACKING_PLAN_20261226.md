# Z80 V2 — estado consolidado e próximos gates

**Atualizado:** 27/12/2026
**Main:** `7bae1c6d96201fe186d1c8823490d45b684fde56`
**CI pós-merge:** #52097172726 — SUCCESS no SHA exato.
**Escopo:** perfil de compatibilidade de software `SMS1_NTSC_JAPAN`; não é declaração de identidade física nem de compatibilidade comercial.

## 1. Estado executivo

O marco de implementação básica do Z80 está integrado: famílias BASE/CB/ED/DD/FD/DDCB/FDCB, RESET V2, interrupções IM0/IM1/IM2 e E7 para o perfil admitido. Isso não equivale a fechamento de todos os encodings, cobertura diferencial integral, ZEXDOC/ZEXALL aprovados ou gameplay.

| Área | Estado atual | Evidência / limite |
|---|---|---|
| BASE | IMPLEMENTED — cobertura parcial da matriz | 252 implementados; 2 prefixos parciais; 2 estados de prefixo ausentes |
| CB | IMPLEMENTED | 256/256, incluindo RMW `(HL)` |
| ED | IMPLEMENTED — subconjunto definido | 78/256 implementados; 178 undefined/reserved explicitamente rejeitados |
| DD | IMPLEMENTED — prefixo/indexado parcial | 252 implementados; 3 parciais; 1 ausente |
| FD | IMPLEMENTED — prefixo/indexado parcial | 252 implementados; 3 parciais; 1 ausente |
| DDCB | IMPLEMENTED | 256/256; shared executor |
| FDCB | IMPLEMENTED | 256/256; shared executor |

A matriz contém 1.792 linhas (7 espaços × 256). Contagem de encoding não é contagem de instruções semânticas distintas: DD/FD incluem fallbacks BASE. Os estados IMPLEMENTED, VALIDATED e MERGED devem continuar separados.

## 2. ED — fechamento da dúvida de cobertura

**FACT de código/teste:** `crates/z80-core/tests/workload_fixture.rs::opcode_probe_classifies_every_base_and_ed_byte` sonda todos os 256 segundos bytes ED. O vetor exato de 78 implementados é comparado; os demais retornam `Z80Error::UnsupportedOpcode` na sonda.

**Cobertura implementada (78 encodings):**
- IN r,(C) e OUT (C),r, incluindo aliases observados ED70/ED71;
- ADC/SBC HL,rr;
- LD (nn),rr / LD rr,(nn);
- NEG, RETN/RETI e IM 0/1/2, incluindo aliases;
- LD I,A / LD R,A / LD A,I / LD A,R;
- RRD/RLD;
- LDI/LDD/LDIR/LDDR, CPI/CPD/CPIR/CPDR e block I/O (8 formas).

**178 encodings restantes:** classificados como undefined/reserved pela matriz e rejeitados pelo core. Não são backlog de implementação automática. O manual ZiLOG não documenta semântica portátil para preenchê-los; não inferir comportamento físico nem converter UNKNOWN em NOP.

**Lacuna de validação identificada:** o probe compara o conjunto positivo de 78, mas ainda não afirma explicitamente que o complemento exato de 178 é o conjunto Unsupported e que `ed_other` está vazio. A matriz marca esses casos como FAIL/Unsupported observado; o próximo lote deve tornar a rejeição esperada explícita e discriminante, sem implementar os opcodes reservados.

## 3. Marcos integrados

- RESET V2: PRs #2146/#2147 integradas; CPU snapshot schema v48; reset de três T-states e generation fencing.
- E7: CLOSED somente para `SMS1_NTSC_JAPAN`; WZ/Q/flags permanecem UNKNOWN onde a evidência não resolve.
- Modularizações: BASE (#2150), DD/FD classifiers (#2151), CB e ED decoder helpers integrados. A execução/microestado continua no sequenciador Z80.
- Interrupções: 07A–07E integradas; IM0 injetado continua pelo decoder comum; SMS1 permanece IM1-only conforme autorização do dispositivo.
- Snapshot composto: PR #2153 MERGED. `SmsMachineSnapshotV1` + `SmsRuntimeSnapshotV1` são in-memory/process-local. Não incluem snapshot global completo do coordenador CHRONOS, filas externas, codec em disco, rewind ou estado host.

## 4. Próxima sequência

1. **ED reserved-opcode fail-closed regression:** afirmar os 178 bytes não implementados, ausência de OtherError, estado de falha explícito e ausência de transação/efeito de dispositivo adicional.
2. Atualizar TSV e inventário de sete espaços no mesmo lote.
3. Executar E8 (ZEXDOC/ZEXALL) somente após a regressão ED e verificar a disponibilidade/integração do harness; registrar resultados por SHA. Nenhum resultado é presumido.
4. Fechar reconciliação diferencial BASE/CB/ED/DD/FD/DDCB/FDCB. A matriz de cadeias de prefixo possui 92 sequências classificadas; 12 ainda aguardam regressões diretas de sequência combinada (prefixos repetidos/fallback ED/EX DE,HL/HALT/NOP).
5. Tratar BUSREQ/BUSACK e snapshot/replay global somente conforme contratos e evidência próprios.

## 5. Regras de evidência e arquitetura

- ZiLOG UM008011-0816 é autoridade para comportamento documentado.
- V1 é referência comportamental, não arquitetura nem dependência de runtime.
- Marcar FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.
- CHRONOS é autoridade temporal única; execução serial; sem JIT, frame skipping ou timing hacks.
- Preservar WAIT, sample/commit, identidade/generation, snapshot e replay.
- Manter fail-closed para encodings não suportados e operações sem autorização.
- Não executar ROMs comerciais nem versionar ROM/BIOS antes do marco manual autorizado.

## 6. Fontes vigentes

- [Matriz de opcodes](Z80_OPCODE_MATRIX_20261225.md)
- [TSV dos sete espaços](Z80_OPCODE_MATRIX_20261225.tsv)
- [Matriz de cadeias de prefixo](Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv)
- [Contrato do bus adapter](Z80_BUS_ADAPTER_CONTRACT.md)
- [Contrato CHRONOS](Z80_CHRONOS_INTEGRATION_CONTRACT.md)
- [Contrato RESET V2](Z80_RESET_V2_CONTRACT_20261226.md)
- [Contrato INTACK](Z80_INTACK_004_BUS_CONTRACT.md)
- [Rastreabilidade IM0 V1→V2](Z80_IM0_V1_TRACEABILITY_20261226.md)

Os antigos documentos de fatias EXEC foram removidos após consolidação neste índice e nas matrizes. Contratos normativos e evidências de arquitetura permanecem separados.

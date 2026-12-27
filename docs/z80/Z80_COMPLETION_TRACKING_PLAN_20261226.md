# Z80 V2 — estado consolidado e próximos gates

**Atualizado:** 27/12/2026
**Main:** `5aef182489e864d27f76adc52d8a214417870a7b`
**CI pós-merge:** #52100242407 — SUCCESS no SHA exato.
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

**Regressão ED — IMPLEMENTED na PR #2155; validação CI pendente:** o probe afirma o conjunto positivo de 78, o complemento exato de 178 como Unsupported e `ed_other` vazio. Um teste separado percorre os 178 bytes e verifica fault persistente após os dois M1, 8 T-states, PC/R esperados e ausência de escrita em memória, I/O ou fronteira concluída. A matriz usa `EXPECTED_UNSUPPORTED`; nenhum opcode reservado recebe semântica inventada.

## 3. Marcos integrados

- RESET V2: PRs #2146/#2147 integradas; CPU snapshot schema v48; reset de três T-states e generation fencing.
- E7: CLOSED somente para `SMS1_NTSC_JAPAN`; WZ/Q/flags permanecem UNKNOWN onde a evidência não resolve.
- Modularizações: BASE (#2150), DD/FD classifiers (#2151), CB e ED decoder helpers integrados. A execução/microestado continua no sequenciador Z80.
- Interrupções: 07A–07E integradas; IM0 injetado continua pelo decoder comum; SMS1 permanece IM1-only conforme autorização do dispositivo.
- Snapshot composto: PR #2153 MERGED. `SmsMachineSnapshotV1` + `SmsRuntimeSnapshotV1` são in-memory/process-local. Não incluem snapshot global completo do coordenador CHRONOS, filas externas, codec em disco, rewind ou estado host.

## 4. Próxima sequência

1. **Validar e integrar a regressão ED** da PR #2155; estados IMPLEMENTED até os workflows do SHA exato passarem, depois VALIDATED/MERGED.
2. E8: confirmar source/release do binário ZEXDOC, harness isolado e seleção do subconjunto; executar ZEXDOC primeiro, depois ZEXALL. Enquanto a proveniência dos binários não estiver resolvida, manter BLOCKED/NOT RUN.
3. Fechar 12 regressões diretas de sequência combinada na matriz de prefixos (92 sequências classificadas): prefixos repetidos com operandos, fallback DD/FD→ED, EX DE,HL com prefixo ignorado, HALT prefixado e fallback NOP.
4. Fechar reconciliação diferencial BASE/CB/ED/DD/FD/DDCB/FDCB, sem confundir IMPLEMENTED com cobertura de conformance.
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

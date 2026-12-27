# Z80 V2 — estado consolidado e próximos gates

**Atualizado:** 27/12/2026
**Main:** bfd76da3e8d66e6ec0c7e144baae9d6671f02a5a
**CI pós-merge:** #52131835798 SUCCESS (PR #2156).
**Escopo:** perfil de compatibilidade de software SMS1_NTSC_JAPAN; não é declaração de identidade física ou compatibilidade comercial.

## Estado executivo

Marco básico Z80 integrado: BASE/CB/ED/DD/FD/DDCB/FDCB, RESET V2, interrupções 07A–07E e E7 no perfil admitido. Isso não equivale a conformance integral, gameplay ou aprovação ZEXDOC/ZEXALL.

| Espaço | Implemented | Estado |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | completo na matriz |
| ED | 78 | 178 undefined/reserved EXPECTED_UNSUPPORTED |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | classificado; diferencial adicional pendente |
| FDCB | 256 | classificado; diferencial adicional pendente |

## ED

PR #2155 MERGED/VALIDATED: probe classifica todos os 256 segundos bytes ED, afirma exatamente 78 implementados, 178 EXPECTED_UNSUPPORTED e ed_other vazio. Regressão percorre os 178 reservados, exige UnsupportedOpcode persistente após 2 M1/8T, preserva PC/R e não permite efeitos de memória/I/O nem fronteira concluída. Reservados não são backlog de instruções.

## E8

PR #2156 MERGED: harness CPU-only ZEXDOC/ZEXALL v0.21, testes ignored em Release, SHA-1 oficial e 79 grupos CRC/SCF/CCF. Execução NOT RUN até arquivos ROM locais externos e SHA-1 confirmado. Executar ZEXDOC primeiro, depois ZEXALL. Ausência das ROMs não bloqueia outras tarefas de produção.

## Prefixos combinados

Matriz com 92 sequências. PR #2157 adiciona 12 regressões diretas: 4 combinações de prefixos repetidos com LD IX/IY,nn; DD/FD→ED; DD/FD EB; DD/FD HALT; NOP após prefixos repetidos. Os testes medem T-states, M1/R, PC e estado arquitetural, com snapshot/restore a cada ação. Estado de validação: VALIDATED no CI #52132931593; merge da PR #2157 pendente.

## Marcos integrados

- RESET V2: CPU snapshot schema v48; reset de três T-states e generation fencing.
- E7: CLOSED somente para SMS1_NTSC_JAPAN; WZ/Q/flags UNKNOWN fora da evidência delimitada.
- Modularizações BASE, CB, ED e DD/FD integradas; execução permanece no sequenciador.
- Interrupções 07A–07E integradas; SMS1 permanece IM1-only.
- Snapshot composto PR #2153 MERGED, process-local/in-memory; G5 PARTIAL/OPEN.

## Próximas etapas

1. Validar/merge PR #2157 e confirmar CI pós-merge.
2. Reconciliar diferencial dos sete espaços sem duplicar cobertura existente.
3. Desbloquear runtime SMS no perfil autorizado; input, VDP/IRQ, PSG/áudio, frames/presenter, firmware, GUI e primeira sessão executável SMS1 NTSC Japan.
4. Só então iniciar testes com ROMs comerciais locais autorizadas.

## Regras

ZiLOG UM008011-0816 é autoridade para instruções documentadas. V1 é referência comportamental, não arquitetura. CHRONOS é autoridade temporal única; execução serial; sem JIT, frame skipping, timing hacks ou clocks independentes. Preservar UNKNOWN e BlockUnresolved seletivamente. Não versionar ROMs/BIOS. SKIPPED nunca é PASS.

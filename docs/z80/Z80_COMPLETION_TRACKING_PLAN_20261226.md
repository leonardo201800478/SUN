# Z80 V2 — estado consolidado e gates remanescentes

**Atualizado:** 27/12/2026
**Main:** `d4d9b86f2d4b86cf79154fe560b80d1011be8ba6`
**PR #2157:** MERGED; CI pós-merge #52134070611 SUCCESS.
**Escopo:** perfil de compatibilidade de software `SMS1_NTSC_JAPAN`; não é declaração de identidade física ou compatibilidade comercial.

## Estado executivo

O marco básico Z80 está integrado: sete espaços de opcode, RESET V2, interrupções 07A–07E, modularizações e E7 no perfil admitido. Isso não equivale a conformance integral, gameplay ou aprovação ZEXDOC/ZEXALL.

| Espaço | Implemented | Estado diferencial |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | implementado |
| ED | 78 | 178 undefined/reserved EXPECTED_UNSUPPORTED |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | workload probes PENDING |
| FDCB | 256 | workload probes PENDING |

## Matriz de opcodes

A matriz contém 1.792 linhas, 256 por espaço. `opcode_matrix_inventory.rs` exige cobertura única de todos os 256 bytes nos sete espaços, contagens de implementação e os 178 ED reservados EXPECTED_UNSUPPORTED.

BASE tem 252 implementados, dois partial-prefix e dois missing-prefix. Os três probes BASE marcados FAIL são precisamente DD, ED e FD como bytes de prefixo (não instruções BASE ordinárias); o inventário fixa 253 PASS/3 FAIL. DDCB/FDCB têm os 256 encodings classificados como implementados, mas todas as 512 entradas de workload permanecem PENDING. Não converter essa lacuna diferencial em falha de implementação nem em validação concluída.

## ED

PR #2155 MERGED/VALIDATED: probe classifica todos os 256 segundos bytes ED, afirma exatamente 78 implementados, 178 EXPECTED_UNSUPPORTED e `ed_other` vazio. A regressão percorre os 178 reservados, exige UnsupportedOpcode persistente após 2 M1/8T, preserva PC/R e não permite efeitos de memória/I/O nem fronteira concluída. Reservados não são backlog de instruções.

## E8

PR #2156 MERGED: harness CPU-only ZEXDOC/ZEXALL v0.21, testes ignored em Release, SHA-1 oficial e 79 grupos CRC/SCF/CCF. Execução NOT RUN até arquivos ROM locais externos e SHA-1 confirmado. Executar ZEXDOC primeiro, depois ZEXALL. Ausência das ROMs não bloqueia runtime SMS.

## Prefixos combinados

A matriz `Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv` contém **92/92 sequências VALIDATED**. O inventário exige exatamente 92 sequências e zero PENDING. PR #2157 integrou as 12 regressões compostas: prefixos repetidos com LD IX/IY,nn; fallback DD/FD→ED; DD/FD EB; DD/FD HALT; NOP após prefixos repetidos. Os testes verificam T-states, M1/R, PC, estado arquitetural e snapshot/restore. CI pós-merge #52134070611 SUCCESS.

## Marcos integrados

- RESET V2: CPU snapshot schema v48; reset de três T-states e generation fencing.
- E7: CLOSED somente para SMS1_NTSC_JAPAN; WZ/Q/flags UNKNOWN fora da evidência delimitada.
- Modularizações BASE, CB, ED e DD/FD integradas; execução permanece no sequenciador.
- Interrupções 07A–07E integradas; SMS1 permanece IM1-only no contrato atual.
- Snapshot composto PR #2153 MERGED, process-local/in-memory; G5 PARTIAL/OPEN.

## Próximas etapas

1. Não duplicar os 92 testes de prefixos já validados.
2. Fechar apenas gaps diferenciais reais em DDCB/FDCB quando houver hipótese/teste discriminante; não reabrir cobertura validada sem hipótese nova.
3. Avançar no runtime SMS1_NTSC_JAPAN: PSG software I/O, input real, VDP/IRQ, áudio, frames/presenter, firmware e sessão executável.
4. Executar ZEXDOC/ZEXALL somente com ROMs locais autorizadas e SHA-1 conferido.

## Regras

ZiLOG UM008011-0816 é autoridade para instruções documentadas. V1 é referência comportamental, não arquitetura. CHRONOS é autoridade temporal única; execução serial; sem JIT, frame skipping, timing hacks ou clocks independentes. Preservar UNKNOWN e BlockUnresolved seletivamente. Não versionar ROMs/BIOS. SKIPPED nunca é PASS.

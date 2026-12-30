> **Atualização de estado — 30/12/2026:** o snapshot original deste plano está baseado em `ae779ea8...` e não representa a main atual. A PR #2223 fechou a fatia F1 limitada de execução direta com composição real SMS/CHRONOS/Bus, memória, retomada e equivalência de partição. F1 não significa cobertura integral dos sete espaços, E7 universal, gameplay nem conformance ZEXDOC/ZEXALL. F2/cobertura ampliada permanece separada e não deve ser marcada como concluída a partir dos números históricos abaixo. O SHA corrente do checkpoint documental é `7dbaad7584cf7f7b3f2c8df62e5d44e37abc04f0`; consulte [estado operacional](../../OPERATIONAL_STATE_20261230.md). As contagens e referências de PR deste arquivo permanecem vinculadas ao baseline explicitado no corpo até serem revalidadas no HEAD corrente.

---

# Z80 V2 — estado consolidado e gates remanescentes

**Atualizado:** 28/12/2026
**Main:** `ae779ea8ec6c8901e5409eacbad95a29c9a7fa9d`
**PR #2200:** MERGED; CI PR run `52375570342` SUCCESS no HEAD `afbfd2ed2233c221cd65ca72013a8158e752d390`; CI pós-merge `52376311951` SUCCESS no SHA `2b718d1291eda38d10a45f7ddcce94108a75cc7b`.
**Escopo:** perfil de compatibilidade de software `SMS1_NTSC_JAPAN`; não é declaração de identidade física ou compatibilidade comercial.

## Estado executivo

O marco básico Z80 está integrado: sete espaços de opcode, RESET V2, interrupções 07A–07E, modularizações e E7 no perfil admitido. Isso não equivale a conformance integral, gameplay ou aprovação ZEXDOC/ZEXALL.

| Espaço | Implemented | Estado diferencial |
|---|---:|---|
| BASE | 253 | 2 partial-prefix (DD/FD); 1 expected unsupported (ED) |
| CB | 256 | implementado |
| ED | 78 | 178 undefined/reserved EXPECTED_UNSUPPORTED |
| DD | 253 | 3 partial-prefix (repeated DD/FD and ignored ED) |
| FD | 253 | 3 partial-prefix (repeated DD/FD and ignored ED) |
| DDCB | 256 | workload probes PASS (256/256) |
| FDCB | 256 | workload probes PASS (256/256) |

## Matriz de opcodes

A matriz contém 1.792 linhas, 256 por espaço. `opcode_matrix_inventory.rs` exige cobertura única de todos os 256 bytes nos sete espaços, contagens de implementação e os 178 ED reservados EXPECTED_UNSUPPORTED.

BASE tem 253 probes PASS, dois PREFIX_PENDING (DD/FD) e um ED prefix EXPECTED_UNSUPPORTED; CB é rota de prefixo implementada. Não há encodings BASE missing. DD/FD têm 253 encodings implementados cada. DDCB/FDCB têm 256 encodings implementados por espaço e as 512 entradas de workload agora PASS na PR #2200. Três testes V2 reais são exigidos pelo inventário: referência de todos os subopcodes, WAIT/snapshot/replay/prefix replacement e BIT read-only/signed wrap. O modelo é test-only e não constitui evidência de silício físico.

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
2. DDCB/FDCB workload probes estão fechadas (512/512 PASS); não reabrir sem hipótese nova.
3. Avançar no runtime SMS1_NTSC_JAPAN: bus/memória/mapper, VDP/IRQ, PSG, áudio host, frames/presenter e sessão executável.
4. Executar ZEXDOC/ZEXALL somente com ROMs locais autorizadas e SHA-1 conferido; E7 já está CLOSED somente no perfil `SMS1_NTSC_JAPAN`.

## Regras

ZiLOG UM008011-0816 é autoridade para instruções documentadas. V1 é referência comportamental, não arquitetura. CHRONOS é autoridade temporal única; execução serial; sem JIT, frame skipping, timing hacks ou clocks independentes. Preservar UNKNOWN e BlockUnresolved seletivamente. Não versionar ROMs/BIOS. SKIPPED nunca é PASS.

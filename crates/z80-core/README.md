# sun-z80-core — núcleo Z80 V2

O crate implementa o sequenciador retomável da CPU Z80. CHRONOS concede os T-states; o core emite ações tipadas de M1, leitura/escrita de memória, I/O, WAIT e acknowledge. O core não avança tempo global nem acessa dispositivos diretamente.

## Organização interna

- `architectural_state.rs`: estado arquitetural, latches de interrupção, reset policy e versão de snapshot.
- `alu8.rs`: operações ALU de 8 bits e flags.
- `base_decode.rs`: classificadores e helpers BASE.
- `cb_decode.rs`: CB e indexed-CB operation classifiers/helpers.
- `ed_decode.rs`: helpers ED (IN/OUT, ADC/SBC HL, aliases, modos de interrupção, RRD/RLD e bloco).
- `index_prefix.rs`: classificadores DD/FD e operações IX/IY.
- `lib.rs`: sequenciador, estados suspensos, transações, WAIT, snapshots e integração dos decoders.

A modularização separa classificação/cálculo da execução temporal. Não cria decoders paralelos nem transfere execução para a GUI.

## Estado da cobertura — 27/12/2026

Consulte [matriz Z80](../../docs/z80/Z80_OPCODE_MATRIX_20261225.md) e [plano/estado](../../docs/z80/Z80_COMPLETION_TRACKING_PLAN_20261226.md).

| Espaço | Implemented | Parcial / ausente |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | — |
| ED | 78 | 178 undefined/reserved fail-closed |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | — |
| FDCB | 256 | — |

ED: PR #2155 MERGED; o conjunto positivo de 78, complemento de 178 `EXPECTED_UNSUPPORTED`, `ed_other` vazio e fault persistente sem efeitos de memória/I/O estão validados. A matriz de 92 sequências de prefixo mantém 12 regressões combinadas PENDING. Não implementar encodings undefined/reserved por analogia.

## Contratos e limites

- ZiLOG UM008011-0816 é autoridade para instruções documentadas e timing.
- V1 é referência comportamental apenas; sua arquitetura não é importada nem compilada.
- E7 está CLOSED somente para o perfil de software `SMS1_NTSC_JAPAN`; WZ/Q e flags não documentadas permanecem UNKNOWN fora da evidência delimitada.
- RESET V2 usa snapshot CPU schema v48; reset é retomável e dura três T-states.
- IM0/IM1/IM2 existem no core genérico; SMS1 permanece IM1-only pela autorização do dispositivo.
- WAIT, sample/commit, identidade owner/generation, snapshot e replay permanecem contratos do backend.
- Sem JIT, timing hacks, frame skipping ou ciclos globais controlados pela GUI.

Nenhuma contagem desta matriz equivale a ZEXDOC/ZEXALL aprovado, gameplay ou compatibilidade comercial.


## E8 — conformance ROM harness

Dois testes `#[ignore]` executam ZEXDOC v0.21 e ZEXALL v0.21 em Release, verificam SHA-1, 79 grupos CRC e SCF/CCF counts. São CPU-only e usam o SDSC debug console; não validam VDP/runtime SMS. As ROMs GPL-2.0 são externas e nunca devem ser versionadas. Veja `docs/testing/EXTERNAL_SMS_DIAGNOSTICS.md` para os hashes e comandos. E8 permanece NOT RUN até os binários locais serem fornecidos.

# ADR — identidade física estruturada do hardware SMS

**Status:** ACCEPTED BY OWNER — alternativa C aprovada em 2026-12-16; implementação condicionada aos gates aplicáveis
**Data:** 2026-12-17 UTC
**Baseline:** `main` em `2712fd95dee0e5778efab73a9c4242a08306dcd4`
**Escopo:** identidade de placa, ASIC de I/O, VDP e perfil de vídeo para admissão BUS-A07
**Relacionados:** ADR BUS-A07 Active Context Authority; R4 SMS1 Operation Boundary Evidence Matrix; R5 SMS1 Supported Scope; BUS-A07 active SMS context authority audit

> Esta ADR não cria registros de produção e não libera `IoRead`/`IoWrite`. Até implementação, `DeviceRevision::Unknown` continua bloqueando e o registry BUS-A07 de produção permanece vazio.

## 1. Contexto

A ADR BUS-A07 aceita `sun-device-contracts` como autoridade única de admissão I/O e exige correspondência exata de profile, software model, hardware, operação, porta e evidência. A PR #1794 integrou owner/generation ao token e vinculou a resolução ao contexto SMS ativo.

O contrato atual de hardware, porém, representa somente `DeviceIdentity { family, revision }`. Isso não distingue de forma inequívoca:
- número de peça do VDP;
- número de peça do ASIC/gate array responsável por decode de I/O;
- número/revisão da placa;
- revisão interna do silício;
- região e padrão de vídeo/clock.

Um número de peça não é uma revisão de silício. Não codificar um número de peça como `DeviceRevision::Exact(n)` por conveniência.

## 2. Evidência disponível

### 2.1 FACT

1. A documentação técnica SMS Power distingue os VDPs Sega `315-5124` e `315-5246` como variantes físicas diferentes. A mesma documentação registra exceções à associação simples entre geração comercial da consola e variante do VDP; portanto, “SMS1” ou “SMS2” isoladamente não prova o chip instalado.
2. O service manual do Master System Export PAL VA1 documenta a placa `171-5534 VA1`, com VDP `315-5124` (IC5) e ASIC de I/O `315-5216` (IC4), admitindo também `315-5204` como alternativa documentada para IC4.
3. A matriz R4 do projeto mantém separadas as identidades de board, I/O ASIC, VDP, CPU, região/padrão de vídeo, clock e estado de BIOS. Ela proíbe inferir equivalência de decode/edge apenas a partir do nome comercial da consola.
4. A validação física de hardware não faz parte do plano atual. A evidência N02 usada neste escopo é documental, de comparadores software e fixtures sintéticas; não representa medição em placa física.

### 2.2 OBSERVATION

A matriz R4 registra para uma população japonesa SMS1 a observação de placa `171-5541` com referências a `315-5297`, `315-5124` e YM2413. Essa linha é OBSERVATION derivada de inventário documental, não uma tabela oficial completa de produção nem uma prova de população por serial range.

A disposição R5 usa `315-5124` como VDP do escopo documental SMS1, mas declara que a revisão física completa da placa/ASIC não foi determinada.

### 2.3 UNKNOWN

Permanecem UNKNOWN:
- população completa e intervalos de serial para cada combinação de board/ASIC/VDP;
- revisão física exata de cada placa SMS1 Japan candidata;
- se as variantes de ASIC de I/O listadas são equivalentes para cada decode/alias de porta N02;
- revisões internas do silício e quaisquer diferenças de edge/WAIT/sub-T-state;
- clock source e fase física específicos de cada combinação, salvo onde um documento primário os fixe.

## 3. Problema de modelagem

O modelo atual não consegue expressar simultaneamente, sem ambiguidade, por exemplo:

- board `171-5534 VA1`;
- I/O ASIC `315-5216` ou `315-5204`;
- VDP `315-5124`;
- revisão interna do silício UNKNOWN;
- perfil PAL Export.

Também não consegue distinguir uma observação sobre a população de uma placa de um FACT que fixa uma peça em um board/serial range.

Não resolver isso:
- usando `sms1` como sinônimo de `315-5124`;
- convertendo UNKNOWN em `Exact(1)`;
- usando um wildcard de revisão;
- usando maioria entre emuladores como prova de hardware;
- inferindo que o ASIC de I/O não afeta a operação apenas porque o VDP é o mesmo.

## 4. Decisão proposta

Introduzir um tipo neutro e estruturado em `sun-device-contracts`, denominado provisoriamente `SmsHardwareProfileIdentity`, separado de `SoftwareDeviceModelIdentity`.

O tipo deverá representar, no mínimo:

| Campo | Semântica | Exemplo documental |
|---|---|---|
| `board_part_number` | número de peça da placa | `171-5534` |
| `board_revision` | revisão impressa/identificada da placa | `VA1` |
| `silicon_revision` | revisão interna do silício, independente do part number | UNKNOWN até evidência específica |
| `io_asic_part_number` | ASIC/gate array de decode de I/O | `315-5216`, `315-5204`, `315-5297` |
| `vdp_part_number` | variante física do VDP | `315-5124`, `315-5246` |
| `cpu_part_number` | identidade da CPU, quando relevante | `Z80A` |
| `region_video_standard` | região e PAL/NTSC | `Export/PAL`, `Japan/NTSC` |
| `clock_profile` | fonte/configuração documentada ou UNKNOWN | sem inferência |
| `bios_state` | presente/ausente/UNKNOWN | estado explícito |
| `field_evidence` | classe e referência de evidência por campo | FACT/OBSERVATION/HYPOTHESIS/UNKNOWN |

Os campos podem usar tipos genéricos reutilizáveis em vez de strings livres, desde que preservem o número de peça literal e a revisão separadamente.

### 4.1 Regras de admissão

1. A resolução compara literalmente os campos exigidos pelo contrato da operação. Não normaliza, faz fallback ou aceita wildcard.
2. Cada operação declara quais dimensões físicas são relevantes para sua compatibilidade. Para decode de portas PSG/VDP, a proposta inicial exige VDP e I/O ASIC identificados; board/revisão e região também são exigidos quando a evidência ou contrato os vincular.
3. Campo relevante UNKNOWN, evidência HYPOTHESIS ou evidência sem revisão Accepted bloqueia a resolução.
4. Campo irrelevante para uma operação só pode ser omitido se o contrato dessa operação justificar explicitamente a irrelevância. Omissão não significa wildcard.
5. Número de peça não prova revisão interna de silício. Se a revisão interna continuar UNKNOWN, ela permanece UNKNOWN; a decisão sobre sua relevância deve ser explícita e operation-local.
6. Evidência de comparador software/fixture continua OBSERVATION sobre o comportamento software-visible, não FACT sobre uma placa física.
7. Nenhuma alteração define edge física, T3, `/WR`, latch edge, WAIT interno, clock ratio, phase, epoch ou microtiming.

### 4.2 Aplicação inicial proposta

- **Export PAL VA1:** pode ser um perfil documental exato para iniciar a modelagem, pois existe service manual para board `171-5534 VA1`, VDP `315-5124` e ASIC `315-5216`/`315-5204`. A alternativa de ASIC deve permanecer separada; não fundir os dois sem evidência de equivalência para a operação.
- **SMS1 Japan:** permanece perfil distinto. A observação de board `171-5541` e componentes associados não basta para transformar a população inteira em FACT nem para assumir um único ASIC.
- Não habilitar produção para nenhum dos perfis nesta ADR. A seleção apenas define como a identidade deverá ser expressa e revisada.

## 5. Alternativas consideradas

| Alternativa | Disposição | Motivo |
|---|---|---|
| A — manter `DeviceIdentity { family, revision }` e usar `Exact(n)` para part numbers | Rejeitada | Confunde número de peça, revisão de placa e revisão interna do silício. |
| B — usar apenas `ProfileIdentity` textual, por exemplo `sms1-japan` | Rejeitada | A documentação registra exceções entre modelo comercial e VDP instalado; não distingue I/O ASICs. |
| C — identidade física estruturada e evidência por campo | **Recomendada** | Mantém part numbers, board revision, região e UNKNOWNs distintos; permite contratos operation-local sem wildcard. |

## 6. Consequências

### Positivas
- Elimina a ambiguidade entre número de peça e revisão.
- Evita tratar SMS1/SMS2 como substituto de identidade física.
- Permite que PSG e VDP declarem dependências físicas específicas por operação.
- Preserva FACT/OBSERVATION/HYPOTHESIS/UNKNOWN por campo.
- Mantém o registry vazio até haver um perfil e evidência exatos.

### Custos
- Exige novo tipo neutro e migração do selector BUS-A07.
- Exige atualizar `SmsMachineContext` e fixtures para carregar identidade estruturada.
- Exige revisar cada operação N02 para definir seu conjunto de campos relevantes.
- Exige separar perfis Export PAL VA1 e Japan SMS1, sem inferir equivalência.

### Não objetivos
- Não adicionar registros de produção.
- Não liberar PSG/VDP writes ou reads.
- Não iniciar testes físicos, ROM/gameplay ou campanhas externas.
- Não alterar CHRONOS, A(E), W, deadlines ou scheduler.
- Não preencher clocks, ratios, fases, epochs, edges ou microtiming UNKNOWN.

## 7. Critérios de aceitação

- [x] Responsável aceita explicitamente a alternativa C (aprovação explícita em 2026-12-16).
- [ ] `sun-device-contracts` representa part number, board revision e silicon revision separadamente.
- [ ] O selector BUS-A07 preserva a identidade estruturada e a evidência por campo.
- [ ] Contexto SMS é construído a partir de um perfil estruturado imutável.
- [ ] Operações N02 declaram explicitamente os campos físicos que exigem.
- [ ] UNKNOWN em campo exigido bloqueia antes de T1 e sem mutação.
- [ ] Testes cobrem 315-5124 versus 315-5246, 315-5216 versus 315-5204, board/profile mismatch e UNKNOWN.
- [ ] Registry de produção continua vazio até revisão de evidência e decisão explícita de liberação.
- [ ] Checks aplicáveis PASS no HEAD exato; SKIPPED não conta como PASS.

## 8. Estado após esta proposta

**Esta ADR foi ACEITA pelo responsável (alternativa C).** A aceitação autoriza a implementação do modelo estruturado, mas não libera operações de I/O. Até implementação validada e revisão operation-local:
- `DeviceRevision::Unknown` continua bloqueando;
- registry BUS-A07 de produção permanece vazio;
- production `IoRead`/`IoWrite` continuam `BlockUnresolved`;
- PSG N02 permanece test-only; VDP separado;
- G2 permanece PARTIAL/OPEN; G3 em andamento; G4–G7 NOT RUN;
- nenhuma ROM/gameplay/captura física ou externa será executada por esta proposta.

## 9. Referências

- [SMS Power — SMS1/SMS2 VDPs](https://www.smspower.org/Development/SMS1SMS2VDPs)
- [SMS Power — Sega Master System Service Manual](https://www.smspower.org/Development/SegaMasterSystemServiceManual)
- [SMS Power — SMS Official Docs](https://www.smspower.org/Development/SMSOfficialDocs)
- `docs/temporal-core/R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md`
- `docs/temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md`
- `docs/temporal-core/R5_SMS1_SUPPORTED_SCOPE_20261214.md`
- `docs/temporal-core/BUS_A07_ACTIVE_SMS_CONTEXT_AUTHORITY_AUDIT_20261216.md`

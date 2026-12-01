# Z80 V2 — fatia M1 + LD A,n + LD (HL),A sob CHRONOS

**Branch:** `feat/sun-v2-z80-chronos-m1-nop-20261201`
**Crates:** `SUN-V2/crates/z80-core`, `SUN-V2/crates/bus-core` e `SUN-V2/crates/z80-bus-adapter`
**Status:** fatia técnica publicada pela PR #1368 (merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`); integração tipada CPU–ledger e adapter transacional implementados. Barramento/máquina SMS runtime ainda não implementados.

## 1. Objetivo

Demonstrar o ownership temporal aprovado em R5 em uma sequência mínima de CPU e barramento: o Z80 expõe sua próxima obrigação; CHRONOS concede avanço local; o ledger do barramento emite observações tipadas nos pontos documentados. A CPU não calcula nem avança o tempo comum.

O Z80 não depende de `sun-chronos-time` e não possui domínio de clock, agenda ou scheduler. A ligação temporal é responsabilidade do futuro coordenador/adaptador CHRONOS. A CPU mantém apenas a fase da microsequência e a identidade lógica da operação.

## 2. Comportamento implementado

### M1 opcode fetch

- Transação M1 com ID estável e chave completa owner/ID/generation.
- Fases explícitas T1, T2, Tw, T3 e T4.
- WAIT observado em T2 e em cada Tw.
- Opcode amostrado uma vez em T3.
- Refresh I:R' exposto em T4.
- Incremento dos sete bits inferiores de R, preservando o bit 7.
- PC e R atualizados ao concluir T4.

### Leitura imediata — LD A,n (0x3E)

- Nova transação de leitura de memória, com ID diferente do M1.
- Fases T1, T2, Tw e T3; MREQ/RD ativos em T2/Tw/T3.
- WAIT observado em T2 e em cada Tw.
- Byte imediato amostrado em T3; A recebe o byte e PC avança nesse marco.
- Fronteira da instrução emitida após a leitura.

### Escrita de memória — LD (HL),A (0x77)

- Usa HL como endereço e A como payload, sem alterar os registradores.
- M-cycle de escrita T1/T2/Tw/T3, com MREQ e WR ativos em T2/Tw/T3.
- WAIT externo/fixture observado em T2 e cada Tw; TW automático permanece separado.
- WR permanece ativo durante T3; o adaptador aplica o efeito no marco WR deactivation e recebe do ledger um `CommitReceipt`.
- A CPU só conclui o M-cycle ao consumir receipt com a chave/geração, marker e fronteira esperados.
- Snapshot CPU em T3 + snapshot do ledger após commit permitem restore/retry sem reaplicar o efeito.

NOP (0x00) continua suportado como instrução sem ciclo de operando.

## 3. Integração CPU–ledger

`Z80TStateInput` não aceita booleano WAIT nem byte cru:

- `WaitObservation` é emitido por `PendingBusTransaction::record_wait_sample` após validação de chave, sequência, origem e fronteira.
- `BusSample` é emitido por `PendingBusTransaction::sample` após registro do marker e valor capturado.
- Os campos dos tokens são privados. O Z80 valida owner/ID/generation, origem WAIT permitida, fronteira T2/Tw, marker e fronteira do sample.
- WAIT externo e WAIT de fixture são fontes identificadas no ledger; TW automático permanece em API separada.
- O contador/histórico WAIT foi removido do estado da CPU. Snapshot do Z80 preserva microsequência; snapshot do ledger preserva WAIT, samples e commits. A CPU consome o receipt de commit antes de encerrar LD (HL),A.

O crate `sun-z80-bus-adapter` admite as ações M1/leitura/escrita, cria e mantém um ledger por M-cycle, emite os tokens e oferece complete/cancel/snapshot/restore. O chamador ainda controla a integração com o dispositivo, concede tempo, entrega tokens ao Z80 e compõe os snapshots CPU+adapter. É um adapter transacional, não um barramento SMS completo.

## 4. Evidência e limites

- **FACT — R1/Zilog:** M1 opcode fetch é amostrado na borda de subida em T3; WAIT externo é amostrado na borda de descida durante T2 e cada Tw subsequente.
- **INFERENCE — R1:** leitura padrão não-M1 usa T3 como fronteira de amostragem; não extrapolar para ciclos especiais ou perfis não conformes.
- **FACT — baseline V1 no SHA congelado:** `native/z80_cpu/src/m1.rs` modela fases M1, refresh em T4, WAIT e sample de opcode em T3.
- **OBSERVATION — V2:** a CPU consome tokens tipados emitidos pelo ledger e rejeita chaves, gerações, markers e fronteiras incompatíveis.
- **LIMITAÇÃO:** o adapter transacional existe; ainda faltam mapa/decode SMS, integração com dispositivos e snapshot composto CPU+adapter.
- **LIMITAÇÃO:** não há validação elétrica SMS, fonte física de WAIT, jogos, IRQ/NMI, snapshot composto ou frame pacing.

## 5. Validação

CI da PR #1368: run [#46552335496](https://github.com/leonardo201800478/SUN/actions/runs/46552335496), HEAD validado `97a87c2c67935b7c12fca75fc104720013c060fc`. Rust workspace regression, Rust quality, workflow validation, R2 independente Linux, R2 Python Windows, change impact e higiene documental = PASS. O job Z80 focused legado, VDP, PSG, YM2413, R3, frame pacing e desktop = SKIPPED; SKIPPED não é PASS. O workspace Rust executou fmt, Clippy e testes dos crates V2. CI pós-merge #46561137759 no merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1` = SUCCESS nos jobs aplicáveis; VDP/PSG/YM2413/R3/frame pacing/desktop/input e Z80 focused legado = SKIPPED.

## 6. Próximos passos

1. Integrar `sun-z80-bus-adapter` à SMS temporal machine, incluindo decode de endereço, ciclo de vida e snapshot composto CPU+adapter.
2. Adicionar testes de geração obsoleta e replay composto CPU+adapter no caminho integrado.
3. Comparar traces com R1 e baseline V1 congelada.
4. Só então expandir I/O, ciclos internos, HALT e IRQ/NMI.

Nenhum resultado desta fatia equivale a PASS de compatibilidade SMS, precisão elétrica, performance ou frame pacing.

## 7. Registro de publicação

A PR #1368 foi merged em 01/12/2026, merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`. A validação acima está vinculada ao HEAD da PR antes do merge; não equivale a uma CI executada no merge commit.

A fatia publicada comprova a integração técnica inicial CHRONOS/Z80, mas não conclui a primeira máquina SMS vertical (Gate F2). Não declara compatibilidade de ROM, precisão elétrica, IRQ/NMI, VDP/PSG, performance ou frame pacing.

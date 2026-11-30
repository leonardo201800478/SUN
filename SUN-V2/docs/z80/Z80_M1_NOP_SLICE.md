# Z80 V2 — fatia M1 + LD A,n sob CHRONOS

**Branch:** `feat/sun-v2-z80-chronos-m1-nop-20261201`
**Base de código:** HEAD da PR #1366, `fb1e0ba61a0afacc03b2be66c4b7c6bb658f6032`
**Crate:** `SUN-V2/crates/z80-core`
**Status:** implementação incremental; CI #46533577168 PASS no SHA `f9debeb5922d5ddfdf02fd3df9c1651f7e38f8c6` para a versão M1/NOP. A extensão LD A,n está em validação no próximo SHA.

## 1. Objetivo

Demonstrar o ownership temporal aprovado em R5 em uma sequência mínima de CPU e barramento: o Z80 expõe sua próxima obrigação; CHRONOS concede avanço local; o adaptador de barramento fornece WAIT ou dado nos pontos documentados. A CPU não calcula nem avança o tempo comum.

O crate não depende de `sun-chronos-time`: a API desse crate fornece primitivas de conversão/domínio, mas não o coordenador/grant. O Z80 não deve possuir domínio de clock. A ligação temporal é responsabilidade do coordenador/adaptador CHRONOS, quando seu contrato mínimo estiver implementado.

## 2. Comportamento implementado

### M1 opcode fetch

- Transação M1 com identidade estável.
- Fases explícitas T1, T2, Tw, T3 e T4.
- WAIT amostrado em T2 e em cada Tw.
- Opcode amostrado uma vez em T3 e validado pelo ID da transação.
- Refresh I:R' exposto em T4.
- Incremento dos sete bits inferiores de R, preservando o bit 7.
- PC e R atualizados ao concluir T4.

### Leitura imediata — LD A,n (0x3E)

- Nova transação de leitura de memória, com ID diferente do M1.
- Fases T1, T2, Tw e T3; MREQ/RD ativos em T2/Tw/T3.
- WAIT amostrado em T2 e em cada Tw.
- Byte imediato amostrado em T3, com identidade de transação validada.
- A recebe o byte e PC avança somente no ponto de amostragem.
- Fronteira da instrução emitida após a leitura.

NOP (0x00) continua suportado como instrução sem ciclo de operando.

## 3. Evidência e limites

- **FACT — R1:** M1 opcode fetch é amostrado na borda de subida em T3; WAIT externo é amostrado na borda de descida durante T2 e cada Tw subsequente.
- **INFERENCE — R1:** leitura de memória padrão não-M1 usa T3 como fronteira de amostragem, inferida da Figura 6 e da indicação de MREQ/RD; não extrapolar para ciclos especiais ou perfis não conformes.
- **FACT — baseline V1 no SHA congelado:** `native/z80_cpu/src/m1.rs` modela fases M1, refresh em T4, WAIT e sample de opcode em T3.
- **OBSERVATION — V2:** a CPU expõe transações identificadas e retoma a fase somente após cada concessão local e resposta válida.
- **LIMITAÇÃO:** não existe ainda crate de barramento, transação pendente composta ou coordenador CHRONOS; o adaptador de teste fornece WAIT/dado diretamente.
- **LIMITAÇÃO:** leitura não-M1 usa a fronteira T3 como INFERENCE R1. Não há validação de barramento elétrico SMS, fonte física de WAIT, jogos, IRQ/NMI, snapshot composto ou frame pacing.

## 4. Testes adicionados

1. M1 sem WAIT: fetch, sample, refresh, incremento PC/R e fronteira NOP.
2. WAIT M1: identidade constante durante T2/Tw e retomada em T3.
3. LD A,n: M1 seguido de leitura T1/T2/T3; valor A e PC corretos.
4. WAIT na leitura: identidade estável e snapshot/restore no meio de Tw.
5. Amostra de memória ausente ou com ID incorreto: rejeição sem mutação.
6. Entrada fora da fase, snapshot inconsistente e opcode não suportado: rejeição explícita.

## 5. Validação

- **SHA `f9debeb5922d5ddfdf02fd3df9c1651f7e38f8c6`:** CI #46533577168 SUCCESS; fmt, Clippy, testes isolados SUN V2, testes workspace legado, ThinLTO e higiene documental PASS.
- **SHA `4dec00ee00911655f41d7e9eb9695ebc375282f8` — CI #46537611493: PASS.** Rust fmt/Clippy, testes isolados SUN V2, workspace unit/integration, ThinLTO, Clippy/testes de observability runtime, actionlint e higiene documental passaram. R2 Python: 258/258 Linux e 258/258 Windows, zero falhas/erros, mutation PASS e worktree CLEAN.
- Jobs específicos Z80 V1, R2/R3, VDP, PSG e Windows permaneceram SKIPPED; não contam como PASS.

## 6. Próximos passos

1. CI #46537611493 passou para a fatia e para a validação diferencial de relógio.
2. O contrato do adaptador está documentado em [Z80_BUS_ADAPTER_CONTRACT.md](Z80_BUS_ADAPTER_CONTRACT.md); ainda não está implementado.
3. O ledger isolado existe em sun-bus-core; integrar TransactionKey/observações e refatorar WAIT/amostra para o ownership do adaptador.
4. Implementar escrita de memória com commit separado e exactly-once, usando a fronteira WR documentada e mantendo a borda interna de latch do destino como específica/UNKNOWN quando não comprovada.
5. Implementar ciclos internos somente quando houver cenário discriminante; depois snapshot composto, HALT e IRQ/NMI.

Nenhum resultado desta fatia equivale a PASS de compatibilidade SMS, precisão elétrica, performance ou frame pacing.

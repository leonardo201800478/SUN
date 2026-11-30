# Z80 V2 — primeira fatia M1/NOP sob CHRONOS

**Branch:** `feat/sun-v2-z80-chronos-m1-nop-20261201`  
**Base de código:** HEAD da PR #1366, `fb1e0ba61a0afacc03b2be66c4b7c6bb658f6032`  
**Crate:** `SUN-V2/crates/z80-core`  
**Status:** implementação inicial em branch dependente; ainda não integrada nem validada por CI.

## 1. Objetivo do corte

Demonstrar o ownership temporal aprovado em R5 em um caminho executável mínimo: o Z80 expõe sua próxima obrigação; CHRONOS concede o avanço local; o barramento fornece apenas os sinais/dados nos pontos de observação definidos. A CPU não calcula nem avança o tempo comum.

O crate não depende ainda de `sun-chronos-time`: a API atual desse crate fornece primitivas de conversão/domínio, mas não existe contrato executável do coordenador que deva ser acoplado à CPU. A ligação será feita pelo adaptador/coordenador quando esse contrato existir, sem colocar relógio ou domínio temporal dentro do Z80.

## 2. Comportamento implementado

- Início de uma transação M1 com identidade estável.
- Fases explícitas T1, T2, Tw, T3 e T4.
- WAIT amostrado somente em T2 e em cada Tw.
- Opcode fornecido uma única vez no ponto de amostragem T3 e validado pela identidade da transação.
- Endereço de refresh I:R' exposto em T4.
- Incremento dos sete bits inferiores de R, preservando o bit 7.
- Incremento de PC e commit de R ao concluir T4.
- Fronteira de instrução explícita após NOP (0x00).
- Snapshot/restore do microestado M1, com validação de endereço, identidade, refresh, fase e presença do opcode.

## 3. Relação com os contratos e evidências

- **FACT — R1:** o contrato temporal define a amostragem de opcode no ponto do M1 aplicável, a observação de WAIT nos pontos de amostragem Z80 e a necessidade de suspensão/retomada sem repetição de efeitos.
- **FACT — baseline V1 no SHA congelado:** `native/z80_cpu/src/m1.rs` possui fases explícitas T1/T2/WAIT/T3/T4, endereço de refresh e validação de amostragem do opcode em T3.
- **OBSERVATION — esta fatia V2:** o adaptador recebe uma ação M1 estável e devolve o sinal WAIT ou o byte amostrado com o mesmo ID. A CPU só altera a fase após a conclusão explícita de um T-state concedido externamente.
- **LIMITAÇÃO:** a fatia não prova forma de onda elétrica SMS, fonte física de WAIT, prioridade causal entre dispositivos, nem equivalência completa com a V1. Não implementa transação de barramento genérica nem commit de escrita.
- **LIMITAÇÃO:** somente NOP é aceito. Qualquer outro opcode termina em erro explícito após concluir o M1; não representa cobertura funcional Z80.

## 4. Testes adicionados

1. M1 sem WAIT: fetch, sample, refresh, incremento de PC/R e fronteira NOP.
2. WAIT estendido: identidade constante durante T2/Tw e retomada em T3.
3. Identidade de sample incorreta e input na fase incorreta: rejeição sem mutação.
4. Snapshot/restore no meio de WAIT.
5. Opcode ainda não implementado: erro explícito, sem fingir execução.

## 5. Próximos passos

1. Executar `cargo fmt --check`, Clippy e testes do workspace quando a branch puder entrar no pipeline autorizado.
2. Adicionar modelo independente de trace para as fases M1 e comparar amostragem/WAIT/refresh.
3. Definir contrato mínimo do adaptador de barramento e do grant local CHRONOS, incluindo transação pendente e sample/commit.
4. Expandir para leitura/escrita de memória e ciclos internos com suspensão/retomada.
5. Só então adicionar HALT e interrupções; snapshots compostos dependem também do barramento e do coordenador.

Nenhum resultado desta fatia equivale a PASS de compatibilidade SMS, precisão elétrica, performance ou frame pacing.

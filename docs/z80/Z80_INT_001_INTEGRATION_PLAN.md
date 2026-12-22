# Z80-INT-001 — plano de integração Z80/CHRONOS/adapter

**Status:** IN PROGRESS — interface proposal; no production code changed by this document.
**Baseline:** `main` SHA `7910c9c93dbae965f3a8b37fb28e4ef2a30eefca`.
**Branch:** `feat/sun-v2-z80-chronos-bridge`.
**Escopo:** primeira integração operacional da fatia existente M1/NOP, LD A,n e LD (HL),A.
**Gate F2:** permanece NOT RUN / BLOCKED.

## 1. Evidência inspecionada

- `sun-chronos-coordinator` fornece `plan_advance` e `validate_outcome`: seleção do menor limite e validação de resultados. Não possui agenda, dispatch, lifecycle de deadlines ou orquestração de dispositivos.
- `sun-chronos-time::ClockDomain` fornece preview/commit exato, preservação de fase e `edge_time_after`, cujo resultado é `RationalInstant`.
- `sun-z80-core` expõe `next_action` e conclusões retomáveis de T-state. A CPU não possui relógio comum nem API de avanço temporal. O escopo executável atual é M1/NOP, LD A,n e LD (HL),A.
- `sun-bus-core` mantém identidade owner/ID/generation, WAIT tipado, amostras e commits.
- `sun-z80-bus-adapter` adapta ações Z80 ao ledger, mas não implementa mapa SMS, memória, dispositivos, clock ou coordenação CHRONOS.
- A API Z80 documenta que erro de protocolo após concessão não autoriza replay do intervalo temporal já consumido.

## 2. Fronteira de dependências proposta

Adicionar uma crate de composição, candidata a nome `sun-z80-chronos-bridge`, dependente de:

- `sun-chronos-time`
- `sun-chronos-coordinator`
- `sun-z80-core`
- `sun-bus-core`
- `sun-z80-bus-adapter`

A dependência é unidirecional: o coordenador CHRONOS não depende de Z80; CPU e adapter não ganham relógio, agenda ou scheduler próprios. A crate nova compõe os componentes existentes e não implementa mapa/decode SMS.

A interface deve permanecer pequena e coarse-grained no nível da máquina. Internamente, a integração pode consumir uma concessão por T-state porque a microsequência Z80 atual expõe essa fronteira e os marcos M1/read/write dependem dela; isso não estabelece política global de evento por T-state para outros dispositivos.

## 3. Regras para concessões

1. Consultar a próxima ação Z80 sem mutação.
2. Determinar o próximo edge local por conversão exata do `ClockDomain`.
3. Solicitar ao coordenador um plano limitado por alvo, safe horizon e obrigações aplicáveis.
4. Nunca avançar além do limite escolhido.
5. Fazer preview e commit do domínio de clock; um preview obsoleto não pode ser reaplicado.
6. Só após alcançar a fronteira, registrar WAIT/sample/commit no adapter e entregar os tokens à CPU.
7. Preservar a mesma chave owner/ID/generation durante toda a transação.
8. Encerrar o ledger somente depois que a CPU consumir o token correspondente.
9. Se uma falha ocorrer depois do commit temporal, não repetir a concessão. O estado deve entrar em falha explícita ou permanecer numa fronteira de commit recuperável sem avançar novamente, conforme o contrato da operação.
10. Retry de efeito de escrita só é permitido se a closure for atômica em caso de erro e o ledger ainda não tiver registrado o commit.

## 4. Resolução temporal e limite de representação

`ClockDomain::edge_time_after` retorna um `RationalInstant`, enquanto o coordenador atual recebe `MachineTime` inteiro. A integração não pode arredondar ou truncar uma borda fracionária para encaixá-la no coordenador.

A implementação inicial deve:
- aceitar apenas edges representáveis exatamente na linha `MachineTime` usada pelo fixture/perfil;
- retornar erro explícito e sem mutação quando o edge tiver parte fracionária não nula;
- testar uma razão sintética que produza edges inteiros (por exemplo, um T-state por três ticks comuns);
- não declarar que essa razão é o clock físico/configuração definitiva do SMS.

A unidade comum e a codificação numérica final permanecem sujeitas ao ADR-0005, provas de perfil e validação da composição. Nenhum valor de fase física será inferido.

## 5. WAIT e barramento

- WAIT de fixture e WAIT externo permanecem identificados separadamente.
- WAIT automático/TW não será inventado nem introduzido para os opcodes atuais.
- WAIT externo pode ser exercitado como entrada tipada sintética; isso não prova que o cartridge port SMS esteja fisicamente conectado a WAIT.
- A leitura fornece valor ao ledger somente na fronteira declarada.
- A escrita aplica efeito por `commit_write` na fronteira WR declarada; o mesmo efeito não pode ser aplicado duas vezes.
- Não adicionar mapa, RAM, ROM, cartridge, I/O ou VDP nesta tarefa.

## 6. Testes discriminantes previstos

1. Progressão M1/NOP sob concessões CHRONOS, sem avanço independente da CPU.
2. LD A,n: sample de memória no marco declarado e retomada correta.
3. LD (HL),A: commit exactly-once na desativação de WR.
4. WAIT T2/Tw com source e boundary tipados; suspensão e retomada.
5. Safe horizon antes do próximo edge: nenhum T-state consumido e nenhum avanço além do limite.
6. Endpoint com obrigação pendente: `StoppedAt(T)`, nunca `Reached(T)`; após resolução, replanejamento pode confirmar conclusão.
7. Retry idempotente, token de grant obsoleto e owner/ID/generation incompatível.
8. Edge racional não integral: rejeição explícita, sem arredondamento nem mutação.
9. Erro após concessão: máquina não repete o intervalo já consumido.

Snapshot composto, agenda de deadlines, IRQ/NMI, I/O, memória/cartucho SMS, VDP e PSG ficam fora do escopo e não serão declarados concluídos.

## 7. Sequência de execução

- **INT-001A — interface e invariantes:** fechar a interface mínima de concessão/consumo e o tratamento de erro após avanço temporal.
- **INT-001B — fatia M1/NOP:** conectar a primeira ação e validar limites/monotonicidade.
- **INT-001C — leitura/escrita:** integrar os tokens de sample e commit do adapter.
- **INT-001D — WAIT e retry:** cobrir suspensão/retomada e idempotência.
- **INT-001E — revisão e validação:** fmt, Clippy, testes do workspace, diff integral e CI vinculada ao SHA.

Cada etapa deve ser pequena e manter os estados PASS limitados à evidência executada. Se a inspeção revelar insuficiência normativa, interromper e registrar BLOCKED em vez de inventar semântica.


## 8. Implementação inicial publicada na branch (2026-12-01)

A crate `sun-z80-chronos-bridge` foi criada em `SUN-V2/crates/z80-chronos-bridge/` e adicionada ao workspace e lockfile.

**PR:** #1377. O SHA de validação é mantido no registro operacional `SUN-V2/WORK_STATE.md`.

### Interface implementada

- `Z80ChronosBridge::grant_next_tstate(safe_horizon)`: planeja um passo até a próxima borda local, usando `plan_advance`/ `validate_outcome`; só concede quando a borda é representável exatamente em `MachineTime`.
- `GrantDecision::StoppedAtHorizon`: pode avançar o tempo comum até um safe horizon anterior à borda sem consumir ciclo local nem alterar a continuação Z80.
- `GrantDecision::Granted(TStateGrant)`: token compacto e opaco, com ID monotônico, instante, ação Z80 e identidade transacional; o `AdvancePlan` fica retido privadamente na bridge, não no enum público.
- `complete_grant`: consome a continuação uma única vez; somente depois do consumo bem-sucedido valida `AdvanceOutcome::Reached`. Erro Z80 após concessão torna a bridge terminal (`Faulted`) para impedir replay do intervalo.
- `record_wait_sample`, `sample_read`, `commit_write`: registram WAIT, sample e commit no adapter apenas no marco declarado da ação atual.
- A identidade owner/generation da CPU e do adapter é verificada uma única vez, antes do primeiro uso, fora do hot path de T-state; os campos são imutáveis pela bridge.
- A bridge não implementa `Clone`, evitando duplicar uma máquina com grant/transação pendente e permitir dois consumidores do mesmo estado causal.
- O plano de avanço fica em `pending_plan` privado da bridge para não inflar o tamanho do enum de decisão/grant.

### Cobertura adicionada (CI PASS)

1. M1/NOP sob quatro concessões CHRONOS exatas e sample do adapter.
2. Safe horizon anterior à próxima borda, sem consumo de T-state, seguido de retomada.
3. Rejeição de borda racional fracionária sem mutação.
4. Segunda concessão bloqueada enquanto existe grant pendente.
5. Falha de protocolo após avanço torna a bridge terminal e impede replay.
6. LD A,n com leitura de memória amostrada pelo adapter.
7. LD (HL),A com commit de efeito exactly-once, incluindo retry idempotente.
8. WAIT externo assertado em T2 e liberado em Tw, preservando a mesma identidade.
9. Owner/generation incompatíveis são rejeitados.
10. Reutilização de grant consumido é rejeitada.

### Limites explícitos

- O clock usado nos testes é sintético (1 T-state por 3 ticks comuns); não representa uma declaração de clock físico SMS.
- A bridge inicial só aceita bordas inteiras em `MachineTime`; bordas fracionárias retornam erro explícito.
- A API atual recebe apenas safe horizon; ainda não despacha deadlines, resolve fronteiras externas/causais nem implementa agenda.
- Não há mapa SMS, RAM/cartucho real, I/O, VDP, PSG, IRQ/NMI ou snapshot composto.
- O host não recebe autoridade sobre o relógio; esta crate é backend Rust.
- Os testes escritos não são PASS até a CI executar no SHA final.

**Estado:** INT-001A interface inicial implementada; INT-001B M1/NOP e parte de INT-001C read/write implementados; INT-001D WAIT tem cobertura inicial sintética. CI #46577009881 PASS no SHA `a2e958a550dc983e29515cd16e00d90ef82f0786`: fmt, Clippy, testes do workspace e build Release Linux/Windows; Windows tooling, isolamento V1 e higiene documental PASS. R2/R3 e workflow lint ficaram SKIPPED. Nenhum gate F2 ou compatibilidade SMS é declarado concluído.

# ADR-0008 — política semântica de tempo virtual exato

- **Status:** ACCEPTED FOR R5 CLOSEOUT — CONCRETE REPRESENTATION DEFERRED.
- **Date:** 2026-12-14.
- **Gate:** R5.
- **Baseline:** R1 v0.3.22 / R2 v0.3.22.
- **Scope:** semântica temporal; representação concreta permanece aberta.

> Esta ADR atualiza a proposta histórica de ADR-0005 para a baseline vigente. A política semântica é adotada no fechamento R5; tipo concreto e otimizações permanecem adiados. Não herda automaticamente o aceite histórico de 30/11 e não autoriza produção antes da aprovação formal de R5.

## Contexto

R1 exige monotonicidade, conversões exatas para razões declaradas pelo perfil, preservação de resto/fase residual, overflow explícito e ausência de ponto flutuante como verdade temporal. R2 usa aritmética exata como referência, mas não seleciona a representação eficiente do runtime Rust.

## Decisão semântica proposta

1. Contadores locais inteiros por domínio de clock.
2. Razões de conversão racionais exatas, definidas pelo perfil.
3. Preservação de resto/fase residual em conversões e avanços particionados.
4. Coordenada comum para comparações causais entre domínios.
5. Aritmética checked nas operações que podem exceder o intervalo representável.
6. Overflow, razão inválida ou conversão não representável geram erro explícito antes de mutação; nunca wrap ou saturação silenciosa.
7. Ponto flutuante pode ser usado para apresentação/telemetria, nunca como verdade temporal.
8. Frequência nominal, fase inicial, reset phase e incerteza são campos distintos. Relação de frequência não prova fase física.

## Decisões concretas adiadas

Não selecionar nesta ADR:
- `u64`, `u128` ou base comum de ticks;
- `RationalInstant` ou racional no hot path;
- frequência-base, epoch ou fase física;
- estrutura de agenda ou política de armazenamento de resíduos.

A escolha concreta exige:
- bounds de sessão e prova de overflow;
- conservação de fase e chunk invariance;
- razões válidas por perfil SMS;
- custo de conversão/comparação no hot path;
- serialização canônica e restore/replay;
- equivalência com o modelo independente R2;
- benchmark representativo após existir runtime integrado.

## Consequências

A política semântica pode permanecer estável sem antecipar uma codificação numérica inadequada. Os modelos Python descartáveis não provam overflow de tipos finitos Rust. Fase física UNKNOWN permanece UNKNOWN.

## Verificação pós-R5

Após autorização R5, criar protótipo aritmético descartável, separado de produção, com propriedades de monotonicidade, chunk invariance, conversão exata, limites/overflow, perfis e serialização. Selecionar tipos concretos somente após comparação diferencial com R2, prova de bounds e benchmark no ambiente-alvo.

**Decisão:** ACCEPTED FOR R5 CLOSEOUT — inteiros locais, conversões exatas, resto/fase preservados, coordenada comum e erros checked; tipo concreto adiado.
**R5:** IN PROGRESS — NOT APPROVED até revisão independente e aprovação formal.
**Production CHRONOS/V2:** NOT AUTHORIZED.

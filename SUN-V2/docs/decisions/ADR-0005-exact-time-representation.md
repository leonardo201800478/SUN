# ADR-0005 — política de representação exata do tempo virtual

> **Estado vigente após reset de governança de 04/12/2026:** esta ADR permanece como proposta/decisão histórica de 30/11/2026, mas não é aprovação arquitetural vigente de R5. **R1 v0.3.22 está APROVADA** no closeout vigente; a aceitação histórica aqui registrada foi avaliada contra R1 v0.3.18 e precisa ser reavaliada contra a baseline atual antes de ser ratificada novamente. R5 permanece **NÃO APROVADA** e não autoriza implementação de produção.

- **Status histórico:** ACCEPTED BY OWNER em 30/11/2026 para a política semântica; não constitui aprovação vigente após reset de governança de 04/12/2026.
- **Data:** 2026-11-30.
- **Contexto:** SUN V2 / CHRONOS.
- **Decisores:** responsável pelo projeto SUN V2.
- **Gate:** R5; nenhum tipo/runtime de produção autorizado por este rascunho.

## Contexto

R1 v0.3.18 exige tempo monotônico, conversões exatas para as razões declaradas pelo perfil, preservação de resto/fase residual, overflow explícito e ausência de ponto flutuante como verdade temporal. R1 deliberadamente não escolhe `u64`, `u128`, racional ou composição.

O oráculo R2 usa aritmética exata como modelo de referência, mas não determina a representação eficiente do runtime Rust. R3 comparou mecanismos de coordenação, não fechou uma prova completa da representação numérica de produção.

## Decisão proposta

Congelar a **política semântica**, aceita explicitamente pelo responsável em 30/11/2026, mantendo a codificação concreta sujeita a prova:

1. Contadores locais inteiros por domínio de clock.
2. Razões de conversão racionais exatas, definidas pelo perfil.
3. Resíduo/fase residual preservado entre conversões e avanços particionados.
4. Coordenada temporal comum para comparações causais entre domínios.
5. Aritmética checked em todas as operações que podem exceder o intervalo representável.
6. Overflow, razão inválida ou conversão não representável produzem erro explícito; nunca wrap ou saturação silenciosa.
7. Ponto flutuante pode ser usado para apresentação/telemetria, nunca como fonte de verdade temporal.
8. Frequência nominal, fase inicial, reset phase e incerteza são campos distintos. Relação de frequência não prova fase física.

## Codificação concreta ainda não decidida

As alternativas abaixo permanecem em avaliação:

- `u64` ou `u128` em uma base comum de ticks;
- inteiros locais com razão racional e acumulador de resíduo;
- timestamp inteiro amplo com razões racionais por domínio;
- outra composição que prove os mesmos contratos com menor custo.

Não selecionar uma alternativa sem demonstrar:
- intervalo máximo de sessão e margem de overflow;
- custo de conversão e comparação no hot path;
- conservação de fase sob avanço em blocos e particionamento arbitrário permitido;
- compatibilidade entre perfis NTSC/PAL e razões efetivamente declaradas;
- serialização canônica e restore/replay;
- ausência de deriva em sessões longas;
- equivalência contra o modelo independente R2.

## Consequências

- A semântica exata fica estável sem antecipar uma estrutura numérica inadequada.
- O runtime pode otimizar a codificação mantendo o contrato.
- A decisão concreta exige teste de propriedade, teste de limites e microbenchmark antes do congelamento.
- Fase física UNKNOWN permanece UNKNOWN; o timestamp matemático não inventa alinhamento de chips.

## Condições de implementação e verificação pós-aceite

1. Responsável aprova a política semântica acima.
2. Plano de trabalho define um experimento de aritmética descartável e critérios de seleção da codificação.
3. Tipos concretos somente são congelados após prova de limites, testes diferenciais e benchmark.
4. Nenhuma mudança em R1 v0.3.18 ou R2 aprovado é necessária para implementar esta política.
5. Nenhum código de produção CHRONOS/V2 antes do aceite formal de R5.

## Referências

- `R1_TEMPORAL_CONTRACTS.md` §§3, 12, 16.14 e 17.
- `R2_REFERENCE_MODEL.md`.
- `R2_CLOSEOUT.md`.
- `CHRONOS_MINIMAL_HYBRID_SPEC.md` seção 12.
- `R3_CLOSEOUT.md`.


## Registro de decisão do responsável — 30/11/2026

Ao aceitar a arquitetura híbrida mínima proposta, o responsável aceita a política semântica de tempo exato que a acompanha: contadores locais inteiros por domínio, razões racionais exatas por perfil, preservação de resíduo/fase, coordenada comum para comparações causais, aritmética checked, erros explícitos e ausência de ponto flutuante como verdade temporal.

**Disposição:** ACCEPTED — SEMANTIC POLICY ONLY. Nenhuma escolha foi feita entre u64/u128, base comum, acumulador de resíduo ou outra codificação. O tipo concreto, os limites de sessão e a prova de overflow/conversão continuam obrigatórios antes de congelar a implementação. O plano pós-R5 deverá incluir experimento descartável de aritmética, propriedades, comparação diferencial com R2, serialização/restore/replay e benchmark.

O aceite não altera R1 v0.3.18 nem R2 aprovado, não infere fase física entre chips e não converte UNKNOWN em FACT.

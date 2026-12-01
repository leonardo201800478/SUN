# TIME-REP-002 — análise de intervalo e perfis de clock

**Estado:** proposta técnica / evidência candidate-local; não congela a codificação nem declara clocks físicos PAL/PAL-M.
**Tarefa:** TIME-REP-002
**Baseline:** main `7f113e768a8b0c60a2ef51e035514dda94a9335b`
**Branch:** `research/time-rep-002-profile-range-20261201`

## 1. Objetivo e limites

Demonstrar que a codificação temporal candidata representa uma sessão longa sem wrap, saturação ou perda de fase, usando razões racionais derivadas dos perfis de clock documentados em R0.

Este documento separa:
- **FACT:** valor suportado por fonte primária de hardware/documentação;
- **OBSERVATION:** valor configurado por implementação de referência ou descrito por fonte técnica secundária;
- **HYPOTHESIS/INFERENCE:** escolha matemática/operacional para testar a representação;
- **UNKNOWN:** característica física não demonstrada.

Os vetores em `tests/profile_session_range.rs` são testes da aritmética candidata. Não constituem perfis de máquina de produção, não definem fase de reset e não promovem uma configuração MAME a fato físico.

## 2. Proposta de horizonte de sessão

**HYPOTHESIS/INFERENCE — proposta:** limitar uma sessão contínua a **100 anos julianos**, isto é, 3.155.760.000 segundos. É um envelope operacional conservador para execução contínua, replay e diagnóstico; não é uma propriedade do hardware nem uma exigência normativa de R1.

A origem temporal de uma sessão começa em zero para o cálculo de intervalo. Reset de hardware, pause/resume e snapshot/restore não devem implicitamente rebasear o tempo virtual; a política de epoch/reset permanece separada e precisa respeitar R1.

Para um perfil cujo tick comum candidato corresponda a uma borda de referência de frequência (F_r), o maior timestamp da sessão é:

[
T_{max}=F_r\times 3{,}155{,}760{,}000
]

O teste verifica:
1. o produto cabe em `u128` e também em `u64`;
2. conversão exata dos domínios CPU/VDP e PSG quando a fonte sustenta a frequência;
3. resto final zero para o intervalo de segundos inteiros;
4. snapshot/restore preserva integralmente o estado;
5. `edge_time_after(1)` continua representável após o horizonte.

### Resultado aritmético do horizonte proposto

| Referência de perfil | Frequência de referência | Ticks em 100 anos | Bits necessários |
|---|---:|---:|---:|
| NTSC | 53.693.175 Hz | 169.442.773.938.000.000 | 58 |
| PAL europeu — modelo MAME | 53.203.425 Hz | 167.897.240.478.000.000 | 58 |
| PAL-M — modelo MAME | 10.726.833 Hz | 33.851.310.508.080.000 | 55 |

**Consequência importante:** sob este horizonte e estas unidades candidatas, `u64` já comporta o timestamp com margem superior a 100×. Logo, o horizonte proposto **não justifica por si só `u128`**. A seleção entre `u64` e `u128` exige comparar também intermediários, índices de borda, custo de hot path, serialização e margem de evolução. Não se deve congelar `u128` apenas porque a implementação atual o utiliza.

## 3. Mapeamento de frequências — candidatos, não fase

A unidade comum usada pelo teste é uma borda da frequência de referência indicada. Isso é uma coordenada matemática candidate-local. Não afirma que todos os chips compartilham uma fase elétrica conhecida.

| Candidato | Referência comum | CPU/Z80 | VDP | PSG | Classificação e tratamento |
|---|---:|---:|---:|---:|---|
| SMS NTSC | 53.693.175 Hz | 3.579.545 Hz | 10.738.635 Hz | 3.579.545 Hz | Z80 e VDP: **FACT** documental do manual de serviço Sega (pinos 34 e 30, com tolerâncias ±30 Hz e ±100 Hz). 53.693.175 Hz é **INFERENCE** pela multiplicação nominal. PSG: **OBSERVATION** SMS Power. Fases continuam UNKNOWN. |
| SMS PAL europeu — MAME | 53.203.425 Hz | 3.546.895 Hz | 10.640.685 Hz | não fixado neste vetor | **OBSERVATION** do modelo MAME (`MASTER_CLOCK_PAL` e divisões). Não prova frequência física de todas as placas PAL. |
| SMS PAL europeu — fonte de serviço/SMS Power | 53.203.425 Hz como referência matemática | 3.546.893 Hz | 10.640.684 Hz | 3.546.893 Hz | **OBSERVATION** das frequências publicadas na pesquisa R0. A referência comum serve apenas para expressar razões racionais exatas; a divergência de 2 Hz e a ausência de tolerância conhecida permanecem explícitas. |
| TecToy SMS PAL-M — modelo MAME | 10.726.833 Hz | 3.575.611 Hz | 10.726.833 Hz | não fixado neste vetor | **OBSERVATION** da configuração MAME. Clock físico CPU/PSG da revisão TecToy-alvo permanece **UNKNOWN** até esquema/medição rastreável. |

### Razões racionais usadas

Para cada domínio, o teste constrói `ClockRatio::new(local_hz, reference_hz)`. A redução é feita pelo próprio tipo. Não se arredondam frequências PAL para forçar uma razão inteira 1/15 ou 1/5.

NTSC produz nominalmente Z80 = 1/15 e VDP = 1/5 da referência derivada. PAL MAME também produz 1/15 e 1/5. O candidato PAL alternativo mantém as razões fracionárias correspondentes a 3.546.893/53.203.425 e 10.640.684/53.203.425; isso evita apagar a divergência documentada.

**Não incluído como fato:** fase inicial, reset phase, tolerância física PAL, relação elétrica exata entre osciladores, fase CPU/VDP/PSG, PAL-M TecToy real e revisões de ASIC. O timestamp comum não cria essas relações.

## 4. Prova de intervalo e limites

Para 100 anos, o maior dos timestamps candidate-local da tabela é 169.442.773.938.000.000, menor que (2^{64}-1). O maior número de ciclos de domínio também é limitado pela maior frequência local multiplicada pela duração; permanece abaixo de (2^{64}) nos candidatos listados.

A implementação atual usa `u128` para `MachineTime`, contadores locais e intermediários. Os testes demonstram que o caminho candidato atual sobrevive ao horizonte proposto, mas não provam que todos os intermediários para entradas arbitrárias `u128` sejam representáveis. Os testes existentes de overflow continuam necessários e devem continuar rejeitando operações fora do domínio.

A ordenação de `RationalInstant` multiplica numeradores e denominadores `u64` em `u128`; o produto máximo de dois valores `u64` cabe em `u128`. Isso é uma propriedade aritmética do tipo, não prova de que qualquer timestamp futuro calculado por `edge_time_after` caiba: a operação completa deve permanecer checked.

## 5. Capacidade de agenda e OOM

O limite de sessão não define capacidade máxima de deadlines. Tempo de sessão e quantidade de eventos simultaneamente pendentes são dimensões independentes.

A agenda ainda não foi selecionada. Antes de escolher estrutura de produção, uma tarefa própria precisa definir:
- limite lógico de eventos pendentes;
- política de reserva/crescimento;
- erro explícito de capacidade/alocação;
- comportamento transacional em falha (nenhum deadline parcialmente publicado);
- cancelamento e compactação de gerações obsoletas;
- orçamento de memória e testes de saturação;
- snapshot/restore do estado da agenda.

Não inferir capacidade a partir do benchmark sintético TIME-BENCH-001. Não converter OOM em descarte de evento, perda silenciosa ou avanço temporal.

## 6. Conclusão provisória

- A aritmética candidata `u128` cobre os intervalos calculados para os candidatos de frequência e o horizonte operacional proposto.
- O mesmo horizonte cabe em `u64` para os ticks e ciclos apresentados; portanto, `u128` ainda não está justificado como largura mínima.
- NTSC tem base documental primária para clocks Z80/VDP, mas fase continua UNKNOWN.
- PAL europeu mantém dois candidatos; não colapsar a divergência de 2 Hz.
- PAL-M continua candidate-local e não pode ser declarado clock físico TecToy.
- TIME-BENCH-001 continua PARTIAL: a capacidade/OOM da agenda não foi modelada.
- Nenhuma estrutura de agenda ou codificação concreta é congelada por este documento.

**Estado da tarefa:** `IN PROGRESS`. O próximo passo é medir no Windows x64 o custo de uma alternativa `u64` equivalente contra a implementação `u128`, com workload idêntico e verificação de equivalência; em paralelo, definir o contrato de capacidade/OOM da agenda sem escolher ainda sua estrutura.

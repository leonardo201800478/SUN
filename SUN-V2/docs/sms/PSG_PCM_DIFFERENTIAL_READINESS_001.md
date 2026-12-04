# PSG-PCM-DIFF-001 — prontidão para comparação PCM SUN × ares

**Data:** 2026-12-04  
**Status:** BLOCKED — o núcleo SUN SMS PSG atual não produz PCM.  
**Escopo:** determinar o próximo experimento válido após a captura PSG-only do ares v148.  
**Produção:** nenhuma alteração.  
**Hardware SMS1:** UNKNOWN.

## 1. Resultado executivo

A captura PCM do ares v148 está validada como baseline de software: stream `PSG` isolado, pós-resampler/high-pass do core, 48 kHz, mono, float64 LE, 1.536 frames por fixture e alinhamento do primeiro sample não-zero ao primeiro evento digital de saída.

**A comparação PCM Ares × SUN ainda não pode ser executada validamente.** O crate `sun-sms-psg` declara explicitamente que não renderiza PCM, não mistura níveis analógicos e não acessa áudio do host. Sua API expõe estado digital e `channel_logic_levels()`; não há renderer, mixer, filtro ou resampler SUN a comparar. Criar um PCM sintético dentro do comparador exigiria inventar amplitude, polaridade elétrica, ganho, DC, filtro e política de resampling, produzindo um resultado sem autoridade.

A próxima etapa correta não é fabricar um PCM SUN de conveniência nem alterar o PSG de produção. É preservar o comparador digital e aguardar a integração do caminho de áudio SMS sob o contrato de máquina/tempo aprovado. Quando esse caminho existir, executar a captura diferencial em um ponto de observação explicitamente definido.

## 2. Fatos confirmados no código

Fonte: `SUN-V2/crates/sms-psg/src/lib.rs`, branch `research/psg-pcm-001-capture`, blob `16996c1f4a3f8033649800d5219355e650914892`.

- O módulo declara: não cria clock, não renderiza PCM, não mistura níveis analógicos e não acessa dispositivo de áudio host.
- `SmsPsg::channel_logic_levels()` retorna quatro níveis lógicos; o bit de ruído atual é o bit 0 do LFSR pós-shift.
- `SmsPsgSnapshotV1` preserva registradores, contadores, divisor, flip-flops e políticas digitais, mas não possui estado de mixer ou filtro.
- `SUN-V2/crates/sms-psg/Cargo.toml` não declara dependências de áudio.
- O workspace V2 ainda não contém crate de áudio SMS/mixer na lista de membros do `SUN-V2/Cargo.toml` deste branch.

Classificação: **FACT sobre o escopo do código atual**. Isso não é uma afirmação de que o projeto nunca terá renderer PCM; significa apenas que a comparação PCM não está implementada hoje.

## 3. Baseline Ares preservada — sem extrapolação

Fonte: `PSG_SMS1_PCM_CAPTURE_001.md`, captura ares v148 no commit `0aafd85789215e84e1e43415c07d4c88461b7899`.

| Propriedade | GEAR-005 white | GEAR-006 mute/unmute |
|---|---:|---:|
| Stream | PSG | PSG |
| Sample rate | 48.000 Hz | 48.000 Hz |
| Canais | 1 | 1 |
| Formato original | float64 LE | float64 LE |
| Frames | 1.536 | 1.536 |
| Primeiro sample não-zero | 110 | 110 |
| Primeiro evento digital de saída | tick 511 | tick 511 |
| Erro de alinhamento | 0 samples | 0 samples |

Tap: `Core::Audio::Stream::read()`, depois do resampler e dos filtros configurados no stream Ares, antes do processamento dinâmico do host. O filtro `name() == "PSG"` exclui a stream `YM2413`. O sink ALSA null consome a stream sem dispositivo físico.

**Limite:** Ares é baseline de compatibilidade de software. PCM Ares não é medição do SMS1 físico e não seleciona por si só a semântica de hardware.

## 4. Evidência digital SUN × Ares que continua válida

O exemplo compilado `ares-trace-compare` inicializa o PSG SUN a partir do estado pós-write Ares e reproduz os clocks capturados.

- GEAR-005 white: 8.191 clocks comparados; zero divergências de counter/flip/LFSR; 3.520 divergências de bit de saída; primeiro mismatch no tick 479.
- GEAR-006 mute/unmute: 8.191 clocks; zero divergências de counter/flip/LFSR; 994 divergências de bit de saída; primeiro mismatch no tick 479.
- O comparador de eventos `ares-output-events-compare` cobre 8.192 clock exits e valida o modelo candidato de latch pré-shift Ares, incluindo power-after e retenção nos eventos registrados.

Esses resultados são observações de replay digital contra Ares. Não são PCM SUN, não provam equivalência acústica e não provam a topologia física de latch do SMS1.

## 5. Por que não criar um PCM artificial agora

Um PCM digitalmente sintetizado a partir de `channel_logic_levels()` precisaria escolher, sem contrato/evidência suficiente:

1. mapeamento lógico para amplitude bipolar/unipolar;
2. amplitude de cada nível de atenuação e curva do mixer;
3. ganho relativo dos quatro canais;
4. comportamento de DC e filtros analógicos/digitais;
5. frequência e fase do renderer em relação ao clock SMS;
6. interpolador/resampler e política de alinhamento de amostras;
7. comportamento de mute, clipping e acumulação;
8. estado desses elementos em snapshot/restore/replay.

Escolher esses valores para aproximar a forma de onda Ares seria ajustar o SUN ao oracle, não demonstrar o comportamento físico. Também contaminaria o comparador com decisões de áudio que pertencem ao subsistema de áudio, não ao núcleo digital PSG.

## 6. Plano de comparação após existir o caminho de áudio SMS

A próxima campanha PCM deve começar somente quando houver uma integração SMS que forneça clock/agenda causal e um caminho de áudio de produção identificável. Não exige, por si só, YM2413: a primeira captura deve isolar PSG e excluir FM.

### Fase A — observabilidade digital

- Reutilizar GEAR-005 e GEAR-006 com as mesmas ROMs, SHA-256 e sequência de writes.
- Preservar o trace digital Ares e o comparador Rust existente.
- Registrar no SUN os eventos digitais de PSG e o instante virtual correspondente, sem timestamps de parede.
- Comparar estado interno, bit de saída, atenuação e mute em relatórios separados.

### Fase B — pontos de captura SUN

Quando implementados, registrar dois taps separados:

- **Tap digital/mixer input:** níveis de canal, atenuações e soma antes de filtros/resampling.
- **Tap PCM:** samples após o resampler do core, antes do backend host (CPAL/driver).

Cada artefato deve identificar clock/frequência, taxa de amostragem, canais, formato, ganho, filtros, mute, fase inicial, política de clipping, versão do renderer e SHA do executável. A saída host não pode dirigir o tempo virtual.

### Fase C — análise comparativa

- Preservar PCM original Ares e SUN sem alteração e calcular SHA-256.
- Alinhar por marcadores de evento digital/tempo virtual, não por correlação que possa ocultar erro de fase.
- Comparar primeiro o tap digital/mixer input, separando sequência de bits, amplitude por canal, mute e clipping.
- Comparar depois PCM pós-resampler; igualdade sample-a-sample só será critério se frequência, filtros, ganho, resampler e ponto de captura forem equivalentes.
- Se os pipelines forem diferentes, usar métricas derivadas claramente identificadas (onset, silêncio, envelope, transições, energia por janela e correlação limitada), sem reescrever o original nem declarar equivalência por uma métrica isolada.

### Fase D — critérios de saída

O relatório deve terminar com estados independentes:

- estado digital: PASS/FAIL/BLOCKED;
- mixer pre-filter: PASS/FAIL/BLOCKED;
- PCM core: PASS/FAIL/BLOCKED;
- backend/host: NOT RUN ou resultado separado;
- comportamento físico SMS1: UNKNOWN, salvo medição física independente.

## 7. Gates e performance

- Nenhuma política de latch, reset, mute ou Tone-2 é promovida por este documento.
- `Tone2NoiseClockPolicy::BlockUnresolved` permanece default.
- Nenhum código de produção PSG, CHRONOS, mixer, CPAL, WGPU ou YM2413 foi alterado.
- Nenhum gate R0–R5 é promovido.
- O microbenchmark PSG device-local não é benchmark de frame. O limite de 8,00 ms/frame SMS base continua sem medição integrada e não pode ser declarado atendido.
- F2/gameplay e captura de áudio integrado permanecem NOT RUN/BLOCKED até existir a máquina SMS vertical necessária.

## 8. Próxima ação autorizada

**Continuar a integração vertical SMS e o contrato de áudio em sua etapa própria; não criar renderer temporário dentro de `sun-sms-psg`.** Quando o caminho de áudio estiver integrado, abrir uma campanha PCM separada, preservando os artefatos Ares já validados e reusando os fixtures GEAR-005/006.


# PSG-PCM-001 — Captura PCM independente dos emuladores de referência

**Status:** IN PROGRESS — harnesses e workflow em implementação; nenhuma captura PCM foi aprovada ainda.  
**Escopo:** GEAR-005 white noise e GEAR-006 mute/unmute.  
**Perfil de referência:** SMS1 NTSC-U.  
**Produção SUN:** nenhuma alteração.  
**Hardware físico:** UNKNOWN.

## 1. Objetivo

Corroborar, por saída digital de áudio efetivamente produzida pelos emuladores, as diferenças já observadas nos estados internos do PSG:

1. GEAR-005 white: avaliar se a relação source-derived de um deslocamento de LFSR entre as saídas ares/Gearsystem aparece nas saídas PCM resampladas.
2. GEAR-006: avaliar a supressão de saída durante attenuation 15 e a retomada após unmute, separando a saída PCM do avanço interno do LFSR.

Esta captura compara implementações de referência. Não constitui medição do SN76489 físico e não autoriza alteração do PSG de produção.

## 2. Identidades fixadas

| Implementação | Versão/commit | Perfil/core |
|---|---|---|
| Gearsystem | 3.9.27; source `7babc530c30b5bfd06f300a899e44074f8cadcbc` | SMS1 NTSC-U |
| ares | v148; source `0aafd85789215e84e1e43415c07d4c88461b7899` | core `ms` |

Gearsystem release asset SHA-256: `ea12ab58bcb79a37ea222607d071a99884b7e922088a98ac1fc99005f9ed0ee7`.

O build ares é realizado a partir do commit fixado e compila somente o core Master System. MAME permanece source-only e não participa deste experimento.

### ROMs

| Fixture | ROM SHA-256 |
|---|---|
| GEAR-005 white (`0xE4`) | `9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3` |
| GEAR-006 mute/unmute | `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a` |

As ROMs são geradas pelos builders já existentes no repositório e não são versionadas.

## 3. Caminhos de captura

### 3.1 Gearsystem 3.9.27

- Executável oficial fixado pelo SHA-256 do release asset.
- MCP em modo headless.
- `start_video_recording` / `stop_video_recording`.
- Dois frames síncronos por fixture.
- Extração da faixa de áudio AVI com FFmpeg, sem alterar taxa ou precisão.
- Formato esperado: PCM S16LE, 44.100 Hz, estéreo.
- `SDL_AUDIODRIVER=dummy` e `SDL_VIDEODRIVER=dummy`; nenhum dispositivo físico.

O AVI registra o caminho de áudio misturado do emulador, incluindo os filtros/resampler do Gearsystem. Não é uma captura de registradores internos nem um tap isolado do canal de ruído.

### 3.2 ares v148

O build descartável recebe duas instrumentações:

1. Trace digital SN76489 já existente, sem alteração da semântica de clock.
2. Tap PCM em `Core::Audio::Stream::read`, depois do resampler e dos filtros do stream, antes do mixer/dynamic resampler do host.

Configuração de consumo:

- `Audio/Driver=ALSA`.
- `ALSA_CONFIG_PATH` apontando para `pcm.!default { type null }`.
- Nenhum dispositivo físico.
- `Audio/Driver=None` é proibido nesta captura, pois não garante consumo do stream.

Formato bruto `SUNPCM1`:

| Campo | Formato |
|---|---|
| Header | 48 bytes, little-endian |
| Sample format | IEEE-754 float64 little-endian |
| Sample rate esperado | 48.000 Hz |
| Canais esperados | 1 |
| Frames | 4.096 por fixture |
| Clock de origem | registrado no header |

O tap registra as amostras após `Stream::read` aplicar o estado de mute do próprio stream. O header registra esse estado. A conversão para WAV S16LE é derivada; o arquivo float64 original é preservado.

## 4. Alinhamento e interpretação

Os dois caminhos têm taxas de amostragem, número de canais e filtros diferentes. Portanto:

- Não exigir igualdade binária dos arquivos PCM.
- Não comparar SHA-256 de PCM entre emuladores como critério de fidelidade.
- Preservar os arquivos originais e suas taxas de amostragem.
- Para comparação, normalizar canais e taxa de amostragem de forma documentada.
- Medir RMS, pico, silêncio/retomada, transientes e correlação cruzada.
- Registrar o melhor lag e a polaridade observada, sem forçar a hipótese de um deslocamento.
- Correlacionar o PCM ares com os ticks de `noise_output` do trace digital.
- Tratar os eventos Gearsystem derivados de estado privado como evidência source-derived, não como PCM.

A hipótese de trabalho de GEAR-005 é uma relação de um shift de LFSR entre os estados de saída digitais modelados. A conversão desse shift para tempo absoluto entre runtimes depende da fase/divisor efetivamente observados. Não assumir que os ticks internos do trace ares são T-states Z80.

Em GEAR-006, o silêncio pode conter cauda de filtros/resampler. A análise deve separar cauda de filtro, amostras efetivamente nulas e retomada do sinal.

## 5. Critérios de validação

### Integridade do artefato

- [ ] ROM SHA-256 coincide com a identidade registrada.
- [ ] Executável/source commit e perfil registrados.
- [ ] PCM não vazio e sample rate/canais/formato validados.
- [ ] Header `SUNPCM1` e contagem de frames validados.
- [ ] SHA-256 de AVI/WAV/PCM/trace/metadata registrado.
- [ ] Logs de runtime preservados.
- [ ] Nenhum dispositivo de áudio físico utilizado.

### GEAR-005 white

- [ ] Registrar amostras PCM originais dos dois emuladores.
- [ ] Medir transições e correlação cruzada.
- [ ] Verificar se o lag observado é compatível com a relação de um shift do modelo source-derived.
- [ ] Documentar filtros, taxa, canais, alinhamento e limitações.

### GEAR-006 mute/unmute

- [ ] Registrar PCM antes, durante e depois do intervalo muted.
- [ ] Medir RMS/peak e primeiro sinal retomado.
- [ ] Correlacionar com os writes e `noise_output` do trace ares.
- [ ] Não inferir avanço interno do LFSR apenas pela ausência de áudio.

## 6. Artefatos e retenção

A workflow `.github/workflows/psg-pcm-capture.yml` publica dois artefatos independentes:

- `sun-gearsystem-psg-pcm-001-*`
- `sun-ares-psg-pcm-001-*`

Retenção configurada: 90 dias. O relatório final deverá registrar IDs, hashes e limitações dos artefatos. Nenhum PCM/AVI será adicionado ao código de produção.

## 7. Limitações e segurança de conclusão

- **OBSERVATION:** os arquivos representam saídas de Gearsystem 3.9.27 e ares v148 nos caminhos de captura descritos.
- **HYPOTHESIS/INFERENCE:** a correlação de fase pode corroborar a relação source-derived, mas não determina o comportamento físico do chip.
- **UNKNOWN:** comportamento PCM do SMS1 físico.
- O tap ares adiciona escrita de arquivo no caminho de consumo de áudio. Ele é exclusivo do build descartável e pode alterar o desempenho do host; não é benchmark.
- O PCM Gearsystem é saída de referência, não medição de hardware.
- Nenhum resultado desta captura pode, isoladamente, aprovar uma política de mute/LFSR para o SUN.

## 8. Próxima ação

Executar a workflow nos dois emuladores, inspecionar os artefatos originais e só então produzir a análise comparativa PCM. Não alterar `Tone2NoiseClockPolicy::BlockUnresolved`, não implementar `Tone2NoiseClockPolicy` alternativa e não modificar o PSG de produção.

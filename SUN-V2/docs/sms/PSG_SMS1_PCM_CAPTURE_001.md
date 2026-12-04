# PSG-PCM-001 — Captura PCM independente dos emuladores de referência

**Status:** IN PROGRESS — ares PCM capturado; primeiro caminho Gearsystem AVI rejeitado; tap direto Gearsystem em implementação.  
**Escopo:** GEAR-005 white noise e GEAR-006 mute/unmute.  
**Perfil:** SMS1 NTSC-U.  
**Produção SUN:** nenhuma alteração.  
**Hardware físico:** UNKNOWN.

## 1. Objetivo

Corroborar por saída de áudio digital as diferenças já observadas nos estados internos do PSG:

1. GEAR-005 white: verificar se a divergência de sequência LFSR entre ares/Gearsystem aparece no PCM.
2. GEAR-006: verificar o efeito audível do intervalo muted e a sequência após unmute, separando saída PCM de estado interno.

As capturas comparam implementações de referência. Não medem o SN76489 físico e não autorizam alteração do PSG de produção.

## 2. Identidades fixadas

| Implementação | Versão/commit | Perfil/core |
|---|---|---|
| Gearsystem | 3.9.27; 7babc530c30b5bfd06f300a899e44074f8cadcbc | SMS1 NTSC-U |
| ares | v148; 0aafd85789215e84e1e43415c07d4c88461b7899 | core ms |

Gearsystem release asset SHA-256: ea12ab58bcb79a37ea222607d071a99884b7e922088a98ac1fc99005f9ed0ee7.

### ROMs

| Fixture | ROM SHA-256 |
|---|---|
| GEAR-005 white (0xE4) | 9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3 |
| GEAR-006 mute/unmute | 10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a |

As ROMs são geradas pelos builders existentes e não são versionadas.

## 3. Caminhos de captura

### 3.1 Gearsystem — tap direto em Audio::EndFrame

A captura inicial pela faixa AVI do start_video_recording foi executada, mas rejeitada como PCM válido:

- O AVI/WAV de GEAR-005 e GEAR-006 tinha SHA-256 idêntico.
- Ambos os WAVs tinham 1.274 frames, 44.100 Hz, estéreo, pico 0, RMS 0 e somente um valor de amostra.
- Os estados finais do PSG estavam diferentes e corretos para cada fixture: white/feedback 0x9000 versus periodic/feedback 0x8000.
- Portanto, o silêncio é uma limitação do caminho de gravação headless, não evidência de silêncio do PSG.

Evidência preservada no workflow [#47323818857](https://github.com/leonardo201800478/SUN/actions/runs/47323818857), artifact ID 15836201476. WAV SHA-256 comum: dfd6b95915772485c1f25778001f7b94c19f5f1544aa8a30f2a26e61b5db8370. AVI SHA-256 comum: 0ac36e6f28e0745d5c1063e250f89fdd8d9bdbfdc214c9d4a6ec44ddc7997948.

**Novo caminho:** instrumentação descartável no commit fixado 7babc530c30b5bfd06f300a899e44074f8cadcbc, em src/Audio.cpp, logo após Stereo_Buffer::read_samples em Audio::EndFrame.

- Tap em m_pSampleBuffer, após o Blip resampler.
- Buffer estéreo intercalado blip_sample_t (S16LE).
- Antes do mute global, master/PSG gain e mistura FM.
- O header registra mute, PSG/FM enabled, volumes, taxa e quantidade de valores.
- O tap ocorre dentro do core e não depende do callback de áudio SDL nem do gravador AVI.
- Audio::EndFrame é alcançado pelo caminho de execução de frame (GearsystemCore::RunToVBlank).

Fontes de implementação:
- [Gearsystem Audio.cpp, commit fixado](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/Audio.cpp)
- [Gearsystem GearsystemCore.cpp, commit fixado](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/GearsystemCore.cpp)
- [Gearsystem Stereo_Buffer.cpp, commit fixado](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/audio/Stereo_Buffer.cpp)

Formato bruto GSPCM1:

| Campo | Formato |
|---|---|
| Header | 44 bytes, little-endian |
| Sample format | signed 16-bit little-endian |
| Sample rate | registrado pelo core; esperado 44.100 Hz |
| Canais | 2 |
| Sample count | valores S16 intercalados; par para preservar frames estéreo |

A captura não exige global_muted=false, pois o tap é anterior ao mute do host. O flag é preservado no header. PSG deve estar habilitado e saída YM2413 desabilitada.

### 3.2 ares v148

Build descartável com core ms, instrumentação no Core::Audio::Stream::read, depois do resampler/high-pass do stream e antes do mixer/dynamic resampler do host.

- Audio/Driver=ALSA.
- ALSA_CONFIG_PATH usa pcm.!default { type null }.
- Nenhum dispositivo físico.
- PCM float64 little-endian, mono, 48.000 Hz.
- Header SUNPCM1 de 48 bytes, com sample rate, canais, source frequency, mute e sample frames.
- source_frequency_hz observado: aproximadamente 223721.5909 Hz, frequência do stream PSG (system.colorburst()/16), não T-states Z80.

Fontes de implementação:
- [ares PSG SMS, commit v148 fixado](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/psg/psg.cpp)
- [ares Audio Stream, commit v148 fixado](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ares/node/audio/stream.cpp)

A primeira captura produziu 4.096 frames por fixture, mas o trace foi limitado a 8.192 clocks PSG. Com sample_rate=48.000 e source_frequency≈223.721,59, esse horizonte suporta aproximadamente 1.757 frames. Para análise, usar somente o prefixo de 1.536 frames; não interpretar o restante como saída core válida. O runner foi corrigido para calcular e impor orçamento seguro de frames e adota 1.536 como default.

Evidência no workflow [#47324226607](https://github.com/leonardo201800478/SUN/actions/runs/47324226607), artifact ID 15834752973.

- ares binary SHA-256: a0ae365ab9bd545cac05766cacbe83eaa5d4004fbf94d57d6813362393a7919b.
- GEAR-005 PCM SHA-256: 437eac20c1ed816fdc5dcddee53feb4b0f659cc3987d019de601548765f95099.
- GEAR-006 PCM SHA-256: c96d15e07d7aa07498ce7b642dcfc4521c880f065caf368516fa777973263561.
- GEAR-005 trace SHA-256: 8b6f3f3a61665161d24c5b12d18f8171c5e2a43dfebbe3da7d7d2fe9ebc7088e.
- GEAR-006 trace SHA-256: cf664f34576e136fe50d8f2f7c92605c0816617f34560cd1e1c4c4a9fd6bd464.

**OBSERVATION — GEAR-006 ares trace:** writes de mute/unmute em ticks 98 e 259. O LFSR teve transições em 127, 159, 191, 223 e 255 durante esse intervalo (cinco avanços). A primeira transição de noise_output foi observada em tick 511. Logo, a saída digital permaneceu no mesmo nível durante o intervalo muted; ausência de diferença PCM nesse intervalo não prova que o LFSR ficou parado.

## 4. Alinhamento e interpretação

Os caminhos têm taxas, canais e filtros diferentes. Portanto:

- Não exigir igualdade binária de PCM entre emuladores.
- Não usar SHA-256 de PCM como critério de fidelidade.
- Preservar os arquivos originais e seus formatos.
- Normalizar canais/taxa somente em cópias derivadas e documentar cada transformação.
- Medir RMS, pico, transientes, janelas de silêncio/retomada e correlação cruzada.
- Registrar lag, polaridade e janela usada.
- Correlacionar PCM ares com o trace digital e o orçamento de clocks.
- Alinhar Gearsystem com as traces GEAR originais, usando ROM SHA e source commit iguais.
- Considerar a latência do resampler e o início do stream; não assumir sample zero como tick zero.
- Separar o tap Gearsystem pré-mute/master gain do tap ares pós-stream mute.

Para GEAR-006, os cinco avanços internos de ares durante mute são OBSERVATION do trace da implementação. O PCM só pode revelar a consequência quando a sequência de saída divergir após unmute; a saída pode permanecer no mesmo nível durante a janela muted.

## 5. Critérios de validação

### Integridade

- [ ] ROM SHA-256 coincide com a identidade registrada.
- [ ] Executável/source commit e perfil registrados.
- [ ] PCM header, sample rate, canais, formato e contagem validados.
- [ ] SHA-256 de PCM, WAV, trace e metadata registrado.
- [ ] Logs preservados.
- [ ] Nenhum dispositivo físico utilizado.

### GEAR-005 white

- [ ] Capturar PCM Gearsystem pelo tap direto.
- [ ] Comparar waveform com prefixo válido ares.
- [ ] Medir lag/correlação e verificar se a divergência de sequência aparece na saída.
- [ ] Documentar filtros, taxa, canais e limitações.

### GEAR-006 mute/unmute

- [ ] Capturar PCM Gearsystem pelo tap direto.
- [ ] Medir amplitude durante mute e após unmute.
- [ ] Alinhar com writes nos ticks 98/259 e os cinco avanços de LFSR observados em ares.
- [ ] Verificar se a sequência pós-unmute apresenta diferença de fase.
- [ ] Não inferir estado interno apenas por silêncio PCM.

## 6. Artefatos e retenção

A workflow .github/workflows/psg-pcm-capture.yml publica artifacts independentes:

- sun-gearsystem-psg-pcm-001-*
- sun-ares-psg-pcm-001-*

Retenção configurada: 90 dias. Nenhum PCM/AVI é adicionado ao código de produção.

## 7. Limitações e segurança de conclusão

- **FACT:** os taps descritos são posições concretas nas implementações fixadas.
- **OBSERVATION:** ares v148 avançou o LFSR cinco vezes no intervalo muted da fixture GEAR-006.
- **OBSERVATION:** a gravação AVI headless do Gearsystem produziu PCM zero para ambas as fixtures e foi rejeitada.
- **HYPOTHESIS/INFERENCE:** a divergência pós-unmute pode produzir deslocamento de sequência PCM; precisa da captura Gearsystem direta e alinhamento.
- **UNKNOWN:** comportamento PCM e estado interno do SN76489 SMS1 físico.
- Os taps são instrumentação descartável e alteram o build de referência, não o comportamento de produção SUN.
- Nenhum resultado de emulador é prova isolada do hardware físico.

## 8. Próxima ação

Executar o build Gearsystem instrumentado em Audio::EndFrame, baixar o artifact, validar PCM não nulo e comparar com o prefixo válido ares. Não alterar Tone2NoiseClockPolicy::BlockUnresolved, não promover política Tone2 e não modificar PSG de produção.

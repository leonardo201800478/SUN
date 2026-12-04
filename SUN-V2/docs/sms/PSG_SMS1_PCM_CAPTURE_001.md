# PSG-PCM-001 — captura PCM do PSG SMS1 no ares v148

**Status:** ARES PCM CAPTURE PASS — stream `PSG` isolado; onset alinhado ao trace; análise Ares-vs-SUN em andamento.
**Escopo:** GEAR-005 white noise e GEAR-006 channel attenuation 15 / unmute.
**Perfil:** SMS1 NTSC-U, ares core `ms`.
**Referência de software primária:** ares v148, commit `0aafd85789215e84e1e43415c07d4c88461b7899`.
**Produção SUN:** nenhuma alteração.
**Hardware físico:** UNKNOWN.

## 1. Autoridade e método

Para esta investigação, **ares v148 é a referência primária de comportamento emulado**. O objetivo é obter uma saída PCM correta e reprodutível do stream PSG do ares para comparação com a saída do SUN.

Gearsystem 3.9.27 não é considerado uma implementação de precisão, não arbitra divergências e não participa dos critérios de aceitação. Resultados antigos do Gearsystem podem ser mantidos como observações históricas de código/execução, sem peso para selecionar comportamento do SUN. O workflow deixa sua captura opcional e desabilitada por padrão.

Ares é uma referência de software, não prova isolada do comportamento elétrico do SN76489 físico. Fontes primárias e evidências físicas existentes continuam sendo necessárias para classificar FACT sobre hardware. Nenhuma conclusão deste experimento autoriza mudança no PSG de produção.

## 2. Identidades fixadas

| Item | Identidade |
|---|---|
| ares | v148; `0aafd85789215e84e1e43415c07d4c88461b7899` |
| Core | `ms` — Sega Master System |
| Perfil | SMS1 NTSC-U |
| GEAR-005 white ROM SHA-256 | `9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3` |
| GEAR-006 mute/unmute ROM SHA-256 | `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a` |
| Captura | `Core::Audio::Stream::read()`, filtrada por `name() == "PSG"` |
| Sink | ALSA null; sem dispositivo físico |

Fontes ares fixadas:
- [SN76489 clock/mixer](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/component/audio/sn76489/sn76489.cpp)
- [SMS PSG stream e scheduler](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/psg/psg.cpp)
- [SMS OPLL/YM2413 stream](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/opll/opll.cpp)
- [Audio Stream read/resampler](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ares/node/audio/stream.cpp)
- [Audio Stream declaration and accessors](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ares/node/audio/stream.hpp)

## 3. Auditoria da captura anterior — REJECTED

Workflow [#47324226607](https://github.com/leonardo201800478/SUN/actions/runs/47324226607), artifact ID `15834752973`, ZIP SHA-256 `9c151a8c63a264f2e35ba0c7fcefac24cb2baee2eda9958883f2bc2cdfe4b1d1`.

O instrumentador anterior gravava indiscriminadamente toda chamada a `Stream::read()`. A auditoria da fonte fixada mostrou:

- `ares/ms/psg/psg.cpp` cria um stream mono chamado `PSG`.
- `ares/ms/opll/opll.cpp` cria outro stream mono chamado `YM2413`.
- Ambos passam por `Core::Audio::Stream::read()`; o filtro por nome era indispensável.
- O arquivo antigo apresenta alternância de amostras de áudio e valores residuais próximos de `7.07e-26`. O caminho de escrita do stream adiciona `1e-25` para supressão de denormals; o padrão é consistente com amostras do stream YM2413 silencioso intercaladas às amostras PSG.

**Conclusão:** o artefato anterior contém mistura de streams e é inválido para qualquer inferência de PCM PSG. Não usar os seus RMS, waveform, silêncio, alinhamento ou hashes como evidência de saída do PSG. Os traces digitais ares associados não são invalidados por esse defeito do tap PCM.

## 4. Correção aplicada

O instrumentador descartável em `SUN-V2/tools/psg-reference/instrument_ares_psg_pcm.py` agora chama o gravador somente quando:

```cpp
if(name() == "PSG") {
  sunpsg_pcm::record(samples, channels(), resamplerFrequency(), frequency(), muted());
}
```

O nome é propriedade pública de `Core::Object`; a inspeção da revisão fixada confirma que o nó SMS PSG se chama exatamente `PSG` e o nó FM se chama `YM2413`. O filtro exclui os demais streams.

O tap permanece após o resampler e depois dos filtros configurados no stream, mas antes do mixer/dynamic resampler do host. Para SMS1 NTSC-U, o stream PSG declara um canal e frequência de origem `system.colorburst() / 16`; a taxa de leitura do host é 48.000 Hz. O arquivo é float64 little-endian mono, com header SUNPCM1.

A workflow agora dispara no push desta branch quando os arquivos do experimento mudam. A captura Gearsystem é opt-in manual, default false, e não é necessária para esta investigação.

### 4.1 Captura corrigida — PASS

Workflow [#47334445958](https://github.com/leonardo201800478/SUN/actions/runs/47334445958), artifact ID `15840794599`, artifact ZIP SHA-256 `380642ece73a37152675722140a866973ecddc04bf58d354ac6edc0a169c2303`.

- ares v148 source commit: `0aafd85789215e84e1e43415c07d4c88461b7899`.
- Instrumented binary SHA-256: `965a87aa33339b13890a9f3dbbddf56c249b7874a296652c49611af3557c2d47`.
- Stream filter in the disposable source patch: `name() == "PSG"`; the separate `YM2413` stream is excluded.
- Both fixtures: 48.000 Hz, mono, float64 LE, 1.536 frames; source frequency `223721.5909090909 Hz`; `stream_muted=false`.
- The previous alternating PSG/YM2413 pattern is absent. The small near-zero residual is present throughout the mono stream and is consistent with the pinned ares denormal-suppression offset; it is not alternating stream data.

| Fixture | PCM SHA-256 | Trace SHA-256 | Peak | RMS | First nonzero |
|---|---|---|---:|---:|---:|
| GEAR-005 white | `47ac81d7fb514b51e1ea639621d578d18eac3644e2e0fb2eb19cae2bfa0fbd84` | `8b6f3f3a61665161d24c5b12d18f8171c5e2a43dfebbe3da7d7d2fe9ebc7088e` | 0.2057841 | 0.0946467 | 110 |
| GEAR-006 mute/unmute | `5b0e30c4b6abf8dd6ccba290f33d3c0ccd618e0768bbd5077d7bfedd5f4a7a0e` | `cf664f34576e136fe50d8f2f7c92605c0816617f34560cd1e1c4c4a9fd6bd464` | 0.2057711 | 0.0420093 | 110 |

**Deterministic onset alignment:** both traces first change `noise_output` at PSG tick 511. At the measured stream/source-rate ratio, `round(511 × 48000 / 223721.5909090909) = 110` samples; both PCM captures first become nonzero at sample 110. The observed error is zero samples. This aligns the captured stream to the digital trace for these fixtures; it does not convert ares ticks into Z80 T-states or physical chip clocks.

The 1.536-frame capture is below the safe 1.581-frame budget derived from the 8.192-tick trace horizon. No samples beyond the trace-supported horizon are used.


## 5. Limite temporal da captura

O trace digital anterior contém 8.192 clocks do thread PSG. Com taxa de saída de 48.000 Hz e frequência de origem observada de aproximadamente 223.721,5909 Hz, o horizonte corresponde a cerca de 1.757 frames de saída. A execução anterior gravou 4.096 frames, excedendo o horizonte traceado.

O runner limita a captura a 1.536 frames, abaixo do orçamento de 90% (aproximadamente 1.581 frames). Não interpretar amostras além do horizonte coberto pelo trace. A nova execução deverá registrar os valores reais no metadata e validar tamanho, header, sample rate, canal, mute e hashes.

## 6. Critérios de aceitação da nova captura ares

- [ ] Build descartável ares v148 concluído no commit fixado; SHA-256 do binário registrado.
- [ ] ROM SHA-256 corresponde exatamente ao fixture.
- [ ] Header SUNPCM1 válido: float64 LE, 48 kHz, mono, stream `PSG`, `stream_muted=false`.
- [ ] Exatamente 1.536 frames gravados e tamanho consistente com o header.
- [ ] Nenhuma amostra intercalada do stream YM2413; nenhuma cadência artificial de amostras residuais por alternância de stream.
- [ ] PCM original, WAV derivado, trace e metadata preservados e hashados.
- [ ] Alinhamento PCM/trace demonstrado por marcador temporal ou correlação reproduzível; não assumir sample zero = tick zero.
- [ ] GEAR-005: waveform/saída do ruído branco analisada contra o estado digital ares correspondente.
- [ ] GEAR-006: saída antes/durante/depois da atenuação 15 avaliada separadamente dos avanços internos do LFSR.

A nova captura PCM ares pode ser usada como baseline de compatibilidade do SUN com ares. Ela não transforma comportamento do ares em FACT de hardware.

## 7. Estado das evidências

| Evidência | Estado |
|---|---|
| ares GEAR-005/006 traces digitais anteriores | PASS — observações internas preservadas |
| ares PCM artifact 15834752973 | REJECTED — PSG/YM2413 streams não isolados e horizonte excedido |
| ares PCM artifact 15840794599 | PASS — PSG stream isolado; trace onset alinhado; 1.536 frames |
| ares instrumentação filtrada por nome `PSG` | PASS — artifact 15840794599; 1.536 mono frames por fixture |
| Gearsystem AVI/headless | REJECTED — WAV silencioso; sem valor para precisão |
| Gearsystem tap direto | NOT REQUIRED — não é referência de precisão |
| Captura física SMS1 | NOT RUN / UNKNOWN |
| Alteração PSG de produção | NONE |
| `Tone2NoiseClockPolicy::BlockUnresolved` | PRESERVED |
| CHRONOS gates | NONE PROMOTED |

## 8. Próxima ação

Executar a workflow ares-only disparada nesta branch; validar o novo artefato e corrigir qualquer problema de build/captura antes de comparar PCM com o SUN. Não usar Gearsystem para escolher semântica, não alterar PSG de produção e não promover política Tone-2.

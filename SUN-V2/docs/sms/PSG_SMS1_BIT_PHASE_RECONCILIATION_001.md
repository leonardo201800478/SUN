# PSG SMS1 — reconciliação da fase do bit de saída 001

**Data:** 2026-12-04
**Perfil investigado:** SMS1 NTSC-U
**Referência de software:** Ares v148, commit `0aafd85789215e84e1e43415c07d4c88461b7899`
**Status:** reconciliação documental concluída; sem validação física
**Classificação:** FACT documental limitado / FACT de implementação Ares / OBSERVATION de trace / UNKNOWN físico

## 1. Pergunta delimitada

A documentação SMS Power contém duas formulações que, se executadas literalmente na mesma convenção de deslocamento à direita, selecionam bits diferentes:

1. A prosa diz que o bit deslocado para fora do LFSR é enviado ao mixer.
2. O pseudocódigo executa o shift à direita e depois atribui `Output = ShiftRegister & 1`.

Para um registrador de bits numerados de 0 (LSB) a 15 (MSB), um shift à direita produz:

- bit que sai: bit 0 **antes** do shift;
- bit 0 **depois** do shift: bit 1 **antes** do shift.

Portanto, a ordem literal do pseudocódigo seleciona o bit seguinte ao bit deslocado para fora. Isso é uma ambiguidade de fase/ordem na apresentação documental; não é suficiente para declarar a documentação errada nem para inferir a implementação física.

Fonte: [SMS Power — SN76489](https://www.smspower.org/Development/SN76489), seções “The Linear Feedback Shift Register” e “An implementation of the noise shift register”.

## 2. Ares v148 — fonte exata

Arquivo: `ares/component/audio/sn76489/sn76489.cpp`
Commit: `0aafd85789215e84e1e43415c07d4c88461b7899`
Blob SHA-1: `f023c0979d4932ab77b3a4518207cb9cde98e153`

Trecho relevante da implementação fixada:

```cpp
if(flip ^= 1) {  //0->1 transition
  output = lfsr.bit(0);
  lfsr = (lfsr.bit(0) ^ lfsr.bit(3) & enable) << 15 | lfsr >> 1;
}
```

**FACT — implementação Ares:** no evento de transição 0→1, Ares copia o bit 0 do LFSR atual para o campo independente `noise.output` e, em seguida, desloca o LFSR à direita. O campo de saída não é recalculado a partir do estado pós-shift nesse trecho.

**FACT — implementação Ares:** a escrita do controle de ruído redefine `rate`, `enable` e `lfsr = 0x8000`; esse caminho não atribui `noise.output`, `counter` ou `flip`. `SN76489::power()`, por outro lado, zera a estrutura `noise`.

Esses fatos descrevem somente o código Ares fixado. Não são FACTs do chip físico.

## 3. Vetores matemáticos discriminantes derivados do trace

Os dois eventos abaixo foram capturados com eventos before/after no experimento de output latch. Em ambos, os bits candidatos são diferentes, logo discriminam as duas convenções sem depender de PCM.

| Fixture / tick | LFSR pré-shift | LFSR pós-shift | bit 0 pré-shift (bit que sai) | bit 0 pós-shift | Ares `noise.output` |
|---|---:|---:|---:|---:|---:|
| GEAR-005 white / 479 | `0x4002` | `0x2001` | 0 | 1 | 0 |
| GEAR-005 white / 511 | `0x2001` | `0x9000` | 1 | 0 | 1 |
| GEAR-006 periodic / 479 | `0x0002` | `0x0001` | 0 | 1 | 0 |
| GEAR-006 periodic / 511 | `0x0001` | `0x8000` | 1 | 0 | 1 |

**OBSERVATION:** nos quatro eventos, a saída Ares coincide com o bit 0 pré-shift e diverge do bit 0 pós-shift. O evento tick 479 discrimina 0 contra 1; tick 511 discrimina 1 contra 0.

**OBSERVATION:** a execução mais recente do comparador compilado V2 cobre 8.192 ticks, encontra zero divergências em contador/flip/LFSR e 3.328 divergências no sinal de saída. O primeiro mismatch é tick 481. Isso demonstra a diferença entre o sinal derivado pós-shift atual da V2 e o latch de saída Ares; não determina o hardware.

## 4. Conclusão técnica limitada

- A prosa “bit deslocado para fora” é compatível com a amostragem pré-shift para um LFSR deslocado à direita.
- A ordem literal “shift; Output = ShiftRegister & 1” é compatível com o bit pós-shift e, portanto, com o antigo bit 1.
- Ares v148 implementa explicitamente a primeira convenção nos eventos de shift capturados.
- A reconstrução histórica SMS Power de 2002, derivada de dados amostrados, lê bit 0 pré-shift e relata correspondência com a sequência de ruído SMS. Isso fornece **OBSERVATION** documental em favor da convenção pré-shift para a sequência de saída observável, mas não é uma captura de nós internos nem define a sincronização exata com reset/write.
- Portanto, pré-shift é agora a interpretação mais bem sustentada para a sequência de saída publicada. A fase absoluta do primeiro bit relativa a reset, a arquitetura física do latch e a resposta imediata a noise-control write/reset permanecem **UNKNOWN**.
- A convenção não deve ser promovida para produção V2 apenas por compatibilidade com Ares. É necessário fechar os contratos do PSG e validar o efeito sobre a cadeia de áudio; se houver hardware SMS1 disponível, uma captura externa com ROM de diagnóstico é a evidência discriminante para a semântica física.

## 5. Disposição

| Item | Resultado |
|---|---|
| Indexação matemática do shift à direita | **FACT matemático** |
| Prosa SMS Power = bit deslocado para fora | **FACT documental** |
| Pseudocódigo SMS Power = bit 0 pós-shift, na ordem escrita | **FACT documental literal** |
| Ares v148 = latch pré-shift | **FACT de implementação + OBSERVATION de trace** |
| V2 atual = saída derivada pós-shift | **FACT de implementação V2**, sem alteração nesta tarefa |
| Sequência de saída SMS1 = pré-shift | **OBSERVATION-supported** pela reconstrução histórica baseada em amostras; sem captura de borda física direta |
| Arquitetura física de latch independente | **UNKNOWN** |
| Resposta física imediata a noise-control write/reset | **UNKNOWN** |

**Limites preservados:** nenhuma alteração de produção V1/V2; V1 permanece source-only; `Tone2NoiseClockPolicy::BlockUnresolved` permanece default; nenhum gate R2/R3 promovido; PR #1551 permanece aberta e sem merge.


## 6. MAME — auditoria secundária source-only (não arbitra o hardware)

Pin secundário definido em `reference-pins.json`: MAME commit `20d278a27f121c8ef0ca561622267775fa9cab9d`. Nenhum build ou runtime foi executado nesta etapa.

Arquivos e blobs inspecionados:

- `src/devices/sound/sn76496.cpp`, blob `85bae2ff3d26af11460232af3b2472ebe30ec4cd`: `segapsg_device` é construído com feedback mask `0x8000`, taps `0x01` e `0x08`, shift à direita e configuração Sega-style.
- No `sound_stream_update()`, o caminho de ruído atualiza `m_RNG >>= 1` (e insere feedback quando aplicável) e depois atribui `m_output[3] = m_RNG & 1`. Literalmente, o output é derivado do estado pós-shift.
- No mesmo arquivo, `device_start()` inicializa `m_RNG = m_feedback_mask` e `m_output[3] = m_RNG & 1`. O caminho Sega-style de noise-register write também reinicializa o RNG e atualiza `m_output[3]` a partir do RNG.
- `src/devices/video/315_5124.cpp`, blob `e343586abfd580461975e66253ecd194e86d02f4`, instancia `SEGAPSG` na configuração do VDP 315-5124.
- `src/mame/sega/sms.cpp`, blob `b494978702c4368f2f18798d883ec21b12bda74b`, encaminha as escritas SMS pelos ports `0x40–0x7f` ao callback PSG do VDP.

**OBSERVATION — implementação MAME fixada:** a amostra lógica exposta em `m_output[3]` é derivada do bit 0 pós-shift, e o caminho de escrita do registrador de ruído atualiza a saída a partir do RNG reinicializado. Isso difere do Ares v148, que mantém `noise.output` separado e não o atribui no caminho normal de noise-control write.

**Limite:** MAME é a auditoria secundária source-only prevista pelo plano. A divergência Ares/MAME prova somente que as implementações selecionam/atualizam o sinal de saída de forma diferente. Não usar maioria, MAME ou Ares isoladamente para escolher a semântica física SMS1. Não executar MAME nesta etapa.


## 7. Historical SMS sampled-sequence reconstruction (2026-12-04)

New source: [PSG_SMS1_HISTORICAL_NOISE_SEQUENCE_001.md](PSG_SMS1_HISTORICAL_NOISE_SEQUENCE_001.md).

The SMS Power forum thread from 22–25 March 2002 reports a noise algorithm derived from sampled SMS output. Maxim gives initial sequence state 0x4000, taps 0/3 and period 57,337; Heliophobe's follow-up code reads bit 0 before shifting and matches the supplied sample data. This is stronger historical evidence for the **pre-shift output-bit sequence** than the current development-page pseudocode alone.

The 2013–2014 SUPER PSG manual also reports the Sega integrated 16-bit configuration, taps B0/B3, period 57,337 and initial/reset state 0x8000. It is secondary VST documentation and credits SMS.org, Maxim and TmEE, so it is not an independent hardware measurement. One recurrence step maps 0x8000 → 0x4000, so the forum's 0x4000 may be a post-first-shift observation. This remains an inference because the forum capture has no reset synchronization marker.

The 2004 forum's 53,537-state statement is explicitly tentative and conflicts with the 2002 model, direct enumeration (57,337) and 2013 manual. Preserve it as an unresolved historical estimate, not as the accepted period.

**Disposition:** the historical sampled-output model supports pre-shift bit 0 and is recurrence-equivalent to Ares v148. This does not prove a physically separate output latch or settle the output response to noise-control rewrite/reset. The SMS Power development-page pseudocode remains an ordering ambiguity. Physical latch/reset semantics remain UNKNOWN.

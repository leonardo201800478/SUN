# PSG SMS1 — matriz de vetores discriminantes 001

**Status:** documento de pesquisa; evidência de software registrada; validação física NOT RUN.
**Perfil alvo:** SMS1 NTSC-U.
**Referência de compatibilidade:** Ares v148, commit `0aafd85789215e84e1e43415c07d4c88461b7899`.
**Regra:** resultados Ares são OBSERVATION de software, não verdade de silício. Nenhum vetor autoriza alteração de produção isoladamente.

## 1. Objetivo

Separar as hipóteses de saída do LFSR, retenção do output latch, comportamento em mute, reset de host e power-on. Cada vetor fixa estado inicial, ação, eventos esperados, evidência e lacunas. A matriz impede que um teste de escrita seja confundido com reset ou que um estado pós-shift seja tratado como amostra física sem evidência.

## 2. Matriz atual

| ID | Estado inicial / estímulo | Ares v148 observado | SUN V2 observado | Situação / limite |
|---|---|---|---|---|
| OUT-001 | 256 atribuições do latch durante clocks de ruído; comparar bit 0 anterior e posterior ao shift | Latch coincide com bit pré-shift em 256/256; com bit pós-shift em 152/256 | V2 atual deriva saída lógica de `LFSR & 1` pós-shift; no trace de 8.192 ticks há 3.328 divergências de saída; zero divergências de contador/flip/LFSR | **OBSERVATION**; não fecha o instante físico de amostragem |
| WRITE-001 | Output latch ativo; reescrita do controle de ruído no tick 516 | Output permanece 1; LFSR reinicializa para `0x8000` | V2 também reinicializa LFSR na escrita; não representa latch de saída separado | **OBSERVATION**; escrita de ruído não equivale a power/reset |
| MUTE-001 | Output latch ativo; mute no tick 517, clocks durante mute e unmute no tick 550 | Mute preserva output=1; 33 clocks de ruído ocorrem enquanto muted; latch muda para 0 no tick 545; unmute preserva 0 | A V2 digital não implementa roteamento/mute de placa; não inferir equivalência | **OBSERVATION** Ares; mute externo e evolução do chip devem permanecer conceitos distintos |
| RESET-001 | Output latch=1, LFSR=`0x6D34`, counter=15; chamada host `power(true)` no tick 7154 | PSG power limpa output para 0, LFSR=`0x8000`, counter=0; primeiro clock no tick 7155 faz counter 0→16, flip 0→1, LFSR `0x8000`→`0x4000` | V2 não possui integração de reset da máquina; não aplicar esse estado inicial como verdade física | **PASS** do probe Ares; hardware SMS1 **UNKNOWN** |
| POWER-001 | Cold power/startup sem latch previamente ativo | Startup observado com output posterior 0; não havia latch=1 antes da chamada | Estado V2 é sempre fornecido por snapshot explícito; não há fase universal de power-on inferida | Controle de startup apenas; não substitui RESET-001 |
| PCM-001 | GEAR-005 white, GEAR-006 mute/unmute e fixture RESET-001; captura do stream PSG isolado | Primeiro sample não zero=110 a 48 kHz; stream post-resampler/high-pass; YM2413 excluído | PCM integrado V2 ainda não implementado | **OBSERVATION** de pipeline Ares; sample index não prova fase elétrica sem modelo de filtro/latência |
| TONE2-001 | Noise rate 3 derivado do Tone 2 | Cenários experimentais disponíveis, mas fase/relacionamento ainda não resolvidos | `Tone2NoiseClockPolicy::BlockUnresolved` continua default | **BLOCKED / UNKNOWN**; não habilitar em perfil SMS padrão |

## 3. Proveniência dos principais vetores

### OUT-001 / WRITE-001 / MUTE-001

- Workflow Ares output-latch inicial: [#47362705804](https://github.com/leonardo201800478/SUN/actions/runs/47362705804).
- Artefato: [15854907543](https://github.com/leonardo201800478/SUN/actions/runs/47362705804/artifacts/15854907543); ZIP SHA-256 `e3e3386abec1fe0d2fc16a6ebbc7fc8f93802fa5ea59307cb79d6b7652fcf90a`.
- ROM SHA-256 `84a4bcde585d45406b42223b495fab3583144f7073f176a54975cee0979a11d2`; trace SHA-256 `c17107420753c7c444f8ae40b8f667656459d7e48258f21c6eb8fbb3ca674314`.
- O trace registra eventos before/after do latch, LFSR, clock e writes; 256 latch assignments; retenção independente sem divergências em 17.931 fronteiras.

### RESET-001

- Workflow: [#47391370980](https://github.com/leonardo201800478/SUN/actions/runs/47391370980).
- Artefato: [15872075200](https://github.com/leonardo201800478/SUN/actions/runs/47391370980/artifacts/15872075200); ZIP SHA-256 `fa8d2e0c41e317fd25fb17fb5c548482fe20d32755b44f4d1021cc703ad0383d`.
- ROM SHA-256 `f0c227adbb1f7bbf02c2d3c0a6b7fc19f9e3a5bdb763698947161bd2f29a4830`; reset trace SHA-256 `cdf721dd9c23abef8a30ab6c070c41a241c43e43fea4cd1436b9382b903b7ddd`.
- O adaptador invoca a API pública `emulator->root->power(true)` sob `Program::Guard`, igual à expressão do hotkey/menu. Não simula tecla física nem mede hardware.

### PCM-001

- Workflow PSG-only PCM: [#47391371023](https://github.com/leonardo201800478/SUN/actions/runs/47391371023).
- Artefato: [15870851333](https://github.com/leonardo201800478/SUN/actions/runs/47391371023/artifacts/15870851333); ZIP SHA-256 `e74d4590f37aec2cf46c4df4a6fe5c1dc79c74044319ea3707c721c5c17172eb`.
- GEAR-005 ROM SHA-256 `9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3`; GEAR-006 ROM SHA-256 `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a`.

## 4. Referências técnicas e interpretação

- [SMS Power — SN76489](https://www.smspower.org/Development/SN76489) documenta os reloads de ruído `0x10`, `0x20`, `0x40` ou Tone 2, e o shift no evento de subida do contador. A descrição textual da saída como bit deslocado para fora deve ser reconciliada cuidadosamente com o pseudocódigo `ShiftRegister >>= 1; Output = ShiftRegister & 1`; não colapsar as duas convenções de índice.
- [SMS Power — SMS Official Docs](https://www.smspower.org/Development/SMSOfficialDocs) descreve a porta `$7F` e as seleções de clock documentadas Clock/2, Clock/4, Clock/8 e Tone Generator #3. Não define a fase pós-reset do divisor.
- [SMS Power — GG Official Docs / PSG Manual](https://www.smspower.org/Development/GGOfficialDocs) diz que os dados são imediatamente latched e que a saída fica OFF em power-on reset. Não especifica por completo o reset de host/warm reset SMS1.
- Ares v148 é referência de compatibilidade de software. O código e traces não provam o comportamento físico do SN76489 integrado do SMS1.

## 5. Critérios para qualquer promoção de política

1. Um resultado deve ter fixture, SHA, perfil, revisão do emulador de referência, método, trace bruto e checksum.
2. Separar estado do LFSR, latch de saída, contador/divisor, mute de placa, nível digital, DSP/resampler e PCM.
3. Não usar PCM pós-resampler como substituto do trace digital quando a pergunta é sobre estado interno.
4. Não usar o comportamento de Ares ou V1 como prova isolada de silício.
5. Para reset de hardware, exigir evidência primária específica ou captura física. Se indisponível, manter UNKNOWN.
6. Qualquer mudança de produção deve ser isolada, testada contra todos os vetores relevantes e medida em Release; sem mudança de semântica motivada por benchmark.
7. V1 permanece source-only: sem build, execução, teste, CI, cópia de código ou dependência path.

## 6. Próximo passo

Revisar a convenção de índice/bit na descrição SMS Power e construir um pequeno conjunto de vetores determinísticos que separe explicitamente: bit pré-shift, bit pós-shift, retenção de latch em noise-control write, evolução durante mute e reset de host. Sem nova evidência física, os resultados permanecem uma comparação de implementações e nenhuma política de produção deve ser promovida.

**Estado:** nenhum código de produção alterado; `Tone2NoiseClockPolicy::BlockUnresolved` permanece default; nenhum gate R2/R3 promovido.

## 7. BIT-PHASE-001 — reconciliação pré/pós-shift

A análise formal e a proveniência estão em [PSG_SMS1_BIT_PHASE_RECONCILIATION_001.md](PSG_SMS1_BIT_PHASE_RECONCILIATION_001.md).

| Evento | LFSR antes → depois | bit 0 antes | bit 0 depois | Ares output |
|---|---|---:|---:|---:|
| GEAR-005 tick 479 | `0x4002 → 0x2001` | 0 | 1 | 0 |
| GEAR-005 tick 511 | `0x2001 → 0x9000` | 1 | 0 | 1 |
| GEAR-006 tick 479 | `0x0002 → 0x0001` | 0 | 1 | 0 |
| GEAR-006 tick 511 | `0x0001 → 0x8000` | 1 | 0 | 1 |

**OBSERVATION:** os quatro eventos favorecem a interpretação “bit deslocado para fora”/pré-shift na implementação Ares. A ordem literal do pseudocódigo SMS Power (shift à direita e depois ler bit 0) selecionaria o antigo bit 1. Tratar como ambiguidade de fase documental; não declarar qual convenção é fisicamente correta para SMS1.


## 8. Reexecução dos vetores — OUTPUT-LATCH / RESET-LATCH / PCM (2026-12-04)

### OUTPUT-LATCH-001 — Ares v148

- Workflow [#47398921951](https://github.com/leonardo201800478/SUN/actions/runs/47398921951), artefato [15873369026](https://github.com/leonardo201800478/SUN/actions/runs/47398921951/artifacts/15873369026), ZIP SHA-256 `76497d47158e150b6338991f1bbca756fcaa90da87cc027798cd2b767f37a05b`.
- 256 atribuições de latch: pré-shift 256/256; pós-shift 152/256. Noise-control rewrite tick 516 preserva output=1 mesmo com LFSR reiniciado para `0x8000`. Mute tick 517 preserva output=1; 33 clock exits enquanto muted; latch atualiza para 0 no tick 545; unmute tick 550 preserva output=0.
- PCM pós-resampler PSG-only: 48 kHz mono float64 LE, first nonzero sample 110.

### RESET-LATCH-002 — reset de host com latch não-zero

- Mesmo workflow, ROM SHA-256 `f0c227adbb1f7bbf02c2d3c0a6b7fc19f9e3a5bdb763698947161bd2f29a4830`.
- Antes do reset host: counter=5, flip=0, LFSR=`0xB269`, output=1. Depois de `emulator->root->power(true)`: counter=0, flip=0, LFSR=`0x8000`, output=0.
- Primeiro noise clock pós-reset no tick 3421: counter 0→16, flip 0→1, LFSR `0x8000→0x4000`, output permanece 0.
- Reset trace SHA-256 `856a54f2d940c93cdd6bf0bb357feaaf1f56904f918823136a2fce22403e2d27`. Evidência de caminho Ares host API, não de botão/reset físico SMS1.

### PCM-001 — GEAR-005/006

- Workflow [#47398921853](https://github.com/leonardo201800478/SUN/actions/runs/47398921853), artefato [15877077378](https://github.com/leonardo201800478/SUN/actions/runs/47398921853/artifacts/15877077378), ZIP SHA-256 `d3017bf7d77bd44fe2416f3a3ccbf6b8110e809d14399f60af2ec616351157c1`.
- Ambos os fixtures: PSG-only pós-resampler, 48 kHz, first nonzero sample=110, erro=0. YM2413 excluído.
- Comparador SUN Release: 8.191 ticks; zero mismatch em counter/flip/LFSR; saída: 3.520 mismatches GEAR-005 e 994 GEAR-006; primeiro mismatch tick 479. PASS é sucesso do comparador, não equivalência de output.
- GEAR-005 trace SHA-256 `8b6f3f3a61665161d24c5b12d18f8171c5e2a43dfebbe3da7d7d2fe9ebc7088e`; GEAR-006 trace SHA-256 `cf664f34576e136fe50d8f2f7c92605c0816617f34560cd1e1c4c4a9fd6bd464`.

**Limite:** os vetores estabelecem comportamento das implementações Ares/SUN fixadas. Não promovem uma política física SMS1 nem alteram a default Tone2.


## 9. Proveniência e limites das fontes de hardware

- [TI SN76489AN datasheet](https://ftp.whtech.com/datasheets%20and%20manuals/Datasheets%20-%20TI/SN76489.pdf): para o IC discreto, declara que mudança no noise control register limpa o shift register e que a fonte de ruído alimenta um atenuador. Não define a fase do bit de saída nem o latch/reset de host; não é automaticamente o PSG integrado Sega do SMS1.
- [SMS Power — SN76489](https://www.smspower.org/Development/SN76489): histórico registra amostragem de ruído do SMS1 por Charles MacDonald em 21/04/2003, com padrão de bits igual ao SMS2/GG/Genesis. Isso não inclui alinhamento temporal, evento de latch ou reset.
- [John Kortink — SN76489](https://www.zeridajh.org/articles/me_sn76489_sound_chip_details/index.html): medição do SN76489 discreto no Acorn BBC, sequência de 15 bits; não transferir a fórmula output pós-shift/invertida para o SMS1 de 16 bits.
- Classificação: TI = FACT documental limitado ao discrete SN76489AN; SMS Power 2002 = OBSERVATION de modelo pré-shift derivado de amostras SMS; SMS Power history 2003 = OBSERVATION de sequência sem fase; Kortink = OBSERVATION para variante BBC; arquitetura de latch e semântica de write/reset SMS1 = UNKNOWN.

**Correção de escopo:** a nota de histórico 2003 citada acima não especifica fase; a discussão SMS Power de 2002 publica algoritmo de saída pré-shift baseado em amostras SMS. Ver [PSG_SMS1_HISTORICAL_NOISE_SEQUENCE_001.md](PSG_SMS1_HISTORICAL_NOISE_SEQUENCE_001.md). A evidência favorece a sequência pré-shift, mas não prova latch físico nem comportamento de write/reset.

undefined
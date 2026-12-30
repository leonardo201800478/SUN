> **RESULTADO HISTÓRICO — 27/12/2026; não é status da main atual.** A execução documentada usou runtime SHA `1b748d4130144241ecafdc0c7c3e44519367fda9`. A admissão de mapper/controle foi alterada posteriormente pela PR #2240, e o contrato atual `SMS1_NTSC_JAPAN_MAPPER_VDP_IO_ADMISSION_20261224.md` admite `$FFFC` com `0x00` ou `0x80` quando não há SRAM declarada. Portanto, o bloqueio observado `$FFFC <- $80` não deve ser reportado como bloqueio atual. Kenseiden ainda não foi reexecutado neste checkpoint; gameplay atual permanece UNKNOWN/NOT RUN até nova execução com ROM local autorizada. Os hashes e logs abaixo permanecem evidência histórica da execução original.

---

# Validação local de gameplay — Kenseiden (Japan)

**Data:** 27/12/2026
**Classificação geral:** `OBSERVATION` de execução local; não é evidência de identidade física nem de compatibilidade completa.
**Runtime-base:** `1b748d4130144241ecafdc0c7c3e44519367fda9` (`origin/main` à data do teste).
**ROM:** arquivo fornecido pelo usuário, mantido fora do repositório e do CI.

## Resultado executivo

Com o perfil de software `SMS1_NTSC_JAPAN`, bypass explícito de firmware e mapper Sega `Standard` selecionado pelo harness, o runtime leu a imagem e executou cinco instruções Z80. Antes de concluir a primeira linha raster, a CPU tentou escrever `$80` em `$FFFC`. A execução parou com `BlockUnresolved { MapperWriteAuthorizationMissing }`; foram concluídos zero frames e zero scanlines de imagem.

**Conclusão observada:** nesta configuração e com o contrato atual, Kenseiden não alcança a primeira tela; portanto, não demonstrou gameplay nem jogabilidade. Isso não permite concluir se o título seria jogável após tratar a operação de mapper, nem quais outros bloqueios surgiriam depois dela.

## Identidade da mídia e política de boot

A mídia carregada tinha **262.144 bytes**, SHA-256 `7a9c056edfb1b973482430a41074b0b0a076ee4591d5df8f19007e7058cadc93` e SHA-1 `cd349833ff41821635c6242a0b8cef7e071103d5`. O cabeçalho foi reportado como metadado em `0x7FF0`, versão `0`, região `SmsExport` e tamanho `KiB256`. O nome “Kenseiden (Japan)” é o rótulo do arquivo fornecido; não foi usado para inferir região, mapper ou identidade física.

O caminho testado selecionou explicitamente `SMS1_NTSC_JAPAN`, `ExplicitCompatibilityFirmwareBypass` e mapper Sega `Standard`, bancos iniciais `[0, 1, 2]`. Isso é uma escolha de compatibilidade de software, não uma alegação sobre reset físico, BIOS ou silício do console. A sequência automática de controles do harness é aplicada entre frames de software; não modela fase elétrica nem temporização física de input.

## Observação discriminante

No primeiro limite de scanline, o relatório foi:

```text
frame=0 line=1 collected_scanlines=0 psg_samples=3
T-states concluídos=49; CHRONOS ticks=147
instruções concluídas=5; PC=0x00D5
operação pendente: MemoryWrite { address: 0xFFFC, data: 0x80 }
stop_reason: BlockUnresolved { reason: MapperWriteAuthorizationMissing }
completed_frames=0
```

As três amostras PSG são estados digitais capturados pelo backend; não são PCM nem evidência de áudio audível no host. Nenhum frame Mode 4 foi montado nem PPM foi produzido; não houve interação de jogo observável nem evidência de leitura das portas de controle.

**FACT — contrato versionado:** `docs/compatibility/SMS1_NTSC_JAPAN_MAPPER_VDP_IO_ADMISSION_20261224.md` admite escrita em `$FFFC` somente com valor zero; valor não zero permanece `BlockUnresolved`. `crates/sms-memory/README.md` descreve o mesmo limite, e o teste `nonzero_fffc_control_write_blocks_before_chronos_advances` em `crates/sms-machine/src/lib.rs` o protege.

**OBSERVATION — execução desta ROM:** a operação pendente foi `$FFFC <- $80` e o runtime parou antes de avançar até a fronteira seguinte. Duas execuções independentes do binário otimizado produziram logs idênticos. O SHA-256 da ROM antes e depois permaneceu igual.

**HYPOTHESIS/INFERENCE — próximo requisito de compatibilidade:** Kenseiden depende, neste caminho de inicialização, de um efeito de controle do mapper não admitido pelo contrato atual. A semântica necessária para `$80` não foi demonstrada por este teste. Não se deve remover o bloqueio genericamente nem inferir a operação física a partir do perfil de software.

**UNKNOWN:** se e sob quais condições esse valor deve ser admitido em um contrato de compatibilidade do SUN V2; se a ROM exige um mapper/revisão ou estado inicial diferente; e se a execução alcançaria gameplay após esse ponto.

## GUI e limites do ambiente

O app desktop abriu com Slint/WGPU 30 sobre Vulkan usando o adaptador de CPU `llvmpipe` e `SLINT_WGPU_CPU=1`. Isso verifica apenas a abertura da janela nesse ambiente, não desempenho, apresentação sustentada, áudio ou GPU física. O seletor nativo de arquivo não ficou visível após o comando de abertura; por isso a ROM não foi carregada pela GUI e não houve sessão interativa com teclado. A validação do core foi feita pelo harness headless do `SmsRuntime`, não pela GUI.

O harness usa o raster autônomo software-modelado, WAIT da política do perfil e captura PSG digital. Seus limites são os do contrato software-modelado; os resultados não reivindicam contadores H/V, sub-scanline timing ou temporização física.

## Reprodução local

O exemplo manual não inclui nem procura uma ROM específica e não é um teste automatizado de CI. Com uma cópia local autorizada:

```bash
cargo run --release -p sun-sms-runtime --example sms_rom_probe --locked -- \
  "$LOCAL_SMS_ROM" 360 /tmp/sun-kenseiden-frames
```

O caminho do argumento deve apontar para a ROM já presente localmente. O diretório de frames também fica fora do repositório. O exemplo informa hashes da mídia, diagnóstico Z80/CHRONOS, estado de parada, contagem de amostras PSG e, somente se houver um frame Mode 4 completo, digest visual e arquivo PPM.

## Estado da validação

| Critério | Estado | Evidência |
|---|---|---|
| Leitura da ROM local | **PASS** | 262.144 bytes; hashes registrados; hash antes/depois igual |
| Execução do runtime com bypass explícito | **PASS** | Construtor do perfil SMS1 executado sem BIOS |
| Determinismo do primeiro bloqueio | **PASS** | Duas execuções do binário otimizado com logs idênticos |
| Conclusão de um frame de vídeo | **FAIL** | `completed_frames=0`; bloqueio antes da primeira fronteira raster |
| Gameplay/jogabilidade demonstrada | **NOT RUN / NÃO DEMONSTRADA** | A ROM não alcançou uma tela de jogo; leitura/efeito dos controles não foi observado |
| Sessão da ROM pela GUI | **BLOCKED** | O seletor nativo de arquivo não apareceu neste ambiente |
| Áudio audível no host | **NOT RUN** | Apenas três amostras PSG digitais; sem PCM/saída de host |
| GPU física e frame pacing | **NOT RUN** | Adaptador observado é `llvmpipe` CPU |
| Operação não admitida `$FFFC <- $80` | **BLOCKED por contrato** | Somente `$FFFC <- $00` está admitido atualmente |

`SKIPPED` não foi tratado como `PASS`. A conclusão permanece restrita ao ponto de bloqueio observado; os gates VDP, IRQ, demais operações de mapper e comportamento de gameplay após esse ponto não foram exercitados por esta ROM nesta execução.

## Próximo passo técnico

Antes de uma nova tentativa de gameplay, delimitar com evidência a semântica necessária à escrita `$FFFC <- $80` e, se autorizada para o perfil de software, criar um contrato estreito com testes discriminantes para valores aceitos e rejeitados, seleção de slot, efeito no mapa e ausência de avanço CHRONOS nos casos bloqueados. Manter identidade física `UNKNOWN` e fail-closed para valores/revisões sem contrato. Depois disso, repetir o probe e reavaliar, sem antecipar o resultado de VDP/IRQ/PSG que ainda não foi alcançado.

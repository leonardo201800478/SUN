> **Estado Z80 — 27/12/2026:** E7 CLOSED para `SMS1_NTSC_JAPAN`; regressão ED dos 178 reservados MERGED/VALIDATED; harness E8 IMPLEMENTED. Execução ZEXDOC/ZEXALL NOT RUN até fornecer as ROMs v0.21 e confirmar SHA-1. Não versionar ROMs de diagnóstico.

# Catálogo de diagnósticos externos — SMS / Z80 / VDP / PSG

**Escopo:** SUN V2, Sega Master System primeiro.
**Status:** catálogo e harness E8 incorporados; execução ZEXDOC/ZEXALL ainda NOT RUN.
**Política de uso (27/12/2026):** SingleStepTests foi a suíte autorizada durante a reconstrução do Z80. E7 está CLOSED para `SMS1_NTSC_JAPAN`; a regressão ED reserved-opcode está MERGED na PR #2155; o harness E8 CPU-only foi IMPLEMENTED na PR #2156. E8 permanece NOT RUN até os binários locais serem fornecidos e conferirem com os SHA-1 v0.21. Os demais diagnósticos são testes de aceitação pós-implementação, executados por subsistema após seus pré-requisitos.
**Critério:** priorizar programas escritos para exercitar comportamento de consoles reais, com resultados publicados/observados em hardware, e não testes criados para reproduzir peculiaridades de um emulador específico.

## 1. Interpretação da evidência

Estes programas são *hardware diagnostic/test ROMs*. Alguns foram concebidos e calibrados em consoles físicos; outros são padrões visuais, testes funcionais ou benchmarks. Não são todos "testes de silício" no sentido de caracterização elétrica direta do die.

Classificar cada resultado como:

- **FACT:** comportamento descrito em fonte primária/manual ou resultado explicitamente documentado pelo autor.
- **OBSERVATION:** resultado visual/sonoro ou saída capturada em uma execução específica, vinculada à ROM, perfil e SHA.
- **HYPOTHESIS/INFERENCE:** explicação possível para uma divergência.
- **UNKNOWN:** expectativa ou procedência não confirmada.

Uma ROM de diagnóstico não é infalível. Não converter automaticamente o texto "PASS/FAIL" do programa em verdade física. Preservar a observação bruta, verificar o que o teste realmente mede e cruzar divergências com fonte técnica independente. Um teste pode conter erro de expectativa, pressuposto de perfil ou limitação de medição.

## 2. Catálogo

| Recurso | Alvo principal | Uso aprovado no SUN | Limitações / direitos |
|---|---|---|---|
| [ZEXALL-SMS](https://github.com/maxim-zhao/zexall-sms) | Z80 | Exerciser de instruções, flags e CRCs; usar ZEXDOC antes de ZEXALL e selecionar apenas os grupos compatíveis com a CPU implementada | GPL-2.0 no repositório. O binário local ainda não foi correlacionado byte a byte com um release/tag; não redistribuir até fechar essa proveniência. |
| [SMSVDPTest](https://github.com/FluBBaOfWard/SmsVdpTest) / [SMS Power](https://www.smspower.org/Homebrew/SMSVDPTest-SMS) | VDP SMS | Diagnósticos de portas, latches, VRAM/CRAM, H/V counter, IRQ, scroll, colisão e overflow de sprites | O repositório consultado não declara licença de distribuição. Manter ROM local. O próprio guia recomenda pré-requisitos temporais e há discussão pública sobre expectativas incorretas em alguns testes; investigar cada caso. |
| [SMS Test Suite](https://github.com/sverx/SMSTestSuite) | Vídeo, áudio, input e identificação do sistema | Padrões de vídeo, testes interativos de áudio/controles e identificação de BIOS/modelo/região | Não foi encontrada licença explícita no repositório consultado. Manter ROM local; fonte pública não equivale a autorização de redistribuição. Testes visuais/sonoros exigem avaliação humana. |
| [SMS 240 Tester](https://github.com/maxim-zhao/sms-240-tester) | Modos verticais / apresentação | Smoke test para alternar 192, 224 e 240 linhas ao pressionar um botão | Repositório sem licença explícita identificada. Não copiar fonte nem redistribuir ROM compilada. Não é teste abrangente de timing do VDP. |
| [SMS Sound Test](https://github.com/maxim-zhao/sms-sound-test) | PSG SN76489 | Testes auditivos e inspeção do comportamento de tone/noise; versão 1.2 corrige reset indevido do shift register de ruído por frame e rótulos invertidos | Repositório sem licença explícita identificada; a documentação descreve uma disassembly comentada da ROM original de Nicolas Warren. Manter ROM local e não copiar fonte. Não é um oráculo PCM automatizado. |
| [Z80Bench](https://github.com/maxim-zhao/z80bench) | Z80 / I/O VDP | Referência metodológica para contagem de ciclos e benchmark de rotinas; opção de comparar VRAM | Repositório sem licença explícita identificada. Não incorporar o código C#/.NET ao SUN. Desenvolver benchmark nativo Rust, com CHRONOS como única autoridade temporal. Não confundir ciclos emulados com tempo de parede. |

### Regressões de jogos comerciais (aceitação pós-integração)

Além das ROMs diagnósticas, o SUN mantém cenários de compatibilidade de jogos reais. Esses casos não substituem as suítes por subsistema e só podem ser executados quando a máquina SMS correspondente estiver integrada.

- **Road Rash (SMS):** [SMS_GAME_COMPATIBILITY_REGRESSIONS.md](SMS_GAME_COMPATIBILITY_REGRESSIONS.md) — regressão P0 de progressão da tela de título, line-counter reload do VDP e isolamento de Pause/NMI. ROM comercial permanece local, identificada por SHA-256; nunca entra no Git/CI.
- O cenário primário exige progressão autônoma sem Pause ou F5. Usar Pause para destravar a animação é FAIL, não workaround.
- A correção MAME MT09493 mudou o callback de display/line-counter reload em `315_5124.cpp` (HPos 2 → 12). É evidência comparativa, não constante física a importar.
- Game Gear é perfil futuro e possui registro separado; não misturar com a aceitação SMS.

### Versões e revisões observadas

- ZEXALL-SMS: release consultada **v0.21**, tag publicada em 02/10/2025; commit de ponta consultado: `8bfcd2ca594fa95c8dd7be33da64043b706e5480`.
- SMSVDPTest: SMS Power lista versão **1.31**, 04/11/2009; repositório-fonte público em FluBBaOfWard.
- SMS Test Suite: ROM fornecida identifica versão **0.38**; o código-fonte público de sverx define `MAJOR_VER=0`, `MINOR_VER=38`.
- SMS Sound Test: README do projeto descreve versão **1.2**; commit consultado: `fe7349f1bde1b7becf0fbfc054a24a224dc37ae6`.
- SMS 240 Tester: commit consultado: `d3ed663abe438e02e6af369fdd7c8a9b52044fd2`.
- Z80Bench: commit consultado: `9d29cfbb6c99994840ebc1b02a6fd62a1549e1ef`.

Os commits acima identificam o código consultado, não necessariamente a versão exata das ROMs fornecidas pelo usuário.

## 3. Proveniência das ROMs fornecidas para esta campanha

Os arquivos abaixo foram recebidos nesta conversa. Os hashes identificam exatamente os bytes recebidos; não comprovam por si só autor, release ou licença.

| Arquivo local | Tamanho | SHA-256 | Proveniência/licença | Distribuição no Git |
|---|---:|---|---|---|
| `zexall.sms` | 64 KiB | `f7272c50a45d1881492a95276161581fd26f82c94a801b00da8232071df4a28e` | Strings internas creditam FluBBa, Maxim, Eric R. Quinn, Brett K., asynchronous e outros; baseado no ZEXALL de Frank Cringle. Compatível com a família do repositório GPL-2.0, mas release exata não confirmada. | **BLOCKED até SHA-1 corresponder ao release v0.21 e a execução completar os 79 grupos.** |
| `zexdoc.sms` | 64 KiB | `ec8bcc754fc177ec5ab57adba13c69c1ed45c7b1bce0efa07a9e014a695e339f` | Strings internas identificam a mesma família ZEXALL-SMS. README do projeto distingue ZEXDOC (ignora bits não documentados) de ZEXALL. Versão exata não confirmada. | **BLOCKED até SHA-1 corresponder ao release v0.21 e a execução completar os 79 grupos.** |
| `SMSVDPTest.sms` | 32 KiB | `2b64b55ded7406aecf60a85547639dd4a0ab9f9c212a04676b79e15e8711f3a0` | Nome sugere SMSVDPTest; o hash ainda não foi comparado ao ZIP oficial v1.31. Sem licença explícita localizada. | **Não redistribuir.** |
| `SMS Test Suite  V038.sms` | 32 KiB | `edbe62071e94cbd10faa51f9035159f36b1b2fae8e3e4bec2a0f20848d877ebb` | Strings internas: devkitSMS e versão 0.38; compatível com o projeto sverx/SMSTestSuite. Sem licença explícita localizada. | **Não redistribuir.** |

### Política de armazenamento

- O diretório `SUN-V2/tests/roms/` é reservado exclusivamente para ROMs diagnósticas SMS fornecidas localmente.
- Os binários `.sms`/ `.SMS` ficam ignorados pelo Git. Não entram em commits, PRs, releases, CI, pacotes ou artefatos públicos.
- O diretório contém apenas documentação/rastreamento versionado. O usuário copia as ROMs para ele em sua máquina.
- As ROMs são temporárias para a campanha de testes e podem ser removidas após a validação. Não são assets de produto.
- Não adicionar ROMs de terceiros ao Git só porque estão publicamente disponíveis para download.
- Uma licença permissiva ou GPL precisa ser verificada para o arquivo binário específico, incluindo fonte correspondente, avisos e obrigações aplicáveis. A ausência de licença explícita significa **sem permissão presumida**.

## 4. Política de fases: reconstrução versus aceitação

### Durante a reconstrução do Z80

- **SingleStepTests:** autorizado para uso incremental durante a reconstrução. Cada caso deve ser selecionado conforme a semântica já implementada e comparar estado inicial, operação, estado final, registradores, flags e memória, quando aplicável. Registrar a origem e versão exata do corpus, o caso executado e a divergência observada.
- Nenhuma ROM de diagnóstico isolada é critério geral de conclusão do Z80. SingleStepTests foi a suíte incremental de reconstrução; ZEXDOC/ZEXALL são a validação E8 complementar, condicionada aos pré-requisitos e ao subconjunto explicitamente declarado.
- SingleStepTests não substitui o modelo de referência independente exigido pela arquitetura nem autoriza antecipar os gates R1–R5.

### Após conclusão dos subsistemas

Os demais recursos deste catálogo constituem uma bateria de aceitação e regressão funcional. Devem ser executados somente depois que o subsistema correspondente estiver concluído e integrado. O objetivo é detectar e localizar classes de falha sem depender de gameplay prolongado; não se presume que todo programa apresente uma descrição precisa da instrução defeituosa. A saída bruta, o teste/subteste, o estado e o ponto da falha devem ser preservados para reduzir o caso e identificar a causa.

**Z80:** E7 CLOSED para `SMS1_NTSC_JAPAN`; regressão ED MERGED; harness E8 IMPLEMENTED, mas execução NOT RUN. Quando os binários locais forem disponibilizados e validados pelo SHA-1 v0.21, executar ZEXDOC primeiro e ZEXALL depois.
**VDP:** SMSVDPTest e SMS 240 Tester após VDP, contadores, IRQ e apresentação implementados.
**PSG/áudio:** SMS Sound Test e a parte de áudio da SMS Test Suite após o PSG integrado.
**Sistema/input/vídeo:** SMS Test Suite após os recursos correspondentes estarem implementados.

## 5. Plano de execução por pré-requisito

| Etapa | Diagnóstico | Pré-requisito | Estado inicial |
|---|---|---|---|
| Z80 semântico | ZEXDOC | E7 fechado; ED reserved MERGED; harness disponível; confirmar SHA-1 v0.21 no arquivo local; executar em Release e aprovar os 79 grupos CRC | BLOCKED / NOT RUN — aguardando ROM local e execução |
| Z80 ampliado | ZEXALL subset | ZEXDOC subset PASS; grupos adicionais selecionados; política de flags não documentados por perfil; proveniência do binário confirmada | BLOCKED / NOT RUN — depende do ZEXDOC |
| VDP | SMSVDPTest | Máquina SMS integrada, I/O, VDP, contadores, IRQ e raster correspondentes ao teste | BLOCKED / NOT RUN |
| Modos verticais | SMS 240 Tester | VDP integrado e renderização dos modos 192/224/240 implementada | BLOCKED / NOT RUN |
| PSG | SMS Sound Test / áudio da SMS Test Suite | PSG SN76489 integrado e caminho digital determinístico | BLOCKED / NOT RUN |
| Sistema/input | SMS Test Suite | Mapa de memória, portas, BIOS/profile detection e input implementados conforme cenário | BLOCKED / NOT RUN |
| Desempenho | Z80Bench como referência; benchmark Rust próprio | Fatia integrada, perfil Release, baseline reproduzível e autoridade CHRONOS | BLOCKED / NOT RUN |

**Não executar a ROM completa ZEXALL como primeiro passo.** Começar por ZEXDOC e grupos que correspondam à semântica já implementada. Não declarar uma suite completa PASS se grupos foram omitidos; registrar subconjunto, grupos executados e cobertura restante.

## 6. Regras de execução e interpretação

Cada execução deve registrar:

1. commit SHA exato do SUN V2;
2. nome, tamanho e SHA-256 da ROM;
3. origem, versão/tag/commit do projeto de teste e licença conhecida;
4. perfil SMS (região/clock/VDP) e estado inicial;
5. método de execução, harness, comandos e limites;
6. resultado bruto, screenshot/trace quando aplicável e limitações;
7. classificação FACT / OBSERVATION / HYPOTHESIS / UNKNOWN;
8. status `PASS`, `FAIL`, `BLOCKED` ou `NOT RUN`; `SKIPPED` nunca equivale a PASS.

Para testes visuais/sonoros, não depender apenas de screenshot ou audição subjetiva: capturar também estados, eventos de barramento, registros/portas e saída digital quando o teste permitir. A captura não deve mudar o tempo virtual.

### Restrições arquiteturais

- CHRONOS permanece a única autoridade temporal. Nenhum test harness, benchmark ou dispositivo avança ciclos em clock próprio.
- Não inserir hooks por instrução na GUI. Instrumentação pertence ao backend/test harness e deve ser coarse-grained.
- Não transformar timings descritos por um autor de teste em FACT sem confirmar perfil e evidência.
- Não alterar hardware para fazer a ROM passar.
- Divergência de um teste exige reduzir o caso, auditar a expectativa, identificar o limite observável e buscar fonte independente antes de alterar produção.
- Nenhum resultado destes diagnósticos conclui F2 isoladamente. F2 exige máquina SMS vertical CPU + barramento/memória/cartucho + VDP + PSG + CHRONOS integrados.

## 7. Fontes

- ZEXALL-SMS: https://github.com/maxim-zhao/zexall-sms
- SMSVDPTest: https://github.com/FluBBaOfWard/SmsVdpTest
- SMS Power SMSVDPTest: https://www.smspower.org/Homebrew/SMSVDPTest-SMS
- Discussão técnica SMSVDPTest: https://www.smspower.org/forums/10695-SMSVDPTester
- SMS Test Suite: https://github.com/sverx/SMSTestSuite
- SMS Sound Test: https://github.com/maxim-zhao/sms-sound-test
- SMS 240 Tester: https://github.com/maxim-zhao/sms-240-tester
- Z80Bench: https://github.com/maxim-zhao/z80bench


## E8 — proveniência fixada e harness disponível (27/12/2026)

**Fonte oficial:** [maxim-zhao/zexall-sms, release v0.21](https://github.com/maxim-zhao/zexall-sms/releases/tag/v0.21), tag commit `8bfcd2ca594fa95c8dd7be33da64043b706e5480`. O ZIP oficial `ZEXALL-SMS-0.21.zip` tem SHA-256 `704e39402516fba832b923395c7579b617896e1f00d2f036696342ab4b5fde7c`. Licença GPL-2.0: executar, nunca versionar as ROMs.

**Hashes individuais de referência (cross-check independente em [emuforge/sgemu docs](https://github.com/emuforge/sgemu/blob/main/docs/development.md)):**
- `zexdoc.sms`: SHA-1 `23e895db089b03d11ea7b448e3f61c4b427279b1` — build sem `UndocumentedFlags`.
- `zexall.sms`: SHA-1 `3cdb58bfe62d5374fd8d7cd3df35c2b4f806924c` — build com `UndocumentedFlags`.

O Makefile no tag v0.21 confirma a distinção de build: ZEXDOC é montado sem a definição `UndocumentedFlags`; ZEXALL com ela. Cada imagem tem 64 KiB; o harness mapeia os primeiros 48 KiB e captura a saída SDSC Debug Console nos ports `$FD` (texto) e `$FC` (comando suspend `$01`). O programa reporta 79 grupos CRC e SCF/CCF counts.

**Harness SUN:** `crates/z80-core/tests/workload_fixture.rs`, testes ignorados `zexdoc_v021_documented_flags_full_conformance` e `zexall_v021_undocumented_flags_full_conformance`. São CPU-only, usam o microsequenciador T-state do core e não validam VDP, mapper, BIOS ou runtime SMS. Exigem Release e arquivos externos:
```powershell
$env:SUN_ZEXDOC_ROM = "C:\caminho\zexdoc.sms"
cargo test --release -p sun-z80-core --test workload_fixture zexdoc_v021_documented_flags_full_conformance -- --ignored --nocapture

$env:SUN_ZEXALL_ROM = "C:\caminho\zexall.sms"
cargo test --release -p sun-z80-core --test workload_fixture zexall_v021_undocumented_flags_full_conformance -- --ignored --nocapture
```

**Status:** harness IMPLEMENTED; execução E8 NOT RUN. Os SHA-256 das cópias locais anotados anteriormente não podem ser correlacionados ao SHA-1 oficial sem os bytes das ROMs. Os binários não estão anexados ao workspace desta sessão. Não executar nem declarar E8 PASS até fornecer as cópias locais e o harness confirmar os SHA-1 acima.

### Achados e correções da campanha de 28/12/2026

- **SMSmemtest v0.40:** o asset ZIP oficial continua pinado por 4.017 bytes e SHA-256 `850a6dc03e01c9e5600e1cf8920d28abd51a1cfe5308f58772d7e72e152fc184`. A extração no runner produziu uma ROM de 65.536 bytes; o manifesto antigo esperava 32.768 e impedia o download. PR #2191 corrigiu `expected_rom_size_bytes` para 65.536. O SHA-256 da ROM extraída ainda precisa ser capturado e fixado a partir do novo artefato; não inferir a partir do hash do ZIP.
- **ZEXALL Quick — primeira divergência:** PC `0x1F5D`, instrução `DD CB 00 46` (`BIT 0,(IX+0)`), read de `0xC100`, valor `0x80`, transação `9379`. O Z80 passava de `IndexedCbEffective` em T3 para `IndexedCbEffectivePending` em T4 mantendo a mesma transação, mas `memory_read_pins()` sinalizava `transaction_complete=true` em T3. O bridge concluía o ledger no T3; a conclusão prevista no T4 recebia `Adapter(StaleKey)`. A correção em PR #2191 mantém `IndexedCbEffective` aberto no T3 e finaliza no T4. A regressão exige `transaction_complete=false` em T3 e `true` em T4, percorre a matriz dos 512 subopcodes DD/FD-CB. CI do SHA da correção ainda pendente; não marcar PASS antes do run.
- **Classificação de CI:** o job VDP misturava testes/geração de fixtures com runtime de ROM e downloader homebrew. A falha no download era agregada como `VDP_WINDOWS=failure` mesmo com os testes/fixtures VDP aprovados. PR #2191 separou outputs de VDP, ROM sintética, download e runtime homebrew e tornou o quality gate individual por trilha. Validar YAML/actionlint e resultados no novo SHA antes de aceitar a correção do gate.
- **Frames sintéticos anteriores:** as capturas PPM examinadas eram uniformemente verdes (uma cor; 49.152 pixels não pretos) e idênticas entre si. Embora satisfizessem o marcador sintético do probe, não constituem prova visual discriminante de tiles/sprites ou gameplay. Exigir os critérios de `--acceptance` para homebrews e inspecionar imagens reais antes de qualquer alegação de vídeo funcional.

## 3. Homebrew de licença permissiva — aceitação automatizada

A partir da PR #2191, a CI baixa ROMs externas apenas para o diretório temporário do runner Windows x64. Nenhum binário é versionado no SUN. Cada download é registrado com origem, licença, tamanho e SHA-256; assets com digest oficial ou Git blob imutável são verificados antes da execução. Um asset sem digest publicado fica explicitamente marcado como bootstrap até que o SHA-256 observado seja fixado no manifesto.

| ROM | Licença | Cobertura primária | Limite conhecido |
|---|---|---|---|
| [SMSmemtest v0.40](https://github.com/sverx/SMSmemtest) | Unlicense | RAM de trabalho, VRAM e detecção de cart RAM | A tela do teste é observação do programa; validar seus pressupostos de hardware. |
| [Raposa do Sol v0.20](https://github.com/jflores82/raposadosol) | MIT | Mapper Sega de 64 KiB, SRAM, VDP, sprites, PSG e amostras PCM | SRAM de cartucho ainda não está no contrato atual; executar para localizar a primeira operação bloqueada, sem declarar PASS prematuro. |
| [2048-SMS v1.02](https://github.com/grz0zrg/2048-SMS) | BSD-3-Clause | Cartucho fixo 32 KiB, tilemap Mode 4 e controles | Não é teste de bankswitching nem oráculo de áudio. |
| [Skyhaul v0.0.1](https://github.com/haroldo-ok/skyhaul-sms) | MIT | Background, sprites, controles, loop contínuo e PSG | O jogo limita sua própria lógica a 30 atualizações/s; isso não é limite do emulador. O autor documenta testes por harness e não certifica hardware físico. |

O catálogo distingue `runtime_acceptance=true` de ROMs `exploratory_only`. Nesta revisão, somente 2048-SMS está admitida para aceitação automatizada. SMSmemtest permanece exploratória porque sua saída não produziu Mode 4 e a causa ainda não foi isolada. Raposa do Sol e Skyhaul também permanecem exploratórias: os fontes consultados usam SMSlib cuja tabela `VDPReg_init` grava R0=`0x04` (M3=0), combinação que o renderer 315-5124 mantém em `BlockUnresolved(Mode4M3ClearUnresolved)`. Esse bloqueio é preservado pelo contrato atual; não é convertido em PASS nem removido para acomodar as ROMs.

O `sms_rom_probe --acceptance` não exige marcadores artificiais verdes. Exige 360 frames concluídos, admite no máximo o primeiro frame como `Unconfigured` durante a inicialização e exige Mode 4 em todos os frames restantes. **A saída visível precisa ser sustentada:** pelo menos 75% dos frames Mode 4 devem conter simultaneamente duas ou mais cores e pelo menos 512 pixels não pretos; uma tela transitória ou um único frame colorido não pode aprovar a ROM. Também exige pelo menos duas imagens distintas e, nas ROMs marcadas, amostras PSG ativas em qualquer canal. O script de controles usa pulsos de um frame (START no início e direções em fronteiras espaçadas), em vez de manter START/RESET pressionado por 60 frames — o que reiniciava repetidamente jogos como 2048-SMS. Registra tamanho e SHA-256 da ROM, mapper detection, PC/CHRONOS, hashes FNV-1a dos frames e métricas de cores/pixels/PSG. ROMs `exploratory_only` são executadas para preservar logs, mas não contam como aceitação.

**Limites atuais da evidência (não promover além disto):**
- **Runtime/framebuffer:** o probe chama diretamente `SmsRuntime` e valida o frame Mode 4 que ele retorna. Ele não executa `SmsWgpuPresenter::present_sms_frame`; portanto não comprova upload WGPU nem entrega ao desktop.
- **Áudio:** o probe captura amostras digitais do PSG no runtime, mas não compõe `SmsAudioSession`, `PsgPcmPipeline` nem `WasapiPcmSink`; não comprova PCM produzido/aceito pelo sink nem áudio físico.
- **Controles:** `scripted_input` agora aplica pulsos de um frame em fronteiras do frame (START e direções), evitando reinicializações causadas por botão mantido. A variação de framebuffer é registrada, mas ainda não existe uma assertion individual que associe cada pulso direcional a uma mudança de estado específica; portanto a resposta causal completa dos controles segue sem aprovação.
- **Rastreamento de hardware:** o manifesto registra mapper detectado e o probe loga PC/CHRONOS/frames/PSG, mas ainda não apresenta uma trilha por ROM de bancos selecionados, leituras/escritas de barramento/RAM/VRAM/CRAM/I/O nem primeira operação bloqueada de SRAM. Essa instrumentação limitada permanece necessária.
- **Taxa de atualização:** o runtime usa raster software-modelado; não há evidência física/host de 50/60 Hz nesta aceitação.

A aceitação atual, quando PASS, demonstra execução reproduzível de software homebrew até a saída digital do `SmsRuntime` (framebuffer e captura PSG), sob `SMS1_NTSC_JAPAN` com bypass de firmware explicitamente declarado. Ela **não** certifica Presenter, Audio Session/Host, dispositivo físico, resposta de controles, nem identidade de silício. Essas trilhas devem receber relatórios e gates separados; não rebaixar as exigências para produzir PASS.

O catálogo separado de [YM2413-TestRom](https://github.com/JoppyFurr/YM2413-TestRom) tem licença MIT confirmada e fica reservado para a trilha FM japonesa, após a primeira fatia SMS com PSG. [Binary Gunner](https://github.com/haroldo-ok/binary-gunner) também declara MIT e será candidato adicional de estresse de sprites/controles após estabilizar os quatro primeiros casos.

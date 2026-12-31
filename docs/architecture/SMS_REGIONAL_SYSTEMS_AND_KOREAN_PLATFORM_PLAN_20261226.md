> **Atualização de estado — 31/12/2026 (PR #2257):** o escopo abaixo foi parcialmente superado pelas integrações na main. SG-1000 possui máquina dedicada e integração desktop; SMS1/SMS2 e caminhos regionais estão integrados; o SMS coreano/Gam*Boy permanece uma variante regional da família SMS. A camada de memória SMS inclui Korean mapper e 11 variantes de Korean multi-cartridge. Esta integração não transforma CRC32 em identidade física nem prova compatibilidade de todos os títulos coreanos. O Samsung built-in game/firmware continua sendo um tema distinto do suporte a cartuchos Korean mapper e só deve ser declarado funcional se houver contrato de boot e evidência próprios. Game Gear é a próxima plataforma autorizada e será implementada como sistema próprio.

---

> **Atualização de estado — 30/12/2026 (main pós-PR #2244; checkpoint documental: `7dbaad7584cf7f7b3f2c8df62e5d44e37abc04f0`).** Este plano não deve mais ser lido como “implementação funcional PENDING” em bloco nem como sequência condicionada à PR #2138. A PR #2243 integrou perfis de software SMS1/SMS2, caminhos VDP de 192/224/240 linhas, opções de vídeo, BIOS scan/BIOS-only e suporte de mappers; a PR #2244 integrou a composição de áudio PSG/DSP no desktop. Isso é suporte de software V2 nos limites dos contratos, não prova de identidade física universal. O Samsung Gam*Boy II como plataforma independente, a admissão exclusiva de software Korea e o boot do firmware interno Samsung continuam pendentes. PAL-M é representado nos perfis de software atuais com `VdpRegion::Ntsc` para a geometria/caminho VDP de 60 Hz; isso não constitui modelo físico PAL-M nem medição de clock PAL-M. Consulte [estado operacional](../../OPERATIONAL_STATE_20261230.md), [matriz de capacidades VDP](SMS_VDP_PART_NUMBER_CAPABILITY_MATRIX.md) e contratos por perfil.

**Status atual:** opções de SMS1/SMS2/região e caminhos VDP integrados parcialmente; Samsung/Korea e identidade física completa permanecem não admitidos. A auditoria de 30/12 encontrou identidade de contexto SMS1 hardcoded para todos os perfis no runtime; isolamento de I/O e clock por perfil não estão validados. Consulte SMS_SOFTWARE_PROFILE_CONTEXT_AND_CLOCK_AUDIT_20261230.md.

---

# SUN V2 — SMS1/SMS2 regionais e plataforma Samsung Gam*Boy II

**Status original (26/12):** escopo aprovado; status de implementação superseded pela atualização de 30/12 acima.
**Data:** 2026-12-26.
**Dependência:** concluir e integrar integralmente o Z80 pela PR #2138 antes de abrir a próxima PR de produção.
**Natureza:** contrato de escopo e plano; não promove suporte de hardware, clocks, BIOS, boot, I/O ou gameplay.

## 1. Decisão

O SUN V2 oferecerá duas plataformas:

1. **Sega Master System** — sistema principal, com modelos comerciais SMS1 e SMS2 e regiões Brasil, USA, Europa e Japão.
2. **Samsung Gam*Boy II** — sistema independente para o Master System coreano. Software classificado como Korea só poderá ser carregado neste sistema e será rejeitado pelos perfis comuns SMS1/SMS2.

A separação é de identidade de sistema e política de admissão de mídia, não um fork do Z80, VDP, PSG ou demais cores. Componentes comuns permanecem compartilhados; diferenças são fornecidas por perfis imutáveis e adapters específicos.

Nome visível: **Samsung Gam*Boy II**. Identificador técnico recomendado: samsung-gamboy-ii. A entrada existente samsung-gamboy-ii-korea-alex-kidd continua sendo identidade de firmware/conteúdo, não o identificador da plataforma.

## 2. Inventário V2 existente

- SmsSoftwareProfile contém apenas SMS1_NTSC_JAPAN.
- preferences.rs já persiste firmware_console=sms1|sms2|samsung e regiões brazil|usa|europe|japan|korea, além de slots de firmware por console/região.
- firmware_manager.rs já valida SamsungGamBoyIiKoreaAlexKidd somente para região Korea e console samsung.
- sms-firmware já cataloga “Samsung Gam*Boy II Korea Alex Kidd”, Market::Korea, Console::SamsungGamBoyIi, 128 KiB, BuiltInGameFirmware. Mapping::Unresolved e MappingUnresolvedBootUnverified são intencionais.
- FIRMWARE_BOOT_001_SMS.md lista Korea Alex Kidd, mas declara mapping e boot não validados.
- SmsHardwareProfileIdentity possui nove dimensões físicas obrigatórias; não pode ser reduzido nem preenchido por nome comercial/região.
- SMS2/315-5246 ainda não é perfil V2 implementado/validado.

Esses elementos são base reutilizável, não prova de suporte funcional.

## 3. Matriz comercial/regional

| Sistema | Modelo | Mercado | Padrão inicial |
|---|---|---|---|
| Sega Master System | SMS1 | Japão | NTSC |
| Sega Master System | SMS1 | USA | NTSC |
| Sega Master System | SMS1 | Europa | PAL |
| Sega Master System | SMS1 | Brasil | PAL-M |
| Sega Master System | SMS2 | Japão | NTSC |
| Sega Master System | SMS2 | USA | NTSC |
| Sega Master System | SMS2 | Europa | PAL |
| Sega Master System | SMS2 | Brasil | PAL-M |
| Samsung Gam*Boy II | Samsung Gam*Boy II | Coreia | perfil coreano próprio; identidade física pendente |

SMS1/SMS2 são modelos comerciais. 315-5124/315-5246 são part numbers/famílias de VDP. A relação usual não é universal e possui exceções. A seleção SMS1/SMS2 não pode selecionar automaticamente o VDP físico. O part number deve ser independente e vir de identidade física aceita ou de perfil de compatibilidade de software explicitamente autorizado.

PAL-M deve existir como padrão distinto; nunca convertê-lo automaticamente em PAL ou NTSC.

## 4. Domínios de clock e áudio

CHRONOS continua a única autoridade temporal. Todos os clocks devem usar razões inteiras/racionais e parâmetros tipados, sem ponto flutuante no núcleo e sem temporização na GUI.

### 4.1 Referências documentadas

| Padrão | Z80/PSG input clock | Divisor interno PSG | Classificação |
|---|---:|---:|---|
| NTSC | 3.579545 MHz | /16 | Referência SMS Power; Z80 e PSG compartilham o clock de entrada no modelo documentado |
| PAL | 3.546893 MHz | /16 | Valor SMS Power; MAME deriva também 3.546895 MHz |
| PAL-M | 3.575611 MHz | /16 | Candidato do modelo MAME (10.726833 MHz / 3), não medição da placa TecToy |

A frequência real do Z80/PSG nas placas TecToy-alvo permanece UNKNOWN. O perfil PAL-M poderá ser representado, mas não admitido como identidade física medida nem promovido com base apenas no candidato MAME. Cada parâmetro precisa de origem, classe de evidência e revisão.

O divisor /16 pertence ao PSG; não inserir divisor externo Z80→PSG no host.

### 4.2 VDP e relações

- Manter Z80, PSG, VDP e pixel clock como domínios independentes.
- Relações nominais como VDP input/Z80 3:1 e observações como VDP pixel/Z80 3:2, 342 pixels/linha e 228 Z80 T-states/linha só podem ser aplicadas ao perfil/revisão sustentado pela fonte.
- Não propagar relação de um perfil NTSC para PAL, PAL-M ou Samsung.
- Fase, epoch, origem de contagem, reset e bordas físicas não documentadas permanecem UNKNOWN.
- SMS2 usa capacidades específicas do 315-5246 somente quando o part number estiver selecionado/admitido. Resoluções 224/240 e sprite zoom não podem vazar para 315-5124.
- PAL-M precisa de contrato regional próprio para counters, geometria e encoder; sem equivalência implícita.

### 4.3 FM/YM2413

- FM é capability opcional de hardware, independente de região/modelo comercial.
- O perfil japonês SMS1 já autorizado pode declarar FM somente dentro de seu contrato explícito; não inferir que toda unidade japonesa tem FM.
- O clock candidato YM2413 de 3.579545 MHz (10.738635 MHz / 3) está documentado para Japanese SMS; não copiá-lo para outros perfis sem evidência.
- A PR pausada do port YM2413 permanece fora deste escopo e não será reativada incidentalmente.

## 5. Samsung Gam*Boy II — plataforma coreana

### 5.1 Identidade e isolamento

Criar o sistema samsung-gamboy-ii, visível como Samsung Gam*Boy II. Terá perfil próprio de sistema, mercado Korea, política de firmware/boot, regras de mídia e parâmetros regionais. Não será uma quinta região dentro da lista de Sega Master System.

Compartilhar cores V2 quando equivalência for demonstrada. Diferenças serão expressas por composição, perfis e adapters; nunca copiar arquitetura V1 ou duplicar o Z80.

### 5.2 Firmware catalogado

A entrada Samsung Gam*Boy II Korea Alex Kidd tem:
- ID samsung-gamboy-ii-korea-alex-kidd;
- mercado Korea;
- console Samsung Gam*Boy II;
- classe BuiltInGameFirmware;
- tamanho 128 KiB;
- mapping Unresolved;
- boot MappingUnresolvedBootUnverified.

O catálogo não comprova mapeamento, visibilidade de slots, reset ou inicialização do jogo interno. A plataforma deve reutilizar a identidade existente, mas bloquear boot até contrato e testes discriminantes resolverem o mapping. Não tratar esse firmware de jogo interno como BIOS convencional nem convertê-lo em cartucho sintético.

### 5.3 Admissão exclusiva de ROMs coreanas

- Classificar software por metadados confiáveis de catálogo/manifesto e identidade de conteúdo, não pelo nome do arquivo.
- Software explicitamente classificado como Korea só é admitido pelo sistema samsung-gamboy-ii.
- Sega Master System rejeita software Korea com erro tipado e diagnóstico explícito; sem fallback automático.
- Samsung rejeita software de outros mercados quando não houver compatibilidade documentada.
- Mercado UNKNOWN, cabeçalho ausente ou metadados conflitantes não podem ser promovidos por heurística. Execução deve falhar fechada quando a admissão não puder ser provada.
- Aplicar a regra no loader/runtime, não apenas ocultando opções na GUI. A GUI reflete a política, mas não é autoridade de admissão.

## 6. Arquitetura de perfis

Separar os conceitos:
1. SystemId: sega-master-system ou samsung-gamboy-ii.
2. CommercialModel: SMS1, SMS2 ou Samsung Gam*Boy II.
3. Market: Japan, USA, Europe, Brazil, Korea.
4. VideoStandard: NTSC, PAL, PAL-M.
5. VdpPartNumber: 315-5124, 315-5246 ou UNKNOWN.
6. ClockProfile: domínios, frequências, razões, origem e classe de evidência.
7. AudioCapabilities: PSG conforme hardware; YM2413 somente quando demonstrado.
8. FirmwareProfile: identidade validada, console, mercado, revisão, built-in content e mapping/boot disposition.
9. CartridgeAdmissionProfile: mercado compatível e exclusividade Korea.

Perfil de software preenche somente campos de compatibilidade autorizados; nunca prova identidade física de nove campos.

## 7.1 Estado de implementação revisado — 30/12/2026

| Frente | Estado observado na main | Limite que permanece |
|---|---|---|
| Perfis de software SMS1/SMS2 | INTEGRADO | Perfis de software não substituem identidade física de nove campos. |
| VDP 315-5124/315-5246 | INTEGRADO para seleção Mode 4 e renderização scanline; 224/240 disponíveis conforme part number/região | Não declarar todos os efeitos de sprite/flags/timing como validados; zoom horizontal SMS1 continua bloqueado. |
| Regiões NTSC/PAL/PAL-M | OPÇÕES DE SOFTWARE INTEGRADAS | PAL-M é perfil regional de software com caminho VDP de 60 Hz modelado por `VdpRegion::Ntsc`; não é uma identidade física/clock PAL-M medida. |
| Mappers Sega/Codemasters/Korean e extensões admitidas | SUPORTE DE SOFTWARE INTEGRADO | A seleção e autorização de cada mapper continuam sujeitas ao contrato e aos testes de cada perfil. |
| Firmware scan e BIOS-only boot | INTEGRADO NO DESKTOP | Não equivale a boot físico universal nem a admissão de todos os firmwares/perfis. Samsung built-in game continua sem mapping/boot resolvido. |
| Samsung Gam*Boy II como sistema independente | NÃO INTEGRADO | Firmware interno e identidade de plataforma permanecem sem contrato de boot aceito. |
| Exclusividade de software Korea no Samsung | NÃO DEMONSTRADA / NÃO INTEGRADA | Não assumir que a existência de um Korean mapper equivale a uma plataforma Samsung ou política de admissão Korea. |
| GUI para seleção de console/região e apresentação | PARCIALMENTE INTEGRADO | As opções desktop não concedem autoridade temporal nem provam suporte físico. |

A sequência abaixo é o plano original de 26/12 e deve ser interpretada como histórico de planejamento. A dependência “PR #2138” foi superada pelo fechamento limitado de F1 Z80 (#2223) e pelas integrações posteriores #2243/#2244; não é um gate atual para os itens já integrados.

## 7. Etapas de implementação após conclusão do Z80

| Etapa | Entrega | Testes discriminantes |
|---|---|---|
| SMS-REG-01 | Contratos SystemId/model/market/video/VDP/clock e perfis imutáveis | Oito combinações SMS1/SMS2 × região; sem inferência entre campos |
| SMS-REG-02 | Perfis de clock NTSC/PAL/PAL-M e relações CHRONOS | Aritmética inteira, taxas derivadas, replay/partição; PAL-M UNKNOWN não promovido |
| SMS-REG-03 | Integração SMS2/315-5246 | Mode 4 192/224/240, endereços mascarados, sprites/zoom e fail-closed 315-5124 |
| SMS-REG-04 | Firmware por modelo/mercado/revisão | Matriz de firmware; desconhecido/incompatível/BIOS ausente falham sem fallback |
| SMS-REG-05 | Plataforma Samsung Gam*Boy II | Boot/mapping do firmware após evidência; sem BIOS HLE |
| SMS-REG-06 | Exclusividade de cartuchos coreanos | Korea→Samsung PASS; Korea→SMS1/SMS2 REJECT; Unknown→fail-closed; não-Korea→Samsung REJECT salvo regra explícita |
| SMS-REG-07 | GUI de sistemas/configurações | Sistema separado, modelo/região, firmware e diagnósticos; GUI não controla ciclos |
| SMS-REG-08 | Integração de máquina/snapshot/replay | Snapshot inclui SystemId/perfil/clock/firmware/media identity; restore incompatível bloqueia |
| SMS-REG-09 | Validação diferencial e gates | Testes por perfil, determinismo e CI aplicável; nenhuma ROM/BIOS versionada |

A implementação será dividida em PRs pequenas e sequenciais depois da PR #2138, respeitando uma única PR de produção aberta por vez. Atualizar matrizes, ADRs, WORK_STATE/OPERATIONAL_STATE e roadmap a cada PR. Validar no SHA exato; SKIPPED nunca é PASS.

## 8. Critérios de aceitação

- SMS1 e SMS2 selecionáveis como modelos comerciais sob Sega Master System.
- Brasil, USA, Europa e Japão disponíveis para ambos, com padrão de vídeo explícito.
- PAL-M distinto e sem clock físico inventado.
- VDP 315-5124 e 315-5246 representados separadamente do modelo comercial.
- SMS2 não reutiliza silenciosamente comportamento 315-5124 onde há diferença documentada.
- Samsung Gam*Boy II aparece como sistema independente, não como região do SMS.
- Software Korea rejeitado no Sega Master System e aceito somente no Samsung, com testes de loader/runtime.
- Firmware Samsung existente identificado pelo catálogo/hash, mas mapping/boot permanece bloqueado até resolução e validação.
- BIOS/ROM nunca entram no Git, CI ou uploads.
- CHRONOS permanece autoridade temporal; nenhuma lógica de clock na GUI.
- Preservar BlockUnresolved, UNKNOWNs e proveniência.

## 9. Fontes internas consultadas

- docs/architecture/HARDWARE_PROFILE_AND_REVISION_MATRIX.md
- docs/architecture/SMS2_VDP_DIFFERENTIAL_PLAN.md
- docs/architecture/FIRMWARE_BOOT_001_SMS.md
- docs/temporal-core/AUDIO_CLOCK_RESEARCH.md
- crates/sms-machine/src/software_profile.rs
- crates/sms-firmware/src/catalog.rs
- apps/desktop/src/firmware_manager.rs
- apps/desktop/src/preferences.rs

**Conclusão atualizada — 30/12/2026:** os perfis SMS1/SMS2, caminhos VDP estendidos e opções regionais de software foram parcialmente integrados pelas PRs #2243/#2244. Isso não conclui o Samsung Gam*Boy II, firmware Samsung, exclusividade Korea, clock físico PAL-M ou identidade física. Os itens remanescentes continuam sujeitos a contratos e evidência próprios.

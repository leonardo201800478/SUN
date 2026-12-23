# SMS1 VDP — matriz comportamental V1 → V2

**Data:** 23/12/2026
**Main baseline auditada antes desta fatia:** `a1fd16dcf710a2bab84e819115e6555c7f5a9276`
**Escopo:** comparação de comportamento funcional do VDP SMS1/315-5124. Este documento não é prova de hardware, não promove gates e não autoriza microtiming.

**Proveniência do primeiro teste in-game:** o relato de que o mapeamento de sprites foi corrigido após o primeiro teste visual é preservado como contexto do projeto. A PR/commit histórica exata dessa correção não foi isolada nesta auditoria; portanto, este documento registra as regras V1 sobreviventes e sua paridade V2, sem atribuir a correção a um jogo específico.

## Classes de evidência

- **FACT (código/teste):** comportamento existente no SHA indicado ou resultado reproduzível de teste.
- **OBSERVATION:** comportamento encontrado no código/documentação V1, em fontes de engenharia reversa ou em emuladores pinados. Não equivale a medição física.
- **HYPOTHESIS:** explicação plausível ainda sem reprodução diferencial discriminante.
- **UNKNOWN:** evidência insuficiente; preservar **BlockUnresolved** ou não integrar o efeito.

A V1 é uma fonte de regras observáveis e casos regressivos. Sua arquitetura, pipeline e modelo temporal não devem ser transplantados para V2.

## Matriz de comportamento

| Área | V1 / referência observada | V2 em main / candidato nesta PR | Evidência e classificação | Limite / próximo passo |
|---|---|---|---|---|
| Seleção Mode 4 por ASIC | A V1 distinguia revisões 315-5124 e 315-5246. A documentação técnica usa R0.2=M4, R0.1=M3, R1.4=M1 e R1.3=M2. | O decoder V2 usa os bits físicos corretos. Para 315-5124, M1=1 é InvalidTextMode; M1=0 seleciona logicamente Mode 4/192. O renderer permanece `BlockUnresolved(Mode4M3ClearUnresolved)` quando M3=0 por divergência documental. | **OBSERVATION:** SMS Power Modes/VDP Registers. **FACT:** decoder e regressões V2 por part number. | Não promover M3=0 nem habilitar 315-5246/224/240 sem evidência/gate específico. |
| SAT base e gate A7 | A função V1 sms1_sprite_attribute_address aplica o gate de R5.0 sobre A7 da SAT. | O renderer V2 calcula o offset X/Y conforme R5.0; testes cobrem o alias da tabela X/Y para a região Y quando o bit está limpo. | **OBSERVATION:** comparação V1/V2; **FACT:** testes unitários V2. | Regressões estáticas cobrem o mapa, não o instante em que a SAT é amostrada. |
| Pattern bank de sprites | A função V1 sms1_sprite_pattern_address aplica R6.1:0 aos bits de endereço 12:11; R6.2 seleciona o banco superior. | V2 aplica o mask de R6.1:0 e a base de pattern de R6.2. | **OBSERVATION:** comparação de helpers V1/V2; **FACT:** testes V2 de endereço/banco. | Não confundir endereço lógico com fase de fetch da VRAM. |
| Geometria, 8x16 e prioridade | V1 aplica o deslocamento Y+1, termina a SAT em D0, usa tile par em 8x16 e preserva a ordem SAT/prioridade. | V2 cobre terminador, geometria 8x16, ordem e composição em testes estáticos. | **OBSERVATION:** código V1; **FACT:** regressões V2. | O mapeamento interno de Y para valores D1–EF difere entre as implementações; ambos deixam esses sprites fora das 192 linhas visíveis, mas semântica de borda/status não está estabelecida. |
| Limite de sprites e overflow | A V1 oferece seleção por scanline com limite 8 e registra o primeiro excedente (nono sprite); o buffer é funcional, não um fetch pipeline por dot. | V2 mantém `HardwareLimit` (8, padrão) e oferece `UnlockedCompatibility` para compor até 64 entradas SAT; o overflow continua marcado a partir do nono sprite em ambos os modos. O runtime expõe a política. | **OBSERVATION:** auditorias V1 de fases 1–3; **FACT:** testes de sprite 9, composição e overflow nos dois modos. | A seleção SAT não é latched temporalmente na fronteira de linha; writes dinâmicos na SAT permanecem sem equivalência estabelecida. O modo desbloqueado é compatibilidade visual, não alteração do hardware. |
| Zoom horizontal SMS1 | O histórico V1 contém fórmulas/documentos conflitantes para quais slots deixam de ser ampliados. | V2 retorna BlockUnresolved(Sms1HorizontalSpriteZoomSelectionUnresolved); PR #2038 testa 1–8 sprites e preservação do snapshot. | **UNKNOWN:** issue #898 e reconciliação de fontes não discriminam first-four versus first-(N-4). | Não escolher regra por maioria de emuladores; manter bloqueado até evidência discriminante. |
| Transparência e colisão | V1 distingue pixels opacos de transparentes e calcula colisão por sobreposição de pixels. | V2 compositor produz observação line-local de colisão; o VDP tem API explícita para latch de observações. | **OBSERVATION:** código/testes V1; **FACT:** testes V2 de composição. | A API de latch não é chamada pelo runtime de linha; a publicação temporal da colisão permanece UNKNOWN. |
| Momento de overflow/colisão | Documentos V1 descrevem publicação em HBlank, mas versões do código V1 também expõem commit parcial de span/pixel. | V2 não inventa uma edge; flags são latches separados e status read os limpa. | **UNKNOWN:** divergência entre documentação, comentários e caminho de execução V1. | Não mover flags para HBlank, pixel ou boundary sem fonte independente/fixture discriminante. |
| Background: name table e patterns | V1 compõe tiles Mode 4 com máscaras de R2/R3/R4 e scroll. | V2 renderiza background SMS1/192, máscaras de pattern/name table, prioridade e backdrop. | **OBSERVATION:** V1; **FACT:** testes V2 e benchmark. | Sem raster writes, fetch por dot ou arbitragem VRAM. |
| Fine scroll e tile $100 | A V1 usa plane 1/pixel 4 do tile $100 para selecionar palette color 0 dos pixels iniciais; a correção histórica #920 incluiu os três bits inferiores de R9. | PR #2039 integrou os primeiros R8 & 7 pixels, fórmula de linha com R9 latched e gate de endereço R3. R0.5 continua mascarando a coluna esquerda com backdrop R7. | **OBSERVATION:** código V1, PR #920 e comparação de fonte MAME; **FACT:** matriz R8=1..7 × R9&7=0..7 e testes R3 V2. Não é medição física. | O seletor é comportamento de pixels; não define fetch phase ou writes no meio da linha. |
| Coluna esquerda / Crop Left Column | V1 separa o mask de hardware R0.5 do crop `CropLeft8` (256→248) aplicado ao frame publicado. | V2 aplica R0.5 após composição background/sprites, substituindo x=0..7 pelo backdrop da paleta de sprites `16 + (R7 & 0x0F)`; avaliação SAT, colisão e overflow ocorrem antes. O presenter host oferece crop opcional 256→248 sem alterar o frame interno 256×192. | **OBSERVATION:** auditoria V1 R0 left-column; **FACT:** testes V2 de composição/backdrop e teste do slice do presenter. | Crop é apresentação; R0.5 é comportamento VDP. Nenhum deles altera avaliação SAT, status ou timing. |
| Locks de scroll R0 | V1 aplica blank da coluna esquerda, inibição horizontal nas primeiras 16 linhas e lock vertical nas 8 colunas da direita. | V2 tem regressões para R0.5/R0.6/R0.7 e scroll horizontal/vertical estático; R0.5 é aplicado no compositor final. | **OBSERVATION:** comparação V1; **FACT:** testes V2. | Não inferir latches de R0 durante a scanline. |
| R8/R9 raster e parallax | Auditorias V1 registram modelo de latch de R8/HPos e R9 por frame; o Scroll Test altera R8/R9 para scroll de background. | V2 recebe scroll vertical latched explicitamente e lê R8 para render estático; não simula writes raster nem latch temporal horizontal. | **OBSERVATION:** código/auditorias V1 e fontes pinadas. **HYPOTHESIS:** raster writes em R8 podem explicar certos efeitos de parallax. | HCounter, fase, epoch, reset, edge R8/R9 e ordenação causal seguem UNKNOWN sob SMS-TIME-001. O Scroll Test não anima a SAT; não atribuir seu movimento a sprites. |
| Runtime e frame | V1 tem um caminho temporal por scanline/span, com aproximações explicitamente documentadas; não é dot-accurate universal. | V2 despacha fronteiras fornecidas pelo chamador via CHRONOS e renderiza após o dispatch. O frame assembler foi testado com fronteiras sintéticas. | **FACT:** código/testes V2. **OBSERVATION:** auditorias V1. | Sem fonte autônoma de raster, frame/gameplay real, mid-scanline writes ou fetch por dot. |
| Portas VDP e efeitos | V1 possui caminho integrado legado; isso não autoriza copiar seu commit model. | V2 mantém I/O de produção bloqueado; o write-acceptance edge e o drive mask elétrico não estão resolvidos. | **FACT:** estado atual de SMS-IO-001 e auditoria de fontes pinadas. | Não mapear write para T3 nem escolher commit imediato/slot posterior sem plano DeviceSpecific aceito. |

## Observação histórica: comparação V1 x Ares

**Fonte:** arquivo anexado pelo usuário, comparativo_de_testes_vdp_sega_emulator_vs_ares.md. O relatório identifica a ROM SMS VDP Test v1.31 (World), mas não registra SHA-256 da ROM, SHA/versão dos emuladores, configuração completa nem logs brutos. Portanto, os resultados abaixo são **OBSERVATION**, não evidência reproduzível nem prova de hardware.

| Teste SMS | Sega Emulator (V1, conforme relatório) | Ares | Interpretação limitada |
|---|---:|---:|---|
| VDP data test | 17/19 | 19/19 | Ares passa os dois casos de escrita de 1 byte na porta de controle que falham no Sega Emulator. Não usar V1 como oráculo para essa semântica de porta. |
| VDP misc test | 11/16 | 11/16 | Divergem: V1 passa HCounter correct; Ares passa Frame IRQ VCount e Line IRQ VCount. |
| VDP sprite test | 17/19 | 16/19 | V1 passa Spr ovr correct HC; Ares falha. Ambos falham Offscreen Y, col e Spr col correct HC. |
| X-Scroll latchtime | Bem-sucedido | Mal-sucedido | Observação favorável ao caminho V1 de scroll; ainda não estabelece a edge física do latch R8. |
| HCounter Values | Inicia 2A 2B 2C... | Inicia 32 33 33... | Ambos apresentam o salto 93→E9; a fase inicial difere. |

**Conclusão:** o relatório sustenta a lembrança de que V1 tinha resultados melhores em partes da avaliação de sprites e X-Scroll, mas também demonstra que V1 não era um oráculo universal. Ares foi melhor no teste de dados e em dois casos de VCount; ambos falharam em colisão fora da área visível e no HCounter exato de colisão. Não portar para V2 como FACT os comportamentos em que ambos falharam. Para transformar essas observações em regressões de projeto, primeiro recuperar ROM hash, build SHA, configuração e saída bruta.

## Referências internas

### V1 — comportamento e limites

- legacy/v1/source/native/video_core/src/sms/vdp.rs
- legacy/v1/docs/historical-root/audits/sms-vdp-sprite-evaluation-phase1-2026-11-14.md
- legacy/v1/docs/historical-root/audits/sms1-sprite-line-buffer-phase2-2026-11-14.md
- legacy/v1/docs/historical-root/audits/sms1-sprite-overflow-evaluation-phase3-2026-11-14.md
- legacy/v1/docs/historical-root/audits/sms1-sprite-collision-hblank-phase5-2026-11-14.md
- legacy/v1/docs/historical-root/audits/sms-vdp-shared-sprite-line-evaluation-2026-11-15.md
- legacy/v1/docs/historical-root/audits/sms-vdp-r0-left-column-2026-11-06.md
- legacy/v1/docs/historical-root/audits/sms-vdp-r8-hcounter-temporal-latches-2026-11-06.md
- legacy/v1/docs/historical-root/audits/scroll-test-program-charles-macdonald-2026-11-15.md
- [V1 fine-scroll correction PR #920](https://github.com/leonardo201800478/SUN/pull/920)

### V2 — implementação atual

- crates/sms-vdp/src/mode.rs
- crates/sms-vdp/src/render.rs
- crates/sms-vdp/src/render/sprites.rs
- crates/sms-vdp/src/lib.rs
- crates/sms-machine/src/raster_dispatch.rs
- crates/sms-runtime/src/lib.rs

### Gates e I/O

- docs/sms/SMS_IO_DECODE_EVIDENCE.md
- docs/sms/SMS_IO_PINNED_SOURCE_AUDIT_20261216.md
- docs/sms/SMS_MEM_002_ADMISSION_MATRIX_20261222.md
- docs/temporal-core/SMS_TIME_001_COUNTER_SOURCE_CROSSWALK_20261221.md
- docs/sms/SMS_BUS_COMPLETION_AND_MEMORY_WRITE_AUDIT_20261216.md

## Próxima fronteira segura

1. Não ampliar modos/revisões VDP antes de fechar a fatia SMS1.
2. Manter zoom SMS1, timing de colisão/overflow e latches raster como UNKNOWN/BlockUnresolved.
3. Trabalhar o próximo bloqueio de runtime em uma fatia própria e baseada em evidência — SMS-IO-001 / SMS-TIME-001 — sem habilitar writes VDP ou clocks raster por aproximação.
4. Não usar ROM comercial/BIOS nem declarar gameplay enquanto G1 permanecer DEFERRED e G3 incompleto.
5. CHRONOS continua autoridade temporal única; a GUI não emula nem controla ciclos.

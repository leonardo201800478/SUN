# SMS VDP — matriz de capacidades por part number

**Status:** matriz documental ativa, atualizada após PR #2243. O VDP 315-5246 é aceito no core e possui seleção Mode 4/renderização de scanline para alturas estendidas; as diferenças ainda não cobertas e os limites temporais permanecem explicitamente separados.
**Base de atualização:** `main` após PR #2244, commit `7dbaad7584cf7f7b3f2c8df62e5d44e37abc04f0`. PR #2243 integrou VDP 315-5246, seleção de altura e caminhos de renderização estendida. A matriz mantém distinção entre implementação de software e identidade física.
**Escopo:** diferenças não temporais entre VDP 315-5124 e 315-5246.
**Não autoriza:** inferir identidade física a partir do modelo comercial, declarar PAL-M como perfil físico medido, liberar sprite zoom SMS1 ainda UNKNOWN, ou inferir H/V live, sublinha, raster IRQ e timing físico.

## 1. Regra de identidade

`VdpPartNumber` identifica o componente de silício, não o modelo comercial do console:

- `Sms3155124`: família frequentemente chamada SMS1 VDP.
- `Sms3155246`: família frequentemente chamada SMS2 VDP.

A documentação registra exceções à associação usual entre Master System Model 1/2 e esses chips. O SUN deve usar o part number explicitamente fornecido; carcaça, nome comercial, mercado ou região não podem inferi-lo.

**FACT — código integrado:** `VdpPartNumber` identifica explicitamente 315-5124/315-5246 em estado inicial, instância e snapshot V3. O core aceita ambos os part numbers; restore de snapshot com identidade diferente é rejeitado antes de mutação.

**FACT — limite atual:** 315-5246 possui seleção Mode 4 e renderização de scanline de software; isso não prova identidade física de uma placa nem valida todos os modos, flags, sprite zoom ou boundaries temporais.

## 2. Matriz de capacidades

| Capacidade | 315-5124 | 315-5246 | Evidência / estado SUN |
|---|---|---|---|
| Mode 4 básico | 256×192 | 256×192 | FACT documental; baseline de código atual 315-5124 |
| Mode 4 224 linhas | Não suportado | Selecionável e renderizável no caminho SMS2 | FACT documental + implementação V2 integrada pela PR #2243; gameplay/ROM diferencial ainda requer evidência separada |
| Mode 4 240 linhas | Não suportado | Selecionável/renderizável em PAL; NTSC+240 permanece rejeitado | FACT documental + implementação de software; não generalizar a disponibilidade para NTSC |
| PAL-M | UNKNOWN | UNKNOWN | Fora de `VdpRegion`; não mapear para PAL/NTSC |
| Modos TMS9918 legados | Há diferenças de geração/máscara de endereço VRAM | Gates de máscara documentados como não aplicáveis ao 315-5246 | Diferença documental; matriz bit-a-bit e testes SUN pendentes |
| Sprites por linha | Até 8 em Mode 4 | Até 8 em Mode 4 | FACT documental comum |
| Tamanho de sprite | 8×8 e 8×16 | 8×8 e 8×16 | FACT documental comum |
| Zoom vertical | Duplicação vertical | Duplicação vertical | FACT documental |
| Zoom horizontal | UNKNOWN/BLOCKED: fontes discordam sobre quais entradas SAT recebem zoom horizontal | A documentação 315-5246 descreve zoom para todos os oito sprites; o renderer V2 ainda retorna BlockUnresolved quando zoom encontra sprite na linha | 315-5124 UNKNOWN/BLOCKED; 315-5246 documentado, mas não implementado no renderer; manter bloqueio até implementação/teste por part number |
| Terminador Y=$D0 | Regra especial no modo 192 linhas | Em 224/240 linhas, Y=$D0 não tem significado especial | FACT documental; teste SUN por altura pendente |
| Flags de overflow/colisão | Implementação SMS1 existente, sem timing de hardware validado | UNKNOWN | Não generalizar estado/status para 315-5246 |
| Control/data ports e read buffer | Implementação atual SMS1 | Diferença por part number não demonstrada | UNKNOWN para diferença; manter contrato atual somente no 315-5124 |
| H/V counters, HBlank, VBlank e IRQ | Parcial/documental e dependente de boundary externo | UNKNOWN por revisão | Fora desta matriz não temporal; CHRONOS continua autoridade |
| Paleta / saída analógica | Convenção digital SMS1 implementada | Equivalência não demonstrada por revisão física | Não inferir DAC, níveis elétricos ou mixer |

### 2.1 Seleção de Mode 4 — posições físicas dos bits

Usar sempre número do registrador e posição do bit. Os rótulos simbólicos M1/M2/M3 variam entre fontes.

- R0.2: habilitação Mode 4.
- R0.1: M3.
- R1.4: M1.
- R1.3: M2.

A posição física do bit é a fonte de verdade; não reutilizar a nomenclatura simbólica trocada em documentação secundária.

Tabela para R0.2=1 (Mode 4). Cada célula representa seleção lógica documentada, não prova de saída física de uma placa específica. No 315-5124, as linhas com M3=0 são decodificadas como Mode 4, mas a renderização SUN permanece `BlockUnresolved(Mode4M3ClearUnresolved)`: a matriz documenta essas combinações enquanto a referência de registradores recomenda M3=1. Não remover o bloqueio sem evidência física que resolva a divergência.

| R0.1 | R1.4 | R1.3 | 315-5124 | 315-5246 |
|---:|---:|---:|---|---|
| 0 | 0 | 0 | Mode 4 / 192 | Mode 4 / 192 |
| 0 | 1 | 0 | Invalid text mode | Invalid text mode |
| 0 | 0 | 1 | Mode 4 / 192 | Mode 4 / 192 |
| 0 | 1 | 1 | Invalid text mode | Mode 4 / 224 |
| 1 | 0 | 0 | Mode 4 / 192 | Mode 4 / 192 |
| 1 | 1 | 0 | Invalid text mode | Invalid text mode |
| 1 | 0 | 1 | Mode 4 / 192 | Mode 4 / 240 |
| 1 | 1 | 1 | Invalid text mode | Mode 4 / 192 |

**Limite regional:** seleção de 240 linhas pelo 315-5246 não garante funcionamento correto em NTSC. A documentação técnica relata instabilidade/rolagem em NTSC; a função SUN `v_counter_value_for_scanline` também rejeita NTSC+240. PAL-M não é representado. Não transformar a capacidade do chip em promessa de compatibilidade regional.

### 2.2 Bits legados e endereços VRAM

A documentação comparativa identifica gates de endereço associados a:

- R2.0: bit baixo da base da name table;
- R3: bits de base do pattern generator para planos baixos;
- R4[2:0]: bits de base do pattern generator para planos altos.

No 315-5124, bits específicos podem ser mascarados/forçados na geração de endereço. No 315-5246, a documentação descreve esses gates como fixados em nível lógico que não aplica a mesma máscara.

**Não codificar uma tabela numérica por inferência textual resumida.** Antes de implementar, derivar cada equação bit-a-bit da fonte técnica primária fixada, registrar a fórmula e criar testes puros para cada bit e combinação relevante. A existência de máscaras SMS1 no renderer atual não prova equivalência de toda a decodificação legada.

### 2.3 Sprites e zoom

Capacidades documentadas comuns: até 64 entradas na SAT, limite de oito sprites selecionados por linha, formatos 8×8/8×16 e zoom por duplicação de pixels.

- **315-5246:** a documentação SMS Power descreve zoom horizontal e vertical para todos os oito sprites da linha.
- **315-5124:** permanece UNKNOWN/BLOCKED. A documentação atual de SMS Power descreve zoom horizontal para os primeiros N−4 sprites selecionados; a cópia de Charles MacDonald/EmulationResources e discussões históricas descrevem os primeiros quatro por índice SAT. MAME é somente OBSERVATION de implementação, não prova física independente.
- A ordem relevante precisa ser discriminada entre índice SAT e posição X; não substituir uma hipótese pela outra.
- O terminador Y=$D0 é documentado para 192 linhas; em 224/240 linhas a documentação afirma que Y=$D0 não tem significado especial. O comportamento ainda precisa de teste SUN por altura.
- Overflow, colisão, prioridade, sprite masking e instante de atualização de status não são liberados por esta matriz.

O renderer atual bloqueia `BlockUnresolved(Sms1HorizontalSpriteZoomSelectionUnresolved)` quando zoom está ativo e há sprite na linha. Esse bloqueio deve permanecer no 315-5124 até resolução reproduzível da divergência.

## 3. Implementação SUN atualmente integrada na main

| Área | Estado no código | Testes existentes relevantes |
|---|---|---|
| Identidade/snapshot | 315-5124 e 315-5246 aceitos; snapshot V3 inclui part number | `snapshot_restore_rejects_a_different_part_number_atomically`; `snapshot_round_trip_preserves_every_vdp_owned_state_field` |
| Seleção Mode 4 / M3 | Mapeamento físico R0.2=M4, R0.1=M3, R1.4=M1, R1.3=M2; 315-5124 M1=1 inválido; M3=0 permanece `BlockUnresolved(Mode4M3ClearUnresolved)` no renderer | `mode.rs`; testes por part number e matriz de seleção no renderer background/sprites; PR #2047, checks direcionados PASS no HEAD da PR |
| Geometria | `DisplayHeight` representa 192/224/240; 315-5246 renderiza alturas estendidas e 315-5124 permanece limitado a 192 | testes de renderização de background/sprites e dispatch de raster; NTSC+240 permanece rejeitado |
| VCounter | Mapeamento puro NTSC/PAL existente, sem part number e sem avanço temporal | `ntsc_vcounter_sequences_match_documented_192_and_224_boundaries`; `pal_vcounter_sequences_match_documented_192_224_and_240_boundaries`; `vcounter_mapping_rejects_unsupported_ntsc_240_and_out_of_range_lines` |
| Máscaras SMS1 | Renderer aplica máscara de R2/R3/R4 | `sms1_name_table_mask_mirrors_rows_when_r2_bit_zero_is_clear`; `applies_register_three_and_four_pattern_address_masks` |
| Sprites SMS1 | Avaliação estável por scanline, sem pixel-clock; zoom horizontal permanece bloqueado | `renders_8x8_sprite_pixels_from_sat_and_pattern_table`; `renders_8x16_sprite_using_even_tile_index_and_sequential_lower_tile`; `zoom_enabled_with_intersecting_sprite_blocks_unresolved_horizontal_selection` |

A seleção lógica por part number e os caminhos de renderização SMS2 estão integrados. A presença de testes unitários não substitui validação externa de ROM nem prova de temporização física; os bloqueios SMS1 para M3=0 e zoom horizontal permanecem onde o contrato os exige.

## 4. Testes não temporais a produzir — Etapa B

Todos os testes abaixo devem ser puros/determinísticos, selecionar explicitamente `VdpPartNumber` e não depender de raster, HBlank, IRQ, VCounter live, clocks ou microtiming.

| ID | Caso | Critério de aceitação | Estado |
|---|---|---|---|
| HP2-MODE-01 | Tabela completa das oito combinações R0.1/R1.4/R1.3 com R0.2=1 | Resultado por part number exatamente conforme §2.1; modos inválidos permanecem erro explícito; M3=0 no renderer 315-5124 permanece BlockUnresolved | PASS — integrado pela PR #2047; testes direcionados do VDP e Clippy passaram no HEAD exato |
| HP2-RES-01 | Limites 192/224/240 e seleção regional | 315-5124 não aceita 224/240; 315-5246 renderiza 224 e 240 em PAL; NTSC+240 rejeitado; PAL-M usa perfil de software separado sem modelo físico VDP independente | IMPLEMENTED EM SOFTWARE — PR #2243; manter validação externa de ROM separada |
| HP2-LEG-01 | Máscaras de R2.0, R3 e R4[2:0] | Fórmulas por bit derivadas da fonte primária; endereços efetivos e casos negativos testados por part number | NOT IMPLEMENTED |
| HP2-SPR-01 | Zoom H/V com 0–8 sprites intersectando a linha | 315-5246: todos os oito conforme contrato documental; 315-5124: preservar BlockUnresolved enquanto a regra não for discriminada | NOT IMPLEMENTED |
| HP2-SPR-02 | SAT order vs X order, transparência, offscreen e Y=$D0 | Não confundir índice SAT, X e contagem de sprites; regra de terminador testada separadamente para cada altura suportada | NOT IMPLEMENTED |
| HP2-SPR-03 | 8×8/8×16, padrão par, prioridade e colisão estática | Cobrir diferenças de capacidade sem afirmar o instante temporal das flags | PARCIAL — baseline SMS1 existente |
| HP2-SNAP-01 | Round-trip e restore entre part numbers | Restore incompatível rejeitado atomicamente; snapshot conserva identidade | PASS — identidade/snapshot já integrados na main antes desta PR |
| HP2-PORT-01 | Data/control ports, latch, buffer e endereços | Testar invariantes comuns; diferenças não demonstradas continuam UNKNOWN e não recebem implementação específica | PARCIAL — baseline SMS1 existente |

Os casos HP2-MODE-01 e HP2-RES-01 foram parcialmente implementados na integração SMS2. HP2-LEG-01 e HP2-SPR-01/02 permanecem itens de auditoria diferencial por cobertura e evidência; não adicionar assertions que escolham uma hipótese UNKNOWN.

## 5. Etapas posteriores — fora do escopo não temporal

A renderização de scanlines 224/240 por part number foi integrada pela PR #2243. Permanecem posteriores e sujeitos a contratos/evidência próprios:

- validação diferencial completa de máscaras legadas, sprites e flags por part number;
- VCounter/HCounter live, HBlank/VBlank, raster IRQ, status flags e fronteiras de linha/quadro;
- integração temporal completa de frame e mid-scanline effects sem introduzir timing inventado.

A etapa temporal exige evidência e contratos próprios. O VDP não pode possuir clock autônomo nem avançar CHRONOS; a composição serial e o scheduler permanecem sob autoridade exclusiva do CHRONOS.

## 6. Classificação de evidência e fontes

- **FACT (documental):** SMS Power, [SMS1/SMS2 VDPs](https://www.smspower.org/Development/SMS1SMS2VDPs), registra os part numbers distintos e exceções de associação comercial.
- **FACT (documental):** SMS Power, [VDP Registers](https://www.smspower.org/Development/VDPRegisters) e [Modes](https://www.smspower.org/Development/Modes), descreve seleção de modos, bits de registradores e alturas estendidas.
- **FACT (documental):** SMS Power, [Sprites](https://www.smspower.org/Development/Sprites), descreve formatos, limite por linha e zoom; a descrição de zoom SMS1 conflita com a documentação histórica citada abaixo.
- **FACT (documento técnico secundário):** Charles MacDonald, [Sega Master System VDP documentation](https://github.com/franckverrot/EmulationResources/blob/master/consoles/sms-gg/Sega%20Master%20System%20VDP%20documentation.txt), reproduzida em EmulationResources; preservar autoria, contexto e divergências.
- **OBSERVATION:** [MAME 315_5124](https://github.com/mamedev/mame/blob/master/src/devices/video/315_5124.cpp) é implementação comparativa, não observação física independente.
- **OBSERVATION (comunitária):** [SMS Power — No effect bits](https://www.smspower.org/forums/14795-NoEffectBitsOnVDPRegisters) e [SMS1 double size sprite bit test](https://www.smspower.org/forums/19189-SMS1DoubleSizeSpritesBitTest) registram relatos, mas não substituem protocolo físico controlado.
- **FACT (código):** os arquivos e testes descritos na §3 são o comportamento efetivo do HEAD indicado; isso não prova comportamento físico.

## 7. Invariantes

- Não inferir VDP pelo nome comercial do console.
- Não habilitar 315-5246 apenas pela presença do enum.
- Não remover `BlockUnresolved` nem converter UNKNOWN em comportamento padrão.
- Não inventar máscaras, timing, reset values, clocks ou fases.
- Não alterar CHRONOS, barramento, IRQ ou raster nesta etapa.
- Não duplicar o Z80 por console nem atribuir responsabilidade de emulação à GUI.
- Não versionar ROM/BIOS/firmware.
- Nenhum gate é promovido por esta matriz.

> **Atualização de estado — 30/12/2026:** a antiga afirmação “renderer SMS2 ainda não implementado / testes SUN V2 NOT RUN por ausência de fatia vertical” foi supersedida. A PR #2243 integrou o VDP 315-5246 no software V2, incluindo seleção Mode 4 e renderização de scanlines em alturas estendidas, com 240 linhas restritas ao caminho PAL e NTSC+240 fail-closed. Isso não fecha a auditoria diferencial completa: máscaras legadas, sprite zoom e diferenças de portas/flags ainda exigem cobertura discriminante. O zoom horizontal SMS1 continua UNKNOWN/BLOCKED; no 315-5246 a regra documental é conhecida (todos os oito sprites), mas o renderer atual também retorna BlockUnresolved quando zoom está ativo e há sprite na linha. A execução do corpus externo SMS VDP Test continua NOT RUN até ser realizada e registrada com ROM local autorizada. Consulte a [matriz de capacidades por part number](SMS_VDP_PART_NUMBER_CAPABILITY_MATRIX.md) e o [estado operacional](../../OPERATIONAL_STATE_20261230.md).

---

# HP-2 — Plano diferencial dos VDPs 315-5124 e 315-5246

**Status:** diferenças documentais consolidadas com ressalvas; seleção horizontal de zoom do 315-5124 permanece UNKNOWN/BLOCKED por conflito entre fontes; testes SUN V2 NOT RUN.
**Escopo:** comparação dos VDPs SMS 315-5124 e 315-5246.
**Não autoriza:** perfil físico de console por nome comercial, alteração do VDP, novos timings, suporte SMS2, PAL-M ou promoção de gates.

## 1. Correção de nomenclatura

"SMS1" e "SMS2" são rótulos comuns para as famílias de VDP 315-5124 e 315-5246. Não são identificadores físicos infalíveis dos modelos comerciais Master System 1 e Master System 2.

A documentação SMS Power afirma que a associação usual é 315-5124 em consoles Master System e 315-5246 em Master System II, mas registra exceções em que a associação se inverte. A própria documentação técnica de Charles MacDonald recomenda distinguir pelo part number, não pelo nome do console.

**Regra SUN:** registrar o modelo comercial separadamente do part number do VDP. Se o part number não for conhecido, manter UNKNOWN; não deduzir a partir da carcaça.

## 2. Diferenças documentais conhecidas

| Área | 315-5124 | 315-5246 | Classificação e consequência |
|---|---|---|---|
| Resolução Mode 4 | 192 linhas como modo padrão; não oferece as extensões SMS2 | Acrescenta seleção Mode 4 de 224 e 240 linhas | FACT documental sobre capacidade de seleção; comportamento regional de 240 linhas precisa de cuidado |
| Mode 4 / bits M1/M2/M3 | Com M4=1, continua em 192 linhas nas combinações Mode 4; algumas combinações M1/M2/M3 são invalid text mode | Com M4=1 e M2=1, M1/M3 selecionam 224/240; M1=M3 retorna 192 | FACT documental sobre tabela de seleção; codificar somente após testes puros de todas as combinações |
| Sprite zoom | Fontes entram em conflito: uma regra diz primeiros quatro por índice SAT; outra diz primeiros N-4. O runtime SUN deve manter `BlockUnresolved` até discriminação | Documentação técnica descreve zoom H/V para todos os oito sprites | 315-5124: UNKNOWN/BLOCKED; 315-5246: FACT documental, ainda sem teste SUN; MAME é OBSERVATION de implementação, não prova física |
| Part number vs. modelo comercial | Associação usual com SMS/Mark III | Associação usual com SMS II e versões posteriores | FACT documental com exceções explícitas; part number prevalece |
| Níveis de saída de cor | MAME usa uma tabela de níveis específica | MAME usa outra tabela de níveis | OBSERVATION de implementação MAME; não é medição física independente nem critério suficiente para separar comportamento digital |
| PSG | Documentação de VDP descreve PSG SN76489 integrado | Documentação de VDP descreve PSG SN76489 integrado | Sem diferença funcional comprovada nesta auditoria; manter UNKNOWN para revisão elétrica/analógica por placa |

**Limite regional:** a documentação técnica descreve 240 linhas como modo que não funciona corretamente em máquinas NTSC (imagem rola continuamente), embora o VDP 315-5246 possua a combinação de bits de seleção. Portanto, "suporta o modo de 240 linhas" não equivale a "240 linhas utilizáveis em qualquer região". O modo 224 linhas é discriminante prioritário; 240 linhas deve ser testado separadamente em NTSC e PAL, sem converter esse resultado em PAL-M.

### 2.1 Seleção de Mode 4 e alturas

Para evitar ambiguidade entre as nomenclaturas M1/M2/M3 usadas em diferentes tabelas, a matriz usa posições físicas dos registradores:

- R0 bit 2: M4, seleciona Mode 4.
- R0 bit 1: habilita a seleção de altura estendida; sem esse bit, R1 bits 4/3 não selecionam 224/240.
- R1 bit 4: seletor de 224 linhas quando R0 bit 1 está ativo.
- R1 bit 3: seletor de 240 linhas quando R0 bit 1 está ativo.

Há fontes que trocam os rótulos M2/M3 para R0 bit 1 e R1 bit 3. A implementação e os testes devem usar os números dos registradores, não esses rótulos simbólicos. A tabela abaixo segue os comportamentos de modo publicados para os dois part numbers.

| R0.2 (M4) | R0.1 (altura ext.) | R1.4 (224) | R1.3 (240) | 315-5124 | 315-5246 |
|---:|---:|---:|---:|---|---|
| 1 | 0 | 0 | 0 | Mode 4, 192 linhas | Mode 4, 192 linhas |
| 1 | 0 | 1 | 0 | Invalid text mode | Invalid text mode |
| 1 | 0 | 0 | 1 | Mode 4, 192 linhas | Mode 4, 192 linhas |
| 1 | 0 | 1 | 1 | Invalid text mode | Invalid text mode |
| 1 | 1 | 0 | 0 | Mode 4, 192 linhas | Mode 4, 192 linhas |
| 1 | 1 | 1 | 0 | Invalid text mode | Mode 4, 224 linhas |
| 1 | 1 | 0 | 1 | Mode 4, 192 linhas | Mode 4, 240 linhas |
| 1 | 1 | 1 | 1 | Invalid text mode | Mode 4, 192 linhas |

A capacidade de selecionar 224/240 é documental para 315-5246; isso não autoriza renderização SMS2 nem garante estabilidade regional de 240 linhas. O 315-5124 permanece em 192 linhas nas combinações Mode 4 válidas e pode selecionar modos inválidos em combinações específicas.

### 2.2 Bits legados e geração de endereços VRAM

A documentação SMS Power descreve gates de máscara no 315-5124: bits de base de tabelas podem forçar linhas de endereço VRAM a zero. No 315-5246, esses gates recebem valor lógico 1 e não mascaram endereços. Os casos discriminantes incluem R2 bit 0 (bit de linha da name table), R3 (pattern generator para planos 0/1) e R4 (pattern generator para planos 2/3). A matriz exata por bit/endereço deve ser derivada dos diagramas da fonte e validada com testes puros; não inferir equivalência de todos os registradores apenas a partir de um caso.

### 2.3 Limite regional

A seleção de 240 linhas é uma capacidade documentada do 315-5246, não uma garantia de saída estável em todos os padrões regionais. Há relatos técnicos de rolagem/instabilidade em NTSC e testes comunitários de 240 linhas em PAL; no SUN, estabilidade regional de 240 linhas permanece OBSERVATION/UNKNOWN até um protocolo reproduzível. PAL-M não é inferido como PAL nem NTSC.

## 3. Matriz de testes discriminantes

Cada caso deve executar em unidades/fixtures identificadas por part number real. O 315-5124 é controle comparativo; 315-5246 é candidato. A suíte não pode assumir que o modelo comercial determina o chip.

| ID | Subsistema | Procedimento discriminante | Resultado a registrar | Estado esperado antes da execução |
|---|---|---|---|---|
| HP2-ID-01 | Identidade | Registrar nome comercial, board part/revision, VDP part number e fonte/foto | Matriz modelo comercial × part number, com exceções explícitas | NOT RUN |
| HP2-MODE-01 | Mode 4 / seleção | Executar a tabela de oito combinações M4=1 acima em função do part number e R0/R1; sem avanço temporal | Mode 4 192/224/240 ou invalid text mode por combinação | Documentado; testes SUN NOT RUN |\n| HP2-RES-01 | Geometria de renderização | Validar limites de scanline/framebuffer para 192/224/240 sem VCounter, IRQ, HBlank ou frame-boundary timing | Altura aceita/rejeitada por part number e região explícita | Documentado; renderer SMS2 ainda não implementado |\n| HP2-RES-TEMP-01 | Resolução / temporização | Somente na Etapa E: medir VCounter, início/fim de área ativa e frame boundary em cada modo/região | Sequência de contadores e boundaries observados | DEFERRED; não faz parte dos testes não temporais |
| HP2-LEG-01 | Máscaras de endereço legado | Para R2 bit 0, R3 e R4, variar bits de máscara e calcular/observar endereços de name/pattern table em helper puro, sem acesso temporal | Endereço VRAM efetivo e bits forçados a zero por part number | Diferença documental; tabela bit-a-bit/testes SUN NOT RUN |
| HP2-SPR-01 | Sprite zoom | Testar N=0..8 entradas Y-intersecting; variar SAT index vs X order, entradas visíveis/offscreen-X/offscreen-Y/transparente, 8x8/8x16 e zoom on/off; comparar explicitamente as hipóteses first-four e first-(N-4) | Pixels por índice SAT e eixo de zoom; registrar raw output e configuração de referência | 315-5124: UNKNOWN/BLOCKED por conflito documental; 315-5246: all-eight documentado; PR #2021 cobre somente fail-closed N=1..8, sem discriminar as hipóteses |
| HP2-PORT-01 | Portas VDP | Testar escrita de primeiro/segundo byte no control port, escrita/leitura data port, read buffer e address register | Estado do command latch, endereço, code e buffer após cada operação | UNKNOWN para diferenças 5124/5246; não adotar alegações de fórum como fato |
| HP2-IRQ-01 | IRQ/status | Varredura de leitura CPU em torno de VINT/HINT, leitura/limpeza de status e transições de frame/linha | Primeiro valor/flag/IRQ observável pela CPU; timestamp do evento e do sample separados | UNKNOWN por revisão |
| HP2-RASTER-01 | HBlank/raster writes | Escrever R0–R7, R8/R9, VRAM e CRAM em diferentes pontos da linha | Prefixo/sufixo do frame, estado de registradores e primeiro pixel afetado | UNKNOWN para 315-5246; não importar boundaries 315-5124 |
| HP2-COUNTER-01 | H/V counters | Capturar VCounter/HCounter por CPU em offsets repetíveis; separar TH latch do read cycle | Sequência de valores e ponto de amostragem | UNKNOWN por revisão/placa |
| HP2-SPR-02 | Sprite flags | Testar overflow/collision com sprites dentro/fora da área visível e reads de status | Flags e primeiro instante observável | UNKNOWN por revisão |
| HP2-PSG-01 | PSG integrado | Comparar write path, clock, reset e saída do PSG em VDP 315-5124/5246, com captura digital/analógica identificada | Igualdade/diferença de comportamento, separando chip digital de circuito analógico | Sem diferença funcional documentada; medição NOT RUN |

## 4. Protocolo de execução

1. Registrar a unidade física: modelo comercial, part number/revisão da placa, VDP part number, região, encoder, CPU e fonte de cada campo.
2. Capturar fotografias legíveis da placa e dos chips; uma carcaça ou etiqueta externa não basta.
3. Fixar ROM de teste por SHA-256, build/commit do emulador, configuração, BIOS, ambiente e procedimento de reset.
4. Executar o mesmo cenário em 315-5124 e 315-5246 sempre que ambos os exemplares estiverem disponíveis.
5. Repetir os testes sem alterar configuração e preservar logs, frames e traces brutos.
6. Registrar separadamente: evento interno do VDP, timestamp do barramento, sample pelo Z80 e valor visto pelo software.
7. Classificar cada resultado como FACT documental, FACT de implementação, OBSERVATION reproduzida, HYPOTHESIS ou UNKNOWN.
8. Não usar ares/MAME como oráculo físico; comparadores são instrumentos de triangulação.
9. Não importar timings de outra revisão sem teste discriminante.
10. Não versionar ROMs/BIOS. Armazenar somente hashes, manifests e resultados permitidos.

## 5. Gate de execução SUN V2

O protocolo SMS VDP Test existente declara execução SUN V2 como NOT RUN / BLOCKED até existir uma fatia vertical SMS executável após as pré-condições de governança. Essa condição permanece.

Até o gate abrir:
- não afirmar que qualquer caso HP2 passou no SUN V2;
- não pedir execução manual do usuário contra um core ainda não executável;
- não implementar timing SMS2 em produção;
- não alterar o perfil SMS1 baseline para acomodar o 315-5246;
- manter UNKNOWN e BlockUnresolved.

A documentação HP-2 pode ser concluída sem a execução de ROM, mas a conclusão documental não equivale a suporte SMS2.

## 6. Critérios de promoção

Uma diferença pode virar especialização de perfil somente se:

- o chip/revisão está identificado por evidência aceita;
- a diferença é reproduzível e associada ao part number/revisão, não apenas ao nome comercial;
- há teste discriminante com cenário, entradas, valores esperados/observados e artefatos;
- o efeito é observável por software/jogo/periférico suportado;
- a mudança não cria clock ou boundary temporal sem evidência;
- os testes de subsistema e CI aplicáveis passam no SHA exato da PR.

## 7. Fontes e limites

- SMS Power, “SMS1/SMS2 VDPs”: https://www.smspower.org/Development/SMS1SMS2VDPs — resumo das diferenças e exceções de associação entre console e chip.
- Charles MacDonald, “Sega Master System VDP documentation” (cópia em EmulationResources): https://github.com/franckverrot/EmulationResources/blob/master/consoles/sms-gg/Sega%20Master%20System%20VDP%20documentation.txt — modos, registros, sprite zoom e temporização; documento técnico não publicado, usar com proveniência e sem generalizar além do texto.
- SMS Power, páginas atuais Sprites e VDP Registers: https://www.smspower.org/Development/Sprites e https://www.smspower.org/Development/VDPRegisters — descrevem first-(N-4).
- SMS Power, discussões sobre bits não documentados e zoom em SMS1: https://www.smspower.org/forums/14795-NoEffectBitsOnVDPRegisters, https://www.smspower.org/forums/1619-SpriteZooming e https://www.smspower.org/forums/19069-ZoomedSpritesOnSMS1 — contêm a descrição first-four e relatos comunitários divergentes; não são captura física controlada.
- MAME 315_5124 reference: https://github.com/mamedev/mame/blob/master/src/devices/video/315_5124.cpp — implementação comparativa; não é medição física.
- SUN V2: docs/architecture/VDP_OBSERVABLE_BOUNDARIES.md e docs/architecture/SMS_VDP_TEST_REPRODUCTION.md — limites internos e gate NOT RUN / BLOCKED.

**Conclusão:** HP-2 estabelece diferenças documentais suficientes para criar testes separados de resolução, modo legado e sprite zoom. A seleção horizontal de zoom do 315-5124 permanece UNKNOWN/BLOCKED: as páginas atuais SMS Power descrevem first-(N-4), enquanto Charles MacDonald/EmulationResources descrevem first-four; há ainda relatos comunitários posteriores divergentes sem protocolo controlado. MAME implementa first-four, mas é somente uma observação de implementação. A PR #2021 cobre o fail-closed para N=1..8, não o comportamento candidato. Não alterar o runtime nem remover `BlockUnresolved` até resolver a divergência por referências fixadas e teste discriminante reproduzível. HBlank/raster timing, IRQs, counters, portas, PSG e diferenças físicas por revisão permanecem em aberto. Nenhuma diferença ainda autoriza alteração temporal no SUN V2.

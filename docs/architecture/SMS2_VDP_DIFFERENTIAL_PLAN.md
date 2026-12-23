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
| Mode 4 / bits M1/M2/M3 | Bits de modo TMS9918 mantêm semântica antiga e podem afetar endereços VRAM em combinações legadas | Mapeamento desses bits foi alterado para seleção de altura; combinações inválidas/legadas diferem | FACT documental de diferença; especificar cada combinação e endereço observado antes de codificar |
| Sprite zoom | Fontes entram em conflito: uma regra diz primeiros quatro por índice SAT; outra diz primeiros N-4. O runtime SUN deve manter `BlockUnresolved` até discriminação | Documentação técnica descreve zoom H/V para todos os oito sprites | 315-5124: UNKNOWN/BLOCKED; 315-5246: FACT documental, ainda sem teste SUN; MAME é OBSERVATION de implementação, não prova física |
| Part number vs. modelo comercial | Associação usual com SMS/Mark III | Associação usual com SMS II e versões posteriores | FACT documental com exceções explícitas; part number prevalece |
| Níveis de saída de cor | MAME usa uma tabela de níveis específica | MAME usa outra tabela de níveis | OBSERVATION de implementação MAME; não é medição física independente nem critério suficiente para separar comportamento digital |
| PSG | Documentação de VDP descreve PSG SN76489 integrado | Documentação de VDP descreve PSG SN76489 integrado | Sem diferença funcional comprovada nesta auditoria; manter UNKNOWN para revisão elétrica/analógica por placa |

**Limite regional:** a documentação técnica descreve 240 linhas como modo que não funciona corretamente em máquinas NTSC (imagem rola continuamente), embora o VDP 315-5246 possua a combinação de bits de seleção. Portanto, "suporta o modo de 240 linhas" não equivale a "240 linhas utilizáveis em qualquer região". O modo 224 linhas é discriminante prioritário; 240 linhas deve ser testado separadamente em NTSC e PAL, sem converter esse resultado em PAL-M.

## 3. Matriz de testes discriminantes

Cada caso deve executar em unidades/fixtures identificadas por part number real. O 315-5124 é controle comparativo; 315-5246 é candidato. A suíte não pode assumir que o modelo comercial determina o chip.

| ID | Subsistema | Procedimento discriminante | Resultado a registrar | Estado esperado antes da execução |
|---|---|---|---|---|
| HP2-ID-01 | Identidade | Registrar nome comercial, board part/revision, VDP part number e fonte/foto | Matriz modelo comercial × part number, com exceções explícitas | NOT RUN |
| HP2-RES-01 | Mode 4 / resolução | Programar combinações M1/M2/M3 do Mode 4 e capturar área ativa, linhas, VCounter e frame boundary | 192/224/240 e combinações inválidas; repetir NTSC/PAL | Documentado; execução NOT RUN |
| HP2-LEG-01 | Compatibilidade TMS9918 | Executar combinações legadas de bits de modo e observar endereços VRAM gerados/valores lidos | Diferenças por combinação, endereço e sequência de acesso | Documentado em nível geral; detalhe por caso NOT RUN |
| HP2-SPR-01 | Sprite zoom | Testar N=0..8 entradas Y-intersecting; variar SAT index vs X order, entradas visíveis/offscreen-X/offscreen-Y/transparente, 8x8/8x16 e zoom on/off; comparar explicitamente as hipóteses first-four e first-(N-4) | Pixels por índice SAT e eixo de zoom; registrar raw output e configuração de referência | 315-5124: UNKNOWN/BLOCKED por conflito documental; 315-5246: all-eight documentado; SUN V2 NOT RUN |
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
- MAME 315_5124 reference: https://github.com/mamedev/mame/blob/master/src/devices/video/315_5124.cpp — implementação comparativa; não é medição física.
- SUN V2: docs/architecture/VDP_OBSERVABLE_BOUNDARIES.md e docs/architecture/SMS_VDP_TEST_REPRODUCTION.md — limites internos e gate NOT RUN / BLOCKED.

**Conclusão:** HP-2 estabelece diferenças documentais suficientes para criar testes separados de resolução, modo legado e sprite zoom. A seleção horizontal de zoom do 315-5124 permanece UNKNOWN/BLOCKED: a página atual SMS Power descreve first-(N-4), enquanto a documentação de Charles MacDonald/discussão técnica associada descreve first-four; MAME implementa first-four, mas é somente uma observação de implementação. Não alterar o runtime nem remover `BlockUnresolved` até resolver essa divergência por referências fixadas e teste discriminante reproduzível. HBlank/raster timing, IRQs, counters, portas, PSG e diferenças físicas por revisão permanecem em aberto. Nenhuma diferença ainda autoriza alteração temporal no SUN V2.

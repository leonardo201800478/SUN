# SUN V2 — primeiro alvo comercial SMS

**Status:** alvo de compatibilidade selecionado; não é declaração de runtime executável nem de gameplay validado.

## Identidade do alvo

| Campo | Seleção |
|---|---|
| Título | Kenseiden (Japan) |
| Plataforma | Sega Master System 1 |
| Mercado | Japão |
| Padrão de vídeo | NTSC |
| Perfil SUN | `sms1-ntsc-japan` |
| Altura de exibição inicial | 192 linhas |
| Tamanho do dump de referência | 256 KiB |
| CRC32 do dump MAME | `05EA5353` |
| SHA-1 do dump MAME | `cd349833ff41821635c6242a0b8cef7e071103d5` |
| Placa do cartucho (MAME, nota baseada em SMS Power) | `171-5564` |
| ROM IC do cartucho | `MPR-11488` |
| Serial comercial | `G-1358` |
| Data de lançamento registrada | `1988-06-02` |
| Campo de região do cabeçalho | UNKNOWN — não confirmado no dump de referência |

A base de software-list do MAME identifica a variante japonesa com 262.144 bytes, CRC32 `05EA5353`, SHA-1 `cd349833ff41821635c6242a0b8cef7e071103d5`, serial `G-1358`, placa de cartucho `171-5564` e ROM IC `MPR-11488`. Esses dados identificam o dump publicado no catálogo; não provam que o arquivo local do projeto tenha esse conteúdo. A ROM não está presente neste branch e seu SHA-256 local permanece UNKNOWN. O campo `0x7FFF` não foi confirmado. Importante: no cabeçalho TMR SEGA, `0x3` significa SMS Japão e `0x4` significa SMS Exportação; portanto, um valor `0x4` não pode ser usado como evidência de mercado japonês. O padrão NTSC também não é codificado por esse campo. **O arquivo ROM não deve ser adicionado ao repositório, a fixtures, a artefatos de CI ou a pacotes do SUN.**

## Escopo do perfil

O perfil `SMS1_NTSC_JAPAN` representa somente a seleção de software:

- geração de console SMS1;
- mercado japonês;
- padrão NTSC;
- modo de vídeo SMS1 de 192 linhas como alvo inicial.

Ele não identifica nem presume revisão de placa, revisão de silício, ASIC de I/O, part number do VDP, part number do Z80, estado de BIOS ou fase/epoch de clocks. Essas dimensões continuam independentes e sujeitas ao contrato físico de nove campos de `device-contracts`.

## Ordem de implementação para executar Kenseiden

1. Composição executável da máquina e autoridade serial do CHRONOS.
2. Caminho Z80 completo para o workload real, selecionando instruções a partir de evidência/trace permitido — sem declarar CPU completa por contagem de opcodes.
3. Mapeamento de cartucho e memória coerente com o dump identificado, incluindo seleção de mapper baseada em evidência do próprio alvo.
4. I/O de produção para VDP e PSG, somente após contrato e evidência suficientes para cada operação.
5. Dispatch serial de fronteiras VDP já existe: eventos de linha com owner/generation e timestamp comum são aplicados somente após seleção/alcance por CHRONOS. Geração automática do raster, fase/epoch/reset, H/V live counters, IRQ delivery e publicação determinística de frames continuam pendentes.
6. Áudio PSG e, quando aplicável ao alvo, caminho FM/YM2413; separar geração digital, PCM e saída host.
7. Execução de Kenseiden com ROM externa fornecida localmente, registrando SHA-256, perfil, estado inicial e resultados reproduzíveis.

## Evidência e limites atuais

- **FACT:** o projeto selecionou SMS1 antes de SG-1000; a GUI não controla ciclos; CHRONOS é a autoridade temporal.
- **FACT (catálogo MAME):** variante japonesa de 262.144 bytes, CRC32 `05EA5353`, SHA-1 `cd349833ff41821635c6242a0b8cef7e071103d5`, placa `171-5564`, IC `MPR-11488`, serial `G-1358`.
- **UNKNOWN:** SHA-256 do arquivo ROM local; a cópia não foi disponibilizada para cálculo nesta execução.
- **UNKNOWN:** conteúdo efetivo do cabeçalho da cópia externa de Kenseiden. `0x3` é SMS Japão; `0x4` é SMS Exportação. O cabeçalho não identifica NTSC/PAL.
- **OBSERVATION (catálogo MAME):** Kenseiden está marcado com suporte a FM; a implementação de YM2413 permanece necessária para fidelidade de áudio quando o jogo usa esse recurso.
- **UNKNOWN:** revisão física exata do hardware e phase/epoch/reset do VDP no alvo físico.
- **OBSERVATION (integração de software):** o runtime serial CPU/PSG pode parar em uma fronteira VDP externa selecionada por CHRONOS e aplicar uma transição line-level no timestamp exato; eventos simultâneos com deadline/causal limit permanecem bloqueados quando a relação não está resolvida.
- **BLOCKED:** o estado atual do repositório ainda não constitui runtime SMS executável. I/O de produção permanece fail-closed; os renderers VDP são funções puras por scanline, o stream de eventos raster ainda é fornecido externamente e o avanço PSG é parcial.

O crate `sun-sms-memory` agora fornece inspeção somente leitura do cabeçalho TMR SEGA nos offsets documentados, com códigos de região separados e sem inferir mapper ou clock. A ausência de cabeçalho é permitida e não invalida automaticamente ROMs japonesas. O catálogo MAME registra o suporte FM de Kenseiden, mas isso não substitui a validação do dump local nem define, por si só, o estado físico do chip FM.

Este documento fixa o alvo de software e organiza a implementação. Não altera gates nem converte SKIPPED em PASS.

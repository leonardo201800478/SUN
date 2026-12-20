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
| SHA-256 do dump de referência | `7a9c056edfb1b973482430a41074b0b0a076ee4591d5df8f19007e7058cadc93` |
| Campo de região do cabeçalho | UNKNOWN — não confirmado no dump de referência |

O tamanho e o SHA-256 acima são a identificação externa de referência registrada no histórico do projeto; a ROM não está presente neste branch e não foi revalidada nesta execução. O campo `0x7FFF` não foi confirmado. Importante: no cabeçalho TMR SEGA, `0x3` significa SMS Japão e `0x4` significa SMS Exportação; portanto, um valor `0x4` não pode ser usado como evidência de mercado japonês. O padrão NTSC também não é codificado por esse campo. **O arquivo ROM não deve ser adicionado ao repositório, a fixtures, a artefatos de CI ou a pacotes do SUN.**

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
5. Avanço temporal do VDP, interrupções e publicação determinística de frames, sem inventar phase/epoch/reset.
6. Áudio PSG e, quando aplicável ao alvo, caminho FM/YM2413; separar geração digital, PCM e saída host.
7. Execução de Kenseiden com ROM externa fornecida localmente, registrando SHA-256, perfil, estado inicial e resultados reproduzíveis.

## Evidência e limites atuais

- **FACT:** o projeto selecionou SMS1 antes de SG-1000; a GUI não controla ciclos; CHRONOS é a autoridade temporal.
- **OBSERVATION:** o histórico do projeto registra dump de referência de 256 KiB e o SHA-256 acima; o artefato não foi revalidado nesta execução.
- **UNKNOWN:** conteúdo efetivo do cabeçalho da cópia externa de Kenseiden. `0x3` é SMS Japão; `0x4` é SMS Exportação. O cabeçalho não identifica NTSC/PAL.
- **UNKNOWN:** revisão física exata do hardware e phase/epoch/reset do VDP no alvo físico.
- **BLOCKED:** o estado atual do repositório ainda não constitui runtime SMS executável. I/O de produção permanece fail-closed; os renderers VDP atuais são funções puras por scanline e o avanço PSG é parcial.

O crate `sun-sms-memory` agora fornece inspeção somente leitura do cabeçalho TMR SEGA nos offsets documentados, com códigos de região separados e sem inferir mapper ou clock. A ausência de cabeçalho é permitida e não invalida automaticamente ROMs japonesas.

Este documento fixa o alvo de software e organiza a implementação. Não altera gates nem converte SKIPPED em PASS.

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
| Campo de região do cabeçalho | `0x4` — compatível com Japão |

O dump de referência foi identificado e conferido anteriormente. O hash identifica o artefato externo de teste; **o arquivo ROM não deve ser adicionado ao repositório, a fixtures, a artefatos de CI ou a pacotes do SUN**.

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
- **OBSERVATION:** o dump de referência previamente conferido tem 256 KiB, hash acima e cabeçalho compatível com Japão (`0x4`).
- **UNKNOWN:** revisão física exata do hardware e phase/epoch/reset do VDP no alvo físico.
- **BLOCKED:** o estado atual do repositório ainda não constitui runtime SMS executável. I/O de produção permanece fail-closed; os renderers VDP atuais são funções puras por scanline e o avanço PSG é parcial.

Este documento fixa o alvo de software e organiza a implementação. Não altera gates nem converte SKIPPED em PASS.

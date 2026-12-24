# ADR-0012 — Perfil de compatibilidade SMS1 NTSC Japão (Opção C)

- **Status:** AUTORIZADA PELO RESPONSÁVEL — implementação serial em PRs
- **Data:** 2026-12-24
- **Perfil:** `SMS1_NTSC_JAPAN` (`sms1-ntsc-japan`, revisão 1, contrato 1)
- **Relacionados:** SMS-MEM-002 §9; ADR de identidade física SMS; FIRMWARE/BOOT-001; ADR de autorização de leitura I/O SMS.

## Decisão

Adotar a **Opção C** de SMS-MEM-002 §9: separar o perfil de compatibilidade de software da identidade física estruturada do console.

O perfil autorizado é `SMS1_NTSC_JAPAN`: Master System I, mercado Japão, NTSC, 60 Hz como modelo de compatibilidade, 192 linhas visíveis. O tipo existente `SmsSoftwareProfile` em `crates/sms-machine/src/software_profile.rs` é a fonte de identidade desse alvo. Ele não representa nem infere placa, revisão de silício, ASIC de I/O, VDP físico, CPU ou estado físico de BIOS.

**Autorizo a implementação e execução integrada, nesse perfil de software, das operações SMS necessárias à primeira sessão jogável com PSG:** Mapper Sega, I/O SMS1, entrega IRQ/NMI, raster/VDP, boot/reset e PSG/áudio. A autorização cobre o comportamento de compatibilidade definido nesta ADR e nas PRs subsequentes; não é uma afirmação de que o código dessas operações já esteja implementado ou validado.

## Contrato de compatibilidade

1. O perfil permanece explícito e selecionado; não é inferido de ROM, cabeçalho, nome de arquivo ou identidade física.
2. O contrato temporal de software usa aritmética inteira e CHRONOS como autoridade única. A implementação da primeira fatia NTSC pode usar a razão nominal de referência de 10.738.635 Hz, com 3 ticks por Z80 T-state, 2 ticks por pixel, 228 T-states / 342 pixels / 684 ticks por linha e 262 linhas por frame, conforme o contrato temporal implementado na PR de runtime. Esses valores são **OBSERVATION / software-compatibility contract**, não prova de clock ou fase elétrica de toda placa SMS1.
3. Reset, estado inicial, máscaras, decodificação de portas, commits, raster, IRQ e comportamento PSG definidos para o perfil são igualmente **OBSERVATION / software-compatibility contract**. Devem ser determinísticos e testáveis; não devem ser rotulados como FACT de silício sem evidência documental específica.
4. A BIOS é opcional somente quando o plano explícito de boot selecionado permitir o caminho sem firmware. O caminho padrão é `DirectCartridge`; `WithBios` é uma opção explícita, validada por identidade de firmware, sem incluir ou versionar bytes de BIOS. Nenhum caminho pode inventar estado físico ou pular uma BIOS exigida por um perfil físico de fidelidade.
5. Mapper, I/O, IRQ e VDP operam apenas dentro das capacidades implementadas para este perfil. Revisões, bits, periféricos e operações fora do contrato permanecem bloqueados.
6. Autorizações opacas de dispositivo e transação continuam sendo exigidas onde os contratos de `device-contracts`, `bus-core` e adapters as definem. Esta ADR autoriza a compatibilidade SMS1; não permite contornar validação estrutural, atomicidade, exactly-once, snapshot/replay ou limites do CHRONOS.

## Raster autônomo modelado por software

Para o perfil SMS1 admitido, fica autorizada uma fonte autônoma de fronteiras de scanline, implementada como agenda inteira conduzida pelo CHRONOS:

- **NTSC:** 262 linhas por frame.
- **PAL:** 313 linhas por frame.
- **Linha:** 228 Z80 T-states por linha; no domínio comum adotado pelo runtime, três ticks inteiros por T-state (684 ticks por linha).
- A região é explícita no cursor de raster. O perfil de sessão permanece identificado separadamente; selecionar PAL para a agenda não cria uma nova identidade física nem infere mercado/placa.
- Cada fronteira é publicada como boundary pertencente ao dispositivo e selecionada pelo CHRONOS. A máquina só despacha o VDP depois de alcançar exatamente esse timestamp. O CHRONOS continua controlando toda progressão de CPU/PSG e a ordenação serial.
- O evento de linha atualiza o contador de linha R#10 e os flags VBlank/H-IRQ do VDP; a saída combinada do VDP é propagada ao nível INT do Z80. A leitura de status limpa os flags pendentes no core VDP e a linha INT é recalculada. A rota de produção de portas $BE/$BF continua separada e não é admitida por esta PR.
- O modelo VDP admitido nesta fatia permanece **315-5124 com 192 linhas visíveis**. 315-5246 e alturas de 224/240 linhas não são habilitados por esta decisão.

Esses números e transições são **OBSERVATION / software-modeled compatibility contract**. Não são FACT de clock, raster ou fase elétrica de silício físico. H-counter/TH latch, alinhamento físico sub-scanline pixel↔Z80 e zoom horizontal SMS1 permanecem `UNKNOWN` / `BlockUnresolved`.

## Fail-closed seletivo

- **Executar:** operações cobertas pelo contrato de compatibilidade SMS1 acima, após sua implementação e testes discriminantes.
- **Bloquear:** perfil não selecionado/não admitido; identidade física exigida por operação e não disponível quando não puder ser isolada; revisão ou bits não modelados; zoom horizontal VDP #898; `Mode4M3ClearUnresolved`; SRAM, RAM externa ou ROM write-protect não implementados; operações sem autorização opaca válida; e qualquer chamada que viole causalidade/ordenação serial.
- **Preservar:** `BlockUnresolved` para tudo que esteja fora do escopo admitido. Um bloqueio local não deve impedir operações distintas já autorizadas no mesmo perfil.

## Consequências e sequência

- Esta decisão substitui a exigência de nova deliberação do responsável descrita em SMS-MEM-002 §9 **somente quanto à escolha da Opção C e à autorização do perfil de software SMS1 acima**. Não altera a identidade física de nove campos nem declara uma unidade física Accepted.
- A implementação será entregue em PRs de produção pequenas, sequenciais, com testes discriminantes, CI no HEAD exato e squash merge individual na `main`.
- A ordem aprovada é: boot/CHRONOS; mapper; I/O; raster/IRQ VDP; IRQ/NMI Z80; PSG→DSP→host; sessão/GUI; E2E. FM/YM2413 fica fora do caminho crítico até existir dependência ativa apropriada no workspace.
- CHRONOS permanece autoridade temporal única e execução serial. A GUI não emula nem avança ciclos. Nenhuma ROM comercial ou BIOS será versionada.
- Esta ADR não altera por si só estados formais de gates, não fecha Z80 E7 e não autoriza E8/ZEXDOC/ZEXALL antes do fechamento de E7.

## Evidência e classificação

- **FACT:** `SMS1_NTSC_JAPAN` já existe no código como perfil de software com modelo Master System I, mercado Japão, NTSC e 192 linhas; seu comentário separa explicitamente identidade física.
- **OBSERVATION / software-compatibility contract:** o conjunto de clocks, reset, máscaras, decode e efeitos operacionais especificados nesta decisão e nas implementações SMS1 que a seguem.
- **UNKNOWN:** qualquer atributo físico de uma unidade/placa/ASIC que não tenha evidência específica. Esta ADR não converte UNKNOWN em FACT.

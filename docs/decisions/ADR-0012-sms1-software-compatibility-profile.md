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

1. O perfil de compatibilidade de software permanece explícito e não é inferido de ROM, cabeçalho, nome de arquivo ou identidade física. A classificação de mapper software é uma decisão separada e restrita: pode inspecionar o conteúdo imutável da ROM pelo algoritmo V1 para identificar comportamento de mapper, mas nunca infere placa, ASIC, revisão ou identidade física.
2. O contrato temporal de software usa aritmética inteira e CHRONOS como autoridade única. A implementação da primeira fatia NTSC pode usar a razão nominal de referência de 10.738.635 Hz, com 3 ticks por Z80 T-state, 2 ticks por pixel, 228 T-states / 342 pixels / 684 ticks por linha e 262 linhas por frame, conforme o contrato temporal implementado na PR de runtime. Esses valores são **OBSERVATION / software-compatibility contract**, não prova de clock ou fase elétrica de toda placa SMS1.
3. Reset, estado inicial, máscaras, decodificação de portas, commits, raster, IRQ e comportamento PSG definidos para o perfil são igualmente **OBSERVATION / software-compatibility contract**. Devem ser determinísticos e testáveis; não devem ser rotulados como FACT de silício sem evidência documental específica.
4. Na sessão de produto SMS1 NTSC Japão, o caminho padrão é firmware catalogado selecionado, validado por identidade de conteúdo (tamanho + SHA-256) e mapeamento catalogado não `Unresolved`. `ExplicitCompatibilityFirmwareBypass`/`DirectCartridge` é somente opção explícita do usuário, nunca fallback automático. Este caminho é um **software-compatibility boot contract / OBSERVATION** separado de `BootProfile` físico: não declara BIOS boot-verified, não aceita perfil físico nem preenche identidade de nove campos. Evidência `IdentityOnly` ou `MappingDocumentedBootUnverified` permanece visível como não verificada; operações de mapeamento `Unresolved` continuam bloqueadas. Nenhum caminho pode inventar estado físico ou pular firmware exigido por perfil físico de fidelidade.
5. Mapper, I/O, IRQ e VDP operam apenas dentro das capacidades implementadas para este perfil. O classificador V1 pode identificar Sega Standard, Sega Extended e Codemasters como categorias de software; nesta etapa somente Sega Standard é admitido para execução. Sega Extended e Codemasters são reconhecidos e rejeitados antes da composição da sessão até que seus mappers sejam implementados e autorizados. Revisões, bits, periféricos e operações fora do contrato permanecem bloqueados.
6. Autorizações opacas de dispositivo e transação continuam sendo exigidas onde os contratos de `device-contracts`, `bus-core` e adapters as definem. Esta ADR autoriza a compatibilidade SMS1; não permite contornar validação estrutural, atomicidade, exactly-once, snapshot/replay ou limites do CHRONOS.

## Raster autônomo modelado por software

Para o perfil SMS1 admitido, fica autorizada uma fonte autônoma de fronteiras de scanline, implementada como agenda inteira conduzida pelo CHRONOS:

- **NTSC:** 262 linhas por frame.
- **PAL:** 313 linhas por frame.
- **Linha:** 228 Z80 T-states por linha; no domínio comum adotado pelo runtime, três ticks inteiros por T-state (684 ticks por linha).
- A região é explícita no cursor de raster. O perfil de sessão permanece identificado separadamente; selecionar PAL para a agenda não cria uma nova identidade física nem infere mercado/placa.
- Cada fronteira é publicada como boundary pertencente ao dispositivo e selecionada pelo CHRONOS. A máquina só despacha o VDP depois de alcançar exatamente esse timestamp. O CHRONOS continua controlando toda progressão de CPU/PSG e a ordenação serial.
- O evento de linha atualiza o contador de linha R#10 e os flags VBlank/H-IRQ do VDP; a saída combinada do VDP é propagada ao nível INT do Z80. A leitura de status limpa os flags pendentes no core VDP e a linha INT é recalculada. A rota de produção de portas $BE/$BF ficou fora da PR 1; a PR 2 a admite somente para as operações software-modeled enumeradas na seção seguinte.
- O modelo VDP admitido nesta fatia permanece **315-5124 com 192 linhas visíveis**. 315-5246 e alturas de 224/240 linhas não são habilitados por esta decisão.

Esses números e transições são **OBSERVATION / software-modeled compatibility contract**. Não são FACT de clock, raster ou fase elétrica de silício físico. H-counter/TH latch, alinhamento físico sub-scanline pixel↔Z80 e zoom horizontal SMS1 permanecem `UNKNOWN` / `BlockUnresolved`.

## Admissão software-modeled da PR 2 — mapper Sega e I/O VDP

A PR 2 admite, sob o mesmo perfil `SMS1_NTSC_JAPAN`, um caminho software-modeled separado da identidade física de nove campos. O registro de autorização de compatibilidade é distinto do registro de autorização física; nenhum campo físico UNKNOWN é preenchido ou inferido.

### Mapper Sega

- A sessão de alto nível classifica a ROM com o algoritmo V1 e admite somente `SmsSoftwareMapper::SegaStandard`, mapeado para `CartridgeMapper::Sega` com `SegaMapperRevision::Standard`. O caminho de composição de baixo nível (`SmsRuntimeSessionConfig`) continua exigindo seleção explícita do mapper e dos registradores iniciais.
- Os slots de expansão e BIOS devem estar desabilitados, o slot de card desabilitado e o slot de cartridge selecionado; o controle atual do mapper deve ser zero.
- `FFFD–FFFF` atualiza os três bank latches do modelo Standard.
- `FFFC` só admite escrita do valor zero. Valores não zero permanecem `BlockUnresolved`, preservando os bits de bank shift, SRAM, RAM externa e write-protect sem contrato admitido.
- `BankShift512K`, SRAM, RAM externa, mapper de BIOS e mapper não Sega permanecem bloqueados.
- A escrita é um único efeito de software. Quando a RAM espelhada está habilitada, mapper e mirror são atualizados pela mesma operação `SmsMemory` e cobertos por um único receipt/effect ID em `MemoryWriteWrDeassert`, que é somente boundary de conclusão de software, não borda física `/WR`.
- A escrita não é snapshot/replay serializável nesta etapa; não há replay automático. Reversibilidade permanece `UNKNOWN`.

### I/O VDP

- O decode software-modeled admite somente os low bytes canônicos `$BE` (data) e `$BF` (control), ignorando o high byte como escolha explícita do modelo. Famílias de espelhos não são admitidas.
- `$BE` write usa a operação existente de data-port; `$BF` write usa a operação de control-port.
- Escrita de controle cujo segundo byte selecione registradores não suportados 11–15 permanece `BlockUnresolved`; registradores 0–10 e comandos de endereço já modelados são admitidos.
- `$BE` read é um sample stateful de byte completo no boundary inferido de T3, usando staged-read do bridge para aplicar o efeito exatamente uma vez.
- `$BF` status read permanece `BlockUnresolved`: a máscara de bits semanticamente conhecidos não é uma máscara elétrica de drive do barramento e os bits inferiores continuam UNKNOWN.

As autorizações opacas da PR 2 carregam explicitamente a base `SoftwareCompatibility`, perfil, modelo, operação, porta, direction, owner e generation. O caminho físico e seu requisito de identidade completa de nove campos permanecem inalterados. Todas as escolhas acima são `OBSERVATION / software-compatibility contract`, nunca FACT de silício.

A definição operacional e a evidência imutável desta fatia estão em `docs/compatibility/SMS1_NTSC_JAPAN_MAPPER_VDP_IO_ADMISSION_20261224.md`.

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


## Classificação de mapper por paridade com V1

A sessão de alto nível usa o classificador congelado da baseline V1 (`207ccc4cebbc4f8c0aed45c68262eae963491689`) sobre bytes imutáveis da ROM. A ordem é deliberada:

1. Assinatura Codemasters estrita em `$7FE0`, exigindo marcador `TMR SEGA` em `$7FF0`, contagem de bancos coerente, timestamp BCD válido, bytes reservados zerados e par checksum/complemento válido.
2. Sega Extended quando a imagem excede 1 MiB, é múltipla de 16 KiB e contém `TMR SEGA` em `$7FF0`.
3. Fallback V1 para Sega Standard quando nenhuma assinatura especial corresponde; ausência de cabeçalho não rejeita a imagem.

O resultado é OBSERVATION / software mapper classification, não FACT de hardware. O tipo de mapper detectado descreve somente a estratégia de endereçamento que o software espera. Nenhum valor do classificador preenche os nove campos de identidade física.

Nesta etapa, `SmsRuntimeMedia` retém o resultado. A sessão principal só compõe Sega Standard. Codemasters e Sega Extended geram `UnsupportedMapper` antes da criação da máquina; não são executados incorretamente como Sega Standard. A API de configuração explícita permanece explícita. A execução completa desses dois mappers fica fora desta unidade e continua fail-closed.


## Addendum — 28/12/2026: VDP status-read software compatibility

This owner-authorized addendum supersedes only the prior decision that SMS1 NTSC Japan `$BF` status reads remain blocked. The operation is now admitted as a **software-compatibility byte result**, not as a physical full-byte electrical-drive claim.

- Exact profile: `SMS1_NTSC_JAPAN`; physical nine-field identity remains UNKNOWN.
- Canonical low-byte port: `$BF` and existing A7/A6/A0 odd mirrors.
- Operation: `sms1.vdp.status-read`; stateful sample at the existing inferred I/O-read T3 boundary.
- Disposition: `SoftwareCompatibilityByte`, distinct from `FullByteDriven`. Physical authorization continues to reject this disposition.
- Bits 7/6/5 retain the logical known mask `0xE0`; bits 4–0 return the first additional SAT index while overflow is pending, following V1 software behavior.
- Status read clears frame/line pending state, overflow/collision flags, overflow index and pending control latch; the Z80 IRQ input is refreshed.
- The known-bit mask is not an electrical drive mask. No physical bus ownership, pull-up, keeper, or silicon identity is inferred.

The detailed contract, evidence digest and required regression gates are in `docs/compatibility/SMS1_VDP_STATUS_READ_COMPATIBILITY_20261228.md`. HCounter `$7F`, unsupported operations and non-admitted profiles remain fail-closed.

## Addendum — open cartridge compatibility policy

No-Intro and other ROM databases are **identification metadata, never execution allowlists**.

- An image that does not match the pinned DAT remains eligible for loading and runtime composition.
- ROM hacks, translations, homebrew, patched images and user-built ROMs are not rejected because their filename, header, CRC-32, SHA-1 or SHA-256 is absent from a catalogue.
- Header absence and an unknown fingerprint are not incompatibility findings.
- The runtime may reject a cartridge only for a concrete technical reason: invalid/empty media, an implemented safety bound, or a mapper/hardware requirement that has been positively identified and is not implemented for the selected profile.
- A recognized unsupported mapper (currently Codemasters or Sega Extended) remains fail-closed until its actual mapping behavior is implemented. This is a hardware-compatibility boundary, not a ROM provenance or whitelist policy.
- Unrecognized mapper evidence must remain UNKNOWN; it must not be upgraded to UNSUPPORTED solely because no DAT entry exists.
- CI's `runtime_acceptance` flag selects which diagnostic ROM is a required acceptance gate. It does not authorize or deny execution. Exploratory ROMs must still be executed and their logs/artifacts retained, but their incomplete acceptance criteria must not fail the primary acceptance gate.

**Required regression:** an image with a fingerprint absent from the pinned No-Intro DAT must still compose through the supported Sega Standard runtime path. The DAT lookup result is informational only.


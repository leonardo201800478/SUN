> **SUPERSEDED como retrato do estado atual — 30/12/2026.** Esta auditoria descreve uma base anterior à integração do SMS2. A PR #2243 integrou suporte de software para VDP 315-5246, seleção Mode 4 e caminhos de renderização de 224/240 linhas, mantendo restrições regionais e limites de perfil. A antiga afirmação de que a PR #2014 estava pendente e de que o construtor não aceitava 315-5246 não é atual. Para o estado corrente, use [SMS VDP part-number capability matrix](SMS_VDP_PART_NUMBER_CAPABILITY_MATRIX.md) e [SMS2 differential plan](SMS2_VDP_DIFFERENTIAL_PLAN.md). Esta auditoria permanece evidência histórica da lacuna que existia na base indicada abaixo; não apaga nem reescreve essa observação.

---

# HP-2 — Auditoria de implementação do SMS VDP para revisões

**Status:** inspeção estática concluída; sem alteração funcional.
**Base:** main no commit f2fdde3361a678fd531b11627f8c732991c7d053.
**Arquivos:** crates/sms-vdp/src/lib.rs, render.rs e palette.rs.
**Objetivo:** determinar o que impede suportar 315-5246 sem contaminar a baseline 315-5124.

## 1. Resultado executivo

Na base auditada (`f2fdde33`), o crate era explicitamente SMS1 / 315-5124 e não possuía identidade de part number/revisão em SmsVdp, SmsVdpInitialState ou SmsVdpSnapshotV1. A PR #2014 adiciona VdpPartNumber explícito e SmsVdpSnapshotV2 com restore atômico por identidade; está Ready for Review e ainda não integrada à main. O 315-5246 continua fail-closed.

O renderer é deliberadamente SMS1 e 192 linhas. Já existem tipos genéricos DisplayHeight (192/224/240) e VdpRegion (NTSC/PAL), e a função pura de VCounter contém tabelas para alturas estendidas, mas isso não constitui suporte do VDP 315-5246: a função não recebe part number e o renderer bloqueia alturas diferentes de 192.

**Conclusão:** não basta liberar DisplayHeight::Lines224/Lines240. A identidade/snapshot foi endereçada na PR #2014 (pendente de review/integração). A próxima mudança funcional deve implementar e testar capacidades não temporais por part number; boundaries temporais continuam posteriores e dependentes de evidência.

## 2. Fatos observados no código

| Área | Implementação atual | Consequência para revisão |
|---|---|---|
| Identidade de chip | SmsVdp e SmsVdpInitialState não contêm part number/variant | Uma instância não distingue 315-5124 de 315-5246 |
| Snapshot | SmsVdpSnapshotV1 serializa estado local sem identidade de VDP | Snapshot não pode validar que o estado será restaurado na mesma variante |
| DisplayHeight | Enum contém 192, 224 e 240 linhas | Representa dimensões, não capacidade do chip |
| Região | VdpRegion contém NTSC e PAL; PAL-M explicitamente ausente | PAL-M continua fora do contrato |
| VCounter | v_counter_value_for_scanline recebe região/altura/linha, sem part number | Pode calcular uma sequência de 224/240 linhas sem provar que o VDP selecionado suporta o modo |
| Controle | Escrita de primeiro byte atualiza imediatamente low address byte | Implementação explicitamente 315-5124; não assumir igualdade no 315-5246 |
| Renderer | render_background_scanline rejeita alturas diferentes de 192 e documenta Mode 4 SMS1 | 224/240 permanecem bloqueados; isso é correto para escopo atual |
| Renderização | Constantes e LUTs identificadas como SMS1; renderizador não executa raster nem sprite timing | Não é base pronta para alternar chip apenas por flag |
| Paleta | palette.rs documenta expansão RGB8 como convenção digital SMS1, não DAC analógico | Não usar como medição de nível de saída de outro chip |

## 3. Fronteiras de arquitetura

### 3.1 O que pode ser compartilhado

- Estado e operações comuns que tenham comportamento equivalente demonstrado.
- Decodificação de portas quando o contrato de barramento for comum.
- Infraestrutura de VRAM/CRAM quando tamanho, semântica e evidência forem iguais.
- Helpers puros de composição e conversão que não assumam uma revisão específica.

### 3.2 O que precisa ser variante explícita

- Identidade do part number do VDP.
- Decodificação de bits de modo e resolução Mode 4.
- Efeitos dos bits legados TMS9918 na geração de endereços.
- Comportamento de zoom horizontal dos sprites: 315-5124 permanece UNKNOWN/BLOCKED por conflito entre first-four e first-(N-4). A cópia EmulationResources também descreve first-four; a discussão SMS Power de 2022 registra observação comunitária divergente em uma unidade, sem protocolo/captura controlada. 315-5246 all-eight é documental, mas ainda não implementado/testado no SUN.
- Semântica de endereço/read buffer nas portas, se testes confirmarem diferença.
- Snapshot schema e validação de compatibilidade de variante.
- Qualquer boundary de raster, HBlank, IRQ, H/V counter ou reset somente após evidência discriminante.

### 3.3 O que não deve virar configuração genérica agora

Não criar um conjunto de booleans independentes (supports_224, supports_240, legacy_address_bits, all_sprite_zoom etc.) sem tipo de identidade e coerência de capacidades. Não adicionar condicionais "if model == SMS2" espalhadas no renderer. Um perfil imutável de part number deve selecionar uma política coerente, e os testes devem cobrir a matriz por variante.

## 4. Sequência de implementação recomendada

1. Definir VdpPartNumber (ou tipo equivalente no contrato de dispositivos) com valores explícitos 315-5124 e 315-5246; não derivar do modelo comercial.
2. Tornar a identidade parte do estado inicial e do snapshot, com política de compatibilidade de schema/restore. Não alterar o snapshot SMS1 atual sem migração explícita.
3. Criar testes unitários para as diferenças documentais de 315-5246 sem alterar a execução temporal:
   - seleção de 224 linhas;
   - combinação de modo de 240 linhas e bloqueio/resultado regional conforme evidência;
   - tabela de combinações legadas de M1/M2/M3;
   - zoom H/V por entrada de sprite, comparando explicitamente as hipóteses concorrentes do 315-5124; manter `BlockUnresolved` se as fontes/referências fixadas não discriminarem.
4. Separar capacidades puras do VDP de comportamento temporal coordenado pelo CHRONOS.
5. Implementar renderer de 224 linhas apenas quando os contratos de resolução e os dados de renderização estiverem cobertos; 240 linhas permanece regionalmente condicionado.
6. Só depois criar fixtures de máquina completa para VCounter, HCounter, IRQ, HBlank e raster writes. Não inventar offsets.
7. Preservar 315-5124 como default somente se o contrato de construção existente puder fazê-lo sem inferir hardware em uma unidade física; preferir exigir identidade explícita em novos caminhos e manter adaptadores de compatibilidade bem delimitados.

## 5. Critérios de aceite para próxima PR funcional

- Nenhuma alteração em CHRONOS ou avanço temporal por VDP.
- Nenhuma regressão do perfil 315-5124 atual.
- Cada teste declara part number explicitamente.
- Snapshot não pode ser restaurado silenciosamente em variante incompatível.
- 224/240 não podem ser habilitados apenas porque DisplayHeight possui esses valores.
- Seleção horizontal de zoom do 315-5124 continua `BlockUnresolved`/UNKNOWN até resolução do issue #898; não codificar a regra first-four ou first-(N-4) por preferência de emulador. A PR #2021 amplia apenas o guard fail-closed para N=1..8; não compara nem escolhe as políticas.
- Testes do crate sms-vdp, integração sms-machine e CI aplicável PASS no HEAD exato.
- Nenhuma ROM/BIOS é adicionada ao Git.

## 6. Proveniência

- lib.rs blob: 9697e3cc282f568befc221bec0ccd2d93a98f577.
- render.rs blob: d5c3da4de6395f789312656b6566d1c5258fece4.
- palette.rs blob: 379455df590c7d8a12c10a3634eb3156bdb7bae5.
- Diferenças documentais 315-5124/315-5246: SMS Power SMS1/SMS2 VDPs e Charles MacDonald SMS VDP documentation, listados em SMS2_VDP_DIFFERENTIAL_PLAN.md.

**Conclusão:** a arquitetura atual protege o escopo SMS1 ao bloquear 224/240 no renderer, mas ainda não representa explicitamente a identidade do chip. A próxima implementação deve corrigir essa lacuna de identidade/snapshot antes de introduzir comportamento 315-5246.

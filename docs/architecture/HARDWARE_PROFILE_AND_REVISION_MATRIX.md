> **Atualização de estado — 30/12/2026:** a matriz de identidade física continua em construção, mas a linha de compatibilidade de software SMS1/SMS2 já foi integrada pelas PRs #2240/#2243. Perfis comerciais, região e part number de VDP são selecionáveis no software V2; isso não preenche os nove campos de identidade física nem aprova uma unidade concreta. A auditoria de 30/12 identificou que a sessão/runtime hardcodeia identidade SMS1 para todos os perfis, logo isolamento de I/O SMS2/regional e clock por perfil não estão validados. A tabela HP-2 deve ser lida como gate de evidência diferencial restante, não como ausência total de suporte SMS2.

---

# SUN V2 — Hardware Profile & Revision Matrix

**Status:** arquitetura adotada pelo responsável do projeto em 2026-12-23; matriz inicial em construção.
**Escopo:** identidade de máquina, modelo comercial, revisão física, região e componentes.
**Não autoriza:** suporte de hardware ainda não implementado, promoção de gates, inferência de clocks/microtiming ou admissão de I/O.

## 1. Objetivo

O SUN deve representar diferenças entre famílias de máquinas e diferenças entre modelos/revisões da mesma família sem duplicar emuladores ou contaminar os núcleos compartilhados com condicionais comerciais.

A identidade de um alvo de emulação é composta por dimensões independentes:

1. **System family:** família de hardware (SMS, Mega Drive/Genesis, Game Gear etc.).
2. **Commercial model:** modelo comercial/industrial (SMS Model 1/2; Mega Drive Model 1/2).
3. **Board revision:** revisão identificável da placa (silkscreen, part number ou documentação de serviço).
4. **Silicon/components:** part numbers e revisões de CPU, VDP/ASIC, PSG, FM, I/O e demais componentes relevantes.
5. **Market/region/video standard:** mercado, padrão de vídeo e comportamento regional.
6. **Clock profile:** domínios, relações e frequências somente quando sustentados por evidência específica.
7. **Firmware/BIOS state:** presença, identidade e comportamento do firmware, sem versionar bytes proprietários.
8. **Software compatibility target:** alvo de compatibilidade declarado, separado da identidade física.

Nome comercial, região ou aparência da carcaça não podem preencher automaticamente revisão de placa, silício, clock ou BIOS.

## 2. Vocabulário e regras

| Termo | Significado | Não significa |
|---|---|---|
| System family | Plataforma de hardware | Modelo comercial específico |
| Commercial model | Desenho/modelo vendido ao público | Revisão exata da placa |
| Board revision | Revisão física identificada | Revisão do contrato de software |
| Silicon revision | Revisão/part number de componente | Equivalência presumida entre ASICs |
| Software profile | Alvo de compatibilidade selecionado | Prova de hardware físico |
| Hardware profile | Conjunto estruturado de identidades físicas e evidências | Garantia de suporte implementado |
| Contract revision | Versão do contrato do SUN | Revisão de hardware |

**Regra fail-closed:** UNKNOWN não é wildcard, não casa com revisão exata e não autoriza operações. Campos desconhecidos permanecem explicitamente UNKNOWN. Perfis incompletos podem existir como inventário ou seleção diagnóstica, mas não podem ser promovidos a perfis de produção/admissão.

**Regra de evidência:** cada campo físico deve ter sua própria proveniência e classificação FACT, OBSERVATION, HYPOTHESIS ou UNKNOWN. OBSERVATION exige cenário reproduzível. HYPOTHESIS e UNKNOWN não podem ser usados como fatos de implementação.

## 3. Arquitetura de software

A direção normativa é:

- Um core por componente funcional compartilhável (por exemplo, um único `z80-core`).
- Adaptadores por contexto de barramento/host quando a função do componente mudar.
- Perfis de hardware declarativos e imutáveis, selecionados na composição da máquina.
- Especializações de comportamento somente onde uma diferença observável e sustentada por evidência exigir.
- Nenhum perfil pode avançar tempo por conta própria; CHRONOS permanece autoridade temporal única e execução serial.
- GUI não seleciona nem controla ciclos de hardware.
- Não criar crate ou hierarquia de tipos antes de uma necessidade demonstrada.

O mesmo Z80 pode exercer papéis diferentes: CPU principal no SMS e CPU auxiliar no Mega Drive. Isso deve ser representado pela composição, pelo adapter e pelo mapa de barramento; não por forks SMS-Z80 e MD-Z80. Uma diferença de silício comprovada poderá ser representada por um perfil especializado sem duplicar o núcleo comum.

O contrato atual `SmsHardwareProfileIdentity` é deliberadamente SMS-específico e possui nove dimensões independentes: part number da placa, revisão da placa, revisão de silício, I/O ASIC, VDP, CPU, padrão regional de vídeo, perfil de clock e estado de BIOS. Não o reutilizar como identidade genérica de Mega Drive. Uma abstração transversal futura deverá preservar a semântica e a proveniência dos campos, sem enfraquecer os requisitos de admissão SMS existentes.

## 4. SMS — matriz inicial

### 4.1 Estado implementado e evidência

| Alvo | Evidência atual | Estado SUN V2 | Decisão |
|---|---|---|---|
| 315-5124 VDP family (often called SMS1 VDP) | SMS Power documents this part number in original SMS/Mark III and notes exceptions to the usual commercial-model mapping; known VDP differences are recorded in HP-2 | SUN V2 baseline implementation targets 315-5124; physical unit not admitted | Keep as VDP baseline; never infer from shell/model name |
| 315-5246 VDP family (often called SMS2 VDP) | SMS Power documents extra-height Mode 4 and sprite-zoom differences; commercial-model mapping has exceptions; HP-2 lists discriminants and unknowns | Software profile and Mode 4 224/240 scanline paths integrated by PR #2243; differential sprite/flag coverage remains partial; physical unit not admitted | Do not inherit 315-5124 behavior or infer chip from console name |
| Mark III | Há distinções de firmware/BIOS-less documentadas no fluxo de boot; identidade física por revisão ainda requer perfil específico | Perfil físico completo não registrado | Tratar como variante de hardware própria, sem inferir equivalência universal |
| TecToy SMS / SMS II / SMS III | Nomes comerciais brasileiros não identificam de forma inequívoca placa, ASIC, encoder ou clocks | PAL-M e perfis específicos de placa continuam UNKNOWN onde não há evidência aceita | Exigir board part/revision e fontes próprias; não mapear pelo nome comercial |
| SMS regional PAL/NTSC/PAL-M | VDP representa NTSC e PAL em funções delimitadas; PAL-M não está representado no contrato VDP atual | Cobertura regional parcial | Não inferir PAL-M como PAL ou NTSC |

### 4.2 Campos SMS a registrar

- Identificador de família e modelo comercial, com origem da identificação.
- Part number e revisão da placa.
- Revisão/identidade do silício.
- Part numbers de I/O ASIC, VDP e CPU.
- Padrão de vídeo/região.
- Cada clock domain, frequência, razão e fase como campos independentes.
- Estado e identidade de firmware/BIOS.
- Evidência independente por campo e revisão do contrato.

A estrutura de nove campos de `SmsHardwareProfileIdentity` já é o contrato de admissão SMS. Não reduzir campos nem usar valor comercial para preencher campo físico ausente. O registry de produção permanece sujeito às decisões e gates de I/O existentes.

### 4.3 Próximos perfis SMS

1. Consolidar a baseline SMS1 atual e suas lacunas por revisão.
2. Criar inventário documental SMS2/315-5246, começando por diferenças VDP observáveis e testes discriminantes.
3. Separar variantes de mercado/placa, especialmente TecToy/PAL-M, sem declarar clock ou timing não demonstrado.
4. Somente então implementar diferenças em VDP, áudio, barramento, firmware ou clock quando houver contrato e evidência aceitos.

### 4.4 Resultado da HP-1 — baseline física SMS1

A auditoria campo a campo foi registrada em [SMS1_HARDWARE_IDENTITY_AUDIT.md](SMS1_HARDWARE_IDENTITY_AUDIT.md). O alvo de software SMS1_NTSC_JAPAN não equivale a uma unidade física identificada. O candidato documental MK-2000 (board 171-5541) tem 0/9 campos admitidos para uma unidade concreta; part numbers candidatos não substituem identificação física e revisão aceita. Não há perfil SMS1 concreto pronto para admissão de I/O.

O contrato permanece inalterado e fail-closed. A HP-1 fecha apenas o inventário documental do contrato e das lacunas; não fecha identidade física, validação de hardware, I/O, boot ou gameplay.

### 4.5 Regra de nomenclatura VDP

Neste projeto, SMS1/315-5124 e SMS2/315-5246 devem ser tratados primariamente como famílias de VDP identificadas pelo part number, não como sinônimos infalíveis de Master System Model 1 e Model 2. A documentação SMS Power registra exceções nas quais a relação comercial usual se inverte. A identidade do VDP deve vir do part number observado/documentado para a placa concreta; carcaça, nome comercial ou geração não substituem esse dado. Consulte HP-2 para diferenças conhecidas e casos ainda UNKNOWN.

## 5. Mega Drive / Genesis — matriz de pesquisa futura

O Mega Drive é uma família distinta do SMS e não é parte da fatia vertical atual. Model 1 e Model 2 são categorias comerciais, não revisões de hardware suficientes para selecionar automaticamente chips ou comportamento.

| Alvo de pesquisa | Dimensões que precisam ser inventariadas | Estado no SUN |
|---|---|---|
| Mega Drive Model 1 | Revisão VA da placa, CPU 68000, Z80 auxiliar, VDP/ASIC, PSG, FM, I/O, encoder, áudio analógico, região e clocks | Não implementado; todos os perfis físicos ainda não selecionados |
| Mega Drive Model 2 | Revisão VA da placa, variantes de integração/ASIC, CPU, Z80 auxiliar, VDP, PSG/FM, encoder, áudio analógico, região e clocks | Não implementado; todos os perfis físicos ainda não selecionados |
| Variantes de FM/ASIC | Part number e revisão efetivos (não deduzidos pelo Model 1/2), comportamento digital e caminho analógico | Pesquisa necessária; nenhuma variante selecionada |
| Variantes regionais | Região, padrão de vídeo, clocks, encoder e diferenças de firmware/boot | Pesquisa necessária; UNKNOWN por placa até evidência |

**Não congelar neste documento um mapeamento Model 1 → YM2612 ou Model 2 → YM3438.** A identificação do FM, VDP e demais circuitos deve ser feita por revisão de placa e part number, com fontes primárias e testes discriminantes. Números VA são identificadores de revisão a pesquisar, não prova autossuficiente de uma configuração de chips.

### 5.1 Arquitetura futura do Mega Drive

- Z80 continua sendo o mesmo core compartilhado, integrado como CPU auxiliar através de adapter e mapa de barramento próprios.
- O 68000 será um core independente, não uma extensão do Z80.
- VDP, FM e PSG serão componentes separados, com perfis de silício e integração explícitos quando necessário.
- Diferenças analógicas de saída não devem alterar o estado digital do chip; serão tratadas no estágio de saída/mixer quando comprovadas e relevantes.
- CHRONOS coordena todos os domínios e relações temporais. Nenhum chip avança seu próprio relógio fora da concessão temporal.
- O desenvolvimento Mega Drive só começa após a estabilização da fatia SMS, conforme a prioridade SMS-first vigente.

## 6. Critérios para criar um perfil/revisão novo

Criar um perfil separado somente quando pelo menos uma condição for verdadeira:

1. A revisão física ou part number é identificável e muda um contrato de componente.
2. Há diferença observável reproduzível em jogos, periféricos, barramento, interrupções, vídeo, áudio ou boot.
3. A diferença exige estado, mapeamento, boundary temporal ou política de firmware distinta.
4. Um teste discriminante consegue distinguir os perfis.

Não criar perfil separado apenas por cor da carcaça, nome regional, conector, embalagem ou alteração de saída analógica sem efeito relevante no contrato de emulação.

Quando duas revisões forem comprovadamente equivalentes para o escopo suportado, podem compartilhar a mesma implementação, mantendo aliases de identidade/proveniência e limites documentados.

## 7. Processo de evidência e validação

Para cada candidato de revisão:

1. Registrar fonte primária (service manual, schematic, datasheet, inspeção de placa identificada) e revisão exata da fonte.
2. Registrar modelo, part number/revisão de placa, região e componentes observados.
3. Classificar cada afirmação como FACT, OBSERVATION, HYPOTHESIS ou UNKNOWN.
4. Definir teste discriminante e resultado esperado antes da implementação.
5. Fixar SHA de ROM de diagnóstico permitido, configuração, ambiente e artefatos; não versionar ROM/BIOS.
6. Implementar isoladamente o comportamento necessário, sem alterar outros perfis.
7. Executar fmt, Clippy `-D warnings`, testes do subsistema, integração pertinente e `git diff --check`.
8. Exigir checks aplicáveis PASS no HEAD exato da PR; SKIPPED não é PASS.
9. Não promover gates nem declarar compatibilidade de gameplay por testes de identidade ou unitários.

## 8. Sequência de produção adotada

| Fase | Entrega | Dependência/saída |
|---|---|---|
| HP-0 | ADR e vocabulário de identidade | Decisão arquitetural registrada |
| HP-1 | Inventário SMS1 atual, sem mudança funcional | Auditoria documental concluída em SMS1_HARDWARE_IDENTITY_AUDIT.md; identidade física concreta permanece incompleta (0/9 campos admitidos no candidato MK-2000 documentado) |
| HP-2 | Matriz 315-5246 vs 315-5124 e testes discriminantes | Perfis e renderização de alturas estendidas integrados; máscaras legadas, sprite zoom e parte da validação diferencial/external ROM permanecem NOT RUN/BLOCKED; identidade física segue não admitida |
| HP-3 | Identidades de placa/mercado SMS, incluindo candidatos TecToy | Campos UNKNOWN preservados |
| HP-4 | Implementar somente diferenças SMS demonstradas | SMS continua sendo prioridade |
| HP-5 | Pesquisa Model 1/2 Mega Drive e revisões VA | Não implementar máquina antes de SMS estável |
| HP-6 | Contratos genéricos transversais, se necessários | Não enfraquecer contratos SMS |
| HP-7 | Perfis Mega Drive e integração de componentes | Somente após autorização de escopo e evidência |

## 9. Invariantes

- SMS antes de SG-1000 e Mega Drive; Mega Drive permanece pesquisa/planejamento nesta etapa.
- Um único Z80 core compartilhado.
- CHRONOS é a única autoridade temporal; execução serial e determinística.
- Preservar `BlockUnresolved`, UNKNOWNs e proveniência.
- Não inventar microtiming, clocks, fase, epoch, reset ou equivalência de ASIC.
- Não copiar V1; pode ser consultada como evidência auxiliar, nunca como arquitetura/runtime.
- Não versionar ROM, BIOS ou firmware proprietário.
- Não declarar gameplay/compatibilidade completa enquanto o runtime e os gates correspondentes não estiverem aprovados.

## 10. Fontes internas de baseline

- `crates/device-contracts/src/lib.rs`: identidade física SMS de nove campos, evidência por campo e admissão fail-closed.
- `crates/sms-machine/src/software_profile.rs`: perfil de software SMS1/Japan/NTSC; explicitamente não identifica placa ou silício.
- `docs/architecture/VDP_OBSERVABLE_BOUNDARIES.md`: SMS1/315-5124 como escopo inicial; SMS2/315-5246 incompleto; PAL-M e boundaries físicos permanecem limitados/UNKNOWN.
- `docs/architecture/V1_BASELINE_EVIDENCE_MATRIX.md`: proveniência e limites da baseline histórica.
- `ROADMAP.md` e `PROJECT_INSTRUCTIONS.md`: prioridade SMS-first, CHRONOS, gates e política de produção.

> **Atualização de estado — 30/12/2026:** a identidade física de uma unidade concreta permanece NÃO ADMITIDA (0/9 campos para o alvo auditado), mas a pré-condição “SUN V2 sem fatia vertical executável” está supersedida. O runtime e os caminhos de software SMS1/SMS2 já existem; o protocolo SMS VDP Test pode ser executado quando houver ROM local autorizada e captura reprodutível. Não promover um perfil de software ou uma seleção VDP a identidade física.

---

# HP-1 — Auditoria da identidade física SMS1

**Status:** auditoria documental concluída; identidade física de unidade concreta NÃO ADMITIDA.
**Data:** 2026-12-23
**Escopo:** contrato de identidade SMS existente, alvo de software SMS1/Japan/NTSC e evidências de baseline.
**Sem alteração funcional:** esta entrega não altera perfil, registry, I/O, boot, VDP, clock ou CHRONOS.

## 1. Resultado executivo

O SUN V2 separa corretamente o alvo de compatibilidade de software da identidade física. O primeiro alvo de software é SMS1_NTSC_JAPAN (sms1-ntsc-japan, revision 1, contract revision 1), com console MasterSystem1, mercado Japan, vídeo Ntsc e 192 linhas.

Esse perfil **não prova** qual placa, revisão de placa, silício, I/O ASIC, VDP, CPU, clock ou BIOS está presente em uma unidade real. O próprio módulo declara essa limitação.

A documentação FIRMWARE-001 registra um candidato revision-level japonês MK-2000 (board 171-5541, I/O 315-5297, VDP 315-5124, associação BIOS MPR-11124 v2.1), mas declara explicitamente **0/9 campos admitidos para uma unidade física concreta**. Isso não pode ser promovido a perfil de produção.

**Conclusão HP-1:** a baseline de software SMS1 está identificada; uma identidade física SMS1 concreta ainda não está comprovada. A matriz documental está pronta para receber evidências concretas, mas nenhum valor presumido pode ser usado para preencher os campos ausentes.

## 2. Auditoria dos nove campos

| Campo do contrato | O que o campo representa | Estado de evidência para unidade concreta | Resultado HP-1 |
|---|---|---|---|
| board_part_number | Part number exato da placa | UNKNOWN; o candidato MK-2000 cita 171-5541 apenas em nível de dossier/revisão | Não admitido |
| board_revision | Revisão física/silkscreen da placa | UNKNOWN para uma unidade inspecionada | Não admitido |
| silicon_revision | Revisão/identidade interna de silício relevante | UNKNOWN | Não admitido |
| io_asic_part_number | Part number do I/O ASIC | UNKNOWN para unidade concreta; 315-5297 é apenas associação documental do candidato | Não admitido |
| vdp_part_number | Part number do VDP | UNKNOWN para unidade concreta; 315-5124 é associado ao candidato, não a uma unidade inspecionada | Não admitido |
| cpu_part_number | Part number da CPU | UNKNOWN | Não admitido |
| region_video_standard | Região e padrão efetivo de vídeo | O alvo de software seleciona Japan/NTSC; não demonstra o padrão elétrico de uma unidade física | Não admitido como identidade física |
| clock_profile | Domínios, relações e frequências da placa | UNKNOWN; sem dossier físico/medição aprovada para a unidade | Não admitido |
| bios_state | Presença/ausência e identidade do firmware na configuração física | Associação MPR-11124 v2.1 no dossier candidato não prova o estado de uma unidade/sessão concreta | Não admitido |

**Contagem de admissão do candidato MK-2000:** 0/9 campos. Os valores citados no dossier são candidatos documentais, não fatos de uma unidade identificada.

## 3. Comportamento do contrato no código

Arquivo auditado: crates/device-contracts/src/lib.rs, blob na base consultada 6e4ffcea403a3d34f276cf45234fd9b5b18f65a5.

### 3.1 Evidência por campo

- HardwareFieldEvidence guarda classe, disposição de revisão, localizador de fonte, revisão da fonte e cenário de observação.
- Observation exige cenário nomeado e não vazio.
- Fact só é admissível quando a revisão está Accepted.
- Hypothesis, Unknown, evidência Pending ou Rejected não são admissíveis.
- HardwareFieldValue::unknown() produz valor ausente e evidência UNKNOWN; não é wildcard.
- Cada um dos nove campos é avaliado separadamente.

### 3.2 Requisitos e admissão

- HardwareIdentityRequirements mantém máscara explícita dos nove campos.
- requires_all_dimensions() exige os nove campos para admissão de produção.
- resolve_io_commit_authorization() e resolve_io_read_authorization() exigem identidade física, requisitos completos e satisfação por evidência admissível.
- PRODUCTION_REGISTRY e PRODUCTION_READ_REGISTRY estão intencionalmente vazios.
- Consequentemente, nenhuma operação de I/O de produção SMS é atualmente autorizada por esses registries; a resolução permanece fail-closed.

A API pública permite construir seletores não confiáveis, não provas de autorização. Construtores de tokens de teste estão condicionados a cfg(test) ou feature test-fixtures e não devem ser habilitados na árvore de dependências de produção.

## 4. Separação entre software profile e hardware profile

Arquivo auditado: crates/sms-machine/src/software_profile.rs, blob 226b4ee49af584c9cbad5dbd9ea323305269b628.

O enum SmsConsoleModel atualmente só contém MasterSystem1; SmsMarket só contém Japan. A constante SMS1_NTSC_JAPAN seleciona mercado, vídeo e altura de exibição para compatibilidade de software.

O módulo declara explicitamente que essa seleção não identifica placa, ASIC, CPU ou BIOS. A conversão profile_identity() fornece a identidade usada para selecionar contratos de software-compatibility; não cria identidade física nem autoriza I/O físico. A implementação atual retorna sms1-ntsc-japan para todos os SmsSoftwareProfile, e SmsRuntimeSession também hardcodeia o DeviceModelIdentity SMS1; esse gap de isolamento está registrado em SMS_SOFTWARE_PROFILE_CONTEXT_AND_CLOCK_AUDIT_20261230.md.

**Não adicionar SMS2, TecToy ou PAL-M a esse enum como se isso identificasse automaticamente hardware.** A extensão de perfis de software e a introdução de identidades físicas devem ser mudanças separadas, cada uma com seus contratos e evidências.

## 5. Limites do VDP SMS1 que afetam a identidade

Documento auditado: docs/architecture/VDP_OBSERVABLE_BOUNDARIES.md, blob 1ddf5f7927ca9825dabaf515a8e026f3a1309ba7.

A baseline documental atual é SMS1/315-5124. O documento diferencia claramente:

- 228 T-states/linha e 342 HPos como modelo comparativo de implementação; não medição elétrica independente.
- HBlank T213/HPos≈319 como boundary implementado; hardware não medido.
- VINT/HINT e outros boundaries com cobertura unitária, mas ainda dependentes de fixture full-machine/ROM para validação integrada.
- HCounter como convenção 315-5124, ainda dependente de normalização de origem de contagem, ciclo de I/O, atraso de instrução e TH.
- SMS2/315-5246 sem caminho HBlank/raster-write caracterizado; não herdar automaticamente limites SMS1.
- PAL-M com valores conflitantes entre modelos de referência e sem esquema/medição TecToy suficiente para fixar clocks.
- TH externo ainda sem acionar latch HCounter no caminho integrado.

Esses itens são limites de implementação/modelo e evidência, não uma autorização para afirmar que todo SMS1 físico possui o mesmo comportamento em qualquer revisão.

## 6. Histórico de testes: uso permitido

O relatório histórico de comparação SMS VDP Test v1.31 entre SUN e ares registra divergências em VDP data, misc, sprite, X-Scroll e HCounter. Entretanto, o relatório não fixa SHA-256 da ROM, SHA dos emuladores, identidade de placa/ASIC, BIOS, configuração ou artefatos brutos.

Classificação: **OBSERVATION histórica não reproduzível**. Não prova diferenças físicas entre modelos/revisões e não é teste executado pelo SUN V2. O protocolo SMS_VDP_TEST_REPRODUCTION.md mantém execução SUN V2 como NOT RUN / BLOCKED até existir fatia vertical executável e pré-condições de governança.

Portanto, esses resultados não são usados nesta auditoria para admitir qualquer campo físico ou perfil.

## 7. Evidência e proveniência

| Afirmação | Classe | Fonte / limite |
|---|---|---|
| O software profile atual é SMS1/Japan/NTSC/192 linhas | FACT de implementação | software_profile.rs; não é prova de placa |
| A identidade física tem nove campos independentes | FACT de implementação | device-contracts/src/lib.rs |
| UNKNOWN e evidência não aceita bloqueiam admissão | FACT de implementação | funções de validação/admissão do contrato |
| Registries de I/O de produção estão vazios | FACT de implementação | PRODUCTION_REGISTRY e PRODUCTION_READ_REGISTRY |
| Dossier MK-2000 associa board 171-5541, I/O 315-5297, VDP 315-5124 e BIOS MPR-11124 v2.1 | FACT documental sobre o dossier, não sobre uma unidade | FIRMWARE_BOOT_001_SMS.md; dossier classificado como candidato |
| Dossier MK-2000 admite 0/9 campos em unidade concreta | FACT documental sobre o estado do dossier | FIRMWARE_BOOT_001_SMS.md |
| O relatório SUN vs ares descreve divergências VDP | OBSERVATION histórica | sem SHA/configuração/artefatos; não prova física |
| Clock e estado físico de BIOS de uma unidade SMS1 específica | UNKNOWN | exige identificação/inspeção e evidência da unidade |

## 8. Próximas ações HP-1.1 / HP-2

1. Obter dossier de uma unidade física SMS1 claramente identificada: fotografia legível da placa, part number, revisão/silkscreen e região.
2. Identificar part numbers visíveis de CPU, VDP e I/O ASIC; não inferir a revisão interna do silício apenas pelo encapsulamento.
3. Associar schematic/service manual/datasheet à revisão exata da placa e registrar revisão/localizador de cada fonte.
4. Tratar clock domains separadamente: oscilador principal, clocks derivados e subportadora de vídeo não são intercambiáveis.
5. Determinar presença/ausência de BIOS para aquela revisão e identificar firmware por hash local, sem versionar bytes.
6. Preencher os nove campos individualmente somente com evidência aceita; observações precisam de cenário reproduzível.
7. Em HP-2, construir matriz SMS2/315-5246 com testes discriminantes de VCounter, HBlank, raster-write, IRQ, scroll e status, mas não executar ou implementar antes de fechar pré-condições e obter evidência adequada.
8. Não alterar registry de I/O, perfil de produção, CHRONOS, VDP ou timing nesta etapa.

## 9. Conclusão

**HP-1 está concluída no escopo documental.** O SUN tem separação arquitetural adequada entre software profile e identidade física, com admissão rigorosa por campo e registries de produção vazios. A identidade física de uma unidade SMS1 concreta continua não admitida (0/9 no candidato documentado).

Nenhum gate é promovido. Nenhuma operação é desbloqueada. Nenhum timing é inferido. SMS1 continua sendo o alvo de software inicial, não uma afirmação universal sobre todas as placas comercializadas como Master System 1.

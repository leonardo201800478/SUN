# SMS1 japonês — candidato de identidade física MK-2000

**Data:** 17/12/2026
**Estado:** EVIDENCE INVENTORY — NÃO APROVADO PARA REGISTRY
**Escopo:** perfil físico candidato para o alvo japonês SMS1 / MK-2000; não representa captura de uma unidade física do responsável.
**Gate:** BUS-A07 permanece fechado para I/O de produção.

## 1. Decisão de escopo

O plano de desempenho do SUN V2 já usa SMS japonês, NTSC e FM ativo como alvo de referência. O perfil físico candidato correspondente é o **Sega Master System japonês MK-2000**, placa **M4J MAIN 837-6418**, part number **171-5541**.

Esta identificação é deliberadamente mais estreita que “SMS1 genérico”. Não misturar o MK-2000 japonês com o Power Base exportado:
- O MK-2000 japonês usa o controlador I/O **315-5297**.
- O Power Base exportado SMS1 é normalmente associado ao **315-5216**.
- SMS2 usa normalmente o **315-5237** e o VDP **315-5246**.
- O VDP observado no MK-2000 candidato é **315-5124**.

As famílias/associações acima são OBSERVATIONS de inventários de placas e referências de engenharia, não uma prova de universalidade para toda unidade comercializada. Exceções de placa e região existem.

## 2. Matriz de evidência

| Campo SUN | Valor candidato | Classe | Estado/limite |
|---|---|---|---|
| Board part number | `171-5541` | OBSERVATION | Marcação traseira da placa M4J MAIN; requer revisão documental/owner antes de Accepted. |
| Board revision | `837-6418 / M4J MAIN` | OBSERVATION | Identificação de assembly/silkscreen da placa japonesa. Não inferir revisão de silício a partir dela. |
| Internal silicon revision | UNKNOWN | UNKNOWN | Nenhuma revisão interna do ASIC/VDP foi estabelecida. |
| I/O ASIC | `Sega 315-5297` | OBSERVATION | Associado ao MK-2000 japonês; não substituir por 315-5216 do Power Base exportado. |
| VDP | `Sega 315-5124` | OBSERVATION | Inventário da placa MK-2000. Não generalizar para SMS2/VA3 com 315-5246. |
| CPU | `Zilog Z0840004PSC` | OBSERVATION | Marcação do componente reportada no inventário da placa. A página oficial Sega descreve genericamente Z-80A (4 MHz); isso não determina clock real da placa. |
| Region/video standard | Japan / NTSC candidate | FACT + OBSERVATION | Modelo MK-2000 japonês é FACT da fonte Sega; NTSC é OBSERVATION de documentação secundária. Não tratar como medição de vídeo desta placa. |
| Clock profile | UNKNOWN para admissão | OBSERVATION de referência geral | SMS Power descreve sistemas NTSC com master 53.6931 MHz e divisão por 15 para 3.579540 MHz; 3.579545 MHz é valor convencional. A fonte não é captura elétrica nem caracterização específica desta placa. |
| BIOS state | `MPR-11124 / Japanese BIOS v2.1` | OBSERVATION | Identificação de ROM/versão reportada no inventário e no driver MAME. Não comprova que o BIOS esteja ativo em uma sessão concreta. Nenhum binário ou hash de BIOS deve ser versionado. |

### Componentes adicionais relevantes

- **YM2413:** a página oficial da Sega confirma que o MK-2000 incorpora a unidade FM. O inventário da placa identifica Yamaha YM2413. A identidade física atual `SmsHardwareProfileIdentity` não tem campo dedicado para FM chip; antes de autorizar operações FM, adicionar uma identidade explícita de periférico/chip ou contrato equivalente. Não inferir a presença do YM2413 apenas do modelo de software.
- **PSG SN76489:** o VDP 315-5124 incorpora a função PSG segundo a documentação técnica de VDP. O campo VDP identifica o componente combinado; a operação PSG ainda exige seu próprio contrato de operação.
- **BIOS:** `MPR-11124 v2.1` é apenas metadado de identificação. ROM/BIOS não pode ser incluída no repositório, artefato de build ou fixture versionado.

## 3. Classificação de evidência

### FACT
- A Sega identifica o modelo japonês como **MK-2000**, lançado em 18/10/1987.
- A página oficial da Sega declara FM sound unit, rapid-fire e suporte direto aos óculos 3-D integrados ao produto.
- A ficha oficial lista CPU Z-80A (4 MHz) como especificação nominal do produto. Não interpretar o “4 MHz” comercial como medição do clock efetivo do sistema.

### OBSERVATION
- A página de inventário da placa japonesa identifica M4J MAIN 837-6418, part number 171-5541, CPU Zilog Z0840004PSC, I/O 315-5297, VDP 315-5124, BIOS MPR-11124 v2.1 e YM2413.
- O driver MAME associa `smsj` à placa 837-6418/171-5541, ao YM2413 e ao BIOS japonês MPR-11124 v2.1. Isso é observação de metadados/source do emulador, não prova elétrica independente.
- A documentação SMS Power distingue o controlador 315-5297 japonês do 315-5216 exportado e do 315-5237 usado em SMS2.
- A documentação SMS Power distingue VDP 315-5124 e 315-5246 e registra a taxa de clock NTSC geral. Esses dados não estabelecem a revisão interna nem a fase/edge física desta placa.

### HYPOTHESIS
- Nenhuma hipótese é promovida a valor aceito nesta matriz.
- A suposição de que o conjunto de componentes da placa 837-6418 basta para determinar todos os requisitos de uma operação PSG é apenas hipótese até existir matriz operation-local revisada.

### UNKNOWN
- Revisão interna de silício do VDP e do controlador I/O.
- Clock efetivo, tolerância e distribuição/phase profile medidos especificamente para a placa 837-6418.
- Estado ativo do BIOS em uma sessão concreta (presente, habilitado, bypass/reset path).
- Variações de BOM entre unidades com o mesmo identificador de placa.
- Correspondência entre os cinco fixtures VDP / sequência PSG N02 e uma unidade física MK-2000 específica. Os diferenciais R4/N02 são software-visible e não constituem teste físico.

## 4. Consequência para BUS-A07

1. Este documento cria um **candidato de perfil**, não uma entrada de registry.
2. Evidência OBSERVATION permanece pendente de revisão/aceitação por campo. HYPOTHESIS e UNKNOWN nunca autorizam COMMIT.
3. O resolver atual exige conservadoramente as nove dimensões. Como silicon revision e clock profile continuam UNKNOWN/não aceitos, o candidato não satisfaz a máscara atual.
4. Não reduzir a máscara para PSG N02 com base apenas em conveniência ou na ausência de uma diferença observada. A matriz de requisitos deve justificar cada campo dispensado e manter os campos necessários ao decode/compatibilidade.
5. O registry de produção permanece vazio; production `IoRead`/`IoWrite` continuam `BlockUnresolved`.
6. A sequência PSG N02 aceita continua limitada a volume-latch/DATA, aos ports/cenários e à cadência registrados. Não autoriza todos os registradores PSG, aliases ou FM.
7. Não inferir T-state, clock ratio, fase, epoch, WAIT, edge física, reversibilidade ou microtiming a partir deste inventário.
8. O addendum de clock evidence em `SMS_N02_MEMORYWRITE_CLOCK_AUDIT_20261219.md` §8 reconcilia frequências nominais e ratios gerais; não fornece fase/epoch/reset nem medição específica da placa 837-6418 e, portanto, não altera a elegibilidade do candidato.

## 5. Fontes rastreáveis

- Sega, página oficial do Master System japonês (modelo MK-2000, lançamento e funções integradas): https://www.sega.jp/history/hard/mastersystem/
- SMS Power, inventário/scans da placa japonesa M4J MAIN 837-6418: https://www.smspower.org/Development/JapaneseMasterSystemICBOARDM4JMAIN837-6418
- SMS Power, distinção entre controladores I/O japoneses/export/SMS2: https://www.smspower.org/Development/SMSIOControllerChips
- SMS Power, distinção entre VDP 315-5124 e 315-5246: https://www.smspower.org/Development/SMS1SMS2VDPs
- SMS Power, clock rate NTSC/PAL geral: https://www.smspower.org/Development/ClockRate
- SUN V2, clock evidence addendum (20/12/2026): `docs/sms/SMS_N02_MEMORYWRITE_CLOCK_AUDIT_20261219.md` §8
- MAME, driver SMS e identificação da placa/BIOS japonesa (referência de implementação, não oracle de hardware): https://github.com/mamedev/mame/blob/master/src/mame/sega/sms.cpp
- ConsoleMods, comparação de revisões/modelos Master System e identificação 837-6418/171-5541: https://consolemods.org/wiki/Master_System:Master_System_Model_Differences

**Status final:** candidato de hardware suficientemente delimitado para orientar uma revisão de evidência; ainda insuficiente para Accepted/production registry. Nenhum valor UNKNOWN foi preenchido por inferência.

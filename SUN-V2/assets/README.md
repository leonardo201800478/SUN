# SUN V2 — catálogo de assets

**Status:** pacote inicial de identidade e efeitos de interface para avaliação; não significa integração no executável.
**Escopo:** assets do host desktop SUN V2. Nenhum arquivo desta pasta representa áudio ou comportamento de hardware emulado.

## Organização

- `brand/`: marca, símbolo, lockups e fontes vetoriais.
- `icons/windows/`: fontes vetoriais dos ícones de aplicação; derivados binários Windows ainda não gerados.
- `icons/ui/`: pictogramas funcionais SVG, monocromáticos e compatíveis com `currentColor`.
- `illustrations/`: reservado; não adicionar capas, screenshots ou ilustrações decorativas à Biblioteca. Estados vazios/avisos devem priorizar texto e pictogramas funcionais.
- `audio/ui/`: efeitos sonoros curtos de interação do host.
- `metadata/`: inventário, proveniência, licença e hashes.

## Identidade

- [Símbolo principal](brand/sun-mark.svg): proposta vetorial colorida inicial.
- [Símbolo monocromático](brand/sun-mark-monochrome.svg): variante para superfícies de uma única cor.
- [Wordmark](brand/sun-wordmark.svg): lockup horizontal.
- [Ícone de aplicação SVG](icons/windows/sun-app-icon.svg): master vetorial para derivação raster/ICO.

A identidade ainda não é final nem aprovada. O símbolo deve ser validado em tamanhos pequenos, fundos claros/escuros, escalas DPI e superfícies sem cor. O wordmark usa fallback tipográfico; para distribuição final, avaliar conversão do texto em paths para eliminar dependência de fontes instaladas.

### Ícones funcionais

O conjunto em [icons/ui](icons/ui) cobre somente os destinos funcionais definidos na especificação GUI:

| Arquivo | Área |
|---|---|
| `library.svg` | Biblioteca |
| `firmware.svg` | Firmware |
| `audio.svg` | Áudio |
| `video.svg` | Vídeo |
| `controls.svg` | Controles |
| `save-states.svg` | Save States |
| `debugger.svg` | Debugger |
| `about.svg` | Sobre |

Os SVGs usam `currentColor`, traço consistente e viewBox 24 × 24. A aplicação consumidora deve controlar cor, dimensão e estado. Esses arquivos não indicam que as telas ou serviços correspondentes estejam implementados.

## Efeitos sonoros iniciais

O pacote `audio/ui/sun-ui-sounds-preview.zip` contém quatro sons originais de baixa duração:

| Arquivo | Uso | Duração aproximada |
|---|---|---:|
| `ui-navigate.wav` | foco/movimento de navegação | 85 ms |
| `ui-confirm.wav` | confirmação de ação concluída | 190 ms |
| `ui-back.wav` | voltar/cancelar navegação | 150 ms |
| `ui-error.wav` | erro recuperável ou ação recusada | 220 ms |

Formato inicial: WAV PCM, mono, 8-bit, 11.025 Hz. É um pacote leve de protótipo para avaliação auditiva, não um padrão de qualidade final. A masterização, normalização de loudness, teste em alto-falantes/fones e validação de acessibilidade ainda precisam ser feitos.

### Regras de UX para áudio

- Efeitos desligáveis globalmente e com volume independente do volume do emulador.
- Silenciosos por padrão até existir preferência explícita de áudio da interface; nunca surpreender o usuário.
- Não tocar em cada frame, ciclo, instrução, polling de input ou atualização de telemetria.
- Não tocar sons repetitivos em navegação contínua; aplicar debounce/limite de repetição.
- Confirmação somente após sucesso real; erro somente para falha acionável, não para estados normais.
- Respeitar mute, foco, acessibilidade e preferência do sistema quando disponível.
- Não usar os sons como feedback de timing de jogo ou como substituto de áudio emulado.
- Mistura e reprodução pertencem ao host; nenhuma chamada de UI deve entrar no caminho causal do backend.

## Ícones Windows — estado de produção

O master SVG existe, mas `.ico` e PNGs em múltiplas resoluções ainda não foram adicionados. O conector GitHub utilizado nesta alteração aceita arquivos UTF-8 e não permite gravar bytes binários; portanto, não foi criado um arquivo `.ico` falso ou renomeado a partir de SVG.

Antes de distribuir, gerar e validar um ICO real com pelo menos 16, 24, 32, 48, 64, 128 e 256 px, conferir transparência e nitidez em Windows Explorer, barra de tarefas, menu Iniciar e propriedades do executável. O recurso PE deve incorporar o ICO final; o SVG permanece como fonte.

## Proveniência, licença e integridade

Consulte [metadata/ASSET_MANIFEST.md](metadata/ASSET_MANIFEST.md). Os novos SVGs são desenhos originais preparados para este pacote, sem extração de ROMs, BIOS, jogos ou interfaces de terceiros. A licença aplicável deve seguir a licença efetiva do repositório; não declarar licença individual diferente sem decisão explícita.

Hashes SHA-256 precisam ser gerados e conferidos no checkout de release. Não registrar hashes presumidos ou derivados de arquivos diferentes dos efetivamente commitados.

## Critérios para todos os assets

1. Origem original ou licença compatível documentada; registrar autor, fonte, licença e hash.
2. Sem assets extraídos de ROMs, BIOS, jogos, marcas de terceiros ou interfaces de outros emuladores.
3. SVG como fonte vetorial; PNG/ICO/WAV como derivados de build quando aplicável.
4. Não incluir fontes, imagens ou bibliotecas redundantes no pacote final.
5. Contraste, transparência, margens seguras, escala DPI e temas claro/escuro verificados.
6. Nomes estáveis, inventário e validação automatizável; evitar arquivos duplicados.
7. Assets opcionais não podem bloquear inicialização nem comprometer o funcionamento se ausentes.

## Matriz de destinos Windows

- Executável: ícone incorporado ao recurso PE do binário.
- Barra de tarefas, menu Iniciar e área de trabalho: identidade derivada do mesmo app ID/ícone instalado.
- Instalador: variante própria, mas reconhecível como SUN.
- Arquivos ROM/save: não registrar associação até existir fluxo real, reversível e consentido.
- DLLs e ferramentas internas: não receber ícones individuais sem necessidade operacional.

## Gate de integração

Este catálogo e os arquivos de identidade/áudio podem ser avaliados documentalmente. A integração no host V2, carregamento dos sons, preferências, empacotamento e testes de release dependem dos contratos e gates arquiteturais aplicáveis. Não adicionar dependência de V1 nem antecipar código de produção CHRONOS/V2 antes de R5.

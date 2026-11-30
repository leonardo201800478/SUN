# SUN V2 — catálogo de assets

**Status:** pacote inicial de identidade e efeitos de interface para avaliação; não significa integração no executável.
**Escopo:** assets do host desktop SUN V2. Nenhum arquivo desta pasta representa áudio ou comportamento de hardware emulado.

## Organização pretendida

- `brand/`: marca, símbolo, lockups e fontes vetoriais.
- `icons/windows/`: ícones de aplicação, executável, instalador, atalhos, menu Iniciar e barra de tarefas.
- `icons/ui/`: pictogramas funcionais da interface, em conjunto consistente.
- `illustrations/`: estados vazios, avisos e ajuda contextual, apenas quando melhorarem a compreensão.
- `audio/ui/`: efeitos sonoros curtos de interação do host.
- `metadata/`: inventário, proveniência, licença, hashes e matriz de destinos.

## Identidade

O primeiro símbolo está em [brand/sun-mark.svg](brand/sun-mark.svg). É uma proposta vetorial inicial, não um logo final aprovado. O desenho deve permanecer legível em tamanhos pequenos, funcionar em fundo claro/escuro e permitir derivação de ícones Windows sem depender de rasterização em baixa resolução.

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

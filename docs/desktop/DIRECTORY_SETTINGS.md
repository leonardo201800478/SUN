# Configuração de diretórios do desktop — SUN V2

## Escopo

A guia **Diretórios** centraliza os caminhos selecionados pelo usuário e persiste-os no arquivo de preferências do desktop. A configuração é host-side: nenhum caminho é consultado pelo CHRONOS nem altera o tempo virtual da máquina.

## Diretórios

| Chave | Preferência | Estado de integração |
|---|---|---|
| ROMs | `roms_directory` | Usado como diretório inicial do seletor de ROM |
| BIOS/firmware | `firmware_directory` | Integrado ao gerenciador e scanner de firmware SMS existentes |
| Save States | `save_state_directory` | Configuração persistida; serviço de arquivos de snapshot ainda não conectado |
| Saves (SRAM) | `sram_directory` | Persistência automática de SRAM verificada; caminho padrão em dados do usuário |
| Mapeamento de controles | `controls_directory` | Configuração persistida; perfis continuam armazenados nas preferências até integração própria |
| Shaders | `shaders_directory` | Configuração persistida; pipeline de shaders ainda não conectado |

## Comportamento

- O SUN mantém seus dados graváveis fora da pasta de instalação. No Windows, a raiz de dados padrão é `%APPDATA%/SUN Emulator V2` (com fallback para `%LOCALAPPDATA%`); no Linux, os dados usam `$XDG_DATA_HOME/sun-emulator-v2` ou `~/.local/share/sun-emulator-v2`, enquanto `preferences.ini` e o cache de firmware permanecem na raiz de configuração (`XDG_CONFIG_HOME` ou `~/.config`).
- Na primeira execução, o desktop cria automaticamente as pastas padrão necessárias sob a raiz de dados do usuário. Não depende de uma pasta `apps` nem de permissões de escrita na instalação.
- As preferências são salvas em `preferences.ini`, mantendo compatibilidade com arquivos antigos. Caminhos vazios significam **usar o diretório padrão**, não desativar o recurso.
- O seletor nativo permite escolher outro diretório. Essa opção serve para quem deseja mover bibliotecas ou saves para outro disco, pasta sincronizada em nuvem ou armazenamento externo; o padrão continua sendo gerenciado pelo SUN.
- **Padrão** limpa a preferência. Para ROMs, isso devolve ao seletor nativo o diretório inicial padrão; para BIOS, também invalida o cache de scan e limpa as entradas exibidas.
- O caminho de ROM configurado é usado apenas como diretório inicial do diálogo de abertura. O carregamento continua passando pelo fluxo normal de validação de mídia.
- SRAM: o runtime recebe capacidade apenas para fingerprints SHA-1 verificados. O arquivo é nomeado pelo stem da ROM (`Phantasy Star.sms` → `Phantasy Star.srm`) dentro do diretório configurado; sem diretório personalizado, usa a pasta `Saves` sob a raiz de dados padrão do sistema operacional. O conteúdo é validado pelo tamanho esperado e salvo no stop/reset do worker. Não há I/O no caminho temporal da emulação.
- Save States, perfis de controles e shaders continuam apenas configuráveis; seus serviços de leitura/gravação ainda não estão conectados.

## Limites arquiteturais

A GUI e o host desktop gerenciam seleção e persistência de caminhos. Serviços de SRAM e save-state devem ser integrados em uma etapa própria, com identidade de mídia, validação, atomicidade, tratamento de falha e testes de snapshot/replay. Nenhuma operação de filesystem deve ser introduzida no caminho temporal do CHRONOS.

## Validação

Os testes de preferências cobrem defaults, parsing das seis chaves, leitura por chave estável, atualização e rejeição de chave desconhecida. O CI da PR deve validar Slint, Rust, Clippy, testes e build do workspace.

## SRAM de cartucho

O desktop reconhece somente identidades verificadas de SRAM Sega Standard com bateria, usando SHA-1 exato. As variantes comerciais verificadas de Phantasy Star (EUA/Europa, Brasil e Japão) e outros títulos auditados recebem 8 KiB. Variantes evidence-only, hacks não catalogados, RAM volátil e ROMs desconhecidas não recebem SRAM persistente automaticamente.

Os arquivos usam o nome-base do arquivo de ROM e a extensão .srm, por exemplo Phantasy Star.sms gera Phantasy Star.srm. O conteúdo bruto deve ter exatamente a capacidade declarada; arquivos com tamanho incompatível geram erro e não são zerados/substituídos silenciosamente. A gravação ocorre em arquivo temporário no mesmo diretório e depois é renomeada. O worker salva em Stop e Reset; encerramento abrupto do processo ainda pode perder alterações posteriores ao último save.

A capacidade de SRAM é fornecida ao runtime a partir da identidade verificada. O mapper, o barramento e CHRONOS não executam operações de filesystem.

**Limite do contrato atual:** a capacidade de SRAM persistente só é anexada quando o runtime está no perfil de software admitido `SMS1_NTSC_JAPAN`, pois a autorização de escrita do mapper Sega ainda é específica desse perfil. As variantes regionais da ROM são reconhecidas por fingerprint, mas selecionar um perfil de console diferente não libera silenciosamente escritas de mapper; essa ampliação exige contrato e testes próprios. Isso evita criar arquivos `.srm` vazios para sessões em que o barramento continua fail-closed.

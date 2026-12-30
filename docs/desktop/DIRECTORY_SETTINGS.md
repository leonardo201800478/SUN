# Configuração de diretórios do desktop — SUN V2

## Escopo

A guia **Diretórios** centraliza os caminhos selecionados pelo usuário e persiste-os no arquivo de preferências do desktop. A configuração é host-side: nenhum caminho é consultado pelo CHRONOS nem altera o tempo virtual da máquina.

## Diretórios

| Chave | Preferência | Estado de integração |
|---|---|---|
| ROMs | `roms_directory` | Usado como diretório inicial do seletor de ROM |
| BIOS/firmware | `firmware_directory` | Integrado ao gerenciador e scanner de firmware SMS existentes |
| Save States | `save_state_directory` | Configuração persistida; serviço de arquivos de snapshot ainda não conectado |
| Saves (SRAM) | `sram_directory` | Configuração persistida; persistência de SRAM ainda não conectada |
| Mapeamento de controles | `controls_directory` | Configuração persistida; perfis continuam armazenados nas preferências até integração própria |
| Shaders | `shaders_directory` | Configuração persistida; pipeline de shaders ainda não conectado |

## Comportamento

- O seletor nativo do sistema operacional escolhe um diretório existente.
- As preferências são salvas em `preferences.ini`, mantendo compatibilidade com arquivos antigos: chaves ausentes recebem valor vazio.
- **Padrão** limpa a preferência. Para ROMs, isso devolve ao seletor nativo o diretório inicial padrão; para BIOS, também invalida o cache de scan e limpa as entradas exibidas.
- O caminho de ROM configurado é usado apenas como diretório inicial do diálogo de abertura. O carregamento continua passando pelo fluxo normal de validação de mídia.
- Os caminhos de Save States, SRAM, controles e shaders são somente configuração até que os respectivos serviços sejam integrados. Não há criação automática de arquivos, gravação ou leitura nesses destinos nesta etapa.

## Limites arquiteturais

A GUI e o host desktop gerenciam seleção e persistência de caminhos. Serviços de SRAM e save-state devem ser integrados em uma etapa própria, com identidade de mídia, validação, atomicidade, tratamento de falha e testes de snapshot/replay. Nenhuma operação de filesystem deve ser introduzida no caminho temporal do CHRONOS.

## Validação

Os testes de preferências cobrem defaults, parsing das seis chaves, leitura por chave estável, atualização e rejeição de chave desconhecida. O CI da PR deve validar Slint, Rust, Clippy, testes e build do workspace.

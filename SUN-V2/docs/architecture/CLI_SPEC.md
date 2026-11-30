# SUN V2 — contrato de Command Line Interface (CLI)

**Status:** proposta de escopo e contrato documental; não é implementação nem autorização de produção.
**Data:** 2026-12-01
**Sistema inicial:** Sega Master System (SMS).
**Regra de governança:** R4 IN PROGRESS — NOT APPROVED; R5 BLOCKED. Nenhum código de produção CHRONOS/V2 antes da aprovação R5.

## 1. Objetivo e decisão de produto

O SUN V2 deverá oferecer uma CLI completa, documentada, estável e equivalente às operações públicas do emulador. A CLI será uma interface de primeira classe, não um utilitário secundário da GUI.

O usuário deverá conseguir iniciar, configurar, inspecionar, validar, executar, testar e encerrar uma sessão sem abrir a interface gráfica. Toda função operacional que tenha significado para o usuário e esteja disponível na GUI deverá possuir uma operação CLI equivalente, ou uma justificativa documentada para não possuir equivalência (por exemplo, interação visual exclusiva do viewport).

A CLI também será a base para automação, scripts, testes de integração, CI, execução headless, benchmarks reproduzíveis e integração com ferramentas externas.

**Princípio central:** a CLI configura e comanda o host por contratos coarse-grained. Ela nunca implementa hardware, executa instruções Z80, avança ciclos, controla clocks ou cria uma segunda autoridade temporal.

## 2. Requisitos obrigatórios

1. **Cobertura funcional:** todas as funções públicas e suportadas do emulador devem ser alcançáveis pela CLI.
2. **Ajuda completa:** `sun --help` deve listar todos os comandos, subcomandos, opções globais, aliases, valores aceitos, defaults, requisitos, conflitos, exemplos e códigos de saída. A ajuda de cada subcomando deve detalhar suas próprias opções.
3. **Ajuda sem truncamento:** o conteúdo completo deve estar disponível por padrão, com paginação apenas quando solicitada explicitamente. `--help` nunca deve depender de internet, ROM, BIOS, GUI ou inicialização do backend de emulação.
4. **Ajuda legível por máquina:** oferecer formato JSON estável para inventário de comandos/opções, tipos, valores, defaults, disponibilidade e versão do schema.
5. **Documentação executável:** cada comando deve ter descrição, sintaxe, parâmetros, valores aceitos, defaults, pré-condições, efeitos, exemplos completos, erros possíveis e código de saída. Os exemplos documentados devem ser testados automaticamente.
6. **Automação:** saída previsível, códigos de saída estáveis, modo silencioso/quiet, logs configuráveis e formatos JSON/CSV quando pertinentes.
7. **Configuração reproduzível:** uma execução deve poder ser descrita por argumentos, arquivo de configuração e perfil nomeado.
8. **Sem dependência da GUI:** `sun run`, `sun benchmark`, `sun validate` e operações de biblioteca/configuração devem funcionar sem abrir a GUI.
9. **Headless first-class:** execução sem janela e sem saída de áudio física deve ser possível quando a operação exigir apenas backend/headless.
10. **Compatibilidade:** alterações incompatíveis na CLI exigem versionamento explícito, documentação de migração e testes de contrato.

## 3. Forma geral

Nome ilustrativo do executável: `sun`. O nome final deverá ser confirmado antes da implementação.

Sintaxe geral:

```text
sun [opções globais] <comando> [subcomando] [opções]
```

Ajuda:

```powershell
sun --help
sun help
sun help run
sun run --help
sun benchmark --help
sun config --help
sun library --help
sun firmware --help
sun validate --help
```

A ajuda raiz deve apresentar a lista completa de comandos. A ajuda contextual deve apresentar todas as opções do comando solicitado. Não esconder comandos avançados atrás de uma opção undocumented ou de build especial.

### 3.1 Opções globais previstas

| Opção | Semântica |
|---|---|
| `-h, --help` | Exibir ajuda completa do escopo solicitado e sair sem inicializar a emulação |
| `--help-format text\|json` | Escolher formato da ajuda; text é o padrão |
| `-V, --version` | Versão, commit/build ID, target e versão dos schemas |
| `-q, --quiet` | Reduzir mensagens não essenciais; erros continuam visíveis |
| `-v, --verbose` | Aumentar detalhamento de diagnóstico |
| `--log-level off\|error\|warn\|info\|debug\|trace` | Nível de log do host |
| `--log-file <path>` | Destino de log, se suportado |
| `--config <path>` | Arquivo de configuração explícito |
| `--profile <name>` | Perfil nomeado |
| `--output text\|json` | Formato de saída de comandos que suportam saída estruturada |
| `--no-color` | Desabilitar cores ANSI |
| `--non-interactive` | Proibir prompts; ausência de dados obrigatórios resulta em erro explícito |
| `--yes` | Confirmar ações destrutivas quando a operação e a política permitirem; nunca ignorar validações |
| `--timeout <seconds>` | Limite de espera de operações do host, não relógio virtual |
| `--data-dir <path>` | Diretório de dados do usuário |
| `--portable` | Usar diretórios portáteis relativos ao executável, se implementado |

A ajuda deve declarar para cada opção se é global, se pode ser usada antes/depois do comando e se é herdada por subcomandos.

## 4. Inventário de comandos requerido

A lista abaixo é o escopo mínimo previsto. A implementação poderá adicionar comandos por ADR, mas não remover uma capacidade pública sem decisão de compatibilidade.

| Comando | Responsabilidade |
|---|---|
| `run` | Carregar ROM/firmware, aplicar perfil/configuração e iniciar sessão |
| `benchmark` | Executar cenário de medição com duração/frames e relatório |
| `library` | Listar, buscar, indexar e reexaminar ROMs locais |
| `firmware` | Listar, identificar e validar arquivos de firmware/BIOS locais |
| `config` | Mostrar, validar, editar por chave, exportar e importar configurações |
| `profile` | Listar, mostrar, criar, clonar, validar e remover perfis |
| `system` | Listar perfis/sistemas suportados e capabilities reais do build |
| `validate` | Validar ROM, firmware, configuração e compatibilidade sem iniciar gameplay |
| `session` | Consultar estado da sessão e executar pause/resume/stop/reset quando houver sessão gerenciada |
| `snapshot` | Listar, criar, inspecionar, restaurar e excluir snapshots completos, somente quando suportados |
| `input` | Listar dispositivos, mostrar mapeamentos, testar entrada e gerenciar perfis de controle |
| `audio` | Listar dispositivos e consultar/configurar saída de áudio suportada |
| `video` | Consultar/configurar apresentação, janela, fullscreen e backends gráficos suportados |
| `debug` | Consultar informações de diagnóstico expostas pelo backend e executar operações documentadas |
| `doctor` | Diagnosticar ambiente, dependências, permissões e capabilities do host |
| `completion` | Gerar completions para shells suportados (PowerShell, Bash, Zsh etc.) |
| `help` | Exibir ajuda contextual sem inicializar a máquina |

A CLI deverá ter uma matriz de rastreabilidade ligando cada ação pública da GUI, serviço de host, capability e comando/subcomando CLI. Itens não implementados aparecem como indisponíveis; não podem ser simulados como funcionais.

## 5. Execução de ROM e sessão

### 5.1 Exemplo de execução configurada

Exemplo ilustrativo da sintaxe desejada:

```powershell
sun run \
  --system sms \
  --profile "SMS - Compatibilidade" \
  --rom "D:\ROMS\Sega Master System\Sonic The Hedgehog.sms" \
  --bios "D:\Firmware\SMS\bios.sms" \
  --fullscreen \
  --name "Sessao de teste"
```

O comando deverá:

1. Resolver a configuração e o perfil.
2. Validar existência, leitura, identidade e compatibilidade da ROM.
3. Validar a BIOS/firmware se informada e se o perfil/fluxo de boot realmente a utilizar.
4. Resolver as capabilities solicitadas (vídeo, áudio, input, janela/tela cheia).
5. Exibir um resumo de preflight antes de iniciar quando solicitado; em modo não interativo, falhar claramente se houver ambiguidade.
6. Criar uma sessão por meio da API coarse-grained do host/backend.
7. Retornar erro específico e código de saída estável se qualquer etapa obrigatória falhar.

A opção `--bios` não deve ser aceita como garantia de boot por BIOS: o comando precisa verificar se o modelo SMS e a implementação suportam esse caminho. Não inferir BIOS válida apenas pela extensão do arquivo.

### 5.2 Opções de `run` previstas

| Opção | Semântica |
|---|---|
| `--system <id>` | Perfil de sistema explicitamente suportado; inicialmente `sms` |
| `--profile <name>` | Perfil nomeado |
| `--rom <path>` | ROM/cartucho a carregar |
| `--bios <path>` | Firmware/BIOS local, somente quando aplicável e suportado |
| `--fullscreen` | Solicitar apresentação em tela cheia |
| `--windowed` | Solicitar modo janela |
| `--width <pixels>`, `--height <pixels>` | Dimensão da janela, se suportada |
| `--name <text>` | Nome/identificador humano da sessão; metadado, não identidade de ROM |
| `--video-backend <id>` | Selecionar backend gráfico entre os capabilities reportados |
| `--audio-backend <id>` | Selecionar backend de áudio entre os capabilities reportados |
| `--input-backend <id>` | Selecionar backend de input entre os capabilities reportados |
| `--headless` | Não criar janela nem viewport |
| `--no-audio` | Desabilitar saída física de áudio sem alterar o modelo de hardware quando o contrato permitir |
| `--auto-exit-after <seconds>` | Encerrar a sessão após tempo monotônico de parede do host |
| `--auto-exit-frames <count>` | Encerrar após número exato de frames concluídos |
| `--preflight` | Validar e mostrar plano de execução sem iniciar |
| `--wait` | Permanecer em primeiro plano até encerramento ou sinal tratado |

Conflitos como `--fullscreen` e `--headless` devem gerar erro de argumento, não uma escolha silenciosa.

## 6. Benchmark e execução automatizada

Benchmark é uma função central do projeto e deverá ser executável sem GUI. Deve aceitar ROM, firmware quando necessário, perfil, configuração, nome de cenário, backends/APIs, duração ou quantidade de frames, warm-up e formato de relatório.

### 6.1 Exemplo de benchmark por duração

```powershell
sun benchmark \
  --name "Benchmark" \
  --system sms \
  --profile "SMS - Performance" \
  --rom "D:\ROMS\Sega Master System\Sonic The Hedgehog.sms" \
  --bios "D:\Firmware\SMS\bios.sms" \
  --fullscreen \
  --video-backend wgpu-vulkan \
  --audio-backend cpal \
  --input-backend sdl3 \
  --duration 60s \
  --warmup 5s \
  --report "reports\benchmark-sonic.json"
```

Os identificadores `wgpu-vulkan`, `cpal` e `sdl3` são exemplos de nomes de capability, não promessa de que estarão disponíveis em toda build. A CLI deve consultar `sun system capabilities --output json` (ou equivalente documentado) e rejeitar backend não suportado, apresentando os IDs válidos.

### 6.2 Duração e determinismo

- `--duration` representa tempo monotônico de parede do host e define quando interromper a medição. Nunca é usado como relógio virtual nem altera a velocidade de emulação.
- `--frames` executa quantidade exata de frames concluídos e é a modalidade preferencial para repetibilidade funcional entre execuções.
- O relatório deve distinguir duração de parede, tempo de emulação representado, frames concluídos, FPS de processamento/apresentação, tempo por frame e métricas de áudio/vídeo disponíveis.
- Warm-up é separado da janela medida e identificado no relatório.
- Benchmark de apresentação/fullscreen deve ser diferenciado de benchmark headless. Headless mede throughput do backend, não frame pacing nem input-to-photon.
- Benchmark não deve usar S0/OutRun nem recriar o benchmark S0 encerrado da V1.
- A opção `--api` genérica não deve ser introduzida se houver múltiplas APIs distintas. Preferir seletores tipados por domínio (`--video-backend`, `--audio-backend`, `--input-backend`) e documentar exatamente o que cada um seleciona.

### 6.3 Métricas e artefatos

Conforme o serviço realmente fornecer, o relatório deve registrar:
- nome do benchmark e identificador único;
- versão, commit SHA, target, build profile e features compiladas;
- sistema/perfil, região, caminho e SHA-256 da ROM e firmware;
- hash/identificador da configuração efetiva e perfil nomeado;
- backends/APIs selecionados e capabilities detectadas;
- modo de execução (GUI, janela, fullscreen ou headless);
- duração monotônica, warm-up, frames concluídos e frames descartados;
- FPS/throughput, frame time p50/p95/p99 e maior frame time;
- latência de apresentação e input-to-photon somente se medida por método válido;
- underruns/overruns, estado de áudio, contadores de vídeo e telemetria do host disponíveis;
- falhas, warnings, motivo de interrupção e status de cada métrica (measured, unavailable, not measured).

Não preencher métricas ausentes com zero. Não chamar FPS headless de FPS de gameplay. Não alegar input-to-photon sem método de medição. O relatório deve incluir limites e condições do ambiente.

### 6.4 Saída

Formatos mínimos:
- JSON versionado como contrato de máquina e CI.
- CSV para séries temporais/tabelas de amostras, quando houver.
- Texto para resumo no terminal.

O JSON deverá conter `schema_version`, `run_id`, `status`, `environment`, `configuration`, `media`, `backends`, `timing`, `metrics`, `artifacts`, `warnings` e `errors`. A estrutura detalhada será definida antes da implementação e versionada.

## 7. Configuração, perfis e precedência

O sistema deverá permitir:
- arquivo global de configuração;
- arquivo por perfil;
- configuração explícita por linha de comando;
- exportação/importação de configuração;
- mostrar a configuração efetiva resolvida sem iniciar emulação;
- validar chave, tipo, faixa, dependência e compatibilidade.

Precedência proposta, da maior para a menor:
1. argumento explícito de linha de comando;
2. valores do perfil selecionado;
3. arquivo de configuração explícito;
4. configuração global;
5. defaults documentados da versão/build.

A precedência final deve ser confirmada por ADR. O comando `config show --effective` deve exibir origem de cada valor e permitir JSON. Segredos ou caminhos privados devem ser redigidos quando aplicável.

## 8. BIOS/firmware, ROM e validação

Comandos de firmware e ROM devem operar apenas sobre arquivos locais fornecidos pelo usuário. Não baixar, distribuir ou embutir conteúdo protegido.

A validação deve separar:
- arquivo acessível;
- formato reconhecido;
- hash calculado;
- identidade provável;
- perfil/região compatível;
- compatibilidade comprovada pelo backend;
- uso efetivo no fluxo de boot.

Cada estado deve ser explícito. “Arquivo encontrado” não equivale a “firmware compatível” ou “boot suportado”. Comandos de listagem devem permitir busca, ordenação e saída JSON sem depender de GUI.

## 9. Controle de sessão e sinais

A CLI deve documentar como a sessão é encerrada:
- Ctrl+C / SIGINT: solicitar parada segura e aguardar conclusão dentro de limite definido;
- SIGTERM: parada segura quando aplicável ao SO;
- falha fatal: gravar diagnóstico sem mascarar o código de erro;
- terminal fechado: comportamento definido para processo em primeiro plano e serviço/background.

Comandos `session pause/resume/stop/reset` só funcionam em sessão gerenciada acessível ao processo/serviço. Não prometer que um segundo processo CLI controla outra instância sem protocolo IPC documentado e autenticado.

## 10. Códigos de saída

A tabela é proposta e deverá ser estabilizada como contrato:

| Código | Significado |
|---:|---|
| 0 | Sucesso |
| 2 | Uso incorreto, argumento ausente, valor inválido ou conflito de opções |
| 3 | Arquivo ROM/BIOS/configuração não encontrado ou inacessível |
| 4 | Formato inválido, identidade não reconhecida ou hash/estrutura inválida |
| 5 | Perfil, sistema ou capability incompatível/não suportado |
| 6 | Falha de inicialização do host/backend |
| 7 | Falha durante execução da sessão |
| 8 | Timeout de operação do host |
| 9 | Erro de benchmark ou relatório incompleto por falha |
| 10 | Snapshot inexistente, inválido ou incompatível |
| 11 | Erro de configuração/perfil |
| 12 | Operação cancelada pelo usuário |
| 20 | Erro interno inesperado |

Códigos e mensagens devem ser documentados e cobertos por testes. O processo não deve retornar 0 quando o resultado estiver parcial, bloqueado ou não medido, salvo quando a semântica do comando definir explicitamente sucesso parcial.

## 11. Documentação obrigatória por comando

Cada comando/subcomando deve possuir:
1. propósito e quando usar;
2. sintaxe completa;
3. tabela de cada opção, tipo, valores aceitos, default e origem;
4. pré-condições e capabilities exigidas;
5. exemplos copy/paste para PowerShell e shell POSIX;
6. saída normal e JSON;
7. códigos de saída e mensagens de erro;
8. efeitos colaterais e arquivos gerados;
9. comportamento em `--non-interactive`, headless e CI;
10. limitações por sistema/perfil/build;
11. exemplo executável em teste de documentação.

A documentação deve conter um índice de comandos e um tutorial de ponta a ponta: localizar ROM, validar ROM/BIOS, criar perfil, executar fullscreen, executar headless, rodar benchmark, exportar relatório e encerrar sessão.

## 12. Testes e critérios de aceite

- Snapshot de `sun --help` completo e de cada `<command> --help`.
- Teste de schema de `--help-format json` e compatibilidade da versão.
- Teste de parsing, aliases, precedência, defaults, conflitos e argumentos inválidos.
- Testes de códigos de saída.
- Testes de caminhos com espaços, Unicode, caracteres especiais e caminhos Windows/POSIX.
- Testes sem GUI e sem dispositivos de áudio/input conectados.
- Testes de preflight sem iniciar emulação.
- Testes de ROM/BIOS ausente, inválida, incompatível e não suportada.
- Testes de sinais e encerramento seguro.
- Testes de benchmark por frames e por duração, separando wall-clock de tempo virtual.
- Testes de relatório JSON/CSV, schema, métricas indisponíveis e execução interrompida.
- Testes de integração CLI ↔ serviços coarse-grained; nenhuma chamada por instrução/ciclo.
- Testes que garantam que `--help`, `--version` e `system capabilities` não inicializem a máquina.
- CI deve executar os exemplos da documentação em fixtures legais e determinísticas.
- A cobertura CLI deve ser mapeada contra todas as funções públicas e capacidades do host.

**Critério de conclusão:** nenhuma função pública suportada sem caminho CLI documentado; ajuda raiz/contextual completa; saída estruturada versionada; comandos e exemplos testados; operação headless comprovada; benchmark com semântica temporal correta; compatibilidade e códigos de saída testados.

## 13. Integração com GUI e arquitetura

A GUI Slint e a CLI devem ser dois hosts do mesmo conjunto de serviços/aplicações Rust. Não criar uma segunda implementação de lógica de emulação para a CLI.

- CLI e GUI chamam os mesmos serviços coarse-grained.
- A CLI pode ser usada sem inicializar Slint/WGPU quando headless.
- Operações gráficas só inicializam o host gráfico quando solicitadas.
- O backend mantém a propriedade do estado da máquina e do tempo virtual.
- A CLI não controla CPU, instruções, ciclos, scheduler ou relógios.
- A saída de áudio/vídeo e os timers do processo não alteram o tempo virtual.
- IPC entre processos, daemon/server e controle remoto são extensões futuras; não são presumidos por este contrato.

## 14. Relação com os gates

Este documento amplia o escopo de produto e define requisitos a serem considerados na arquitetura, mas não altera nem aprova R0–R5.

Antes de R5 são permitidos: especificação, pesquisa, inventário de serviços, desenho de contratos, CLI UX, taxonomia de comandos, exemplos e testes/documentação que não implementem runtime de produção. Não criar binário CLI funcional, crates, serviços, parser de produção ou código CHRONOS/V2 antes da aprovação R5.

Após R5, a arquitetura deve tratar CLI como host de primeira classe desde o planejamento da primeira fatia vertical. A entrega deve ser incremental, com `--help` e contratos de saída definidos desde o primeiro comando público; não deixar a CLI para o fim do projeto.

## 15. Questões que exigem ADR antes da implementação

- Nome definitivo do executável e política de versionamento da CLI.
- Se a CLI será um binário único ou múltiplos binários auxiliares.
- Diretórios de configuração, dados, cache, logs e relatórios por SO.
- Modelo de processo para sessão persistente e controle entre processos.
- Esquema JSON de ajuda e relatórios de benchmark.
- Taxonomia e disponibilidade real dos backends/APIs por plataforma/build.
- Semântica final de precedência de configuração e perfis.
- Política de benchmark: prioridade de frames exatos, duração monotônica, warm-up e amostragem.
- Política de permissões, privacidade e redaction de caminhos/telemetria.

Nenhuma questão acima autoriza inventar uma capability; cada backend/serviço deverá reportar o que realmente suporta.

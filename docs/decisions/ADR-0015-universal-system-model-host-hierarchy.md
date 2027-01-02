# ADR-0015 — Hierarquia universal do SUN, sistemas e modelos

- **Status:** Accepted — decisão arquitetural do responsável
- **Data:** 2027-01-02
- **Escopo:** SUN V2 completo; todos os sistemas atuais e futuros
- **Prioridade:** bloqueia o início da integração Mega Drive até a conclusão dos gates de extração da infraestrutura universal
- **Relacionados:** ADR-0001, ADR-0010, ADR-0011, ADR-0014

## Contexto

A primeira fatia vertical foi construída para SMS. Durante a evolução, tipos e serviços que não representam hardware exclusivo do Master System passaram a viver em crates com prefixo sms-. SG-1000 e Game Gear passaram a depender de crates com namespace SMS para reutilizar contratos de frame, entrada, captura de áudio, PSG ou componentes de vídeo. Isso inverte a direção da dependência: um sistema passa a depender da implementação de outro sistema para obter capacidades comuns.

A reutilização acidental não deve ser confundida com identidade de hardware. Um tipo RGB, uma política de áudio ou um transporte de frames não é um dispositivo SMS. Em sentido inverso, dois sistemas só podem compartilhar uma implementação de chip quando a identidade e a semântica do componente físico forem compatíveis; nomes parecidos ou conveniência de código não bastam.

## Decisão

O SUN V2 adota quatro domínios de propriedade, além da camada host:

1. **SUN Universal Core** — contratos, serviços e infraestrutura independentes de sistema: CHRONOS, primitives de barramento, observabilidade, métricas, política e pipeline de áudio, entrada abstrata, ciclo de vida de sessão, snapshot/replay genéricos, frame/video contracts, transporte de frames, reciclagem, telemetria de apresentação e políticas universais como fast-forward, rewind e run-ahead.
2. **Reusable Hardware Components** — componentes de hardware reutilizáveis por identidade de dispositivo, não por console: Z80, SN76489 e outros chips quando comprovadamente compatíveis. Esses crates não podem depender de um sistema consumidor.
3. **System Implementations** — composição de CPU, memória, barramentos, mappers, dispositivos e runtime de cada família: SMS, SG-1000, Game Gear, Mega Drive e futuras famílias. Um sistema pode depender do Universal Core e de componentes de hardware compartilhados; não pode depender do runtime de outro sistema.
4. **System Models and Profiles** — variantes de modelo/revisão física e perfis de compatibilidade de software. Identidade física, revisão, região, configuração de placa e perfil de software permanecem conceitos distintos. Um perfil de software nunca prova identidade física.

**Host / Presentation** é a camada externa: GUI, SO, WGPU, WASAPI/CPAL, SDL3, janelas e dispositivos físicos. Ela consome contratos universais e adaptadores por sistema, mas não executa hardware, não avança CHRONOS e não redefine a semântica de sistemas.

## Regras normativas de dependência

- Universal Core não importa nem depende de crates de sistema.
- Um crate de sistema não importa o runtime, a máquina ou o modelo de outro sistema.
- Um componente de hardware compartilhado não depende de um sistema. A composição do componente com o mapa e a temporização da máquina pertence ao crate do sistema.
- Crates universais não recebem prefixos de console. Nomes como SmsRuntimeFrame, SmsControllerInput, SmsPsgCaptureSample ou SmsWgpuPresenter não podem ser contratos de uso cruzado.
- Crates de hardware devem usar nomes da identidade do componente quando compartilhado, por exemplo sn76489, e não o primeiro console em que foi integrado. A extração deve separar o núcleo de registradores/contadores SN76489 das políticas de compatibilidade específicas do SMS; não é permitido renomear o crate atual e presumir que todos os modelos têm comportamento idêntico.
- Crates sms-* permanecem válidos quando o comportamento é realmente específico do SMS: Mode 4/VDP SMS, SegaScope, Light Phaser, mappers SMS, YM2413 em perfis SMS e runtime SMS.
- Não unificar VDPs diferentes por semelhança superficial. TMS9918A do SG-1000 e VDP SMS 315-5124/315-5246 são identidades de dispositivo distintas. **FACT da auditoria atual:** ambos estão expostos pelo crate sun-sms-vdp e SG-1000 consome SmsVdp/SmsVdpSnapshotV3; a separação física ainda não está refletida na fronteira dos crates. A migração deve separar os dispositivos e compartilhar somente primitives de vídeo sem semântica de dispositivo.
- Reuso de pixel/frame, input, áudio, telemetria, transporte e ciclo de vida deve ser expresso por contratos universais e adapters finos.
- Recursos universais devem estar disponíveis a todos os sistemas, mas cada sistema pode declarar capacidades não suportadas por hardware. Disponibilidade universal da função não significa que todo dispositivo tenha a mesma capacidade física.

## Hierarquia de referência

    SUN
    ├── Universal Core
    │   ├── Temporal Core (CHRONOS)
    │   ├── Bus primitives and transaction contracts
    │   ├── System/session lifecycle contracts
    │   ├── Input contracts and routing
    │   ├── Audio policy, capture contracts and host pipeline
    │   ├── Video/frame contracts, transport and buffer recycling
    │   ├── Save-state, snapshot/replay and execution policies
    │   ├── Observability, performance and presentation telemetry
    │   └── Common host-independent utilities
    ├── Reusable Hardware Components
    │   ├── Z80
    │   ├── SN76489
    │   └── Other individually identified chips
    ├── System Implementations
    │   ├── Sega Master System family
    │   ├── Sega SG-1000
    │   ├── Sega Game Gear
    │   └── Sega Mega Drive
    ├── System Models and Profiles
    │   ├── physical model / board / silicon revision
    │   ├── region and clock configuration
    │   └── software compatibility profile (separate identity)
    └── Host / Presentation
        ├── desktop GUI and OS integration
        ├── GPU/audio/input adapters
        └── physical display and audio endpoints

## Classificação inicial dos componentes existentes

| Componente atual | Propriedade correta | Ação arquitetural |
|---|---|---|
| sun-audio-policy | Universal Core | Manter e usar em todos os sistemas |
| sun-chronos-* | Universal Core | Manter como autoridade temporal única |
| sun-bus-core | Universal Core | Manter primitives; mapas e dispositivos nos sistemas |
| sun-observability, sun-performance | Universal Core | Manter independentes de console |
| sun-z80-* | Hardware compartilhado / integração temporal universal | Manter sem dependência de sistema |
| SmsControllerInput | Universal input contract | Extrair e migrar consumidores |
| SmsPsgCaptureSample | Universal audio capture contract, com payloads de fonte tipados | Extrair; não amarrar captura ao SMS |
| SmsRuntimeFrame | Universal completed-frame contract | Extrair; scanline/pixel base não pode depender de sms-runtime |
| sun-sms-psg / SmsPsg | Implementação SN76489 com políticas/observações SMS | Separar core do chip de políticas de modelo; adapters por sistema |
| sun-sms-vdp | Fronteira atual mistura VDP SMS e caminho TMS9918A usado por SG | Separar VDP SMS e TMS9918A; extrair primitives neutras |
| sun-sms-runtime | System Implementation — SMS | Manter exclusivo do SMS |
| sun-sms-audio-session | Hoje acoplado ao SMS; pipeline de sessão deve ser universal | Separar core genérico do adapter/session SMS |
| sun-sms-audio-dsp | Mistura blocos genéricos com alias/semântica de fontes SMS PSG/FM | Extrair mixer/DSP host-independent e manter adapters de fonte por chip |
| sun-sms-audio-host | Adapter WASAPI recebe captura SMS/PSG | Generalizar contrato de sink/endpoint e manter conversores por fonte |
| sun-sms-presenter | Host video presentation | Generalizar para contratos de frame universais; não conter semântica SMS |
| sun-sg1000-machine, sun-gg-machine | System Implementations | Remover dependências de runtime/machine SMS |
| sun-host-* | Host / Presentation | Manter sem autoridade temporal |

Esta tabela é um mapa de destino, não autorização para renomear componentes sem migração de API, testes e compatibilidade.

## Estratégia de migração e gates

A migração é incremental, por contratos, preservando comportamento e snapshots existentes:

1. **Universal contracts:** introduzir contratos neutros para frame/scanline/pixel, input, captura de áudio e ciclo de vida; atualizar dependências sem alterar comportamento de hardware.
2. **Shared hardware:** separar o núcleo SN76489 das políticas de compatibilidade SMS e migrar cada sistema para o núcleo compartilhado com seu perfil explícito, mantendo adapters e snapshots versionados.
3. **Universal session/presentation services:** separar transporte de frame, pool de buffers, rewind/fast-forward/run-ahead, telemetria e presenter de runtime específico.
4. **System dependency cleanup:** remover dependências de runtime/machine SMS dos crates SG-1000 e Game Gear, exceto dependências justificadas por um componente físico compartilhado e renomeado.
5. **Architecture enforcement:** adicionar verificação automatizada de dependências proibidas e garantir que novos sistemas usem somente Universal Core, hardware compartilhado e seus próprios componentes.
6. **Mega Drive gate:** só iniciar depois que os contratos universais essenciais estiverem extraídos, os sistemas existentes consumirem esses contratos e os gates de arquitetura/CI estiverem PASS.

Não realizar uma migração massiva por rename. Cada extração precisa preservar comportamento, determinismo, snapshot/replay, alocação/ownership e testes de cada sistema. Compatibilidade temporária pode existir por re-export/deprecation, mas não pode manter dependência invertida no grafo final.

## Critérios de aceite

- [ ] Nenhum crate universal depende de crate de sistema.
- [ ] SG-1000 e Game Gear não dependem de sun-sms-runtime; a dependência restante de sun-sms-machine está registrada como dívida para extração dos contratos de input e captura de áudio.
- [ ] Contratos de frame, input e áudio compartilhados não têm prefixo SMS.
- [ ] SN76489 vive em crate identificado pelo chip e é consumido pelos sistemas compatíveis.
- [ ] VDP SMS e TMS9918A permanecem dispositivos distintos.
- [ ] Fast-forward, rewind, run-ahead, save-state e transporte de frames são serviços universais com capacidades/limites por sistema.
- [ ] Todos os sistemas integrados têm testes equivalentes de lifecycle, frame transport, snapshots e políticas de execução aplicáveis.
- [ ] CI falha para dependências proibidas e para novo crate de sistema que importe runtime de outro sistema.
- [ ] Workspace fmt, Clippy, testes, release build e diff hygiene passam no SHA exato.
- [ ] Nenhum teste de compatibilidade ou gameplay é removido para facilitar a extração.

## Consequências

- O SMS deixa de ser a camada de compartilhamento implícita do SUN.
- Componentes compartilhados ficam mais fáceis de testar e usar por sistemas futuros.
- A migração exige mudanças de API e possivelmente versionamento de snapshots; essas mudanças devem ser explícitas.
- O início do Mega Drive fica bloqueado por gates objetivos, não por uma auditoria indefinida.

## GUI, configurações, áudio e controles

A hierarquia arquitetural também governa a experiência de configuração do SUN. A organização de telas e opções deve refletir a propriedade real de cada configuração, sem transformar a GUI em proprietária da lógica de hardware.

### Hierarquia de configurações apresentada ao usuário

1. **Configurações gerais do SUN:** preferências globais de interface e host, como tema, idioma, escala, janela, backend de apresentação, dispositivos preferidos, volume global, comportamento geral de áudio, atalhos e preferências gerais de controle.
2. **Configurações do sistema selecionado:** opções que só fazem sentido para uma família, como comportamento de vídeo, periféricos, mapeamento de botões, opções de áudio disponíveis e recursos suportados pelo sistema.
3. **Configurações do modelo/perfil selecionado:** opções que dependem de uma variante física, revisão, região ou perfil de compatibilidade explicitamente selecionado e admitido.
4. **Calibração e configuração de periféricos:** parâmetros de um dispositivo concreto, como zona morta, eixo, sensibilidade ou calibração de Light Phaser/SegaScope, sempre limitados às capacidades reais do periférico e do sistema.

A GUI deve manter a separação visual e funcional entre esses níveis. Não se deve duplicar uma opção geral em cada sistema só para facilitar acesso; a tela do sistema pode mostrar o valor efetivo e indicar quando ele herda uma preferência global.

### Precedência e persistência

- Valores gerais fornecem defaults; um sistema pode sobrescrever somente configurações que façam sentido naquele sistema; um modelo/perfil pode sobrescrever somente opções explicitamente dependentes dele.
- A resolução do valor efetivo deve ser determinística e centralizada em contratos/configuração do backend, não implementada em handlers independentes da GUI.
- Preferências do host (por exemplo, dispositivo de saída) não podem alterar clocks, ciclos, ordem de eventos ou cadência CHRONOS.
- Identidade física e perfil de compatibilidade não são preferências intercambiáveis. A GUI não pode apresentar uma escolha de software como se fosse uma revisão física comprovada.
- Preservar nomes de chaves, defaults, valores e comportamento dos arquivos de configuração existentes. Toda mudança de schema deve ter versão, migração explícita, fallback seguro e testes com arquivos antigos. Nunca descartar silenciosamente opções desconhecidas ou dados existentes.
- A GUI permanece cliente de configuração: valida apresentação/entrada básica, envia comandos e apresenta o estado efetivo retornado pelo backend. Não passa a implementar regras de hardware.

### Propriedade de áudio

- **Global SUN:** volume/master, mute, dispositivo de saída, política de latência/buffer do host, preferência de mixagem e opções gerais de áudio.
- **Contrato universal:** amostras/blocos temporizados, origem tipada, formato/canais, política de mixagem, captura, sink e telemetria. Os contratos não devem conter nomes SMS.
- **Hardware compartilhado:** geração de áudio própria de cada chip (por exemplo, núcleo SN76489), sem depender de um console.
- **Sistema:** composição das fontes, roteamento, canais, FM/PSG disponíveis, filtros e conexões específicas da máquina.
- **Modelo/perfil:** clock, variante, roteamento ou comportamento de compatibilidade somente quando suportados por evidência/contrato do dispositivo ou por perfil de software explicitamente identificado.
- **Host:** conversão e entrega a CPAL/WASAPI/SDL ou outro endpoint. O host não gera áudio emulado nem avança CHRONOS.

O DSP/mixer universal não deve conhecer tipos de captura SMS, frames digitais PSG ou outros tipos específicos de um sistema. Adaptadores de fonte convertem a saída do chip para o contrato universal sem alterar a semântica de hardware.

### Propriedade de controles e periféricos

- **Global SUN:** descoberta de dispositivos, seleção do dispositivo físico, bindings globais, atalhos, preferências de layout e calibração genérica.
- **Contrato universal de input:** estado normalizado de botões, eixos, hats, eventos e identificação de origem, sem assumir controle de dois botões ou portas SMS.
- **Sistema:** traduz o estado abstrato para portas, registradores, multiplexação e protocolos do sistema; declara os tipos de periféricos aceitos.
- **Modelo/perfil:** seleciona capacidades e restrições específicas, sem inventar botões/eixos que o hardware não possui.
- **Periférico:** implementa protocolo e estado próprios (por exemplo, Light Phaser, SegaScope, paddle, mouse ou controle de seis botões) por adaptador tipado.

Um binding físico pode ser reutilizado entre sistemas, mas o significado lógico é resolvido pelo adapter do sistema. Não se deve armazenar o significado de um botão físico como se fosse universalmente o mesmo registrador/bit em todos os consoles.

## Organização dos crates, diretórios e módulos

A estrutura de pastas deve tornar a propriedade e a direção de dependência legíveis. A organização é por responsabilidade arquitetural e identidade do componente, não pela ordem histórica de implementação.

- Crates universais ficam em crates próprios, pequenos e com dependências direcionadas; não devem importar crates de sistema.
- Hardware compartilhado tem crate nomeado pelo chip/dispositivo e não depende de sistemas consumidores.
- Cada sistema mantém seus crates de machine/runtime, composição de dispositivos, mappers, I/O, firmware e adapters específicos.
- Host/GUI permanece em apps e crates host; não recebe lógica de emulação, semântica de registradores ou autoridade temporal.
- Dentro de cada crate, separar quando útil contratos/tipos públicos, núcleo/algoritmos independentes, adapters/integrações, model/identidade e política, e testes/fixtures. Não criar camadas vazias ou módulos artificiais só para cumprir nomenclatura.
- Dependências entre crates devem ser explícitas no Cargo.toml. Re-export temporário pode preservar API, mas não pode perpetuar a dependência invertida na arquitetura final.
- Não fazer renomeação ou movimentação em massa de diretórios. Primeiro introduzir a nova fronteira e testes, depois migrar um consumidor por vez, manter aliases/adapters de compatibilidade e remover o caminho antigo somente quando nenhum consumidor depender dele.
- Preservar paths de configuração, IDs persistidos, nomes de comandos, eventos, serialização e referências de recursos da GUI. Mudanças incompatíveis precisam de migração versionada e testes de round-trip.
- A reorganização deve reduzir acoplamento real e facilitar localização/manutenção do código; contagem menor de diretórios ou nomes mais curtos não é objetivo de arquitetura.

## Critérios adicionais de aceite para GUI e configurações

- [ ] Configurações globais, por sistema e por modelo/perfil têm propriedade e precedência explícitas.
- [ ] A GUI apresenta esses níveis sem duplicar nem misturar opções de hardware, host e compatibilidade.
- [ ] Arquivos de configuração anteriores continuam carregando com valores e defaults preservados; migrações são versionadas e testadas.
- [ ] Nenhuma preferência da GUI/host altera a autoridade temporal CHRONOS ou executa hardware.
- [ ] Áudio e controles usam contratos universais e adapters de sistema/periférico; os contratos compartilhados não dependem de tipos SMS.
- [ ] A estrutura de crates e diretórios reflete Universal Core, hardware, sistemas e host sem migração massiva por rename.
- [ ] Testes de configuração cobrem leitura, migração, round-trip, defaults e preservação de campos desconhecidos relevantes.


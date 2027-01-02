# SUN V2 — Hierarquia arquitetural e propriedade dos componentes

**Norma:** ADR-0015
**Estado:** arquitetura de destino aprovada; migração incremental obrigatória antes do Mega Drive.

## 1. Regra fundamental

O SUN é a plataforma. SMS, SG-1000, Game Gear e Mega Drive são implementações de sistemas dentro dela. Nenhum desses sistemas é a fundação arquitetural dos demais.

A dependência deve apontar para dentro:

    Host / GUI
        ↓
    Universal orchestration and presentation services
        ↓
    System runtime adapter
        ↓
    System implementation
        ↓
    Reusable hardware components + Universal Core contracts

A seta representa consumo de contrato/API. Não significa que o Universal Core possa depender da implementação concreta de um sistema.

## 2. Os cinco domínios

### A. SUN Universal Core

Responsável por capacidades transversais que não pertencem ao hardware de um console:

- CHRONOS e contratos temporais;
- primitives de transação/barramento;
- ciclo de vida de sessão e comandos coarse-grained;
- input abstrato, roteamento e mapeamento;
- política de áudio, captura de áudio e pipeline de processamento;
- contratos de frame, pixel/scanline neutros e transporte;
- buffer pools e ownership/recycling;
- save-state, snapshot/replay e serviços de rewind/run-ahead/fast-forward;
- telemetria de runtime/apresentação e performance;
- observabilidade, erros e diagnóstico;
- políticas de execução compartilhadas e capacidades declaradas.

O Universal Core não conhece portas SMS, registradores VDP, mapas de memória, BIOS, mappers, chips específicos nem nomes de consoles.

### B. Reusable Hardware Components

São implementações de chips/dispositivos reais que podem aparecer em mais de um sistema. Exemplos confirmados no estado atual:

- Z80, compartilhado por SMS, SG-1000 e Game Gear;
- SN76489, componente de hardware presente em sistemas compatíveis; as políticas de clock/ruído e compatibilidade podem variar por modelo/perfil e não devem ser presumidas idênticas.

A identidade do chip e os mecanismos comuns de registradores/contadores ficam no crate do componente. Políticas de variante, clock/ruído e compatibilidade ficam explícitas nos modelos/adapters de sistema. O sistema consumidor conecta o chip ao seu próprio bus, mapa de I/O e CHRONOS.

A semelhança de interface não autoriza compartilhar hardware. O VDP TMS9918A do SG-1000 e o VDP SMS 315-5124/315-5246 não são o mesmo dispositivo. **FACT da auditoria:** hoje ambos passam pelo crate sun-sms-vdp e SG-1000 usa SmsVdp; separar a implementação por identidade de dispositivo é parte da migração, não algo já concluído.

### C. System Implementations

Cada família possui sua própria composição de hardware:

- **SMS:** Z80, VDP SMS, SN76489, memória/mappers SMS, I/O, periféricos SMS, YM2413 quando admitido pelo perfil.
- **SG-1000:** Z80, TMS9918A, SN76489 com política de modelo explícita, memória/mappers e I/O SG-1000.
- **Game Gear:** Z80, LCD/VDP Game Gear, SN76489 com roteamento estéreo próprio, CRAM, I/O, memória/cartucho e BIOS opcional.
- **Mega Drive:** será composto posteriormente com seus próprios processadores, barramentos, VDP, áudio, memória, I/O e modelos. Não deve importar runtime SMS.

Runtime, sessão e snapshot de cada sistema são específicos quando contêm estado ou semântica própria de hardware. Eles implementam os contratos universais.

### D. System Models and Profiles

Separar rigorosamente:

1. identidade física de modelo/placa;
2. revisão de silício/dispositivo;
3. região e configuração de clock/vídeo;
4. perfil de compatibilidade de software.

O perfil de software pode selecionar comportamentos de compatibilidade, mas não altera nem prova a identidade física. A política fail-closed permanece aplicada às operações não admitidas.

### E. Host / Presentation

GUI, janela, GPU, áudio físico, input OS, filesystem e integração com o sistema operacional. O host consome frames e eventos; não avança ciclos nem executa hardware. A apresentação pode ter adaptadores específicos de backend, mas o contrato de frame é universal.

## 3. Diagnóstico concreto de contaminação identificado

| FACT observado no código | Problema | Destino |
|---|---|---|
| sg1000-machine depende de sun-sms-machine, sun-sms-vdp e sun-sms-psg; a dependência de sun-sms-runtime foi removida nesta PR | SG-1000 ainda depende de tipos SMS de input/áudio e da fronteira VDP compartilhada | Extrair contratos e separar TMS9918A; manter o núcleo SN76489 com política de modelo explícita |
| gg-machine depende de sun-sms-machine, sun-sms-vdp e sun-sms-psg; a dependência de sun-sms-runtime foi removida nesta PR | Game Gear ainda depende de tipos SMS de input/áudio e da fronteira VDP compartilhada | Extrair contratos e separar LCD/VDP GG; manter o núcleo SN76489 com roteamento estéreo próprio |
| SG/GG importam SmsControllerInput | Tipo de input transversal nomeado pelo console inicial | sun-input-contracts |
| SG/GG importam SmsPsgCaptureSample | Captura de áudio compartilhada com tipo SMS | sun-audio-contracts |
| SG/GG usavam SmsRuntimeFrame; agora produzem CompletedFrame<VdpRgbScanline> de sun-frame-pipeline | O envelope de frame era propriedade do runtime SMS | Extração do envelope concluída; payload/scanline e metadados de VDP ainda exigem separação |
| sms-presenter trata alturas de SMS e GG | Presenter com nome SMS já conhece Game Gear | Presenter universal baseado em frame contract |
| sun-sms-audio-dsp mistura AudioBlock genérico com PsgDigitalFrame e fontes PSG/FM SMS | DSP/mixer e adapters de chip estão acoplados por namespace | Extrair mixer/DSP universal e adapters de fonte por chip |
| sun-sms-audio-host consome SmsPsgCaptureSample e PsgPcmPipeline | Host endpoint está acoplado a captura SMS | Generalizar sink/endpoint; manter conversores de fonte específicos |
| sun-sms-psg é consumido por SG/GG | Núcleo SN76489 e política de modelo SMS estão acoplados no mesmo crate | separar núcleo do chip e adapters/políticas por modelo |
| sun-sms-vdp é consumido por SG/GG; SG instancia SmsVdp/SmsVdpSnapshotV3 apesar de ser documentado como TMS9918A | Fronteira de crate mistura identidades de dispositivo distintas | separar TMS9918A e VDP SMS; extrair pixel/scanline/frame primitives neutras |

Esses pontos são dívida estrutural real. Não são apenas questões de nomenclatura.

## 4. Matriz de propriedade

| Capacidade | Universal | Hardware compartilhado | Sistema | Modelo/perfil |
|---|---:|---:|---:|---:|
| Tempo virtual/CHRONOS | Sim | — | Consome | Parâmetros explícitos |
| Z80 | — | Sim | Integra | Modelo/revisão quando aplicável |
| SN76489 | — | Sim | Integra e configura roteamento | Variante/configuração do dispositivo |
| TMS9918A | — | — | SG-1000 | Revisão/configuração quando evidenciada |
| VDP SMS | — | — | SMS | SMS1/SMS2, revisão e perfil |
| Frame transport/recycling | Sim | — | Fornece/devolve payload | Capacidades de saída |
| Input abstraction | Sim | — | Decodifica portas e periféricos | Mapeamento por modelo |
| Audio processing policy | Sim | — | Aplica ao hardware de áudio | Preferência de sessão |
| YM2413 | — | componente próprio | Integração SMS | Perfil SMS admitido |
| Rewind/fast-forward/run-ahead | Serviço | — | Adaptador de snapshot/step | Restrições por capacidade/política |
| Light Phaser/SegaScope | — | — | SMS | Configuração/calibração |
| BIOS/firmware | Contrato de carregamento | — | Interpretação por sistema | Imagem/perfil compatível |

## 5. Ordem de migração

1. **CONCLUÍDO nesta PR:** criar CompletedFrame<TScanline> em sun-frame-pipeline e migrar SmsRuntimeFrame para alias de compatibilidade.
2. **CONCLUÍDO nesta PR:** SG-1000 e Game Gear passam a usar CompletedFrame diretamente; removida a dependência de sun-sms-runtime dos dois sistemas.
3. Extrair sun-input-contracts com estado de controles genérico (botões/axes) e adapters para o mapa de portas de cada sistema.
4. Extrair sun-audio-contracts para capturas temporizadas e interfaces de sink; remover SmsPsgCaptureSample de sun-sms-machine.
5. Separar o núcleo SN76489 das políticas de variante/SMS e migrar SMS, SG-1000 e Game Gear com testes de equivalência específicos por modelo.
6. Separar VDP SMS, TMS9918A e VDP Game Gear por identidade de dispositivo; compartilhar apenas primitives de pixel/scanline/frame.
7. Generalizar presenter e sessão de áudio, mantendo adapters específicos de cada sistema.
8. Remover dependências restantes de machine/device SMS em SG/GG quando forem apenas contratos transversais.
9. Revalidar SMS, SG-1000 e Game Gear e fazer passar o gate arquitetural. Só então abrir a fase Mega Drive.

Cada etapa deve ser uma PR pequena e completa, com testes de comportamento, determinismo, snapshots, frame e áudio. Não fazer renomeação em massa antes de estabelecer os contratos substitutos.

## 6. Restrições de implementação

- Não alterar CHRONOS para acomodar o host ou a apresentação.
- Não colocar temporização de hardware no Universal Core.
- Não unificar dispositivos diferentes por compartilharem pixels, registradores semelhantes ou a mesma marca.
- Não criar um UniversalMachine monolítico com condicionais para cada console.
- Não colocar todo código em um único crate sun-core; manter crates por responsabilidade e dependências direcionadas.
- Não quebrar snapshots persistidos sem migração/versionamento explícito.
- Não remover testes existentes para reduzir o custo da migração.
- Não iniciar Mega Drive até que os gates definidos no ADR-0015 estejam PASS.

## 7. GUI e hierarquia das configurações

A organização da GUI deve refletir a propriedade das opções e manter o fluxo atual que já funciona. A arquitetura não exige redesenhar telas; exige que cada opção tenha um proprietário inequívoco.

| Nível visível | Conteúdo | Proprietário efetivo |
|---|---|---|
| SUN / Geral | Tema, idioma, escala, janela, backend gráfico, dispositivo de áudio, volume global, atalhos e bindings globais | Host / preferências universais |
| Sistema selecionado | Opções de vídeo, áudio, periféricos, mapeamentos e recursos daquela família | Adapter/configuração do sistema |
| Modelo ou perfil | Região, revisão/modelo, opções dependentes de hardware e compatibilidade de software | Contrato de modelo/perfil |
| Periférico | Calibração, eixos, zona morta, sensibilidade e protocolo | Adapter do periférico + capacidades do sistema |

**Precedência:** SUN geral fornece defaults; sistema pode sobrescrever opções que lhe pertencem; modelo/perfil pode sobrescrever somente parâmetros explicitamente dependentes dele. O backend resolve o valor efetivo. A GUI não implementa a política em handlers espalhados.

Preferências de host não podem alterar CHRONOS, clocks, ciclos ou ordem de eventos. A seleção de perfil de software não pode ser apresentada como prova de identidade física. A GUI continua responsável por apresentação, entrada e comandos; a emulação permanece no backend Rust.

## 8. Áudio: propriedade e fluxo

| Camada | Responsabilidade |
|---|---|
| SUN geral | Volume global, mute, dispositivo de saída, preferência de latência/buffer e política geral de mixagem |
| Universal Core | Contratos temporizados de amostras/blocos, source tags, formatos/canais, mixer/DSP neutro, captura, sink e telemetria |
| Hardware | Síntese/estado interno do chip (SN76489, YM2413 e outros) |
| Sistema | Composição das fontes, roteamento estéreo, disponibilidade PSG/FM, filtros e ligação ao clock/modelo |
| Modelo/perfil | Variante, clock e compatibilidade somente quando explicitamente suportados |
| Host | Conversão e entrega a CPAL/WASAPI/SDL; sem geração de áudio emulado ou autoridade temporal |

O pipeline universal não conhece tipos de captura SMS. Adaptadores tipados traduzem a saída de cada chip para os contratos comuns. A extração deve manter o resultado de áudio e a cadência de produção existentes, com testes de equivalência e determinismo antes de remover o caminho legado.

## 9. Controles, input e periféricos

| Camada | Responsabilidade |
|---|---|
| SUN geral | Descoberta/seleção de dispositivos, bindings globais, atalhos, layouts e calibração genérica |
| Universal Core | Botões, eixos, hats, eventos e origem do input; sem assumir um mapa de portas de console |
| Sistema | Decodificação em portas/registradores e protocolos de periféricos aceitos |
| Modelo/perfil | Capacidades e restrições específicas do hardware |
| Periférico | Protocolo, estado e calibração próprios (Light Phaser, SegaScope, mouse, paddle, controle 6-button etc.) |
| Host | Captura de eventos físicos e entrega ao contrato universal |

O mesmo gamepad pode ter bindings reutilizados em vários sistemas, mas o significado lógico é resolvido pelo adapter de cada sistema. Um botão físico não corresponde universalmente ao mesmo bit ou registrador.

## 10. Organização de crates e pastas

A organização física do workspace deve acompanhar as fronteiras arquiteturais:

- A pasta crates contém bibliotecas por domínio universal, componente de hardware ou implementação de sistema.
- A pasta apps contém aplicações de host/GUI e composição de apresentação; não deve absorver lógica de hardware.
- Crates de hardware são nomeados por identidade do chip quando compartilhados, e não pelo primeiro sistema que os utilizou.
- Crates de sistema mantêm composição, mappers, I/O, runtime e adapters próprios.
- Módulos internos podem separar contratos, núcleo, modelos e adapters quando essa separação tiver responsabilidade real e testes próprios.
- Dependências Cargo devem tornar as fronteiras explícitas; evitar ciclos, re-export permanente de tipos SMS e crate monolítico universal.
- Não mover/renomear em massa pastas já existentes. Criar primeiro o contrato de destino, migrar consumidores incrementalmente, manter aliases/adapters temporários e retirar a origem antiga somente depois de validar todos os consumidores.
- Preservar API pública, IDs, caminhos de configuração, nomes de comandos/eventos, serialização e recursos da GUI. Mudanças de schema exigem versão e migração explícita.

## 11. Compatibilidade e segurança da migração

Toda extração deve manter o comportamento observável até que a mudança seja deliberadamente aprovada por testes. A sequência mínima é:

1. adicionar contrato novo sem remover o antigo;
2. testar o contrato e a compatibilidade de serialização;
3. migrar um consumidor por vez com adapter/alias temporário;
4. executar regressões do sistema consumidor e dos demais sistemas afetados;
5. comparar snapshots, replay, frames, amostras de áudio e eventos de input quando aplicável;
6. remover o contrato antigo somente após busca de consumidores e validação do grafo;
7. atualizar documentação, gate arquitetural e matriz de propriedade na mesma PR.

Nunca tratar compilação isolada como prova de equivalência comportamental. Não remover testes, opções persistidas ou funcionalidades existentes para facilitar a reorganização.


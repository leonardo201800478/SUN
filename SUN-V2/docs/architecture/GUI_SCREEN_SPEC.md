# SUN V2 — especificação funcional das telas desktop

**Status:** especificação inicial; não representa telas implementadas nem aprovação de arquitetura R5.
**Data:** 2026-11-30
**Escopo:** experiência desktop do SUN V2 para Sega Master System (SMS), com Slint 1.18.x e WGPU 30.x/Vulkan no host Windows x64.
**Origem funcional:** proposta de oito telas enviada pelo responsável em 30/11/2026, revisada para conformidade com as instruções permanentes do SUN V2.

## 1. Estado real e decisão de implementação

A árvore native/sega_desktop contém uma aplicação Slint/WGPU funcional da linha desktop anterior (V1/host existente), incluindo viewport, carregamento de ROM, preferências e integração com serviços existentes. Também existem referências visuais Light/Dark para configurações de vídeo e uma especificação de debugger.

Isso **não equivale a uma GUI V2 implementada**. A árvore SUN-V2/ ainda não contém aplicação desktop nem componentes Slint. Não copiar nem mover automaticamente a GUI existente para V2: ela serve como referência funcional e evidência, sujeita a auditoria de proveniência e compatibilidade.

Decisão: iniciar pelo desenho funcional e pelos contratos de fronteira da GUI. A implementação executável de telas V2 deve ocorrer em uma etapa própria, após aprovação R5 e definição da integração coarse-grained com o backend. Antes disso, são permitidos trabalho documental, inventário, wireframes e revisão de UX; não criar runtime fictício, mock que simule hardware como real, crates duplicados ou dependências de path para V1.

## 2. Invariantes de arquitetura

1. Slint é responsável por janelas, navegação, formulários, acessibilidade e interação.
2. WGPU é responsável pela apresentação de vídeo; Vulkan é o backend inicial no Windows x64.
3. CPAL é responsável pela saída física de áudio. SDL3/input runtime, após a auditoria aplicável, é responsável pela enumeração e entrada de gamepads.
4. O backend Rust é o único proprietário do estado da máquina, CPU, memória, barramentos, VDP, PSG/FM, interrupções, snapshots e tempo virtual.
5. A GUI não decodifica estado de hardware, não executa instruções, não avança ciclos e não controla clocks.
6. Integração exclusivamente coarse-grained: start(), pause(), stop(), reset(), load_rom() e step_frame(), além de consultas a snapshots imutáveis quando contratadas. Nenhum callback por instrução/ciclo.
7. Áudio, vídeo, VSync, VRR, WGPU, CPAL e SO não alteram a autoridade temporal virtual.
8. A interface só apresenta uma ação como disponível quando existe capability/serviço correspondente comprovado. Estado desconhecido deve ser mostrado como indisponível ou não verificado, nunca presumido.
9. Nenhum log, trace ou telemetria diagnóstica persistente sem consentimento explícito e ação de exportação quando aplicável.
10. Nenhuma funcionalidade de sistema futuro será anunciada como operacional apenas porque aparece na biblioteca ou no desenho.

## 3. Mapa de navegação

A navegação principal terá nove áreas, incluindo Sobre, mas a disponibilidade operacional será restrita às capacidades realmente integradas:

| ID | Tela | Objetivo | Estado V2 |
|---|---|---|---|
| GUI-01 | Shell e viewport | Sessão ativa, vídeo e comandos de sessão | Não iniciada |
| GUI-02 | Biblioteca de ROMs | Localizar, filtrar, validar e carregar mídia SMS | Não iniciada |
| GUI-03 | Firmware/BIOS | Gerenciar firmware somente quando boot/mapper suportarem o fluxo | Não iniciada |
| GUI-04 | Áudio | Preferências de saída e opções efetivamente suportadas | Não iniciada |
| GUI-05 | Vídeo | Preferências de apresentação do host | Não iniciada |
| GUI-06 | Controles | Mapear teclado/gamepad e visualizar estado de conexão | Não iniciada |
| GUI-07 | Save States | Listar, salvar e restaurar snapshots completos suportados | Não iniciada |
| GUI-08 | Debugger | Inspeção e comandos coarse-grained fornecidos pelo backend | Não iniciada |
| GUI-09 | Sobre | Identidade, versão, licença, documentação, suporte e atualização opcional | Não iniciada |

**Não iniciado** significa não implementado na árvore V2. A existência de recursos semelhantes na aplicação desktop anterior ou em documentos de referência não altera esse status.

## 4. Especificação das telas

### GUI-01 — Shell principal e viewport

- Barra superior: identidade SUN, sistema/perfil ativo, ROM carregada e estado da sessão. O menu da identidade oferece acesso à área Sobre (GUI-09), sem ocupar um item da navegação operacional.
- Navegação lateral recolhível: Biblioteca, Firmware, Áudio, Vídeo, Controles, Save States e Debugger.
- Área central: viewport de vídeo com proporção selecionável apenas entre modos suportados.
- Barra inferior: ações de sessão e estado resumido.
- OSD opcional: FPS de apresentação e informações do host, identificadas como telemetria de apresentação; nunca inferir clocks ou contadores internos ausentes.

Ações: abrir biblioteca/carregar ROM; iniciar, pausar, continuar, parar, resetar e alternar tela cheia, conforme serviços disponíveis; abrir Save States e Debugger sem criar outra instância da máquina.

Estados: sem ROM, mostrar estado vazio; com ROM, mostrar título, perfil e região efetivamente resolvidos. Falhas devem ser exibidas após retorno real do serviço. Ocultar menus em tela cheia é estado de apresentação do host, sem alterar o runtime.

### GUI-02 — Biblioteca de ROMs

- Lista textual simples, organizada alfabeticamente pelo nome reconhecido do jogo.
- Busca direta pelo nome.
- Ações essenciais: adicionar diretório, atualizar/reexaminar a lista e carregar o jogo selecionado.
- Sem capas, screenshots, miniaturas, scraping, painéis decorativos ou metadados visuais nesta etapa.

A linha deve priorizar o nome do jogo. Caminho, extensão, tamanho, hash e resultado de validação podem ficar em detalhes secundários, sem poluir a listagem principal. Metadados DAT/No-Intro só podem ser marcados como verificados quando houver correspondência e versão da base registrada. A ausência de metadados não pode bloquear carregamento.

Escopo inicial SMS apenas. SG-1000 e sistemas futuros não devem ser anunciados como operacionais. Não baixar ROMs, BIOS ou conteúdo protegido automaticamente.

### GUI-03 — Firmware e BIOS

- Inventário de arquivos locais detectados.
- Tipo, tamanho, hash, sistema/variante compatível e status de validação.
- Ações explícitas para selecionar, substituir e remover arquivo.

Não embutir nem distribuir BIOS protegidas. Não declarar boot por BIOS funcional enquanto o backend não suportar máquina sem cartucho, dispositivo interno e mapeamento da variante. Não exibir slots/versões fictícios nem marcar arquivo apenas por extensão como válido. Política de região deve refletir a resolução efetiva do backend; seleção forçada só quando suportada.

### GUI-04 — Áudio

- Dispositivo e host de saída, taxa de amostragem e buffer quando configuráveis.
- Volume mestre e controles por fonte/chip somente se o mixer expuser esses ganhos.
- Estado do dispositivo, underruns e telemetria de buffer quando fornecidos por serviço real.

PSG é a primeira fonte funcional de SMS. Controles YM2413/FM permanecem ocultos ou desabilitados até integração aprovada do perfil Japanese SMS, contrato de áudio e mixer. A GUI não gera PCM, não avança fase de chip e não usa o dispositivo de áudio como relógio virtual. Métricas do host devem ser rotuladas como host/output; não inferir latência física a partir do tamanho nominal do buffer.

### GUI-05 — Vídeo e apresentação

- Modo de janela/tela cheia, proporção, escala e filtro de apresentação.
- Opções de sincronização expostas somente conforme capacidades WGPU/host verificadas.
- OSD de FPS e informações adicionais.
- Controles de overscan, coluna esquerda, shaders, HDR e VRR condicionados por capability específica.

Preferências de apresentação não modificam registradores, paleta, fetch, limite de sprites ou temporização do VDP. Limite de sprites é comportamento do hardware/compatibilidade, não filtro de renderização do host; não expor como preferência genérica sem contrato de perfil. VSync/VRR sincronizam a apresentação com o monitor, nunca comandam CHRONOS. HDR, shader packs, CRT/NTSC e VRR ficam indisponíveis até implementação e validação próprias.

### GUI-06 — Controles e periféricos

- Perfis por jogador/porta, dispositivo selecionado e mapeamento de direções/botões.
- Teste de entrada e indicação de conexão/desconexão.
- Ações para restaurar padrão e salvar perfil.

Escopo inicial: SMS Control Pad e teclado. Outros periféricos (Light Phaser, Paddle, Mega Drive 3/6 botões) apenas após suporte de runtime e evidência por perfil. O botão físico Pause/NMI, Reset e equivalências de teclado devem ser representados conforme semântica real do backend; não confundir Start de controle com Pause do console. Polling, hotplug e remapeamento pertencem ao host/input runtime; nunca executar lógica de máquina na GUI.

### GUI-07 — Save States e snapshots

- Slots com miniatura opcional, data/hora do host, identificador de ROM, perfil, versão do núcleo e hash do estado.
- Ações explícitas Salvar, Carregar, Renomear e Excluir.
- Erros de incompatibilidade e corrupção apresentados sem substituir o estado ativo.

Só oferecer Save State quando existir snapshot completo da máquina, incluindo todos os componentes que participam do estado determinístico. Snapshots candidate-local do CHRONOS, snapshots de scheduler isolado ou miniaturas de framebuffer não são Save States completos. Restore deve ser atômico segundo contrato do backend; falha não pode deixar máquina parcialmente restaurada. Timestamp é metadado do host, não tempo virtual.

### GUI-08 — Debugger e inspetor

- Janela independente, redimensionável.
- Resumo de CPU e estado de máquina suportado.
- Disassembly, registradores, memória, VDP, áudio, breakpoints e histórico somente quando fornecidos pelo adaptador.
- Controles Pause/Continue/Run e execução de frame (`step_frame()`) sujeitos aos contratos do backend.

A GUI renderiza snapshots imutáveis; não decodifica hardware nem avança ciclos. A superfície pública inicial permite avançar um frame por `step_frame()`; stepping de instrução/ciclo não faz parte deste contrato GUI e não pode ser introduzido como callback fino. Qualquer depuração em granularidade menor exige contrato arquitetural explícito, revisão dos limites coarse-grained e aprovação pelos gates aplicáveis. Breakpoints só podem parar em fronteiras documentadas; não sugerir pausa em meio ciclo. Campos ausentes aparecem como “não disponível”, nunca com valores exemplificativos apresentados como reais. Exportação de diagnóstico exige consentimento aplicável e ação explícita do usuário.

### GUI-09 — Sobre, licença, documentação e atualizações

A tela Sobre será uma área funcional, enxuta e organizada, contendo:

- **Identificação:** SUN — Strife Uranus Neptune, versão, canal, commit/build ID, data de build, sistema operacional e arquitetura, apenas quando os dados estiverem disponíveis.
- **Licença do SUN:** identificação MIT, texto integral offline da licença incluída no pacote e link para o arquivo LICENSE do repositório. Preservar o aviso “Copyright (c) 2026 Sega Emulator contributors”.
- **Licenças de terceiros:** inventário das dependências efetivamente incluídas no build, versões, identificadores SPDX e avisos/arquivos de licença. Não inferir licenças.
- **Repositório e documentação:** links nomeados para repositório, README, documentação V2, instruções, roadmap, changelog, releases e issues/suporte.
- **Manuais:** instalação, manual do usuário, configuração, CLI, solução de problemas e FAQ só aparecem quando publicados e compatíveis com a versão instalada. O manual do usuário V2 deverá existir antes da primeira distribuição pública.
- **Atualizações:** ação manual para verificar release e preferência opcional para verificação automática, desativada por padrão. Mostrar versão instalada/disponível, canal, data e notas da release.

A tela não pode declarar que a MIT cobre ROMs, BIOS, firmware, marcas, assets ou bibliotecas de terceiros. A licença do SUN e as licenças de terceiros devem ser separadas.

O updater consulta exclusivamente GitHub Releases do repositório oficial. Não usar executáveis de branches, commits ou artifacts de Actions. Stable e prerelease são canais distintos; prerelease exige opção explícita. Selecionar asset por SO/arquitetura e validar manifesto, SHA-256 e assinatura conforme política de release. Checksum sozinho não autentica o publicador. Nunca instalar silenciosamente: exigir confirmação, staging, verificação antes da execução, preservação de saves/configurações e rollback. Falhas de rede não bloqueiam o emulador.

A verificação automática permanece desligada por padrão, com frequência/endpoint/dados transmitidos informados. Não enviar ROMs, BIOS, caminhos locais, nomes de jogos, saves ou telemetria pessoal. A comunicação pode ser desabilitada integralmente.

Updater é serviço do host/distribuição, fora do backend e do caminho causal. Não pode modificar estado da máquina, pausar/avançar CHRONOS nem interferir em áudio, vídeo ou input. A CLI poderá oferecer update check/download no futuro, sem instalação silenciosa.

## 5. Sistema visual e responsividade

Diretriz atual: interface funcional, leve e organizada. Priorizar informação e operação; não adicionar cosméticos sem benefício operacional demonstrável.

- Layout desktop enxuto, hierarquia clara e foco no conteúdo/viewport.
- Temas Light e Dark com tokens semânticos equivalentes; não codificar cores isoladas por tela.
- Evitar capas, screenshots, animações, gradientes, sombras, painéis redundantes, slogans e cartões quando uma lista simples resolver.
- **Identidade visual por ícones:** criar uma família própria e coerente de ícones SUN, com variantes adequadas a cada contexto: executável/aplicação, atalho da área de trabalho, barra de tarefas, menu Iniciar, janela, instalador/atualizador e tipos de arquivo associados (quando houver associação implementada).
- O símbolo principal deve manter reconhecimento entre contextos, mas cada uso pode ter composição, enquadramento e simplificação próprios para legibilidade em tamanhos pequenos. Não usar um único bitmap minúsculo esticado para todos os destinos.
- Para Windows, entregar um recurso multi-resolução `.ico` com tamanhos apropriados (incluindo 16, 24, 32, 48, 64, 128 e 256 px quando suportados pelo pipeline), além de fontes vetoriais editáveis (SVG) e PNGs de pré-visualização. Verificar transparência, margens seguras, contraste em temas claro/escuro e nitidez em DPI distintos.
- O ícone do executável deve ser incorporado ao binário no build Release; os atalhos, barra de tarefas e menu Iniciar devem herdar a identidade do aplicativo instalado. Ícones de documentos/ROMs só devem ser registrados se houver associação de arquivos real, opcional e reversível.
- Ícones funcionais da interface devem usar uma biblioteca/conjunto consistente e versões dimensionadas por contexto. Ações críticas continuam acompanhadas de rótulos claros; não depender exclusivamente de cor ou pictograma.
- Manter separados os ativos de identidade do produto e os ícones funcionais da interface. Não empacotar arquivos-fonte de design nem bibliotecas de ícones desnecessárias no pacote final.
- A identidade deve cobrir o ícone do executável, janela, barra de tarefas, menu Iniciar, atalho da área de trabalho e instalador. Cada destino pode ter composição otimizada, mas todos devem derivar da mesma marca e permanecer reconhecíveis.
- O pacote inicial de identidade/áudio está catalogado em [SUN-V2/assets/README.md](../assets/README.md); o símbolo vetorial inicial está em [sun-mark.svg](../assets/brand/sun-mark.svg). São propostas iniciais sujeitas a revisão visual, não identidade final aprovada.
- Efeitos sonoros curtos de interface (navegação, confirmação, voltar e erro) são permitidos como feedback opcional do host. Devem ter preferência de ativação e volume próprios, não podem se misturar ao ganho do emulador e nunca devem tocar por frame, ciclo, instrução ou polling.
- A reprodução desses efeitos pertence ao host e deve ser assíncrona, limitada em frequência e tolerante à ausência dos arquivos/dispositivo. Som de confirmação somente após sucesso real; som de erro somente para falha acionável. Não usar efeitos como feedback de timing de jogo.
- Áudio da interface não é PSG/YM2413, não é parte do estado determinístico, não entra em snapshots/replay e não pode avançar, pausar ou sincronizar o tempo virtual. Falhas no subsistema de efeitos não podem impedir a inicialização ou execução do emulador.
- O pacote de sons de avaliação [sun-ui-sounds-preview.zip](../assets/audio/ui/sun-ui-sounds-preview.zip) contém quatro efeitos originais curtos; qualidade, loudness, acessibilidade e integração ainda não estão aprovados.
- Listagens priorizam texto, ordenação previsível e busca; carregar imagens deve ser opcional e não fazer parte do fluxo inicial.
- Espaçamento consistente e compacto; raios discretos, sem ornamentação excessiva.
- Tipografia do sistema como padrão, evitando empacotar fontes extras sem necessidade comprovada.
- Navegação por teclado deve ter foco visível, ordem previsível e alvos adequados.
- Em janelas estreitas, navegação lateral pode recolher; controles não podem desaparecer sem alternativa acessível.
- O viewport mantém proporção selecionada sem esticar pixels por padrão; escala inteira é preferência de apresentação quando couber.

## 6. Sequência de construção proposta

A sequência abaixo é planejamento de produto, não autorização para antecipar R5:

| Fase | Entrega | Dependências | Critério de conclusão |
|---|---|---|---|
| UI-0 | Inventário de capacidades e serviços do host | R4/R5 e auditoria dos contratos de fronteira | Cada controle ligado a capability, estado e teste; sem ações órfãs |
| UI-1 | Design system, navegação e Shell/viewport estático | UI-0; aprovação R5 para implementação V2 | Light/Dark, navegação, estados vazio/carregado/erro e acessibilidade |
| UI-2 | Biblioteca e fluxo de carregamento SMS | Serviço de mídia/carregamento | Seleção, validação, erros e carregamento real testados |
| UI-3 | Vídeo e controles | APIs de apresentação e input | Preferências persistidas; sem efeito sobre tempo virtual |
| UI-4 | Áudio | Contrato de áudio e CPAL | PSG/output reais, estado de dispositivo e falhas testados |
| UI-5 | Save States | Contrato completo de snapshot/restore | Round-trip, incompatibilidade e restore atômico |
| UI-6 | Firmware/BIOS | Contrato de mídia interna/boot por variante | Boot validado por perfil e arquivos locais |
| UI-7 | Debugger | Adaptador de inspeção e comandos do backend | Snapshot, breakpoint, step e export com limites comprovados |
| UI-8 | Hardening UX | Todas as telas anteriores | Navegação, persistência, recuperação, DPI, teclado, gamepad e regressão |

A ordem pode ser refinada por ADR, mas não pode violar dependências de backend nem os gates CHRONOS.

## 7. Catálogo de estados visuais

Toda tela deve definir explicitamente:
- Loading: operação em andamento, sem bloquear a thread de UI.
- Empty: nenhum item/dado disponível.
- Ready: dados reais e ação habilitada.
- Partial: funcionalidade parcial com limitação visível.
- Unavailable: serviço/capability não suportado.
- Error: falha real, com recuperação segura.
- Stale: snapshot antigo, com instante de atualização do host.

Não usar dados de demonstração em build de produto. Fixtures de testes devem ser identificadas e isoladas.

## 8. Critérios transversais de aceite

- Nenhuma lógica de emulação ou autoridade temporal na GUI.
- Nenhuma ação sem capability e serviço real.
- Nenhuma tela pode declarar hardware/feature como implementado sem evidência.
- Persistência validada contra arquivo ausente, inválido, versão antiga e interrupção durante escrita.
- Erros são apresentados após retorno real do serviço.
- Operações lentas são assíncronas e canceláveis quando seguro.
- Testes de navegação/estado e testes de contrato dos adaptadores.
- Mudanças executáveis exigem cargo fmt, Clippy, testes pertinentes, build Windows x64 Release e git diff --check; documentação exige higiene documental e change-impact.
- Resultados registrados por SHA: PASS, FAIL, BLOCKED, NOT RUN; SKIPPED nunca é PASS.

## 9. Bloqueios e não objetivos

- Esta especificação não aprova R4 ou R5.
- Não autoriza código de produção CHRONOS/V2 antes de R5.
- Não cria runtime de demonstração nem reutiliza crates V1 por dependência de path.
- Não inclui SG-1000, Game Gear, Mega Drive, Sega CD ou 32X na primeira versão operacional.
- Não declara BIOS, YM2413, HDR, VRR, shaders avançados, periféricos especiais ou Save States completos como disponíveis sem os contratos e testes correspondentes.
- Não substitui ADRs, R1 temporal, nem o roadmap mestre.

## 10. Referências internas

- SUN-V2/PROJECT_INSTRUCTIONS.md
- SUN-V2/README.md
- SUN-V2/ROADMAP.md
- docs/desktop-product-roadmap.md (referência histórica/linha desktop existente; verificar status antes de reutilizar)
- native/sega_desktop/README.md (host desktop existente, não GUI V2)
- docs/ui/settings-screen-transfer.md (referência visual; não implementação)
- docs/architecture/shared-debugger-mvp.md (referência de fronteira do debugger; não implementação V2)


## 11. Wireframes iniciais

A Biblioteca foi deliberadamente simplificada para uma listagem textual, sem capas ou elementos cosméticos:

- [Biblioteca — Light](ui-mockups/library-light.svg)
- [Biblioteca — Dark](ui-mockups/library-dark.svg)

Os nomes de jogos exibidos nos SVGs são exemplos visuais e não representam ROMs detectadas. O layout prioriza busca, adição de diretório, atualização da lista e nomes em ordem alfabética. Não há scraping, capas, miniaturas ou dependência de serviços externos.

Shell e viewport:
- [Shell/viewport — Light](ui-mockups/shell-viewport-light.svg)
- [Shell/viewport — Dark](ui-mockups/shell-viewport-dark.svg)

Configurações de áudio:
- [Áudio — Light](ui-mockups/audio-settings-light.svg)
- [Áudio — Dark](ui-mockups/audio-settings-dark.svg)

Configurações de vídeo:
- [Vídeo — Light](ui-mockups/video-settings-light.svg)
- [Vídeo — Dark](ui-mockups/video-settings-dark.svg)

Os wireframes de áudio e vídeo são referências de organização, não declaração de recursos implementados. YM2413/FM, HDR e VRR aparecem explicitamente como indisponíveis/não validados. Seletores e valores são exemplos de apresentação e só poderão ser habilitados quando as capabilities e serviços reais existirem. O Shell não presume sessão ativa nem jogo carregado. Todos os SVGs são referências estáticas, não telas executáveis. A tela Sobre e o updater estão especificados documentalmente em [ABOUT_AND_UPDATER_SPEC.md](ABOUT_AND_UPDATER_SPEC.md); não estão implementados.

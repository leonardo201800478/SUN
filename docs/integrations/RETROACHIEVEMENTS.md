# RetroAchievements — integração transversal no SUN V2

**Status atualizado em 31/12/2026:** integração RetroAchievements presente no produto, com HUD de conquistas e modo Hardcore que desabilita Save State, avanço rápido e rewind. O SUN ainda precisa ser reconhecido/cadastrado como emulador pelo serviço; atualmente pode aparecer como emulador desconhecido ao ativar Hardcore. As seções históricas abaixo descrevem requisitos de arquitetura e validação e não devem ser interpretadas como prova de que todas as capacidades listadas estão pendentes.
**Rastreabilidade:** [Issue #1619](https://github.com/leonardo201800478/SUN/issues/1619).
**Escopo inicial:** Sega Master System; generalização para todas as máquinas Sega suportadas.

## Estado de implementação conhecido — 31/12/2026

**FACT — informado pelo responsável do projeto:**
- O SUN já oferece suporte RetroAchievements e exibe informações/conquistas no HUD.
- O HUD do SUN também apresenta FPS.
- O modo Hardcore já desabilita Save State, avanço rápido e rewind.
- A pendência operacional conhecida é o reconhecimento do SUN pelo serviço como emulador: com Hardcore ativo, o serviço informa emulador desconhecido.

**PENDENTE DE VALIDAÇÃO/CONFIGURAÇÃO:**
- Cadastrar o User-Agent exato do SUN junto ao RetroAchievements para remover o estado de cliente desconhecido em Casual.
- Solicitar a verificação Hardcore separadamente, quando os requisitos oficiais forem atendidos.
- Confirmar com o serviço a elegibilidade Hardcore após o processo de reconhecimento.
- Validar por testes que as restrições ocorrem no backend, e não apenas por ocultação de opções na interface.

**Procedimento oficial publicado pelo RetroAchievements (consultado em 31/12/2026):**
1. Definir um User-Agent único e estável para o SUN, no formato `EmulatorName/vX.Y.Z (OSName version)`; se houver múltiplos cores, acrescentar o nome/versão do core conforme a convenção oficial. Enviar exatamente o mesmo cabeçalho em todas as requisições Connect API da sessão.
2. Para reconhecimento Casual e remoção do aviso “Unknown Emulator”, enviar mensagem privada no site para **RAdmin**, contendo a string User-Agent exata e, opcionalmente, link do repositório/projeto.
3. A aprovação Hardcore é outro processo: o emulador (ou fork) deve estar publicamente disponível há pelo menos seis meses, cumprir os requisitos de conformidade e não incorrer nos critérios de reprovação automática. A solicitação é enviada por mensagem privada a **RAdmin**, não por issue ou canal Discord.
4. A solicitação Hardcore deve incluir links do site/repositório/download público, comprovação da data de disponibilidade pública, consoles/cores suportados, User-Agent exato, versão mínima compatível com Hardcore e informações adicionais exigidas pela política (incluindo histórico de User-Agent, quando aplicável).

**Nuance das regras oficiais:** Save States podem ser criados em Hardcore para depuração, mas não podem ser carregados. Rewind, slowdown e frame advance são proibidos; fast-forward é explicitamente permitido. Se o SUN também bloquear fast-forward, isso é uma política local mais restritiva, não uma exigência do RetroAchievements. A implementação deve distinguir “não permitido pela regra oficial” de “desabilitado voluntariamente pelo SUN”.

A existência da integração e do HUD não implica que o cadastro do cliente ou a aprovação oficial Hardcore já estejam concluídos. Fontes normativas: [Hardcore Compliance Requirements](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html) e [Recomps & Decomps — User-Agent registration](https://docs.retroachievements.org/general/recomps-and-decomps.html).

## 1. Decisão de produto

RetroAchievements (RA) é uma capacidade transversal do SUN. Não pertence a uma máquina específica e não deve ser implementado como lógica embutida no Z80, VDP, PSG ou CHRONOS.

A arquitetura deve ser preparada desde o início para que cada máquina suportada possa fornecer os dados necessários à identificação do jogo e à avaliação de conquistas. A integração funcional será entregue tão cedo quanto viável, sem atrasar a estabilização do SMS nem comprometer fidelidade, determinismo ou os gates arquiteturais.

A ausência de suporte de uma máquina ou jogo deve ser representada explicitamente. Não presumir que todos os consoles, ROMs, regiões, revisões ou conjuntos possuem cobertura RA.

## 2. Arquitetura lógica

A solução será dividida em responsabilidades independentes:

1. **RA service:** conta, autenticação, sessão, comunicação com os serviços RA, sincronização e estado remoto.
2. **RA runtime:** carregamento e avaliação dos conjuntos de conquistas, progresso, desbloqueios, pontos e recursos adicionais quando disponíveis.
3. **Machine adapters:** identificação do sistema/jogo e acesso controlado à memória observável exigida pelo runtime RA.
4. **Presentation adapter:** publicação de estado e eventos para HUD, notificações, telas de conquistas e configurações do host.

Os nomes acima representam fronteiras lógicas, não uma decisão antecipada de crates ou APIs públicas.

### 2.1 Regras de isolamento

- O RA runtime não executa instruções, não altera memória da máquina e não avança o tempo virtual.
- CHRONOS permanece a única autoridade temporal.
- A avaliação deve ocorrer em pontos de observação definidos pelo contrato da máquina, sem callbacks por instrução introduzidos pelo host.
- O backend publica eventos/estado; a apresentação não lê memória de hardware diretamente.
- Falha de rede, indisponibilidade do serviço ou logout não podem bloquear nem alterar a execução do jogo.
- O adaptador de cada máquina implementa apenas o contrato comum e as particularidades de seu mapa de memória/perfil.
- Hashes internos de integridade (por exemplo, SHA-256) não substituem o algoritmo de identificação exigido pelo RetroAchievements. A identificação deve seguir as regras oficiais aplicáveis ao sistema e à ROM.

## 3. Cobertura funcional

### 3.1 Conta e sessão

- Login e logout.
- Armazenamento seguro de credenciais/tokens, sem segredos em logs.
- Estado de autenticação, sessão e conectividade.
- Tratamento de expiração, falha de autenticação, rate limit e indisponibilidade.
- Sincronização de progresso e desbloqueios conforme o protocolo oficial.

### 3.2 Identificação e compatibilidade

A interface deve distinguir pelo menos:

- jogo identificado e conjunto de conquistas disponível;
- jogo identificado, mas sem conjunto de conquistas;
- ROM não identificada;
- identificação ambígua ou incompatível;
- serviço offline ou indisponível;
- usuário desconectado.

Não exibir “não suportado” quando o estado real for apenas desconhecido ou temporariamente indisponível.

### 3.3 Conquistas e recursos

Quando fornecidos pelo conjunto/serviço:

- lista de conquistas bloqueadas e desbloqueadas;
- descrição, ícone, pontos e progresso;
- notificações de progresso e desbloqueio;
- resumo de conclusão do conjunto;
- leaderboards e submissões;
- Rich Presence.

A disponibilidade é determinada pelo conjunto e pelas capacidades reais da API, não por suposição global.

### 3.4 HUD durante o jogo

O HUD deve permitir exibir:

- estado de identificação/suporte do jogo;
- estado da conexão e da sessão RA;
- modo Casual ou Hardcore efetivamente ativo;
- progresso e quantidade de conquistas;
- notificações de desbloqueio com nome, ícone e pontuação;
- progresso de conquistas quando aplicável;
- mensagens de restrição ou perda de elegibilidade.

Preferências visuais incluem ativar/desativar HUD, categorias de notificação, duração, posição, escala e opacidade. A camada visual nunca pode sobrepor-se às regras de elegibilidade do serviço.


### 3.5 Menu de jogo em HUD e navegação por controle

Além das notificações contextuais, o SUN terá um **menu de jogo em HUD**, inspirado apenas no conceito de menu rápido do RetroArch — não uma reprodução de sua interface. A identidade visual e a organização serão próprias do SUN.

Requisitos visuais e de organização:

- O jogo permanece em **fullscreen**; abrir o menu não troca para janela desktop, não altera o modo de vídeo nem recria a sessão gráfica.
- O menu usa **painéis de fundo opaco**, com composição visual própria. Não usar como padrão um painel translúcido que deixe o gameplay atravessar o fundo do conteúdo.
- Tipografia em **pixel art**, coerente com a identidade retrô do SUN, e uso consistente de ícones junto aos rótulos para facilitar leitura rápida.
- Organização por **abas**. Os botões **L/R** do controle alternam entre abas, com indicação visual clara da aba ativa.
- Cada aba apresenta uma tela com **rolagem vertical**. Quando uma linha, lista ou conteúdo exceder a largura disponível, deve haver **rolagem horizontal** para acessar o conteúdo restante; o overflow não pode cortar informação sem uma forma de navegação.
- A área do menu deve respeitar a resolução e a área segura da imagem, sem forçar mudança de fullscreen. A escala de fonte, ícones e painéis deve preservar legibilidade em resoluções suportadas.

Navegação por controle:

- **Direcional:** mover foco e navegar pelos itens; em áreas com conteúdo rolável, controlar a rolagem vertical/horizontal conforme o contexto e o foco.
- **Botão Menu:** abrir/fechar o HUD. A associação física deve ser configurável e o evento deve ser consumido pelo host.
- **Confirmar:** acionar o item focado.
- **Voltar:** retornar à tela/aba anterior ou fechar o HUD a partir do nível principal.
- **L/R:** alternar para a aba anterior/próxima, preservando uma regra consistente de foco e posição de rolagem por aba.
- Os comandos do HUD são roteados exclusivamente para a interface enquanto ela estiver aberta; não podem chegar simultaneamente ao jogo. Ao retomar, limpar/reconciliar estados de botões para evitar input preso, repetição ou ação duplicada.

**Pausa integral da emulação:** ao abrir o HUD, a sessão do jogo deve entrar em estado pausado por completo, e não apenas congelar a CPU ou ocultar a imagem:

- suspender a execução da CPU e de todos os dispositivos da máquina, incluindo VDP, PSG, timers, DMA quando aplicável e geração/entrega de interrupções;
- congelar a autoridade temporal virtual: CHRONOS não avança enquanto a sessão estiver pausada, e nenhum deadline/evento da máquina é consumido nesse intervalo;
- congelar a imagem do jogo no último frame apresentado. O host continua renderizando o HUD sobre esse frame estático;
- interromper a saída audível imediatamente, descartando ou silenciando amostras pendentes na fila de áudio para que não haja áudio residual durante o menu; a retomada não deve introduzir estalos nem avanço retroativo do áudio;
- impedir que os comandos direcionais/confirmar/voltar/L/R usados no HUD sejam entregues como controles de gameplay;
- manter serviços externos não temporais, como rede/conta RA, livres para concluir operações assíncronas sem avançar ou modificar o estado da máquina.

A abertura/fechamento deve usar os comandos coarse-grained de lifecycle do host (pausar/retomar), sem callbacks por instrução e sem transferir à GUI a autoridade temporal. O estado pausado pertence à sessão/backend; a interface apenas solicita a transição e apresenta o resultado. Ao selecionar **Retomar jogo**, a máquina continua do mesmo estado lógico, sem perder ciclos, acumular tempo virtual ou gerar eventos atrasados artificialmente.

Escopo inicial enxuto do menu, organizado em abas:

1. **Jogo:** retomar, identificação do jogo, sistema, região/perfil e sair do jogo.
2. **RetroAchievements:** estado da sessão, modo efetivo, conquistas recentes e lista/progresso quando disponível.
3. **Controles:** visualizar/configurar mapeamento e atalho do menu.
4. **Vídeo e HUD:** opções essenciais de escala, posição e opacidade dos elementos do HUD, sem substituir as configurações completas do host.

Save State, Rewind, cheats, fast-forward e outras funções potencialmente incompatíveis com Hardcore não devem ser adicionadas como atalhos irrestritos. Qualquer ação futura desse tipo depende da matriz oficial de elegibilidade e de bloqueio no backend; esconder um item na UI não substitui a política. A pausa integral também deve ser validada contra as regras oficiais de elegibilidade do RetroAchievements antes de ser apresentada como compatível com Hardcore.

O menu de jogo é uma superfície de apresentação do host Slint, não um subsistema de emulação. A composição WGPU não recebe autoridade sobre CPU, barramentos, dispositivos ou CHRONOS. Falhas de renderização do HUD não podem corromper o estado da máquina; o host deve manter um caminho seguro para retomar ou encerrar a sessão.

### 3.6 Configurações e interface Slint

A interface desktop do SUN V2 usa **Slint**. O suporte RA deve ser integrado a essa interface para:

- login/logout e estado da conta;
- seleção e configuração do modo Casual/Hardcore;
- preferências do HUD e notificações;
- opções de conquistas, leaderboards e Rich Presence quando suportadas;
- diagnóstico de conexão e identificação do jogo.

A camada Slint deve apresentar login/logout, configurações de conta, modo, HUD, notificações, telas de conquistas e o menu de jogo navegável pelo controle descrito na seção 3.5. O Slint oferece elementos nativos de texto e imagem, layouts, retângulos, widgets e bindings para atualização de estado. Para o HUD sobre o jogo, a integração gráfica deve compor a saída do emulador e a camada Slint no pipeline WGPU; a UI não deve ser desenhada dentro do VDP nem receber controle do tempo virtual. No Slint 1.18.x há APIs de renderização WGPU para renderizar a cena em textura (incluindo FemtoVGWGPURenderer e SkiaWGPU30Renderer, conforme features habilitadas), permitindo uma etapa de composição WGPU. Isso exige implementação e validação do host; não é um HUD de emulador pronto que se habilita por configuração.

## 4. Hardcore e elegibilidade

Hardcore é uma política de sessão e de integridade, não apenas uma opção visual.

- O estado efetivo deve ser mantido e validado no backend.
- Ações incompatíveis com as regras oficiais vigentes devem ser bloqueadas na origem, não apenas ocultadas/desabilitadas na interface.
- A transição Casual/Hardcore deve seguir os requisitos atuais do serviço.
- O estado de elegibilidade deve ser exibido claramente.
- Mudanças nas regras oficiais devem ser verificadas antes de cada implementação relevante; não codificar suposições baseadas em documentação desatualizada.
- Fast-forward, pausa, reset, save state, restore, rewind, frame advance, cheats e quick resume precisam de uma matriz explícita de conformidade baseada nas regras oficiais vigentes.

Nenhuma sessão deve ser marcada como Hardcore apenas porque uma preferência local está ativada. O indicador precisa refletir o estado confirmado pelo runtime/serviço.

### 4.1 Pausa do emulador durante Hardcore

A pausa solicitada pelo jogador (inclusive a abertura do menu HUD que pausa integralmente a máquina) não é uma proibição absoluta nas regras de Hardcore. Entretanto, o guia oficial de integração `rc_client` estabelece um controle anti-pause-spam que deve ser respeitado:

- Imediatamente antes de atender a uma solicitação de pausa em Hardcore, consultar `rc_client_can_pause()`. Se retornar `false`, negar a pausa e a abertura do HUD naquele instante, mantendo a emulação em execução e informando o jogador. Não consultar a função a cada frame; ela deve ser chamada no momento da solicitação.
- Enquanto a emulação estiver pausada, não chamar `rc_client_do_frame()`. Chamar `rc_client_idle()` preferencialmente pelo menos uma vez por segundo para manter a comunicação e a presença da sessão RA sem avançar o jogo.
- Durante a pausa, a imagem deve ficar obscurecida por uma superfície visual. O guia de integração recomenda opacidade de pelo menos 70% para essa superfície; os painéis opacos definidos para o SUN atendem ao requisito de opacidade, preservando o fullscreen e a composição sobre o último frame.
- A autorização de pausa não libera nenhuma outra ação restrita: load de Save State, Rewind, slowdown, frame advance e cheats continuam bloqueados em Hardcore.

A lista oficial de conformidade Hardcore não classifica a pausa comum como recurso proibido; o limite anti-pause-spam e o ciclo `rc_client_idle()` vêm do guia de integração do runtime. A implementação deve validar a versão atual da API antes de integrar.

Fontes oficiais:
- [Hardcore Compliance Requirements](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html) — regras de elegibilidade, ações proibidas e troca de modo.
- [rcheevos rc_client integration guide](https://github.com/RetroAchievements/rcheevos/wiki/rc_client-integration) — seções “Emulator Pause” e “Preventing Pause spam”.

## 5. Snapshot, Save State, Rewind e SRAM

- A SRAM já funcional na V1 deve ser preservada como evidência; não faz parte de uma reimplementação RA.
- Snapshot/Save State e Rewind devem ter contratos explícitos de interação com o estado interno do runtime RA.
- A restauração não pode duplicar desbloqueios, regredir progresso remoto ou permitir contornar restrições de Hardcore.
- Rewind deve ser incompatível com sessões Hardcore quando exigido pelas regras oficiais.
- O comportamento de Save State em Casual deve preservar coerência entre estado do jogo e estado local do avaliador RA.
- A política de persistência/restauração do estado RA permanece uma decisão técnica a validar; não assumir que serializar cegamente todo o estado do runtime é correto.
- A sessão RA nunca se torna autoridade sobre a SRAM do cartucho.

## 6. Segurança, licenças e dependências

Antes de selecionar biblioteca/runtime:

- verificar licença e compatibilidade com a distribuição do SUN;
- avaliar manutenção, API, ABI/FFI e integração Rust;
- verificar requisitos de autenticação e armazenamento de credenciais;
- documentar versão/revisão da biblioteca e protocolo;
- manter comunicação de rede fora dos caminhos críticos de emulação;
- não registrar senhas, tokens ou dados sensíveis em logs, traces ou snapshots sem justificativa e proteção adequada.

Nenhuma dependência deve ser adicionada ao workspace apenas por conveniência antes dessa avaliação.

## 7. Sequência de entrega

1. **Preparação arquitetural:** contratos comuns, modelo de estados, identificação e fronteiras por máquina.
2. **Avaliação técnica:** API, biblioteca, licença, autenticação e matriz de conformidade.
3. **Primeira integração:** SMS, quando a máquina e os contratos necessários estiverem disponíveis e a integração não comprometer a estabilização.
4. **Experiência de produto:** HUD, login, configurações e notificações no host de apresentação confirmado.
5. **Generalização:** SG-1000 e demais máquinas Sega conforme estabilização individual.
6. **Hardening:** offline, reconexão, persistência, segurança, testes de elegibilidade e regressão.

A preparação documental e o inventário de interfaces podem ocorrer antes de R5. Não introduzir código de produção CHRONOS/V2 antes da aprovação vigente de R5.

## 8. Critérios de aceite

- Identificação de jogos e conjuntos validada contra as regras oficiais.
- Estados suportado, sem conjunto, desconhecido, incompatível e indisponível distinguidos corretamente.
- Login/logout e gestão segura da sessão.
- HUD com estado de suporte, sessão, modo e notificações.
- Hardcore aplicado no backend e validado por testes de ações proibidas.
- Avaliação de conquistas sem alterar o estado da máquina nem o tempo virtual.
- Leaderboards/Rich Presence apenas quando suportados.
- Contratos comuns cobertos por testes e adaptadores específicos por máquina.
- Interação Snapshot/Save State/Rewind/SRAM documentada e testada.
- Testes de rede/offline e falhas não interferem no gameplay.
- Licenças e dependências aprovadas antes de integrar runtime externo.
- Resultados vinculados ao SHA exato; nenhum gate é promovido por esta especificação.

## 9. Classificação do que está decidido

- **FACT do projeto:** SUN V2 prioriza SMS e mantém CHRONOS como autoridade temporal.
- **DECISÃO de produto do responsável:** RetroAchievements deve estar disponível em todas as máquinas suportadas; HUD, conta/login e configurações fazem parte do escopo.
- **DECISÃO de arquitetura do projeto:** Slint é o host desktop da V2; a integração RA de interface será feita nele.
- **PENDENTE:** protótipo e validação do caminho de composição Slint + WGPU para o HUD em jogo, incluindo painéis opacos, fontes pixel art, ícones, abas e rolagem bidimensional.
- **DECISÃO DE PRODUTO:** abrir o HUD pausa integralmente a sessão de emulação (CPU, dispositivos, tempo virtual, vídeo, áudio e input de gameplay); a UI permanece ativa sobre o último frame congelado.
- **PENDENTE:** validar a conformidade da pausa integral com as regras atuais de elegibilidade Hardcore do RetroAchievements.
- **PENDENTE:** seleção de biblioteca, API, protocolo, contratos finais, política de Snapshot/Replay e matriz atual de Hardcore.
- **FORA DE ESCOPO desta especificação:** implementação de produção CHRONOS antes de R5, alteração dos gates R0–R5 e reimplementação da SRAM V1.

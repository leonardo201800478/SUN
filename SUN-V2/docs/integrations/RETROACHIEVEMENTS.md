# RetroAchievements — integração transversal no SUN V2

**Status:** requisito de produto aceito para planejamento; arquitetura detalhada e implementação funcional pendentes.  
**Rastreabilidade:** [Issue #1619](https://github.com/leonardo201800478/SUN/issues/1619).  
**Escopo inicial:** Sega Master System; generalização para todas as máquinas Sega suportadas.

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

Além das notificações contextuais, o SUN terá um **menu de jogo sobreposto à imagem em execução**, inspirado no conceito de menu rápido do RetroArch, mas deliberadamente menor e restrito às funções realmente necessárias.

Requisitos de experiência:

- O jogo permanece em **fullscreen**; abrir o menu não troca para uma janela desktop, não altera o modo de vídeo e não encerra/recria a sessão gráfica.
- O menu é uma camada HUD/overlay transparente ou translúcida, composta sobre o frame do jogo pelo pipeline WGPU. O jogo continua reconhecível ao fundo e a área ocupada pelo menu deve ser contida.
- A navegação primária é pelo controle: direcional para mover o foco, botão principal para confirmar e botão secundário para voltar/fechar. O mapeamento concreto deve respeitar o dispositivo e ser configurável; não assumir nomes/posições universais de botões.
- Deve existir uma ação de controle configurável para abrir/fechar o menu, com tratamento de borda/consumo do input para impedir que o mesmo pressionamento seja entregue também ao jogo.
- O foco, seleção e estado de navegação pertencem ao host de apresentação. Ao fechar, o foco retorna ao jogo e os estados de botões não podem gerar pressionamentos presos ou ações duplicadas.
- O menu deve ser rápido, previsível e não intrusivo: animações discretas, sem transições longas, sem bloquear o thread de emulação e sem operações de rede síncronas.
- A política de pausa ao abrir o menu ainda será definida como opção explícita; não presumir pausa automática nem permitir que a apresentação altere diretamente o tempo virtual.

Escopo inicial enxuto do menu:

1. **Retomar jogo** — fechar o overlay e devolver o controle ao jogo.
2. **RetroAchievements** — estado da sessão, modo efetivo, conquistas recentes e acesso à lista/progresso quando disponível.
3. **Controles** — visualizar/configurar mapeamento e atalho do menu.
4. **Vídeo e HUD** — opções essenciais de escala/posição/opacidade do HUD, sem substituir as configurações completas do host.
5. **Estado da sessão** — título/identificação do jogo, sistema, região/perfil e conectividade.
6. **Sair do jogo** — solicitar encerramento de forma explícita e segura.

Save State, Rewind, cheats, fast-forward e outras funções potencialmente incompatíveis com Hardcore não devem ser adicionadas como atalhos irrestritos. Qualquer ação futura desse tipo depende da matriz oficial de elegibilidade e de bloqueio no backend; esconder um item na UI não substitui a política.

O menu de jogo é uma superfície de apresentação do host Slint, não um subsistema de emulação. A composição WGPU não recebe autoridade sobre CPU, barramentos, dispositivos ou CHRONOS. Falhas de renderização do overlay devem degradar para jogo sem menu, nunca interromper o runtime.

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
- **PENDENTE:** protótipo e validação do caminho de composição Slint + WGPU para o HUD em jogo.
- **PENDENTE:** seleção de biblioteca, API, protocolo, contratos finais, política de Snapshot/Replay e matriz atual de Hardcore.
- **FORA DE ESCOPO desta especificação:** implementação de produção CHRONOS antes de R5, alteração dos gates R0–R5 e reimplementação da SRAM V1.

# SUN V2 Desktop — plano de migração da interface Slint

**Estado:** FOUNDATION / proposta de implementação serial.
**Base auditada:** `main` em `3527b90e7ec5693dc2097737ffa65fc0b7c4cc69` (20/12/2026).
**Objetivo:** reaproveitar a experiência útil do desktop Slint existente, mas reconstruir sua composição e fronteiras para SUN V2. Este documento não declara a GUI migrada nem o runtime SMS executável.

## 1. Decisão

SUN V2 terá um único frontend desktop nativo em Rust + Slint. A GUI será um host fino de apresentação, mídia, preferências e entrada física. A execução emulada, o estado da máquina, CHRONOS, CPU, barramento, memória, VDP e PSG permanecem sob autoridade exclusiva do backend Rust SUN V2.

A migração é seletiva: **preservar capacidades úteis; não copiar a estrutura monolítica da V1**. A interface antiga é referência funcional e visual, não dependência arquitetural.

Não adotar Qt, PyO3, Python ou runtimes de V1 como ponte para SUN V2. Não manter dois caminhos de emulação selecionáveis sob a mesma interface.

## 2. Evidência observada no HEAD-base

### 2.1 Interface e host existentes

**FACT — código presente em `native/sega_desktop/src/main.rs`:**
- A UI Slint está embutida em um único `slint::slint!` dentro de `main.rs` (arquivo de aproximadamente 319 kB).
- O componente `MainWindow` concentra propriedades de apresentação, callbacks, navegação, atalhos, controles, estados de mídia, áudio, diagnóstico e preferências.
- A barra atual apresenta Sistema, Arquivo, Firmware, Vídeo, Áudio, Controles, Opções e DEBUG.
- A barra de transporte apresenta Start, Pause, Stop, Reset e Step Frame.
- O host inclui seleção de ROM, histórico, proporções de vídeo, fullscreen, volume, mute, remapeamento de teclado, SDL3, estado de entrada e diagnóstico.
- A implementação atual combina UI, composição de host, callbacks e integração de runtime no mesmo arquivo.

**FACT — `native/sega_desktop/src/desktop_session.rs`:**
- `DesktopSession` instancia e despacha `SmsTemporalWorker` e `Sg1000TemporalWorker` dos runtimes existentes.
- O tipo de sessão e seus métodos não são uma API de SUN V2.

**FACT — `native/sega_desktop/src/input_host.rs`:**
- O host SDL3 normaliza gamepad/joystick em ações SMS e atualmente usa tipos de controle do core existente.
- A coleta física acontece na fronteira do host; não deve ser movida para instruções ou Scheduler.

**FACT — árvore Git no SHA-base:**
- `native/sega_desktop/Cargo.toml` não está presente na árvore ativa, embora o README antigo documente comandos que o referenciam. O manifesto foi arquivado em `legacy/v1/manifests/native/sega_desktop/Cargo.toml.legacy`.
- O manifesto arquivado depende explicitamente de `sega-sms-runtime`, `sega-sg1000-runtime`, `sega-sms-core` e outros crates V1; não pode ser reativado ou copiado sem substituir essas dependências.
- O workspace `SUN-V2/Cargo.toml` não contém um crate de aplicação desktop nem dependência Slint.
- Portanto, o desktop antigo não pode ser tratado como um pacote pronto e comprovadamente buildável a partir deste HEAD. A primeira implementação precisa estabelecer um pacote reproduzível e validável.

### 2.2 Limites atuais de SUN V2

**FACT — estado operacional e instruções SUN V2:**
- G0 PASS; G1 DEFERRED até existir runtime SMS executável; G2 PARTIAL/OPEN; G3 IN PROGRESS.
- Ainda não há runtime SMS completo para gameplay.
- Production `IoRead` e `IoWrite` continuam `BlockUnresolved`; registries de produção vazios.
- VDP tem renderers puros por scanline, sem avanço raster integrado; PSG tem avanço digital parcial; frame/PCM, mapper, IRQ runtime e gameplay não estão habilitados.
- CHRONOS permanece autoridade temporal única; execução serial.
- SG-1000 só pode ser habilitado depois da estabilização SMS.

A GUI pode avançar sem esses recursos, mas deve representar capacidades indisponíveis explicitamente. Nenhum botão pode simular sucesso de uma operação que o backend não suporta.

## 3. O que reaproveitar e o que não transportar

| Área | Decisão | Condição |
|---|---|---|
| Slint e apresentação nativa | Reaproveitar tecnologia | Fixar versão e criar pacote buildável dentro de SUN V2 |
| Superfície de vídeo | Reaproveitar conceito e caminho de apresentação | Receber frames imutáveis; sem acesso ao VDP |
| Abrir ROM e ZIP seguro | Reaproveitar regras e testes | Extrair para serviço de mídia independente do runtime antigo |
| Histórico de ROMs | Reaproveitar comportamento | Persistência centralizada e versionada |
| Teclado | Reaproveitar mapeamentos iniciais | Um único normalizador de ações e tratamento de perda de foco |
| SDL3 | Reaproveitar backend físico após revisão | Não importar tipos do core V1; polling só na fronteira do host |
| Preferências | Reaproveitar schema após inventário | Uma autoridade de persistência; sem gravação em callbacks/widgets |
| Áudio | Reaproveitar apresentação de volume/status | Não declarar áudio funcional enquanto backend SUN V2 não expuser saída |
| Diagnóstico | Reaproveitar UX de snapshot/trace | Mostrar apenas dados realmente publicados por SUN V2 |
| Firmware/BIOS | Não portar para a primeira fatia | Não versionar firmware; não expor boot inexistente |
| `DesktopSession` atual | Não copiar | Está acoplada aos runtimes antigos |
| `MainWindow` monolítica | Não copiar como unidade | Dividir em componentes e módulos com responsabilidades únicas |
| Menus e callbacks duplicados | Não transportar | Catálogo central de comandos com estado/habilitação único |
| SG-1000 | Manter desabilitado | SMS primeiro |

## 4. Arquitetura-alvo

```text
SUN-V2/apps/desktop
  Presentation (Slint)
    MainWindow
    MenuBar / CommandToolbar
    VideoSurface
    SettingsDialog
    InputSettingsPage
    DiagnosticsPanel
    StatusBar
          |
          v
  Desktop Application Layer
    CommandCatalog + CommandDispatcher
    AppState / AppEvent
    MediaService
    PreferencesService
    InputHostService
    PresentationService
    DiagnosticsPresenter
          |
          v
  SUN V2 Backend Adapter (Rust)
    capabilities + session lifecycle + immutable snapshots/events
          |
          v
  SUN-V2 runtime crates (quando a API executável existir)
```

A camada de aplicação não pode virar outro monólito. Cada serviço tem um domínio claro; a janela apenas compõe componentes e encaminha intenções.

### 4.1 Módulos previstos

- `ui/`: arquivos Slint e componentes visuais, sem regras de negócio.
- `src/app/`: estado observável, eventos e despacho de comandos.
- `src/media/`: seleção, validação, leitura e histórico de ROM.
- `src/preferences/`: schema, defaults, migração e armazenamento.
- `src/input/`: dispositivos host, mapeamento e snapshots normalizados.
- `src/presentation/`: mailbox/frame upload, escala, proporção e fullscreen.
- `src/diagnostics/`: apresentação de métricas e eventos já publicados.
- `src/backend/`: única fronteira tipada com SUN V2; sem dependência de crates V1.

Não criar módulos vazios para cada item visual. A extração deve acompanhar responsabilidades reais e testes.

### 4.2 Fronteira com o backend

O adaptador deve expor somente operações coarse-grained e dados imutáveis, conforme APIs reais disponíveis. A UI nunca recebe referências mutáveis a CPU, memória, VDP, PSG, bus ou Scheduler.

Contrato de integração futuro:
- identificar capacidades e versão do backend;
- abrir mídia somente quando houver caminho de carregamento real e validado;
- start/pause/stop/reset/step apenas se suportados e com semântica documentada;
- receber frames por mailbox/stream de apresentação, sem pedir à GUI para avançar ciclos;
- enviar snapshots completos de input em fronteiras seguras do host;
- receber estado de sessão, erros e métricas sem consultar o hardware internamente.

**Fail closed:** capacidade ausente resulta em comando desabilitado e motivo visível. Não criar um adapter falso que aceite ROM, retorne sucesso e não execute a máquina. Até o runtime SMS executável existir, o modo de desenvolvimento da GUI deve usar fixtures sintéticas claramente identificadas, sem se apresentar como emulação.

## 5. Organização funcional da interface

A navegação deve ser rasa, previsível e sem duplicidade de telas.

### 5.1 Estrutura principal

1. **Arquivo**
   - Abrir ROM…
   - ROMs recentes
   - Fechar mídia (somente quando houver contrato real)
   - Sair

2. **Sistema**
   - Master System (SMS1 como primeiro perfil implementável)
   - Região/perfil apenas para opções suportadas pelo backend
   - Outros sistemas visíveis como indisponíveis, sem seleção enganosa

3. **Exibir**
   - Proporção 4:3 / 1:1 / 16:9
   - Tela cheia
   - Exibição de FPS e status
   - Opções de apresentação sem alterar a imagem/estado interno do VDP

4. **Configurações**
   - Vídeo
   - Áudio
   - Controles
   - Interface e preferências

5. **Diagnóstico**
   - Estado da sessão/backend
   - Snapshot disponível
   - Trace, somente se suportado
   - Exportação de diagnóstico explícita

Uma barra de transporte única exibe Play/Resume, Pause, Stop, Reset e Step Frame. Itens equivalentes em menus e atalhos são apenas outras apresentações do mesmo comando; nunca callbacks ou implementações paralelas.

### 5.2 Regras de habilitação

O `CommandCatalog` define para cada comando: ID estável, rótulo, atalho, pré-condições, disponibilidade e efeito esperado. Menu, toolbar e atalhos consultam o mesmo `CommandState`.

Exemplos:
- `media.open`: disponível quando o host pode ler mídia e não há transição conflitante.
- `session.play`: habilitado apenas se backend declarar sessão pronta e capacidade de execução.
- `session.pause`: habilitado apenas em execução.
- `session.reset`: habilitado somente se reset estiver implementado no backend.
- `session.step_frame`: habilitado apenas em estado pausado e se existir operação real de frame.
- `diagnostics.trace`: habilitado somente quando o backend oferecer captura.

A GUI não deduz suporte com base no sistema selecionado ou no simples fato de existir um botão.

### 5.3 Modelo de estado

Separar:
- sistema/perfil selecionado na interface;
- estado da mídia;
- estado da sessão;
- capacidades do backend;
- estado de apresentação.

Estados de sessão sugeridos: `Unavailable`, `NoMedia`, `Ready`, `Running`, `Paused`, `Stopping`, `Faulted`. Só serão usados os estados que o backend conseguir distinguir. Não inferir `Ready` apenas porque um arquivo foi lido.

## 6. Input e ergonomia

Mapeamento inicial a preservar como default configurável:
- Setas: direções.
- Z: Botão 1.
- X: Botão 2.
- Gamepad: D-pad/analógico e botões mapeados pelo SDL3.
- Start/NMI: ação separada, somente quando o contrato do backend definir o significado.

Requisitos:
- teclado e gamepad são fontes independentes combinadas por OR lógico por ação;
- perda de foco limpa teclas pressionadas;
- hotplug e desconexão limpam estados obsoletos;
- polling ocorre na fronteira do host, nunca no Scheduler;
- nenhum timestamp de host é convertido em ciclo emulado;
- P1/P2 não devem depender permanentemente da ordem de enumeração; a primeira fatia pode manter atribuição automática, mas a UI deve mostrar claramente a associação e deixar a seleção manual como etapa posterior;
- remapeamento persistido usa um único modelo de perfil, sem tabelas paralelas em widgets.

## 7. Preferências e dados locais

Um único `PreferencesService` é dono de leitura, validação, migração e gravação. Widgets não acessam arquivos diretamente.

Separar namespaces:
- global: idioma/tema e comportamento de janela;
- apresentação: proporção, fullscreen, HUD;
- input: bindings e associação de dispositivos;
- áudio: volume e opções realmente suportadas;
- mídia: histórico e diretório recente.

Gravações atômicas quando aplicável, schema versionado, defaults explícitos e migrações testadas. Preferências nunca serializam estado da máquina.

ROMs, BIOS e firmware não entram no Git. Caminhos locais e histórico permanecem fora dos artefatos versionados.

## 8. Sequência de implementação serial

### UI-0 — pacote desktop reproduzível
- Criar o pacote Rust desktop dentro de `SUN-V2/apps/desktop`.
- Fixar Slint e dependências host necessárias no workspace/lockfile.
- Separar o código Slint em arquivos `.slint`; remover a UI inline de qualquer `main.rs` novo.
- Adicionar build mínimo e teste de inicialização/headless quando suportado.
- Não conectar runtimes V1 nem declarar emulação.

### UI-1 — shell e navegação sem duplicidades
- MainWindow pequena, MenuBar, CommandToolbar, VideoSurface, StatusBar e SettingsDialog.
- Catálogo de comandos único, estado/habilitação central e atalhos roteados pelo mesmo dispatcher.
- Testes de habilitação/transições e teste de que cada comando possui um único handler.

### UI-2 — mídia e apresentação
- Abrir ROM/ZIP com limites e validação; histórico seguro.
- Superfície de vídeo com fixtures sintéticas marcadas como teste.
- Proporção, resize, fullscreen e estado de janela persistidos.

### UI-3 — input host
- Teclado, SDL3, hotplug e remapeamento via snapshots normalizados.
- Testes de composição, foco, desconexão, P1/P2 e bindings.
- Nenhum caminho direto para o Scheduler.

### UI-4 — adapter SUN V2
- Só iniciar quando o backend SMS publicar uma API executável e testada.
- Implementar uma única sessão SMS; mapear somente capacidades realmente disponíveis.
- Integrar vídeo e input sem alterar autoridade temporal.
- SG-1000 permanece desabilitado até estabilização SMS.

### UI-5 — aceite visual e físico
- Testar Windows x64 Release, menus em janela/maximizado/fullscreen, escalonamento, teclado, gamepads, hotplug, troca de ROM, falhas e encerramento.
- Distinguir CI, teste automatizado de UI, teste visual e aceite físico; um não substitui o outro.

## 9. Critérios de qualidade e prevenção de regressão

- Um comando = um ID = um handler = uma política de habilitação.
- Um serviço de preferências; um histórico de ROMs; um modelo de input.
- Nenhuma lógica de emulação na GUI.
- Nenhuma dependência de `sega_sms_runtime`, `sega_sg1000_runtime`, `sega_sms_core` ou outros crates V1 no pacote SUN V2.
- Nenhum botão ativo sem capacidade correspondente no backend.
- Nenhum menu duplicado para a mesma configuração; opções de domínio ficam agrupadas em Configurações.
- Componentes Slint pequenos e com nomes semânticos; `MainWindow` não contém lógica de domínio.
- Testes para comandos, estados, preferências, mídia, input e apresentação.
- `cargo fmt --check`, Clippy com `-D warnings`, testes do pacote e workspace e `git diff --check` no HEAD exato da PR.
- Revisão e checks vinculados ao SHA da PR; SKIPPED não é PASS.
- Não promover G1/G2/G3 por existência da GUI.

## 10. Pendências antes de UI-0

1. Recuperar ou reconstruir um manifesto desktop confiável: o manifesto citado no README antigo não está versionado no SHA auditado.
2. Inspecionar o trecho completo da UI Slint e identificar componentes reutilizáveis; não copiar os 319 kB de `main.rs`.
3. Inventariar preferências, atalhos e operações atuais, distinguindo capacidades úteis de recursos V1 não transferíveis.
4. Definir target(s) suportados e estratégia de dependências nativas para Windows x64 antes de fixar a configuração de build.
5. Definir a API de sessão do backend SUN V2 somente quando a máquina SMS puder executar as operações correspondentes.

## 11. Classificação da evidência

- **FACT:** Slint UI e host existem no código antigo; UI está inline em `main.rs`; o desktop session atual usa runtimes antigos; o manifesto ativo `native/sega_desktop/Cargo.toml` foi arquivado em `legacy/v1/manifests/native/sega_desktop/Cargo.toml.legacy` e referencia crates V1; SUN V2 ainda não tem crate desktop.
- **OBSERVATION:** a UI atual tem funcionalidades úteis, mas a concentração de propriedades/callbacks em `MainWindow` e o arquivo de 319 kB tornam a cópia integral um risco de perpetuar acoplamento e duplicidades.
- **HYPOTHESIS:** separar apresentação, serviços de aplicação e adapter em um pacote Slint próprio reduzirá regressões e permitirá evoluir a GUI antes do runtime completo. Validar por testes e revisão incremental.
- **UNKNOWN:** quais componentes Slint podem ser extraídos sem alterações; se o manifesto desktop antigo existe em algum artefato externo não versionado; quais APIs de vídeo/input/áudio serão expostas pelo runtime SUN V2 final.

---

**Estado após UI-0 a UI-3:** pacote desktop, shell, mídia e input host estão implementados na seção 12. A próxima unidade permitida é o aceite físico UI-5 e a correção dos defeitos observados. UI-4 (adapter SUN V2) permanece bloqueada até existir contrato real e testado de sessão SMS, frames e input; não integrar runtimes V1 nem criar adapter fictício.


## 12. Estado da implementação desktop — 20/12/2026

**Branch de implementação:** `feat/desktop-media-gamepad-20261220`. O código abaixo é uma fatia de host/UI e não altera o estado de nenhum gate de emulação. A aceitação CI e a validação física permanecem condicionais aos checks da PR e ao teste em Windows.

| Fatia | Estado | Entrega / limite |
|---|---|---|
| UI-0 — pacote | Implementado; CI pendente | `SUN-V2/apps/desktop`, Slint 1.19.1, manifesto próprio, dependências fixadas e runner Windows |
| UI-1 — shell | Implementado; CI pendente | MainWindow, MenuBar, Sidebar, TransportBar, StatusBar e páginas com dispatcher central |
| UI-2 — mídia | Implementado; CI pendente | Abrir/fechar ROM, recentes reabríveis, leitura ZIP sem extração, limites e validação fail-closed |
| UI-3 — input | Implementado; CI pendente | Teclado remapeável/persistente, reset de padrões, SDL3 gamepad, hotplug e snapshots P1/P2 |
| UI-4 — adapter SUN V2 | Bloqueado por contrato/runtime | Não conectar ao runtime legado; não criar API fictícia de carregamento ou execução |
| UI-5 — aceite físico | Pendente | Abrir pacote Windows, testar menus, proporções, fullscreen, ROMs, remapeamento e gamepads reais |

### 12.1 Capacidades implementadas no host

- Menus, página de biblioteca, configurações, controles e diagnóstico têm componentes separados.
- Menus, botões de página e atalhos encaminham o mesmo identificador de comando; não existem handlers paralelos para uma mesma operação.
- Ctrl+O abre a seleção de mídia; F11 alterna fullscreen; Escape fecha menu ou cancela captura de tecla.
- ROM `.sms`/`.bin` é mantida em memória; ZIP é lido sem extração e precisa conter exatamente uma entrada compatível.
- Limites de segurança do host: ROM expandida 32 MiB, ZIP 64 MiB, 1024 entradas e 128 MiB de expansão declarada. São limites de leitura local, não características do hardware.
- ZIP com entradas duplicadas/sobrepostas, cabeçalhos inconsistentes, caminho inseguro, criptografia ou múltiplas ROMs candidatas é rejeitado.
- Histórico recente, proporção, FPS e bindings de teclado são persistidos. Remapeamento rejeita conflitos e reserva Escape/F11; restauração dos padrões está disponível.
- SDL3 0.23.0 é isolado em `src/gamepad.rs`; polling de host a cada 16 ms, consulta de hotplug, D-pad/eixos analógicos e face buttons South/East. P1 combina teclado e primeiro gamepad; P2 recebe o segundo. Perda de foco limpa teclas pressionadas; polling SDL3 permanece restrito ao host e não está conectado ao runtime.
- SDL3 usa DLL compartilhada gerada no build Windows; a etapa de CI foi preparada para empacotar executável + DLL, ainda pendente de validação, e a DLL não é versionada.
- A superfície aplica proporção de viewport 4:3/1:1/16:9 e possui overlay FPS condicionado a frame; o valor permanece `FPS --` até o backend publicar uma métrica real.

### 12.2 Limites de integração

**FACT:** abrir uma ROM apenas valida e mantém os bytes no host. Os snapshots de teclado/gamepad são normalizados no host. O backend SMS ainda não publica uma sessão executável nem uma API de input/frame/PCM apropriada; portanto os snapshots não são enviados ao Scheduler e não avançam ciclos. Os comandos de transporte permanecem desabilitados.

**FACT:** não há saída de vídeo real, áudio PCM, save states, mapper operacional, IRQ runtime ou gameplay nesta entrega. SG-1000 permanece desabilitado.

**OBSERVATION:** o desktop é agora uma aplicação SUN V2 independente do manifesto e dos runtimes V1, com estado de mídia/input separado da apresentação e um dispatcher de comandos único.

**HYPOTHESIS:** o host modular permite validar ergonomia, seleção de mídia e dispositivos físicos antes do runtime, sem contaminar a autoridade temporal. Essa hipótese será avaliada no aceite Windows.

**UNKNOWN:** comportamento de gamepads reais, hotplug em diferentes controladores, captura de teclas em todos os layouts regionais, localização exata da DLL SDL3 no pacote final e comportamento visual em múltiplos DPI/monitores aguardam execução física. A CI de compilação não substitui esse aceite.

### 12.3 Critério de conclusão da interface

A interface host será considerada concluída após:
1. checks aplicáveis PASS no HEAD exato da PR e pós-merge;
2. artefato Windows x64 contendo apenas executável, SDL3.dll e documentação, sem ROM/BIOS;
3. teste físico dos menus, fullscreen, proporções, abertura/fechamento/reabertura de ROM, ZIP, remapeamento, perda de foco, hotplug e P1/P2;
4. correção dos defeitos encontrados e novo aceite no SHA final.

A conclusão do host **não** promove G1/G2/G3 e não declara o emulador capaz de executar jogos. A integração do runtime continua condicionada aos contratos reais do SUN V2.

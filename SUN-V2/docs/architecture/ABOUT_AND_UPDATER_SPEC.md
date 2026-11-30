# SUN V2 — Sobre, licenças, documentação e atualização opcional

**Status:** especificação funcional/documental; não implementa GUI, updater ou distribuição.
**Gate:** R4 IN PROGRESS — NOT APPROVED; R5 BLOCKED. Não implementar código de produção V2 antes de R5.

## 1. Objetivo

A área **Sobre** deve ser a fonte oficial, dentro do aplicativo, para identificar a versão/build do SUN, consultar a licença aplicável, abrir repositório e documentação, conhecer dependências/atribuições e, se o usuário optar, verificar atualizações oficiais publicadas no GitHub.

A tela deve ser simples, informativa, navegável por teclado e sem elementos promocionais ou cosméticos desnecessários. Links externos devem abrir no navegador padrão; a falha de rede não pode impedir o uso do emulador.

## 2. Estrutura da tela Sobre

### 2.1 Identificação

Exibir:
- Nome: SUN — Strife Uranus Neptune.
- Versão semântica, quando formalmente adotada.
- Canal de distribuição (stable/prerelease/dev), quando aplicável.
- Commit SHA ou identificador de build e data de compilação, quando disponíveis.
- Sistema operacional/arquitetura do binário.
- Sistemas incluídos no build, sem anunciar sistemas apenas planejados.
- Ação para copiar diagnóstico, redigindo caminhos pessoais e dados sensíveis.

Não inventar versão, data ou commit em builds sem metadados; mostrar “não disponível”.

### 2.2 Licença do SUN

O arquivo raiz LICENSE consultado no branch main contém **MIT License**, com o aviso textual “Copyright (c) 2026 Sega Emulator contributors”.

A tela deve:
- Identificar claramente “SUN — MIT License”.
- Exibir o texto integral da licença incluída no pacote instalado, sem paráfrases no lugar do texto legal.
- Oferecer ação “Abrir licença completa” e link para [LICENSE](https://github.com/leonardo201800478/SUN/blob/main/LICENSE).
- Preservar aviso de copyright e permissão em cópias/substantial portions conforme o texto MIT.
- Explicar que a licença do projeto não substitui as licenças de dependências, assets, fontes, bibliotecas e componentes de terceiros.
- Não declarar que ROMs, BIOS, firmware, marcas ou conteúdo de terceiros são cobertos pela MIT do SUN.

A versão instalada deve incluir a licença offline, para que a tela Sobre continue funcional sem internet.

### 2.3 Licenças de terceiros

Criar seção com inventário gerado a partir das dependências efetivamente incluídas no build:
- nome e versão;
- licença/SPDX identificada;
- origem/repositório;
- texto de licença ou NOTICE, quando exigido;
- exceções/avisos especiais;
- componentes opcionais não incluídos no build separados dos incluídos.

A lista deve ser gerada/validada no pipeline de release e empacotada offline. Licença não identificada com segurança deve ser sinalizada para revisão; nunca inferir licença pelo nome do pacote.

### 2.4 Repositório e documentação

Links permanentes esperados:
- [Repositório SUN](https://github.com/leonardo201800478/SUN)
- [README principal](https://github.com/leonardo201800478/SUN/blob/main/README.md)
- [Documentação SUN V2](https://github.com/leonardo201800478/SUN/tree/main/SUN-V2)
- [Instruções permanentes V2](https://github.com/leonardo201800478/SUN/blob/main/SUN-V2/PROJECT_INSTRUCTIONS.md)
- [Roadmap V2](https://github.com/leonardo201800478/SUN/blob/main/SUN-V2/ROADMAP.md)
- [CHANGELOG](https://github.com/leonardo201800478/SUN/blob/main/CHANGELOG.md)
- [Releases](https://github.com/leonardo201800478/SUN/releases)
- [Issues e suporte](https://github.com/leonardo201800478/SUN/issues)

A tela deve agrupar links sob “Documentação e suporte”, com rótulos e descrições curtas. Manual do usuário, instalação, configuração, CLI, solução de problemas e FAQ só aparecem como disponíveis quando os documentos correspondentes existirem na versão publicada. Não apresentar links quebrados ou documentos planejados como publicados.

Antes da primeira distribuição pública do V2, criar e publicar manual de uso versionado, cobrindo instalação, requisitos, configuração inicial, biblioteca/ROM, firmware quando aplicável, controles, áudio/vídeo, snapshots, CLI, diagnóstico e solução de problemas. O manual deve corresponder à versão do aplicativo.

### 2.5 Atualização opcional

A tela Sobre poderá oferecer:
- opção desmarcada por padrão: “Verificar atualizações automaticamente”;
- ação manual “Verificar atualizações”;
- versão instalada, versão disponível, canal e data da release;
- link “Notas da versão”;
- ação “Baixar atualização” somente quando houver asset compatível e verificado;
- mensagens claras para ausência de atualização, falha de rede ou plataforma sem asset.

Não baixar nem instalar silenciosamente. O usuário sempre inicia a verificação automática opcional e confirma o download/instalação.

## 3. Modelo de atualização GitHub

### 3.1 Fonte de autoridade

- Usar somente GitHub Releases do repositório oficial leonardo201800478/SUN.
- Usar releases publicadas e assets anexados; não baixar executáveis diretamente de main, branches, commits, Actions artifacts ou links arbitrários.
- Canal stable usa releases estáveis; prerelease somente quando o usuário habilitar explicitamente esse canal.
- Não atualizar entre canais automaticamente.
- A release deve possuir metadados de versão, notas, plataforma/arquitetura e assets identificáveis.

### 3.2 Verificação e compatibilidade

Antes de oferecer um asset:
1. comparar versão semântica com a versão instalada;
2. selecionar exatamente SO, arquitetura e formato compatíveis;
3. validar tamanho e SHA-256 publicados em manifesto confiável;
4. verificar assinatura digital/código assinado quando a cadeia de distribuição estiver definida;
5. rejeitar downgrade, asset sem correspondência, checksum ausente/incorreto ou assinatura inválida;
6. informar quando não existe asset para a plataforma.

Checksum detecta corrupção, mas não autentica o publicador se o próprio manifesto puder ser substituído. A arquitetura final deve definir autenticação do manifesto (por exemplo, assinatura de release) e política de chaves/rotação antes de habilitar instalação automática assistida.

### 3.3 Instalação segura

- Download para staging, sem sobrescrever a instalação ativa.
- Verificar assinatura e hash antes de executar o instalador.
- Solicitar confirmação explícita, exibindo versão, origem, plataforma e tamanho.
- Preferir instalador/atualizador assinado e mecanismo apropriado ao SO.
- Preservar configurações, biblioteca e saves; nunca apagar dados do usuário.
- Criar backup/rollback ou usar instalação atômica quando suportado.
- Não executar script remoto ou código obtido de branch.
- Em falha, manter a versão anterior funcional e registrar diagnóstico.
- Usar permissões mínimas; não solicitar elevação administrativa sem necessidade explicada.

### 3.4 Privacidade e rede

- Verificação automática desativada por padrão.
- Informar frequência, endpoint e dados transmitidos.
- Enviar somente requisição pública de consulta à release; não transmitir ROMs, BIOS, caminhos locais, nomes de jogos, saves ou telemetria pessoal.
- Cachear a última verificação e aplicar intervalo mínimo; não consultar GitHub em cada inicialização.
- Timeout e falha de rede não podem bloquear inicialização, gameplay, CLI ou GUI.
- Permitir desativar completamente toda comunicação de atualização.
- Logs registram resultado e versão, sem tokens ou dados privados.
- Não exigir login/token GitHub para consultar releases públicas.

## 4. Arquitetura e limites

O updater pertence ao host/distribuição, não ao backend de emulação. Não pode avançar ou pausar tempo virtual, modificar estado da máquina, baixar ROM/BIOS ou interferir em frame pacing, áudio e input.

A verificação é uma operação assíncrona do host. Downloads e instalação ocorrem por solicitação explícita e fora do caminho de gameplay. A CLI poderá futuramente expor comandos equivalentes update check e update download, sem instalação silenciosa, respeitando o contrato da CLI.

## 5. Critérios de aceite

- Licença MIT integral e offline, com copyright exato da distribuição.
- Avisos/licenças de terceiros completos para dependências incluídas no build.
- Links para repositório, README, docs V2, roadmap, changelog, releases e suporte.
- Nenhum link para manual inexistente; manual de usuário publicado antes do primeiro release V2.
- Versão/build/commit identificados com fallback “não disponível”.
- Atualização manual disponível; automática opcional e desabilitada por padrão.
- Só releases oficiais e assets compatíveis; checksum e assinatura verificados segundo política publicada.
- Confirmação antes de instalar; rollback/proteção de dados.
- Falha de rede ou updater não bloqueia o emulador.
- Nenhuma comunicação de atualização transmite ROMs, BIOS, saves ou caminhos locais.
- Testes de versões iguais, novas, antigas, prerelease, plataforma incompatível, checksum inválido, assinatura inválida, timeout, offline e rollback.

## 6. Gate e estado

Antes de R5, apenas especificação, pesquisa de distribuição/licenças, inventário de documentos e desenho de UX são permitidos. Não implementar updater, downloader, verificação de assinatura ou código de produção V2 antes da aprovação R5.

O arquivo raiz LICENSE foi inspecionado no branch main em 2026-11-30 e contém MIT License. A confirmação de licença de cada dependência e dos assets da distribuição é uma tarefa separada de release engineering.

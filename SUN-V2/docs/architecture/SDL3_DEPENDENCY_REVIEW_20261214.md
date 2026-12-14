# SDL3 — auditoria de dependência e compatibilidade

**Data:** 14/12/2026  
**Baseline auditada:** `main` em `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`  
**Estado:** AUDITORIA DE VERSÕES CONCLUÍDA; SDL3 NÃO ADOTADO NO WORKSPACE V2; GATE DE INPUT NÃO EXECUTADO.

## 1. Escopo e regra de independência

Esta auditoria avalia versões públicas do SDL3 e dos bindings Rust para orientar uma futura integração de gamepads no host SUN V2. Ela não autoriza implementação de input, não altera a arquitetura temporal e não promove código V1 para V2.

A única linha ativa é `SUN-V2/`. Os caminhos V1 `native/`, `rust/`, `tests/` e `tools/` são referências históricas. Não copiar nem adicionar dependências de path desses diretórios. Qualquer integração futura deve ser implementada e testada independentemente dentro de `SUN-V2/`.

Na baseline consultada, `SUN-V2/Cargo.toml` e `SUN-V2/Cargo.lock` não declaram SDL3, `sdl3` ou `sdl3-sys`. Não existe ainda um crate de input SDL3 ativo no workspace V2.

## 2. Versões verificadas

| Componente | Versão observada em 14/12/2026 | Evidência e avaliação |
|---|---:|---|
| SDL nativo | **3.4.22** | Release estável de correções, publicado em 01/12/2026. O pacote oficial Windows x64 é `SDL3-3.4.22-win32-x64.zip`; SHA-256 oficial: `274a51d063f1e66dc4a529af80e52e5f9de382be3f045b84f0560d76b277f417`. |
| Binding Rust de alto nível `sdl3` | **0.23.0** | Publicado em 28/11/2026. O projeto declara que a migração SDL3 continua em andamento, com funcionalidades ausentes e bugs esperados. A página consultada reportava cobertura documental de 32,96%. |
| Binding Rust de baixo nível `sdl3-sys` | **0.7.4 + SDL 3.4.22** | A versão mais recente exibida pelo docs.rs cobre headers/APIs SDL de 3.2.0 até 3.4.22, alinhada à release nativa 3.4.22. |

### Fontes primárias

- SDL releases: https://github.com/libsdl-org/SDL/releases
- Pacote oficial Windows x64 e SHA-256: https://github.com/libsdl-org/SDL/releases/tag/release-3.4.22
- Binding Rust de alto nível: https://docs.rs/crate/sdl3/0.23.0
- Binding Rust de baixo nível: https://docs.rs/crate/sdl3-sys/0.7.4%2BSDL-3.4.22

## 3. Interpretação técnica

**FACT — SDL nativo:** 3.4.22 é a release estável mais recente encontrada. Ela contém correções no caminho Windows, incluindo swap chain de janelas minimizadas via GPU API, resolução de framebuffer Vulkan, escala DPI, IME e eventos de texto, além de atualizações de suporte a controles.

**FACT — binding de alto nível:** `sdl3 0.23.0` é a release mais recente encontrada, mas o próprio projeto declara a migração em andamento. A versão do wrapper, isoladamente, não demonstra cobertura completa da API SDL3.

**FACT — binding de baixo nível:** `sdl3-sys 0.7.4+SDL-3.4.22` é gerado para SDL 3.4.22, sem a defasagem de headers/API descrita na versão anterior. O crate `sdl3 0.23.0` declara dependência `sdl3-sys ^0.7.1`, faixa semver que admite 0.7.4; isso não substitui a validação do conjunto de APIs efetivamente utilizado nem a inspeção do grafo resolvido.

**INFERENCE:** a atualização dos bindings remove a defasagem de headers/API em relação ao SDL nativo 3.4.22, mas não prova que o wrapper de alto nível exponha todo o subconjunto necessário ao SUN nem que o runtime e o processo de distribuição estejam validados. A compatibilidade deve ser verificada para cada API realmente utilizada.

## 4. Decisão para SUN V2

1. **Não adicionar agora** `sdl3` ou `sdl3-sys` ao workspace. O host/input V2 ainda não chegou ao gate de integração SDL3; a atualização dos bindings não antecipa esse gate nem autoriza implementação.
2. **Versão nativa candidata:** SDL 3.4.22 para Windows x64, com pacote oficial e SHA-256 fixado no futuro mecanismo de provisionamento. Não versionar DLLs ou outros binários do SDL no repositório.
3. **Bindings Rust:** `sdl3-sys 0.7.4+SDL-3.4.22` é candidato alinhado à versão nativa. `sdl3 0.23.0` continua com migração em andamento; antes de adotá-lo, resolver e registrar o grafo real de dependências e demonstrar por spike/testes que o subconjunto de APIs requerido está coberto. Não presumir cobertura.
4. **Alternativa FFI direto:** permanece possível, mas exige decisão explícita e implementação V2 independente, com assinaturas C verificadas contra os headers da versão fixada, ownership/lifecycle documentados e testes próprios. Não copiar o backend V1 nem seus caminhos de carregamento.
5. A escolha entre wrapper Rust e FFI direto deve considerar superfície de API realmente necessária, segurança de memória, dependências transitivas, build Windows x64, distribuição do runtime e facilidade de testar hotplug/dispositivos.

## 5. Gate mínimo para adoção futura

Antes de adicionar dependência ou código de produção:

- Inventariar somente as APIs necessárias ao input de gamepads; distinguir Gamepad API de Joystick API e registrar quais capacidades são realmente exigidas.
- Confirmar assinatura, disponibilidade e versão mínima de cada símbolo nos headers SDL fixados.
- Definir ownership de handles, fechamento em erro, shutdown, inicialização única e thread de polling/eventos.
- Definir o tratamento de conexão/desconexão, identidade de sessão e identidade persistente. Não promover GUID, VID/PID, nome ou índice de enumeração isolados a identidade física persistente.
- Manter coleta de input na fronteira do host; entregar snapshots coarse-grained. SDL, timestamps de host, polling, eventos de SO e dispositivos físicos não podem avançar CHRONOS nem alterar ciclos, causalidade ou Scheduler.
- Validar no Windows x64 com a toolchain Rust aprovada no momento da integração: instalação do runtime por URL oficial e SHA-256; resolução/carregamento; versão reportada; inicialização; enumeração sem controle conectado; lifecycle/shutdown; falhas e desconexão; testes automatizados de mapeamento.
- Usar dispositivo virtual ou fixture determinística quando a API e o ambiente de CI permitirem. Ausência de hardware físico não deve ser disfarçada como teste físico PASS.
- Registrar dependências transitivas, licenças, MSRV, features habilitadas, estratégia de distribuição e impacto no tamanho/instalação.
- Executar fmt, Clippy, testes do input runtime e build/test Windows x64 aplicáveis; vincular todos os resultados ao HEAD exato da PR.

## 6. Estado e conclusão

- SDL nativo 3.4.22: **CANDIDATO RECOMENDADO** para futura integração Windows x64.
- `sdl3` 0.23.0: **NÃO ADOTADO**; migração ainda em andamento.
- `sdl3-sys` 0.7.4+SDL-3.4.22: **ALINHADO À VERSÃO NATIVA 3.4.22**.
- Dependência SDL3 no workspace SUN V2: **AUSENTE — CORRETO PARA O ESTADO ATUAL**.
- Integração de input SDL3 V2: **NOT RUN / NÃO AUTORIZADA POR ESTA AUDITORIA**.
- A auditoria de versões está concluída, mas o gate de API, arquitetura, implementação e validação continua pendente. A prioridade de produto e a sequência SMS-first não mudam.

Esta decisão deve ser reavaliada quando houver nova release de `sdl3-sys`, mudança relevante no estado de migração de `sdl3`, ou chegada do host/input V2 ao gate correspondente.

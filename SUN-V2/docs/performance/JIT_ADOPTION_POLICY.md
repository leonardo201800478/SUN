# SUN V2 — política de avaliação e adoção de JIT

**Estado:** política aprovada pelo responsável em 2026-12-01
**Plataforma de aceitação:** Windows x64
**Baseline:** interpretador Z80 Rust otimizado do SUN V2

## 1. Objetivo

Decidir com evidência se a tradução dinâmica de blocos Z80 para código nativo oferece ganho líquido suficiente para justificar sua complexidade, sem reduzir fidelidade, determinismo ou compatibilidade.

O JIT é uma otimização subordinada à correção do emulador. Não é um objetivo independente nem requisito para concluir a máquina SMS.

## 2. Critérios econômicos

O ganho é medido contra o interpretador Rust otimizado, no mesmo commit-base, workload, estado inicial, perfil de máquina e sequência de entradas.

| Ganho líquido reproduzível | Esforço/risco | Decisão |
|---|---|---|
| >30% | Mesmo com esforço moderado, desde que arquitetura/manutenção sejam sustentáveis | Candidato forte à adoção, sujeito aos gates de acurácia |
| Até 10% | Implementação rápida, simples, baixo risco e baixa manutenção | Pode prosseguir; adoção padrão ainda depende dos gates de acurácia |
| 10–30% | Qualquer | Avaliação caso a caso; justificar custo total e benefício no gameplay |
| Qualquer ganho | Risco temporal, incompatibilidade, fallback inseguro ou regressão | Rejeitar ou manter experimental |

O ganho deve ser líquido e medido no workload completo, não apenas no trecho compilado. Reportar separadamente cold-start, custo de compilação, warm-up, throughput aquecido, memória/cache e p50/p95/p99. Se o JIT for usado somente em uma fração da carga, reportar também o ganho total da máquina.

## 3. Plataforma

- Testes de runtime, diferenciais, compatibilidade, regressão e benchmarks executáveis: Windows x64/MSVC.
- Linux não faz parte da matriz futura de testes nem dos critérios de aceite.
- Resultados Linux anteriores são históricos e não serão repetidos como gate.
- Benchmarks hospedados são úteis para regressão relativa; decisão final de performance deve considerar ambiente Windows x64 representativo do usuário.

## 4. Arquitetura e isolamento

- Backend V2 permanece Rust; GUI/host não executa instruções nem controla ciclos.
- O protótipo LLVM ORC C++ da V1/legado é evidência de pesquisa, não implementação reutilizável automaticamente.
- Não adicionar dependências de path, fontes ou ABI da V1 ao workspace V2.
- Qualquer binding/FFI LLVM, distribuição de runtime, versão de LLVM, toolchain MSVC e estratégia de fallback requerem avaliação explícita e proveniência.
- O JIT não pode substituir CHRONOS, o barramento ou o ownership dos dispositivos.
- Não compilar através de fronteiras causais que exijam observação de barramento, I/O, IRQ/NMI, HALT, WAIT ou side exit.
- Blocos precisam ter limites explícitos; código executável modificado exige invalidação correta.
- O interpretador continua disponível como fallback e referência diferencial.

## 5. Gates de acurácia para tornar-se padrão

Antes de qualquer adoção por padrão, o candidato precisa demonstrar:

1. Equivalência de estado arquitetural e efeitos observáveis com o interpretador no subconjunto suportado.
2. Comparação diferencial independente com vetores determinísticos, incluindo flags, PC, registradores, interrupções e estados de bloqueio.
3. Preservação da causalidade temporal sob CHRONOS, sem agrupar efeitos que precisem ser observados entre instruções.
4. Side exits corretos para memória, I/O, instruções não suportadas, WAIT, IRQ/NMI, HALT e demais fronteiras aplicáveis.
5. Invalidação de blocos quando a região de código executável for modificada, incluindo mappers/bancos quando aplicável.
6. Snapshot/restore/replay sem perder cache identity/generation ou reexecutar efeitos já committed; alternativamente, cache descartável e reconstruível com semântica documentada.
7. Fallback seguro ao interpretador sem avanço parcial duplicado nem perda de estado.
8. Nenhuma regressão de compatibilidade, determinismo ou frame pacing na máquina SMS integrada.
9. CI e benchmarks vinculados ao SHA exato em Windows x64.

A aprovação de um smoke test de LLVM, isoladamente, não satisfaz nenhum gate de equivalência completa nem prova ganho de desempenho.

## 6. Sequência de trabalho

1. Concluir a baseline semântica/temporal do interpretador V2 e a integração incremental Z80/CHRONOS.
2. Construir workload de referência representativo e medir o interpretador otimizado em Windows x64.
3. Fazer profiling do runtime integrado e identificar o gargalo dominante; não presumir que decode/dispatch Z80 seja o limitante.
4. Se decode/dispatch for gargalo e houver benefício plausível, avaliar primeiro uma otimização de metadados pré-decodificados/cache bounded (não JIT), com invalidação e fallback seguros. Essa opção só será adotada se o perfil justificar e não criar um segundo caminho temporal.
5. Somente se a CPU continuar sendo gargalo material, definir uma fatia JIT pequena, isolada e opt-in, com contrato de estado e limites causais explícitos.
6. Executar testes diferenciais antes de ampliar o subconjunto de opcodes.
7. Medir ganho líquido, custo de compilação, memória e estabilidade.
8. Aplicar os critérios econômicos da seção 2.
9. Tornar padrão somente após todos os gates de acurácia da seção 5.

### Relação com a proposta histórica F2/F3

A issue legada #1255 propôs F2 (cache de metadados pré-decodificados, sem geração de código nativo) antes de F3/JIT, com F3 condicionado a profiling que confirmasse gargalo de CPU. A proposta referia-se a caminhos V1 (`native/` e `rust/runtime/`) e não é uma task-spec de implementação V2 nem autoriza copiar código. A V2 adota somente a lição de engenharia: medir o gargalo e preferir uma otimização mais simples quando ela resolver o problema; qualquer cache V2 precisará de contrato e validação próprios.

Se a baseline ainda não representar uma máquina SMS integrada, o resultado deve ser rotulado como microbenchmark ou benchmark de subsistema, nunca como ganho de performance do emulador completo.

## 7. Estado inicial em 2026-12-01

- O protótipo legado PR #51 validou apenas a intenção/infraestrutura ORC; a execução Windows observada falhou na configuração CMake porque `LLVMConfig.cmake` não foi encontrado. Build e smoke test foram SKIPPED.
- A branch da PR #71 contém um tradutor experimental limitado a NOP, LD r,n, LD r,r sem (HL) e HALT. Não há evidência recuperada de execução Windows aprovada, equivalência diferencial completa, integração com máquina SMS, cache/invalidação ou benchmark.
- Esse protótipo não foi integrado ao workspace V2 e não deve ser tratado como baseline de desempenho.
- A fatia Z80 V2 ainda é mínima (M1, NOP, LD A,n e LD (HL),A, conforme o estado operacional). Ainda não existe workload de máquina SMS integrada apto a medir ganho global de JIT.
- **Decisão atual:** JIT V2 não iniciado; interpretador continua sendo a direção de execução. Primeiro concluir baseline e medir.

## 8. Registro de decisão

Cada avaliação deve registrar: ID da tarefa, branch/PR, SHA do interpretador, SHA do JIT, LLVM/toolchain/MSVC, CPU/Windows, workload/hash, warm-up, amostras, p50/p95/p99, cold-start, compilação, memória, digest/estado final, diferenças, regressões, conclusão e limitações.

Estados permitidos: `PASS`, `FAIL`, `BLOCKED`, `NOT RUN`, `DEFERRED`. Não promover `SKIPPED` ou ausência de log a `PASS`.

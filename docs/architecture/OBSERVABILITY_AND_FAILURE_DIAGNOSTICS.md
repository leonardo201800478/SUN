# SUN V2 — política de observabilidade e diagnóstico de falhas

- **Status:** diretriz de arquitetura aprovada pelo responsável; detalhes de implementação ainda sujeitos a testes e revisão.
- **Data:** 2026-12-01.
- **Issue:** [#1412 — observabilidade RAM-first e crash reporting sem logging contínuo](https://github.com/leonardo201800478/SUN/issues/1412).
- **Escopo:** backend Rust V2, worker da máquina SMS, host desktop e HUD.
- **Isolamento:** aplica-se somente ao workspace SUN V2 na raiz do repositório. Não cria dependência nem autoriza port automático de código V1.

## 1. Decisão central

O SUN V2 não deve escrever logs continuamente durante a emulação. O diagnóstico essencial permanece em um buffer limitado na RAM e só é persistido em um momento de fronteira: falha fatal ou encerramento ordenado da sessão.

A política é:

1. **Durante a emulação:** nenhum I/O de diagnóstico em disco, flush periódico ou serialização contínua.
2. **Em RAM:** preservar eventos selecionados e relevantes, em armazenamento pré-alocado e limitado.
3. **Em falha fatal:** parar a máquina, preservar o contexto disponível e solicitar uma única gravação de relatório no host.
4. **No encerramento normal:** depois de parar ordenadamente a máquina, gravar no máximo um relatório final compacto se houver eventos diagnósticos relevantes.
5. **Sem eventos relevantes:** não criar arquivo vazio ou relatório sem conteúdo útil.
6. **Exportação detalhada:** continua sendo uma ação explícita do usuário; não é habilitada automaticamente pela política essencial.

A gravação em disco nunca é executada pelo caminho crítico de CPU, barramento, CHRONOS, VDP ou PSG.

## 2. Distinção entre execução, diagnóstico e persistência

| Camada | Responsabilidade | Política |
|---|---|---|
| Máquina emulada | CPU, barramento, dispositivos e estado temporal | Não conhece filesystem, writer ou HUD |
| Trace essencial | Evidência curta de eventos relevantes | RAM-only durante a sessão |
| Registro de falha | Causa e contexto estruturado do incidente | Imutável após captura |
| Host/persistência | Formatar e gravar o relatório | Somente em falha ou shutdown ordenado |
| HUD | Apresentar o erro ao usuário | Notificação coarse-grained |
| Debug detalhado | Instrumentação temporária por subsistema | Opt-in explícito, separado do trace essencial |

O frontend não controla a captura de eventos de hardware nem a temporização. O backend não chama Slint nem realiza I/O de disco.

## 3. Trace essencial RAM-only

### 3.1 Requisitos do buffer

- Capacidade fixa e limite superior documentado; o tamanho concreto será selecionado por benchmark, não copiado automaticamente da V1.
- Memória alocada na inicialização da sessão, nunca por evento.
- Escrita de produtor único, preferencialmente com propriedade do worker que executa a máquina; evitar mutex e contenção no hot path.
- Política de buffer cheio explícita. A opção inicial candidata é sobrescrever o evento mais antigo e incrementar um contador monotônico de perdas.
- Leitura/exportação por snapshot limitado em fronteira de lifecycle, depois de pausar/parar a máquina, ou por protocolo que não bloqueie o produtor.
- Buffer diagnóstico separado do estado funcional e dos Save States. Não participa de snapshot/restore nem de replay como estado de hardware.
- Nenhuma escrita de arquivo, serialização, formatação de texto, backtrace, alocação dinâmica, chamada de GUI ou espera por lock durante a captura.

### 3.2 Conteúdo dos eventos

Registrar apenas eventos de valor diagnóstico, conforme os subsistemas forem integrados:

- falhas tipadas e violações de invariantes;
- fronteiras selecionadas de CPU: PC, opcode/prefixo e estado mínimo necessário, quando disponível;
- operações de barramento, endereço, identificador de transação, WAIT e resultado de commit, quando disponíveis;
- transições efetivas de IRQ/NMI/acknowledge;
- checkpoints causais e estados de worker relevantes para reconstruir a última sequência;
- contadores de perda e metadados de versão/build.

Não registrar por padrão cada instrução, M1, T-state, escrita de registrador ou evento de scanline. O trace detalhado desses eventos é um modo separado, ativado explicitamente e limitado.

### 3.3 Ordem e tempo

O número de sequência do buffer representa a ordem de captura diagnóstica, não uma precedência física entre eventos simultâneos. Não usar ordem de inserção do trace para inferir causalidade de hardware.

Um timestamp virtual só poderá ser incluído quando houver uma representação já definida e estável no contrato CHRONOS aplicável. Não congelar a codificação temporal do SUN V2 por causa do logger. Tempo de parede do host, se necessário para metadados do arquivo, nunca será tratado como tempo da máquina.

## 4. Taxonomia de falhas

A implementação deve distinguir pelo menos:

- **EmulationFault:** erro tipado e determinístico detectado pelo core, como uma violação de contrato ou operação impossível.
- **Unsupported:** configuração, mapper ou recurso não suportado; não equivale automaticamente a defeito do core.
- **Unimplemented:** comportamento ainda não implementado; registrar sem classificá-lo automaticamente como opcode inválido.
- **Unknown:** sem evidência suficiente para classificação.
- **Invalid:** entrada ou estado inválido segundo contrato explícito.
- **InvariantViolation:** estado interno contradiz uma invariante comprovada.
- **HostFailure:** falha do host, worker, renderer, dispositivo de áudio ou integração SO; não atribuir automaticamente ao hardware emulado.
- **Rust panic:** falha de execução do processo/worker, distinta de um erro tipado de emulação.

No Z80, opcode não documentado ou comportamento dependente do perfil não pode ser chamado de inválido apenas por não estar implementado. A classificação exige evidência do perfil SMS e do comportamento em questão.

## 5. Tratamento de falha fatal

1. A máquina emulada é interrompida.
2. O worker não solicita novos grants nem realiza novos commits depois do corte fatal estabelecido pelo contrato de integração.
3. O backend congela um registro de falha com os campos disponíveis e preserva o trace RAM.
4. O host recebe um evento coarse-grained de falha.
5. A HUD informa categoria, subsistema e estágio/função identificável, sem despejar detalhes excessivos na tela.
6. O host grava um único relatório limitado, fora do hot path.
7. O desktop permanece disponível para consulta, exportação ou reinício sempre que a falha estiver restrita à máquina emulada e o processo host continuar íntegro.

Não presumir que existe snapshot consistente da máquina quando a falha ocorreu em meio a uma transação ou corte causal ambíguo. Nessa situação, registrar o trace e declarar o limite; não produzir um snapshot enganoso.

## 6. Panic do Rust e falhas de processo

O relatório de uma falha tipada do core é o caminho prioritário e determinístico. Para panic:

- Não instalar um panic hook global que faça I/O ou tente serializar a máquina.
- Preservar o hook padrão do Rust.
- Em builds com `panic=unwind`, pode-se avaliar um limite superior no worker que capture o término por panic, marque a máquina como encerrada/poisoned e transfira apenas o buffer diagnóstico para o host. Isso não é recuperação da máquina: o worker não retoma e nenhum estado parcialmente mutado é reutilizado.
- O limite de panic só poderá ser adotado depois de demonstrar que o teardown e a extração do buffer são seguros; não envolver cada instrução nem cada dispositivo em `catch_unwind`.
- Em `panic=abort`, abort do processo ou corrupção que impeça execução segura do host, código Rust comum não pode garantir a gravação final. Um mecanismo de dump do sistema operacional é uma possibilidade futura e separada, não uma garantia desta política.
- Não capturar ROM, RAM, VRAM, SRAM, payloads, caminhos pessoais ou backtrace detalhado por padrão.

## 7. Persistência no encerramento

No encerramento normal:

1. o host solicita a parada ordenada da máquina;
2. o worker conclui o lifecycle permitido e entrega o buffer/relatório final;
3. o host filtra e formata apenas os eventos selecionados;
4. o host faz uma gravação final limitada;
5. o processo encerra.

Não há flush periódico, arquivo aberto durante a emulação, snapshot automático da máquina ou gravação repetida por frame. Se a sessão não produziu evento diagnóstico relevante, nenhum arquivo de diagnóstico é criado.

Em falha fatal, a persistência ocorre uma vez após a parada da máquina. O encerramento posterior não duplica o mesmo incidente.

Os limites de tamanho, retenção e deduplicação de relatórios serão definidos antes da implementação do writer. Falhas de disco devem ser tratadas como falhas de persistência, sem tentar reiniciar a máquina ou alterar seu estado.

## 8. Privacidade e coleta detalhada

- Não registrar conteúdo da ROM/BIOS, memória de jogo, SRAM, VRAM, payloads arbitrários ou dados pessoais.
- Evitar caminhos absolutos e nomes de usuário.
- Não incluir backtrace completo por padrão.
- Coleta detalhada deve exigir ação explícita, ter escopo/duração limitados e poder ser revogada.
- Revogar a coleta detalhada interrompe novas capturas detalhadas e descarta a fila de persistência correspondente; não limpa o trace essencial RAM-only.
- A existência do trace essencial não significa consentimento para upload ou compartilhamento.

## 9. Integração e limites atuais

Na baseline V2 consultada para esta diretriz, o workspace contém os crates de tempo, coordenador, Z80, barramento e bridge, mas ainda não possui a máquina SMS integrada nem o host desktop V2. Portanto:

- não adicionar logging nos crates atuais como efeito colateral desta documentação;
- não introduzir dependência de crates V1 `native/observability` ou `sega-observability`;
- não criar writer, UI ou reporter antes de existir o lifecycle de host/worker correspondente;
- a primeira implementação isolada deve ser a primitiva RAM-only, com evento de tamanho fixo e API de produtor único, após revisão do contrato e definição dos campos mínimos;
- a integração com CPU/barramento/CHRONOS ocorrerá somente em fronteiras de eventos já expostas pelos contratos, sem callbacks por instrução;
- integração com HUD e persistência ficará para a fase de host desktop V2.

A criação de um crate dedicado só será feita se a primitiva tiver consumidores reais suficientes e se o limite do crate for justificado; não criar abstração antecipada por conveniência.

## 10. Critérios de validação

### Testes funcionais

- capacidade fixa, wrap-around, overwrite/drop e contador de perdas;
- ordenação por sequência de captura;
- snapshot/export não destrutivo e limitado;
- buffer vazio não gera arquivo;
- fechamento normal gera no máximo uma gravação final;
- falha fatal gera no máximo um relatório por incidente;
- falha de persistência não altera estado da máquina;
- eventos essenciais não entram em Save States nem afetam replay.

### Determinismo e causalidade

- execução com trace essencial ligado e desligado produz estados e saídas digitais idênticos;
- captura não altera grants, deadlines, clocks, WAIT, IRQ/NMI, sample ou commit;
- nenhum commit ocorre depois do corte fatal;
- ordenação diagnóstica não é usada como autoridade temporal.

### Performance e I/O

- prova/teste de que não existe I/O enquanto a máquina está executando;
- nenhuma alocação ou formatação por evento no caminho de captura;
- benchmark A/B em Release com workload idêntico, medindo custo de CPU e memória;
- overhead medido, sem alegar custo zero por ausência de diferença estatística;
- validação Windows x64 no SHA exato; `SKIPPED` e `NOT RUN` não contam como `PASS`.

## 11. Relação com decisões e evidências anteriores

A V1 possui uma política diferente, registrada na ADR 0013: ring essencial em RAM, mas sem crash files automáticos para panics comuns e sem exportação automática no shutdown. Essa decisão permanece histórica e válida para o escopo V1.

A diretriz V2 aqui documentada registra uma decisão específica do responsável para a nova arquitetura: persistência pontual no crash/falha fatal e no encerramento normal, sem I/O contínuo. Isso não significa copiar o runtime V1.

Referências:

- [Issue #1412 — política V2](https://github.com/leonardo201800478/SUN/issues/1412)
- [V1 ADR 0013 — diagnóstico RAM-first](https://github.com/leonardo201800478/SUN/blob/main/docs/adr/0013-no-automatic-runtime-crash-files.md)
- [V1 issue #1103 — crash diagnostics e coleta opt-in](https://github.com/leonardo201800478/SUN/issues/1103)
- [V1 issue #1110 — trace essencial RAM-only](https://github.com/leonardo201800478/SUN/issues/1110)
- [V1 issue #1108 — estabilização desktop e diagnóstico RAM-first](https://github.com/leonardo201800478/SUN/issues/1108)

## 12. Próximas fatias

1. **OBS-01 — RAM ring primitive:** definir evento fixo, capacidade bounded, produtor único, overwrite/drop e testes unitários sem dependência de host.
2. **OBS-02 — fault boundary:** integrar captura tipada e parada fail-stop ao worker da máquina SMS quando o worker existir.
3. **OBS-03 — host persistence:** gravar uma única vez no crash/falha fatal e no shutdown normal; aplicar limites e retenção.
4. **OBS-04 — HUD:** apresentar categoria, subsistema, estágio/função e ação de exportação/reinício.
5. **OBS-05 — hardening:** validar panic unwind/abort, privacidade, determinismo, I/O e benchmark A/B Windows x64.

### Estado do primeiro incremento

A PR draft #1413 contém uma implementação inicial de OBS-01 em `crates/observability`:

- `DiagnosticRing<N>` usa armazenamento inline de capacidade fixa e produtor único;
- o payload é composto apenas por enums e campos numéricos de tamanho fixo, sem strings, payload arbitrário ou timestamp;
- buffer cheio sobrescreve o evento mais antigo e incrementa contador saturante;
- cópia dos eventos mais recentes é feita para slice fornecido pelo chamador, sem alocação;
- testes unitários cobrem buffer vazio, sequência, overwrite, saída menor, wrap-around, cópia não destrutiva e rejeição de capacidade zero.

No SHA `a918279520bc4186abc3338f70126db2cf05e0cf`, o CI Windows x64 #46701689576 concluiu com PASS para `cargo fmt`, Clippy, testes do workspace e build Release, além de isolamento V1, tooling PowerShell e higiene documental. O primeiro run #46701467057 falhou apenas em `cargo fmt --check`; a formatação foi corrigida antes do SHA validado. A PR continua aberta em draft e não foi mergeada. A revisão arquitetural final da PR permanece separada da validação automatizada. A primitiva não está conectada ao worker, CPU, CHRONOS, HUD ou persistência.

Nenhuma dessas fatias autoriza alterar semântica de hardware, temporização, CHRONOS, barramento ou estado funcional da máquina.


## Addendum — Host operational summaries (2026-12-29)

The original no-filesystem-I/O rule remains unchanged for the diagnostic event ring and all emulation paths. The project owner has approved one narrowly scoped exception for aggregate operational metrics, recorded in [ADR-0013](../decisions/ADR-0013-host-operational-telemetry.md).

- The desktop host may enqueue one aggregate summary at the configured interval (default 1 second; minimum 100 ms).
- A dedicated host writer thread owns console/file I/O through a bounded queue. The UI thread only performs a non-blocking enqueue.
- No emulation worker, CHRONOS, Z80, bus, memory, VDP, PSG or DSP path writes to disk or console.
- No per-instruction, per-T-state, per-transaction or per-scanline log records are permitted.
- The operational log is separate from the bounded RAM diagnostic ring. The ring remains timestamp-free and formatting-free.
- A host wall-clock timestamp labels each operational summary; it never controls or represents virtual CHRONOS time.
- The operational writer reports dropped summaries when its bounded queue is saturated, including any final drop count at orderly shutdown, and drains accepted records before exit.
- Profiling recorder state remains outside hardware snapshots and replay. DEEP prefix-family tracking is invalidated on restore; the first post-restore family attribution is omitted rather than inferred.
- Audio endpoint-written frame counts mean successful writes into the host endpoint buffer, not confirmed physical playback.

This exception does not authorize continuous event logging, synchronous host I/O in the machine worker, or filesystem access from hardware subsystems.

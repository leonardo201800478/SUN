# SUN V2 — Matriz consolidada de precondições para R5

**Data:** 2026-12-14
**Estado:** CRITÉRIOS TÉCNICOS VIGENTES; O STATUS “R5 NÃO APROVADO” REGISTRA A SITUAÇÃO NA DATA DESTA MATRIZ E FOI SUPERSEDIDO PELO CLOSEOUT R5 DE 14/12/2026
**Baseline documental anterior à PR #1697:** main em `4eb1c6ffa0a1e99ca3aeb0975477550bd3009436` (merge #1698).
**Contratos normativos:** R1 v0.3.22 e R2 v0.3.22 aprovados; R3 aprovado com limitações aceitas.
**Regra de produção:** nenhuma implementação de produção CHRONOS/V2 antes da aprovação formal de R5.

## 1. Objetivo e regras de interpretação

Esta matriz transforma limitações e lacunas identificadas na revisão R4 em critérios verificáveis para a arquitetura R5 e para a implementação/habilitação posterior de cada operação. Seus critérios técnicos continuam vigentes; o status atual da decisão R5 e a autorização condicional de produção estão registrados em `R5_CLOSEOUT_20261214.md`. A matriz não altera R1/R2/R3 nem habilita operações.

A matriz distingue:
- **Violação contratual:** divergência do candidato perante uma garantia normativa já aprovada. Não pode ser renomeada como limitação aceita sem correção ou bloqueio explícito da operação.
- **Limitação candidate-local:** ausência de integração ou representação no protótipo atual, sem alegação de que a máquina SMS integrada já suporta a operação.
- **UNKNOWN:** evidência insuficiente para determinar semântica software-visível. Não inferir valor, ordem, fase ou ausência.
- **NOT RUN / SKIPPED:** execução não realizada; nunca é PASS.
- **BlockUnresolved:** operação/perfil que dependa de semântica determinística não estabelecida não pode ser admitido como suportado. O bloqueio é local à operação/perfil; não deve desconectar operações já caracterizadas.

## 2. Política de validação

A validação admitida para esta matriz usa:
1. contratos normativos R1/R2/R3;
2. documentação técnica pública aplicável ao perfil;
3. comparação reproduzível com emuladores de referência de alta acurácia, com versão, commit, configuração, ROM SHA-256 e executável SHA-256 fixados;
4. testes diferenciais, probes adversariais, propriedades, traces e artefatos brutos.

**Não são critérios:** consoles físicos, medições elétricas, captura de sinais em hardware real ou comparação de comportamento em placas físicas. Qualquer referência histórica a esse tipo de evidência é excluída da base de aprovação.

## 3. Matriz de precondições

### BUS-A01 — Prefixo ordenado de SAMPLE/COMMIT

- **Descrição:** o ledger candidato permite aceitar marcador posterior antes do primeiro marcador pendente; snapshot/restore preserva essa sequência fora de ordem.
- **Origem:** R1 §16.7(4), §7.3/§7.4; `R4_BUS_TRANSACTION_ADVERSARIAL_AUDIT_20261213.md`; probes PR #1690, HEAD `261aa8e0ab16d9b2e2031c44cad6bde8cec3ee61`, CI #49194820141.
- **Risco:** retomada pode executar um marco posterior antes de um marco causalmente anterior; snapshot perpetua a quebra de prefixo.
- **Bloqueio:** qualquer transação com mais de um marcador SAMPLE ou COMMIT permanece não suportada pelo adapter enquanto a ordem não for aplicada e validada. Operações com um único marcador não são bloqueadas por este achado isoladamente.
- **BlockUnresolved:** rejeitar admissão/execução de descritor multi-marker sem garantia de prefixo; não executar closure de dispositivo para marcador posterior.
- **Critério objetivo:** cada stream SAMPLE e COMMIT só aceita o primeiro marcador ainda pendente; retries idênticos de marcador já aplicado retornam o registro existente; descritor/snapshot inválido não muta estado.
- **Teste de aceitação:** marcador 1 antes de 0 para SAMPLE e COMMIT deve ser rejeitado sem closure/efeito; controle 0→1 deve passar; repetir com snapshot/restore entre 0 e 1; validar retry idêntico de 0 e ausência de efeito duplicado.
- **Evidência de encerramento:** testes unitários e adversariais no SHA exato; CI Linux/Windows quando aplicável; artefato de trace/estado antes/depois com digest.
- **Dependências:** BUS-A02, BUS-A04, BUS-A06 e R1 §16.7/§16.10.

**Estado auditado:** VIOLAÇÃO DO CANDIDATO CONFIRMADA; correção ainda não demonstrada. O probe PASS é reprodução do defeito, não conformidade.

### BUS-A02 — Atomicidade entre efeito do dispositivo e ledger

- **Descrição:** closures de SAMPLE/COMMIT podem alterar estado externo e falhar antes do registro correspondente no ledger; a atomicidade é obrigação do chamador.
- **Origem:** R1 §7.3, §16.7(3)/(7), §16.10; auditoria BUS-A02.
- **Risco:** estado do dispositivo e marcador divergem; retry pode duplicar subefeito.
- **Bloqueio:** transações com efeitos múltiplos ou closure que não prove all-or-nothing não podem ser consideradas suportadas.
- **BlockUnresolved:** bloquear o caminho de efeito se atomicidade não puder ser provada; não repetir closure após erro ambíguo.
- **Critério objetivo:** efeito indivisível em seção atômica; ou ledger explícito de subefeitos parciais/Fault com prefixo exato aplicado e sufixo pendente.
- **Teste de aceitação:** modelo descartável com duas partes e falha injetada entre elas; demonstrar rollback atômico ou preservação de Fault/partial ledger que impeça retry do prefixo aplicado.
- **Evidência de encerramento:** traces de estado do dispositivo e ledger no mesmo corte; retries e restore não duplicam subefeitos.
- **Dependências:** BUS-A01, BUS-A03, BUS-A05, BUS-A06.

**Estado auditado:** LIMITAÇÃO CANDIDATE-LOCAL; discriminante de falha parcial NOT RUN.

### BUS-A03 — Irreversibilidade por operação/marcador

- **Descrição:** o candidato acopla cancelamento à existência de commits e a uma flag transaction-wide; R1 exige fronteira de irreversibilidade específica da operação e do primeiro efeito irreversível.
- **Origem:** R1 §§7.3, 16.7(5), 16.7(6), 16.5; auditoria BUS-A03 e modelo R4-N02.
- **Risco:** cancelamento incorreto antes/depois de SAMPLE/COMMIT; confusão entre A(E) global e boundary local.
- **Bloqueio:** operação sem regra explícita de reversibilidade e fronteira não pode aceitar cancelamento ou commit especulativo.
- **BlockUnresolved:** bloquear operação/perfil cuja primeira fronteira irreversível não esteja caracterizada; nunca inferir que todo COMMIT é irreversível.
- **Critério objetivo:** descritor identifica efeitos reversíveis, fronteira irreversível e relação SAMPLE/COMMIT; cancelamento consulta decisão global A(E) e a boundary local antes de mutação.
- **Teste de aceitação:** SAMPLE reversível; COMMIT reversível; irreversibilidade coincidente com COMMIT; boundary estritamente posterior; cancelamento antes/no/depois de cada boundary, sem rollback indevido.
- **Evidência de encerramento:** diferencial R2/P-A/P-D aplicável e teste de integração do coordenador com ledger, com estado completo e sem mutação em rejeições.
- **Dependências:** BUS-A02, BUS-A08, N02, R1 §16.5/§16.7.

**Estado auditado:** LIMITAÇÃO CANDIDATE-LOCAL; semântica transaction-wide incompleta.

### BUS-A04 — Retry idempotente após terminalidade

- **Descrição:** adapter apaga o descritor/ledger ao concluir/cancelar e mantém apenas `terminal_through`; retry idêntico e descritor conflitante recebem `TransactionAlreadyTerminal`.
- **Origem:** R1 §§7.2, 7.3, 16.7(2)/(8); auditoria BUS-A04; probes PR #1690, HEAD `261aa8e0ab16d9b2e2031c44cad6bde8cec3ee61`, CI #49194820141.
- **Risco:** não devolver resultado terminal idempotente e não distinguir identidade idêntica de payload conflitante.
- **Bloqueio:** qualquer operação que dependa de retry idempotente no adapter permanece não suportada até que o resultado terminal e descritor sejam recuperáveis; o watermark isolado não satisfaz R1.
- **BlockUnresolved:** bloquear retry/re-admissão ambígua; não reinterpretar rejeição genérica como retry idempotente nem reaplicar efeitos.
- **Critério objetivo:** retry do mesmo ID/descritor retorna estado/resultado terminal previamente registrado; mesmo ID com descritor diferente retorna InvalidInput antes de mutação; efeitos não são repetidos; snapshot/restore preserva a distinção.
- **Teste de aceitação:** complete e cancel; retry idêntico e conflitante antes/depois de snapshot/restore; validar também transação pendente e falha/recovery separado.
- **Evidência de encerramento:** testes diferenciais com retorno/estado, comparação de snapshots e contagem de closures/efeitos; CI no SHA exato.
- **Dependências:** BUS-A01, BUS-A05, BUS-A06; R1 §§7.2/16.7.

**Estado auditado:** VIOLAÇÃO DO CANDIDATO CONFIRMADA; correção ainda não demonstrada.

### BUS-A05 — Falha e recuperação explícita no adapter

- **Descrição:** bus-core representa Failed, mas o adapter não expõe operação de fail/recover com identidade e retomada de marcos pendentes.
- **Origem:** R1 §§7.2–7.4, 16.7(7)/(8); auditoria BUS-A05.
- **Risco:** perda da semântica de partial effects e confusão entre retry idêntico e recuperação explícita.
- **Bloqueio:** operação que pode falhar após efeito parcial não pode ser suportada sem estado de falha e recuperação definida.
- **BlockUnresolved:** após erro ambíguo, manter operação bloqueada; não reexecutar requisição original como recuperação.
- **Critério objetivo:** falha registra erro, prefixo de efeitos aplicados e sufixo pendente; somente comando explícito do proprietário pode retomar sufixo.
- **Teste de aceitação:** falhar após marcador 0 com marcador 1 pendente; retry idêntico não recupera; comando distinto recupera somente marcador 1; snapshot/restore preserva o estado.
- **Evidência de encerramento:** trace do ledger e efeitos antes/depois, com exactly-once e atomicidade.
- **Dependências:** BUS-A01, BUS-A02, BUS-A04, BUS-A06.

**Estado auditado:** LIMITAÇÃO CANDIDATE-LOCAL; adapter fail/recover NOT IMPLEMENTED.

### BUS-A06 — Snapshot composto CPU + barramento + dispositivo + tempo

- **Descrição:** snapshot do adapter é ledger-local; não compõe CPU microsequence, VDP/PSG/mapper, CHRONOS participants/deadlines e estado de efeitos.
- **Origem:** R1 §§7.4, 16.10; R4-D/W09; auditoria BUS-A06.
- **Risco:** estado restaurado não corresponde a um corte causal único; perda ou duplicação de efeitos pendentes.
- **Bloqueio:** snapshot/restore de máquina SMS integrada permanece não suportado até existir composição validada.
- **BlockUnresolved:** para cortes sem representação completa, retornar UnsupportedSnapshot sem artefato e sem mutação; não alegar restore parcial como restore integral.
- **Critério objetivo:** snapshot versionado e perfilado contém CPU, bus ledger, WAIT/TW, dispositivos, IRQ/NMI, deadlines, gerações, replay identity/cursor e subefeitos no mesmo corte causal.
- **Teste de aceitação:** capturar antes/depois de SAMPLE/COMMIT e entre marcadores; comparar execução contínua com restaurada, incluindo outputs e efeitos; invalid restore falha atomicamente.
- **Evidência de encerramento:** traces byte-identical quando determinismo exigir, manifestos de snapshot, teste de compatibilidade e atomicidade.
- **Dependências:** BUS-A01..A05, BUS-A07, BUS-A08, W09, WAIT, INT acknowledge.

**Estado auditado:** FULL-MACHINE SNAPSHOT NOT IMPLEMENTED / BLOCKED; evidência candidate-local não promove suporte integral.

### BUS-A07 — Identidade de perfil/dispositivo e proveniência da boundary

- **Descrição:** descritor usa token opaco DeviceSpecific(u16), sem resolver destino/perfil e origem da evidência por registro tipado.
- **Origem:** R1 §§3, 7, 16; matriz SMS1 operation/device/profile; auditoria BUS-A07.
- **Risco:** token de uma operação/perfil ser reutilizado em outro dispositivo sem semântica demonstrada.
- **Bloqueio:** operação/perfil sem mapeamento explícito não pode herdar boundary de outro dispositivo.
- **BlockUnresolved:** bloquear o uso do token quando perfil, dispositivo, revisão ou evidência não coincidirem.
- **Critério objetivo:** boundary vinculada a identidade tipada do dispositivo, perfil/revisão, operação, evidência e versão do contrato.
- **Teste de aceitação:** descritores incompatíveis entre perfis/dispositivos são rejeitados; boundary UNKNOWN não admite commit.
- **Evidência de encerramento:** matriz operation × device × profile atualizada, testes de identidade/proveniência e manifestos.
- **Dependências:** N02, BUS-A03, PSG/VDP, mappers/periféricos.

**Estado auditado:** LIMITAÇÃO CANDIDATE-LOCAL; proveniência incompleta.

### BUS-A08 — A(E) global antes de mutação local

- **Descrição:** adapter.cancel não recebe instante nem participantes e não calcula A(E); a decisão pertence ao coordenador temporal global.
- **Origem:** R1 §§16.1, 16.5; R2/R3 A(E); auditoria BUS-A08.
- **Risco:** cancelamento local ocorrer sem admissão causal global.
- **Bloqueio:** cancelamento/substituição não pode mutar ledger sem decisão do proprietário temporal global.
- **BlockUnresolved:** quando A(E) não puder ser calculado com conjunto completo e conversões válidas, bloquear antes da mutação; não usar watermark local parcial.
- **Critério objetivo:** coordenador fornece decisão de admissão baseada em todos os participantes e conversões exatas; adapter só aplica mutação após decisão autorizada.
- **Teste de aceitação:** cancelamento antes/no/depois de A(E), participantes incompletos, conversões inválidas, watermark divergente e operações simultâneas; verificar atomicidade.
- **Evidência de encerramento:** diferencial com R2 e trace integrado coordenador/adapter.
- **Dependências:** W05, W06/W07, BUS-A03, BUS-A06.

**Estado auditado:** RESPONSABILIDADE EXTERNA AO ADAPTER; composição integrada NOT RUN.

### W05 — Deadlines, cancelamento, gerações e watermark

- **Descrição:** R3 FUP-01 permanece PARTIAL; a matriz documenta crosswalks diretos e parciais, mas não paridade universal de todos os métodos/estados.
- **Origem:** R3 FUP-01 traceability matrix; R2 T06/T15; W05.
- **Risco:** promover cobertura parcial a equivalência completa; usar claim candidate-local como claim lógico.
- **Bloqueio:** APIs/casos não cobertos por crosswalk direto permanecem limitados ao escopo testado.
- **BlockUnresolved:** tie/phase sem base comparável, status Failed não representado e claim candidate-local sem W não podem ser promovidos a fatos de hardware nem a equivalência R2.
- **Critério objetivo:** completar ou justificar cada caso aplicável por correspondência de estado/resultado/atomicidade, sem ampliar W05 para W08/W09.
- **Teste de aceitação:** R2→P-A e P-A→P-D para cada caso alegado; fixtures D=W, D<W, C<D, C=D, C>D, geração e fechamento de W.
- **Evidência de encerramento:** matriz atualizada, testes executáveis e corpora Linux/Windows byte-identical no SHA validado.
- **Dependências:** W06/W07, BUS-A08, snapshot/replay.

**Estado auditado:** PARTIAL; W05 não deve ser declarado integralmente fechado.

### W06 — Fase/ordem de eventos simultâneos

- **Descrição:** evidência software-visível suficiente para ordenar eventos simultâneos não foi estabelecida; metadados sintéticos não são evidência causal.
- **Origem:** R3 FUP-01; R1/R2 causal ordering; R4-B.
- **Risco:** precedência física inventada por ordem de inserção, enum ou prioridade de software.
- **Bloqueio:** perfil/operação que exija desempate não demonstrado.
- **BlockUnresolved:** empate não comutativo sem relação causal conhecida permanece Indeterminate/Blocked.
- **Critério objetivo:** usar apenas relação causal software-visível demonstrada por documentação e emuladores de referência; não inventar microfase.
- **Teste de aceitação:** permutações de inserção e comparação com R2; fixtures de comportamento comutativo/não comutativo.
- **Evidência de encerramento:** trace reproduzível e fonte/commit de cada referência; ou manter restrição explícita.
- **Dependências:** W05, W07, N02.

**Estado auditado:** UNKNOWN; nenhuma precedência inferida por ordem de inserção, enum ou metadado sintético.

### W07 — Relação causal B/C

- **Descrição:** relação entre eventos B/C permanece UNKNOWN/BLOCKED nos casos não comparáveis.
- **Origem:** R3 FUP-01; R1/R2 causal ordering; R4-B.
- **Risco:** impor ordem a eventos sem precedência observável demonstrada.
- **Bloqueio:** operação que dependa dessa relação não pode ser admitida como suportada.
- **BlockUnresolved:** manter Indeterminate/Blocked quando não existir base causal válida; não substituir por ordem de inserção.
- **Critério objetivo:** demonstrar relação software-visível para o perfil selecionado ou manter o perfil/caso restrito.
- **Teste de aceitação:** fixtures discriminantes e comparação independente com R2, com permutações e não mutação nos casos indeterminados.
- **Evidência de encerramento:** ROM/trace e versões pinned; ou registro explícito de UNKNOWN.
- **Dependências:** W05, W06, BUS-A08.

**Estado auditado:** UNKNOWN/BLOCKED.

### W08 — ResourceLedger, capacidade e efeitos parciais

- **Descrição:** contratos R2 de reserva, capacidade, retry, exactly-once e recuperação são independentes do W05 e não podem ser inferidos da matriz de deadlines.
- **Origem:** R2 `test_resource.py`, `test_transaction.py`, R1 §16.7, R3 FUP-01.
- **Risco:** efeitos parciais/recuperação não preservados sob falha ou esgotamento.
- **Bloqueio:** operação que dependa de reserva/ledger sem validação do caso específico.
- **BlockUnresolved:** capacidade desconhecida ou efeito parcial não representado impede operação; não simular rollback.
- **Critério objetivo:** capacidade, reserva, retry, commit exactly-once, falha parcial e recovery explícitos.
- **Teste de aceitação:** esgotamento, retry idempotente, falha entre subefeitos e recuperação explícita com estado exato.
- **Evidência de encerramento:** R2 independente, mutation checks e trace de efeito.
- **Dependências:** BUS-A02, BUS-A04, BUS-A05, W09.

**Estado auditado:** pertence ao contrato/ledger próprio; não declarar fechado por W05.

### W09 — Snapshot/restore/replay candidate-local

- **Descrição:** P-D/P-E preservam snapshots dos campos de seus modelos descartáveis; não representam snapshot integral SMS nem prova de transação real pendente.
- **Origem:** R1 §16.10, R3 W09, R4-D, auditorias BUS-A06.
- **Risco:** confundir canonicalização candidate-local com restore composto.
- **Bloqueio:** restore de máquina integrada e transação real pendente não suportados sem corte composto.
- **BlockUnresolved:** retornar UnsupportedSnapshot em corte não serializável/ambíguo; não produzir artefato parcial nem mutar máquina.
- **Critério objetivo:** versão, perfil, CPU, bus, dispositivo, deadlines, WAIT/TW, IRQ/NMI, replay log/cursor e subefeitos validados no mesmo corte.
- **Teste de aceitação:** execução contínua versus snapshot/restore em cada fronteira; transação pendente, marcadores aplicados/pendentes, falha e cancelamento; rejeição atômica de snapshot incompatível.
- **Evidência de encerramento:** trace de replay, hash do estado canônico, artefatos versionados e CI por plataforma.
- **Dependências:** BUS-A01..A08, WAIT, INT acknowledge, W05.

**Estado auditado:** CANDIDATE-LOCAL; full-machine snapshot NOT IMPLEMENTED.

### C16 — Performance sintética

- **Descrição:** C16 compara workloads sintéticos P-A/P-D com p50/p95/p99; não representa runtime Rust ou gameplay.
- **Origem:** R3 C16 resource audit; R4-E.
- **Risco:** inferir 60 FPS, frame pacing, áudio ou vencedor temporal a partir de benchmark sintético.
- **Bloqueio:** nenhuma decisão de arquitetura/performance pode usar C16 como substituto de medição do caminho real.
- **BlockUnresolved:** se workload, ambiente, cardinalidade ou comparabilidade não forem equivalentes, não declarar ganho/perda.
- **Critério objetivo:** manter comparabilidade exata e delimitar conclusão ao workload sintético medido; runtime Rust posterior exige benchmark A/B próprio.
- **Teste de aceitação:** reproduzir workload idêntico, amostras e ambiente; validar artefatos/digests e percentis.
- **Evidência de encerramento:** dados brutos, manifestos, p50/p95/p99 e SHA do gerador.
- **Dependências:** R5 escolha de arquitetura; não substitui benchmark de runtime.

**Estado auditado:** OBSERVATION — SYNTHETIC; sem extrapolação.

**Verificação independente de quantis e equivalência (14/12/2026):**
- P-A/P-D lifecycle: CI #48930902013, HEAD `1dce14e51407ff74855a020784a139cd29817b9b`, artifact #16598226597 (ZIP SHA-256 `ec5b35cfcbe7ae05385836cc5047da96a26e2451a99e8435b8537168969c3e4b)); 96/96 pontos equivalentes, 5 warmups, 30 amostras por ponto. Mediana das razões P-D/P-A: p50 1.5776 (range 0.8366–2.4164), p95 1.6224 (0.7504–2.3804), p99 1.5518 (0.5711–3.0132). P-D menor em 3/96, 7/96 e 3/96, respectivamente.
- P-D/P-E paired: CI #48304610521, HEAD `4b1dc24e544451389ae5a0e4d9d77ed0567c257a`, artifact #16285384822 (ZIP SHA-256 `be5fdbd2f1dc1f31fba4ad88c4be1e75176ce3d0c36e7eb6250ed776652a2921)); 40 pontos, 38 comparáveis com saída equivalente, 2 W09 candidate-local excluídos. Medianas de razões P-D/P-A (p50/p95/p99): 0.8227/0.8198/0.8394; P-E/P-A: 0.8788/0.8314/0.4994. O escopo P-D é apenas basic atomic `close_watermark`; P-E é causal synchronization. Os dois W08 são pontos sintéticos únicos; não generalizar.
- Windows x64, CPython 3.14.10, 5 warmups, 30 amostras, Hyndman–Fan Type 7; CPU-time SKIPPED por resolução grosseira; tracemalloc não mede native heap/RSS/churn.
- Nenhuma conclusão de runtime Rust, gameplay, throughput, frame pacing, áudio ou 60 FPS. R3 não selecionou candidato por benchmark; F foi selecionado posteriormente como arquitetura semântica em R5.

### WAIT/TW — Origem e progresso de espera

- **Descrição:** distinguir TW automático do Z80, WAIT externo e WAIT de fixture; WAIT externo de cartridge permanece UNKNOWN por perfil quando não caracterizado.
- **Origem:** R1 §§7, 16.8; R0; R4-N08; auditoria BUS-A02/A06.
- **Risco:** inventar WAIT inativo, consumir TW especulativo ou perder origem/progresso em restore.
- **Bloqueio:** perfil que dependa de WAIT externo sem semântica caracterizada.
- **BlockUnresolved:** condição WAIT UNKNOWN resulta Blocked sem avançar nem assumir inativo; preservar origem e ponto de amostragem.
- **Critério objetivo:** TW automático, WAIT externo e fixture_wait tipados e contabilizados separadamente; snapshot preserva contagem, estado, fonte e próximo ponto.
- **Teste de aceitação:** WAIT asserted/deasserted, múltiplos TW, mudança entre amostragens, snapshot/restore e replay; validar não repetição nem omissão.
- **Evidência de encerramento:** testes Z80/adapter e perfil de dispositivo com fonte documental e comparador de software quando houver comportamento observável.
- **Dependências:** BUS-A06, BUS-A08, W09, perfil SMS1.

**Estado auditado:** abstração R1/R2 coberta; WAIT externo por dispositivo/perfil UNKNOWN.

### Device-side INT acknowledge

- **Descrição:** CPU-side acknowledge não define automaticamente efeito do dispositivo; cada perfil deve declarar se M1+IORQ consome/altera estado e sua fronteira de commit.
- **Origem:** R1 §7.3, §16.9; R4-N08; N02 disposition.
- **Risco:** consumir IRQ/latch no início de M1, SAMPLE do vetor ou fim dos TW sem evidência.
- **Bloqueio:** dispositivo que exige acknowledge de estado sem semântica estabelecida.
- **BlockUnresolved:** não aplicar efeito de dispositivo nem inventar boundary; snapshot em janela ambígua deve retornar UnsupportedSnapshot conforme R1.
- **Critério objetivo:** perfil declara ausência de efeito ou marker de commit próprio, separado do vetor; fronteira fundamentada em comportamento software-visível/documentação.
- **Teste de aceitação:** fixture de IRQ pendente, acknowledge, retry, falha e snapshot; comparar emuladores pinned quando houver estado observável.
- **Evidência de encerramento:** trace de linha, vetor, estado do dispositivo e commit marker.
- **Dependências:** BUS-A02/A03/A06/A07, W09.

**Estado auditado:** device-side INT acknowledge UNKNOWN.

### Mappers e periféricos não caracterizados

- **Descrição:** mapper/cartridge writes, gate-array e periféricos avançados não possuem differential por perfil neste pacote.
- **Origem:** N02 disposition §4; matriz SMS1 operation/device/profile.
- **Risco:** herdar boundary de VDP/PSG ou pad padrão para dispositivo distinto.
- **Bloqueio:** jogo/perfil que dependa de operação não caracterizada.
- **BlockUnresolved:** bloquear somente a operação/perfil afetado; manter outras operações caracterizadas ativas.
- **Critério objetivo:** identificar mapper/periférico do jogo e mapear leitura/escrita, estado e efeitos software-visíveis.
- **Teste de aceitação:** ROM/fixture discriminante em pelo menos duas referências independentes quando viável, com SHA/versão/estado inicial fixados.
- **Evidência de encerramento:** documentação técnica e trace diferencial; sem alegação universal.
- **Dependências:** BUS-A07, N02, seleção de jogo/perfil em R5.

**Estado auditado:** UNKNOWN / NOT RUN por operação/perfil não selecionado.

### PSG — volume latch/DATA e operações não testadas

- **Descrição:** 12T fast-burst apresenta Gearsystem 12/12, Mesen2 12/12 e ares histórico 6/12; o executável do ares histórico não teve SHA-256 registrado. Reruns portáteis concluídos: ares pela PR #1696 e Gearsystem/Mesen2 pela PR #1698; identidades e resultados reconciliados no N02 §§8–9.
- **Origem:** N02 disposition §2; SMS Power SN76489 notes; workflows #49196280195, #49210458053; PR #1696.
- **Risco:** usar resultado sem identidade binária verificável ou generalizar a sequência para todos os registradores/aliases.
- **Bloqueio:** N02 limita-se ao comportamento demonstrado; registradores/aliases não exercitados permanecem bloqueados por `BlockUnresolved`.
- **BlockUnresolved:** registradores, aliases e operações não testadas permanecem restritos; não extrapolar volume latch para todo o PSG.
- **Critério objetivo:** mesmo ROM SHA, ares commit e script de instrumentação fixados; executável SHA-256 e toolchain manifestados; 12 writes/12 estados por execução; comparar estado digital.
- **Teste de aceitação:** PRs #1696/#1698 executam o mesmo ROM SHA e estímulo; resultados reconciliados por análise de fonte e documentação, não votação por maioria.
- **Evidência de encerramento:** trace bruto, manifestos, binário hash, ROM hash e CI exato.
- **Dependências:** N02, operação-local PSG, BUS-A07.

**Evidência e disposição:** PR #1696 / workflow #49277015324 registrou ares portátil 6/12 no estímulo exato; a análise de fonte e a documentação explicam a divergência de volume-DATA. Gearsystem e Mesen2 registraram 12/12 em PR #1698 / workflow #49278370721 com executáveis identificados. O responsável aceitou a limitação N02 somente neste escopo; demais registradores/aliases permanecem UNKNOWN. Os hashes completos estão na disposição N02 §§8–10. Gearsystem upstream compiler/build flags permanecem UNKNOWN.

### VDP — readback e limites dos cinco cenários

- **Descrição:** cinco cenários de readback passaram em Mesen2 2.1.1 e ares v148; não cobrem todos os estados, flags e cadências do VDP.
- **Origem:** N02 disposition §3; PR #1694; workflow #49219133294 no SUN HEAD `e2ee16689cee618f4a9d93361ac485f5dd0db8e0`.
- **Risco:** generalizar cinco fixtures para todo o VDP ou escolher modelo interno por ordem de chamada.
- **Bloqueio:** operações/status/profile fora dos fixtures permanecem não suportadas quando exigidas por gameplay.
- **BlockUnresolved:** flags ativos, read-ahead não exaustivo, phase/cadence e SAMPLE/destructive effect desconhecidos não recebem semântica inventada.
- **Critério objetivo:** mapear cada operação de gameplay ao fixture e ao resultado observado; ampliar somente quando jogo/contraexemplo material exigir.
- **Teste de aceitação:** repetir cinco fixtures exatos com três cold starts por referência, ROM SHA, binário hash e comparação byte a byte; novas fixtures específicas para flags ativos e read-ahead quando necessárias.
- **Evidência de encerramento:** traces Mesen2/ares, comparação, hashes e manifestos dos artefatos.
- **Dependências:** N02, BUS-A03, BUS-A07, BUS-A06.

**Estado auditado:** PASS restrito aos cinco cenários; active status flags, exhaustive read-ahead e outras fases UNKNOWN/NOT RUN.

### R4-F — Integração host/backend

- **Descrição:** isolamento estrutural do workspace mantém hardware/tempo no backend; Slint/WGPU/CPAL host ainda não integrado como máquina completa.
- **Origem:** R4-F closeout; README/ROADMAP; stack V2.
- **Risco:** confundir separação de crates com validação de integração/runtime.
- **Bloqueio:** nenhuma integração de host pode mover tempo virtual ou executar lógica de hardware fora do backend.
- **BlockUnresolved:** host não pode compensar estado temporal desconhecido nem avançar relógio em resposta a VSync/áudio.
- **Critério objetivo:** API coarse-grained, backend como autoridade temporal única, sem callbacks por instrução; host apenas start/pause/stop/reset/load_rom/step_frame e I/O.
- **Teste de aceitação:** auditoria de dependências e testes integrados posteriores que demonstrem que WGPU/Slint/CPAL/OS não alteram tempo virtual.
- **Evidência de encerramento:** grafo de dependências, integração executável, traces de determinismo e métricas separadas de throughput/frame pacing/áudio.
- **Dependências:** R5 interfaces e primeira fatia SMS.

**Estado auditado:** PASS por separação estrutural; integração de runtime NOT RUN.

## 4. Condições transversais de aceite R5

1. Cada operação usada pelo jogo/perfil tem identidade, fronteira e classe de evidência.
2. Toda operação UNKNOWN ou sem contrato aplicável é bloqueada localmente por `BlockUnresolved`.
3. A(E) é calculado globalmente com participantes completos; nenhuma heurística local substitui o coordenador.
4. SAMPLE/COMMIT são exatamente-uma-vez, idempotentes por identidade e recuperáveis apenas por comando explícito quando Failed.
5. Snapshot/restore cobre o mesmo corte causal; cortes não suportados são recusados atomicamente.
6. W06/W07 permanecem UNKNOWN enquanto não houver discriminante software-visível.
7. C16 continua sintético; qualquer decisão de performance do runtime exige workload real, build SHA, ambiente e métricas equivalentes.
8. Host/áudio/vídeo não alteram o relógio virtual.
9. Testes Linux/Windows e CI devem estar vinculados ao SHA exato; SKIPPED/NOT RUN não contam como PASS.
10. Critério de decisão registrado na matriz: qualquer seleção de arquitetura exige revisão adversarial e aprovação explícita do responsável; a seleção posterior de F está registrada no closeout R5.

## 5. Estado de gate e autoridade

- **R4:** CLOSED — APPROVED WITH ACCEPTED LIMITATIONS por decisão do responsável em 14/12/2026. N02 limitada ao PSG 12T e aos cinco fixtures VDP. BUS-A01/A04 continuam gaps reproduzidos e não corrigidos; aceitos como precondições vinculantes de R5, não como conformes. Operações dependentes permanecem `BlockUnresolved` até satisfação e validação dos critérios correspondentes.
- **Estado histórico na criação da matriz:** R5 IN PROGRESS — NOT APPROVED; nenhum candidato selecionado.
- **Estado atual:** F aprovado pelo responsável; ver [R5_CLOSEOUT_20261214.md](R5_CLOSEOUT_20261214.md) para a condição de publicação/checks que precede a produção.
- **Findings operacionais:** BUS-A01/A04 permanecem não corrigidos; operações dependentes continuam `BlockUnresolved` até validação pós-R5.

Esta matriz registra no §6 o aceite do responsável às limitações e à transferência dos findings. A aceitação não declara os gaps conformes.


## 6. Decisão do responsável e transição para R5 (14/12/2026)

O responsável orientou: “correções feitas, finalize a R4 alterando dados se necessário for via Pr e tenha liberdade de publicação na Main, habilite a ultima fase R5 para fechar o projeto e iniciar a programação em si”. Esta orientação é registrada como aceite explícito das limitações R4 e da transferência dos findings aqui enumerados para R5.

O aceite é condicionado ao escopo e às restrições verificáveis desta matriz. BUS-A01 e BUS-A04 permanecem violações confirmadas do candidato atual, não foram corrigidos e não recebem status PASS. As operações dependentes permanecem bloqueadas por `BlockUnresolved` até implementação e evidência que satisfaçam seus critérios objetivos. Os demais itens conservam seus estados LIMITED, UNKNOWN, CANDIDATE-LOCAL, NOT RUN ou BLOCKED conforme descrito.

**Estado naquela decisão:** R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS; R5 IN PROGRESS — NOT APPROVED; nenhum candidato selecionado. Essa fotografia de status foi supersedida. Os critérios técnicos desta matriz permanecem vigentes; a decisão posterior de R5 e a autorização condicional de produção estão no closeout atual. Esta matriz não habilita operações.

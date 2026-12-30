> **Atualização de estado — 30/12/2026:** este audit foi feito antes da integração de mapper/memory writes e do runtime SMS. A PR #2240 atualizou a admissão de mapper register writes, e a PR #2243 integrou caminhos adicionais de mapper/perfil. O estado de cada write continua profile-gated; a ausência histórica de runtime/mapper não descreve a main atual. Os findings sobre edge física, WAIT e boundary não resolvidos permanecem UNKNOWN até evidência específica.

---

# SMS V2 — auditoria de conclusão de barramento e ciclos de memória

**Data:** 2026-12-16
**Escopo:** somente `SUN-V2`; auditoria dos contratos de CPU/barramento/memória após o composition root e o stepping read-only.
**Classificação:** fatos do código V2, observações limitadas N02 e UNKNOWNs mantidos.
**Não é:** declaração de precisão elétrica, timing físico, runtime SMS completo ou compatibilidade de jogos.

## 1. Resultado executivo

O caminho V2 não usa o fluxo legado `dispatch_cpu_event_inner` / `BusCompletion` / `pending_request` da V1. A arquitetura ativa é `Z80` → `Z80ChronosBridge` → `Z80BusAdapter` → `bus-core`, composta por `sun-sms-machine`. Nenhum código V1 foi copiado.

A auditoria permitiu habilitar somente escritas na RAM do modelo SMS quando o alvo está dentro da janela espelhada e a RAM está habilitada. O commit usa o boundary já definido no contrato V2. A reversibilidade do efeito permanece **UNKNOWN**; não há cancelamento, snapshot, rewind ou rollback disponível nessa API.

## 2. Contratos de amostragem e commit

| Operação | Boundary no contrato V2 | Evidência | Decisão |
|---|---|---|---|
| Opcode fetch M1 | `M1OpcodeT3` | FACT do modelo de software | Implementado via `SmsMemory`; não afirma edge físico |
| Memory read | `MemoryReadT3` | INFERENCE | Implementado sem promover para FACT |
| Memory write | `MemoryWriteWrDeassert` | FACT do boundary de conclusão do modelo | Permitido somente na RAM C000–FFFB habilitada |
| I/O read | `IoReadT3Inference` | INFERENCE | BlockUnresolved; VDP reads podem alterar estado |
| I/O write | `IoWriteOperationCompletion` | FACT/OBSERVATION conforme plano autorizado | BlockUnresolved sem `IoCommitAuthorization` opaco |

O nome `MemoryWriteWrDeassert` é o identificador do boundary de conclusão existente no contrato de software. Esta implementação não simula pino WR, edge elétrica ou sub-T-state.

## 3. Janela de escrita RAM habilitada

O modelo `sms-memory` declara:
- `SYSTEM_RAM_START = 0xC000`;
- `SYSTEM_RAM_MIRROR_END = 0xFFFB`;
- `SEGA_MAPPER_REGISTER_START = 0xFFFC`.

`SmsMemory::write` pode alterar a RAM espelhada quando `MemoryControl::system_ram_enabled()` está ativo. Endereços FFFC–FFFF também podem alterar registradores do mapper; esses endereços ficam fora da janela permitida. Escritas abaixo de C000 não são promovidas a escritas RAM.

`SmsMachine::step_tstate`:
1. valida o endereço e o estado de habilitação antes de solicitar grant;
2. exige WAIT explícito nos T-states que amostram WAIT;
3. usa o transaction ID do Z80 para derivar um effect ID determinístico não-zero (`transaction_id + 1`);
4. aplica a escrita somente no commit boundary T3 já definido pelo adapter;
5. entrega o receipt de commit ao Z80 e conclui a transação.

A descriptor `TransactionDescriptor::memory_write` conserva `EffectReversibility::Unknown`. Um teste verifica explicitamente esse valor após o commit. A execução normal da escrita não equivale a autorização para cancelar, reverter ou salvar/restaurar o efeito. A API não expõe esses caminhos. Falha após a aplicação do efeito é terminal; não há replay automático.

`step_read_only_tstate` continua bloqueando todas as escritas. A API geral bloqueia escritas a mapper/ROM e RAM desabilitada antes de avançar tempo.

## 4. I/O, VDP e PSG continuam limitados

### VDP

Os métodos atuais `read_data_port` e `read_status_port` são stateful:
- leitura de dados atualiza o read buffer e incrementa o endereço;
- leitura de status limpa flags/status pendentes e o estado de controle correspondente.

A disposição R4/N02 cobre somente cinco fixtures: `write-then-read`, `write-status-write-readback`, `one-byte-control-read-address`, `one-byte-control-write-address` e `vram-back-to-back-readback`. Isso não autoriza extrapolar para outras sequências, flags ativas ou edges físicas.

`SmsVdp` contém VRAM própria e não é `Clone`; os helpers staged genéricos que clonam o estado completo não são uma estratégia aceitável para VDP. Uma integração futura precisa de plano/efeito específico e pequeno para cada operação, sem clonar 16 KiB de VRAM por acesso.

### PSG

A evidência N02 aceita é limitada à sequência de volume latch/DATA de 12T e aos ports selecionados. Não autoriza extrapolar para todos os registradores, divisores ou a relação Tone 2/noise. `Tone2NoiseClockPolicy::BlockUnresolved` permanece.

`SmsPsg` é pequeno e Copy, mas ainda não existe clock-domain mapping composto entre CHRONOS e PSG na máquina. Nenhuma razão física é inferida.

### Autorização

O registry de produção BUS-A07 permanece vazio. Sem `IoCommitAuthorization` correspondente a profile/device/operation/port/evidence/owner, IoWrite continua bloqueado. IoRead também permanece bloqueado até existir contrato para seus efeitos observáveis/destrutivos.

## 5. Auditoria de conclusão e falhas

- `Z80ChronosBridge` avança o `ClockDomain` por grants explícitos; endpoints e limites temporais são retornados separadamente de um T-state concedido.
- A admissão do adapter e a conclusão CPU/adapter são operações sequenciais. Erros após o avanço/grant tornam o bridge faulted; não há rollback temporal nem repetição automática.
- WAIT, sample e commit são registrados no transaction key ativo. O stepping de máquina valida ausência/mismatch de WAIT antes de solicitar o próximo grant.
- `BlockUnresolved` é retornado antes do grant para memória não mapeada, memória-write fora da janela, RAM desabilitada, IoRead e IoWrite não autorizados.
- `StoppedAtHorizon`, `StoppedAtBoundary` e `StoppedAtEndpoint` são estados temporais distintos; não são tratados como falha de operação.

## 6. Auditoria de custo — sem otimização prematura

No caminho V2 inspecionado:
- `Z80` é Copy; o bridge não clona o CPU a cada T-state.
- `Z80BusAdapter` é Copy.
- `PendingBusTransaction` e `BusTransactionSnapshot` usam arrays fixos de markers/receipts (`MAX_MARKERS`), sem Vec por marker.
- `TStateGrant` é Copy.
- `SmsMachine`, `SmsMemory` e `SmsVdp` não são clonados no caminho de stepping; `SmsPsg` é Copy.
- Não foi identificada alocação heap por T-state no ledger de bus-core.
- O preflight atual consulta `SmsMemory::read` em cada T-state de M1/MemoryRead; isso pode resultar em até três consultas por ciclo. Cache é candidato somente após benchmark integrado, com invalidação correta.
- Os microbenchmarks CHRONOS/PSG existentes não são benchmark end-to-end da máquina SMS. Não há medição que sustente alegação de 60 FPS.

Portanto, não portar a otimização de clones do fluxo V1 para V2. Primeiro medir o runtime integrado; preservar as estruturas fixas e os contratos atuais.

## 7. Próximo limite de implementação

1. Manter RAM writes somente na janela já testada e com reversibilidade UNKNOWN.
2. Projetar integração de uma operação N02 por vez, com token tipado e testes de mismatch/owner/generation.
3. Para VDP, preparar efeitos específicos sem clonar o estado completo; para PSG, manter a sequência N02 de 12T como escopo fechado.
4. Definir clock-domain mapping de VDP/PSG somente com evidência FACT/OBSERVATION suficiente; não inferir ratios, fases, epochs ou edges.
5. Não declarar runtime SMS executável até CPU, bus/memória, VDP e PSG avançarem juntos sob CHRONOS e os gates aplicáveis passarem.

G0 permanece PASS; G1 permanece DEFERRED até runtime SMS executável; G2 permanece PARTIAL/OPEN; G3 permanece incompleto; G4–G7 NOT RUN. SG-1000 continua posterior à estabilização SMS.

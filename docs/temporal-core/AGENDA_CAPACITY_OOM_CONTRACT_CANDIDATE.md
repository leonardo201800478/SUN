# CHRONOS — contrato candidato de capacidade e falha de alocação da agenda

**Estado:** proposta técnica para revisão; não é ADR aprovado e não seleciona agenda de produção.
**Baseline:** main após PR #1396, merge SHA `bb0fe282bfa10d92af837dd4f84ec2f25e1839c1`.
**Escopo:** sem código de runtime. Contrato de capacidade, reserva fallible, atomicidade, OOM, snapshot e compactação.

## 1. Objetivo e invariantes

A agenda não pode descartar silenciosamente deadlines, avançar tempo após falha parcial, perder uma transação de barramento, ou deixar uma substituição de geração parcialmente publicada.

O contrato candidato exige:
- capacidade lógica limitada e explicitamente configurada;
- reserva de memória fallible antes de qualquer mutação lógica;
- inserção/substituição atômica: sucesso publica o novo deadline inteiro; erro preserva o conjunto lógico anterior;
- cancelamento por identidade e geração exatas;
- controle independente de eventos ativos e entradas stale;
- dispatch sem consumir eventos se o buffer de saída não puder comportar o resultado;
- snapshot/restore transacional;
- compactação de heap com construção temporária e swap somente após sucesso;
- erros explícitos, sem fallback para descarte, atraso ou mudança de tempo.

**UNKNOWN:** valor numérico de capacidade. Não há workload integrado de jogos SMS nem orçamento final de memória para fundamentar um limite fixo.

## 2. APIs fallible da biblioteca padrão Rust 1.99.1

A documentação oficial atual confirma:
- `Vec::try_reserve` é estável desde Rust 1.57.0; retorna erro para overflow de capacidade ou falha reportada pelo allocator e preserva o conteúdo da coleção em caso de erro.
- `HashMap::try_reserve` é estável desde Rust 1.57.0, com erro para overflow de capacidade ou falha reportada pelo allocator.
- `BinaryHeap::try_reserve` é estável desde Rust 1.63.0, com o mesmo contrato de reserva.
- A API estável documentada de `BTreeMap` não oferece `try_reserve`. Seu `try_insert` é uma API nightly/experimental voltada a colisão de chave, não um caminho fallible de alocação.

`TryReserveError` representa overflow de capacidade ou falha do allocator. A discriminação detalhada por `TryReserveErrorKind` permanece experimental; não depender dela no runtime estável. O runtime pode fazer pré-checagens aritméticas próprias e mapear o restante para um erro genérico de reserva. Para alocações infallible em binários que usam `std`, o comportamento padrão de `std::alloc::handle_alloc_error` imprime uma mensagem e aborta o processo. Portanto, operações de coleção que não oferecem reserva fallible não podem ser tratadas como falhas recuperáveis sob a configuração padrão; não usar o hook global de OOM, que também é experimental, como substituto.

### Consequência para os candidatos

| Candidato | Estruturas | Reserva fallible estável | Elegibilidade sob OOM recuperável |
|---|---|---|---|
| Sorted vector | `Vec<Deadline>` | Sim | Candidato elegível, condicionado a todas as saídas/snapshots também serem fallible ou pré-alocadas |
| Binary heap lazy | `BinaryHeap<Deadline> + HashMap<Identity, Active>` | Sim, em ambas | Candidato elegível se ambas as reservas forem feitas antes da mutação e stale/compaction tiver limite |
| BTreeMap indexado | `BTreeMap<OrderKey, Deadline> + HashMap<Identity, OrderKey>` | HashMap sim; BTreeMap não | Não elegível para garantia de falha de alocação recuperável usando apenas BTreeMap std estável |

A conclusão sobre BTreeMap é limitada à API estável da biblioteca padrão: ainda pode ser comparado como estrutura de desempenho, mas não satisfaz sozinho o contrato de recuperação de falha de alocação. Alternativas seriam um B-tree com arena pré-alocada/fallible, outra implementação com allocator apropriado, ou uma decisão explícita de que OOM do processo é fatal. Não escolher uma dessas alternativas nesta proposta.

## 3. Modelo de capacidade

Separar três grandezas:

- **max_pending:** limite de deadlines logicamente ativos.
- **max_heap_entries:** limite físico de entradas no heap, incluindo entradas stale.
- **max_stale:** limite operacional de entradas obsoletas antes de exigir compactação.

Para sorted vector e BTreeMap, o número físico de entradas tende a acompanhar os ativos. Para binary heap lazy, cancelamentos e substituições deixam entradas stale até serem descartadas no pop ou compactadas; portanto, `max_pending` sozinho não limita o heap.

Os valores numéricos devem ser derivados depois de:
1. workload real representativo (jogos SMS e cenários de barramento/VDP/áudio);
2. máximo de deadlines simultâneos observado e stress discriminante;
3. orçamento de memória por máquina e snapshots;
4. custo de picos temporários durante snapshot e compactação.

Não assumir 65.536, 1.048.576 ou qualquer outro limite sem essa evidência.

## 4. Transação de schedule/substituição

Contrato candidato de `schedule(deadline)`:

1. Validar identidade, owner, geração e invariantes do deadline sem alterar a agenda.
2. Consultar a geração ativa para a identidade.
3. Rejeitar geração menor/igual conforme regra já testada; não modificar o evento existente.
4. Verificar `max_pending` para evento novo e `max_heap_entries` para qualquer nova entrada física.
5. Identificar todas as estruturas que podem crescer.
6. Executar `try_reserve` em todas elas antes da primeira alteração lógica.
7. Somente após todas as reservas terem sucesso, remover/substituir a geração anterior e publicar a nova entrada/índice.
8. Retornar sucesso após a identidade ativa apontar para a nova geração.

Se qualquer reserva falhar, o conjunto lógico de deadlines, gerações, índices e contadores permanece idêntico ao anterior. Uma reserva anterior pode ter aumentado a capacidade física de outra coleção; isso não é mutação lógica e é aceitável, desde que nenhuma entrada tenha sido publicada.

### Particularidades

- **Sorted vector:** reservar antes de remover a geração anterior; depois inserir sem nova alocação.
- **Binary heap + HashMap:** reservar heap e mapa antes de inserir/substituir. Em substituição, a entrada antiga do heap vira stale e o índice ativo aponta para a nova geração.
- **BTreeMap:** a inserção de nó não pode ser pré-reservada via API fallible estável. Não prometer atomicidade recuperável sob falha de alocação com a coleção std.
- Payloads de deadline devem ser fixos/pequenos ou representados por handles. Clonar payloads que alocam memória invalida a garantia de que `try_reserve` prévio cobre toda a operação.

## 5. Dispatch e simultaneidade

O dispatch não pode retirar eventos da agenda antes de garantir espaço para devolvê-los.

Contrato candidato:
- preferir `dispatch_through_into(&mut DispatchBuffer, horizon)` com buffer reutilizável e previamente reservado;
- se a API precisar reservar, fazer isso antes de remover qualquer evento;
- se a reserva falhar, retornar erro e deixar a agenda intacta;
- emitir eventos ordenados por `RationalInstant`, mas agrupar simultâneos por igualdade temporal exata;
- representar lotes como ranges/cursors sobre um buffer flat, evitando um `Vec` alocado por lote;
- a ordem canônica de identidade dentro de um mesmo instante serve a replay/digest, não estabelece precedência física.

Para heap, a quantidade due pode não ser conhecida sem percorrer/duplicar a estrutura. Um limite seguro é reservar o buffer de saída para até `pending_len` antes do dispatch, ou exigir que o chamador mantenha um buffer com capacidade pelo menos igual a `max_pending`. A escolha tem custo de memória e permanece aberta.

## 6. Snapshot, restore e compactação

### Snapshot
- snapshot deve ser uma operação fallible ou usar buffer de snapshot pré-alocado;
- reservar/capacitar antes de copiar;
- em falha, não alterar a agenda nem produzir snapshot parcial considerado válido;
- snapshot deve incluir eventos ativos, gerações e estado stale/compaction necessário ao replay determinístico.

### Restore
- construir agenda temporária;
- validar deadlines, identidades, gerações, limites e invariantes;
- reservar todas as estruturas temporárias antes da publicação;
- trocar o estado live somente após construção completa;
- falha deixa a máquina e a agenda live inalteradas.

### Heap lazy e compactação
- compactar em estrutura temporária;
- reservar capacidade para todos os eventos ativos via `try_reserve(active.len())`;
- copiar somente entradas ativas;
- validar digest/contagem;
- fazer swap atômico após sucesso;
- se reserva falhar, manter heap original; se atingir `max_heap_entries` e não puder compactar, rejeitar novo schedule sem alterar o estado;
- definir threshold de stale e frequência de compactação por workload/benchmark, não por constante arbitrária.

## 7. Matriz mínima de testes futuros

| Cenário | Resultado exigido |
|---|---|
| Inserção no limite `max_pending - 1` | PASS; passa a `max_pending` |
| Nova inserção quando `pending == max_pending` | `CapacityExceeded`; estado idêntico |
| Falha de reserva em cada estrutura, uma por vez | erro; digest/snapshot lógico idêntico |
| Substituição de geração com falha no reserve do heap | geração anterior permanece ativa |
| Substituição com falha no reserve do índice | geração anterior permanece ativa |
| Cancelamento da geração errada | sem mutação |
| Cancelamento exato | remove somente a geração correspondente |
| Dispatch com buffer insuficiente | erro; nenhum evento consumido |
| Snapshot com buffer/reserva insuficiente | erro; agenda live intacta |
| Restore com falha em cada reserva | estado live anterior preservado |
| Compactação com falha | heap antigo preservado; sem perda de eventos |
| Heap no limite stale e compactação indisponível | schedule rejeitado; nenhum evento perdido |
| Eventos simultâneos | mesmo lote por igualdade racional; nenhuma precedência física inferida |
| Replay após snapshot/restore | digest idêntico e mesma geração/eventos pendentes |

As falhas devem ser simuladas por failpoints determinísticos antes de cada etapa de reserva/publicação. Não provocar OOM real no processo de teste.

## 8. Decisões ainda abertas

- Valor de `max_pending`, `max_heap_entries` e `max_stale`.
- Se o produto exige recuperação de falha de alocação ou aceita OOM do processo como fatal.
- Se BTreeMap sai da shortlist sob a política de OOM recuperável.
- Se o heap lazy compensa seu stale/compactation overhead.
- Forma de buffers reutilizáveis para dispatch e snapshots.
- Orçamento de memória por máquina e snapshot completo.

**Conclusão:** sorted vector e binary heap têm caminho fallible de reserva disponível em Rust std estável, com atomicidade lógica possível se todas as reservas forem feitas antes de mutar. BTreeMap std não oferece esse caminho de reserva. Nenhuma agenda está selecionada; os limites e a política final dependem de workload real e decisão explícita do produto.

## 9. Fontes técnicas (Rust 1.99.1)

- [Vec::try_reserve](https://doc.rust-lang.org/1.99.1/std/vec/struct.Vec.html#method.try_reserve) — estável desde 1.57.0; preserva conteúdo em erro.
- [BinaryHeap::try_reserve](https://doc.rust-lang.org/1.99.1/std/collections/struct.BinaryHeap.html#method.try_reserve) — estável desde 1.63.0.
- [HashMap::try_reserve](https://doc.rust-lang.org/1.99.1/std/collections/struct.HashMap.html#method.try_reserve) — estável desde 1.57.0.
- [BTreeMap API](https://doc.rust-lang.org/1.99.1/std/collections/struct.BTreeMap.html) — lista de métodos estáveis sem `try_reserve`; `try_insert` é experimental e não trata falha de alocação.
- [TryReserveError](https://doc.rust-lang.org/1.99.1/std/collections/struct.TryReserveError.html) — o método `kind()`/`TryReserveErrorKind` é experimental.
- [std::alloc::handle_alloc_error](https://doc.rust-lang.org/1.99.1/std/alloc/fn.handle_alloc_error.html) — comportamento padrão de erro de alocação em binários `std`.
- [std::collections](https://doc.rust-lang.org/1.99.1/std/collections/index.html) — `TryReserveError` e a estabilidade das APIs de reserva.

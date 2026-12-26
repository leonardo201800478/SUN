# Z80-07B — aceitação de interrupção mascarável INT

**Estado:** IMPLEMENTED + VALIDATED no SHA `5f890dc77e82b02f19471787fa1814f49ad5d4bd`; não equivale a serviço/acknowledge completo. **MERGED:** NO — PR funcional-mestre #2138 permanece Draft e bloqueada até fechamento integral do Z80.
**Baseline:** `31795e4fba643c3eaabe9406d5f1e48946dbf8eb` (#2136 integrado).
**Snapshot CPU-local:** schema v42.
**Fonte normativa principal:** ZiLOG, *Z80 CPU User Manual*, UM008011-0816, seção de interrupções e seção HALT Exit: https://www.zilog.com/docs/z80/UM0080.pdf

## 1. Escopo desta etapa

Esta etapa implementa somente a decisão da CPU de aceitar INT no boundary de instrução, separando:

1. nível externo INT, de propriedade do dispositivo;
2. amostragem/decisão da CPU no boundary;
3. decisão aceita, persistida em `int_accept_pending`;
4. ciclo Interrupt Acknowledge e efeito do dispositivo, que pertencem à etapa Z80-07C e continuam não implementados.

Não criar um M1 comum, não buscar opcode de memória e não simular acknowledge com callback ou leitura de memória. Enquanto a decisão estiver aceita e 07C não estiver integrado, `begin_instruction` retorna `Z80Error::InterruptServicePending` sem alocar transaction ID nem alterar o estado. Esse bloqueio explícito é temporário e fail-closed; a próxima fatia deve consumir a decisão pelo ciclo de acknowledge real.

## 2. Regra de aceitação

No boundary de instrução reconhecido pelo coordenador, a CPU aceita INT somente se todas as condições forem verdadeiras:

- `int_level == true`;
- `IFF1 == true`;
- `ei_delay == false` depois de aplicar a regra de expiração do EI;
- não houver uma borda NMI pendente no mesmo boundary.

Ao aceitar INT:
- `int_accept_pending = true`;
- `IFF1 = false`;
- `IFF2 = false`;
- `halted = false`;
- o nível externo `int_level` permanece exatamente como publicado pelo dispositivo.

A decisão aceita não é cancelada se a linha externa INT for desassertada depois. O latch é consumido somente pela futura implementação do acknowledge (07C).

**Prioridade:** uma borda NMI já pendente no boundary impede aceitação INT nesse boundary. NMI continua usando o caminho de borda já integrado pela #2136; não converter NMI em nível nem limpar a linha INT externa.

## 3. EI e DI

- EI coloca IFF1/IFF2 em true e ativa `ei_delay`.
- O boundary do próprio EI não consome a inibição.
- A inibição expira no boundary da instrução completa imediatamente seguinte, incluindo instruções prefixadas.
- Após expirar a inibição nesse boundary, INT pode ser aceita se o nível permanecer assertado e não houver NMI pendente.
- DI limpa IFF1/IFF2 e `ei_delay`; INT não é aceita nesse boundary.

A persistência de INT enquanto IFF1 está false é responsabilidade do nível externo do dispositivo. O core não transforma uma solicitação mantida em pulso perdido nem cria latch de borda para INT.

## 4. HALT

A execução repetida de HALT permanece no ciclo M1/refresh já implementado. O boundary produzido pelo T4 do M1 repetido é reconhecido pelo mesmo caminho de aceitação. Se INT estiver ativo e IFF1 habilitado, a aceitação limpa HALT e grava `int_accept_pending`. Se IFF1 estiver desabilitado, HALT continua ativo.

A saída por NMI no T4 permanece coberta pela PR #2136. Se NMI estiver pendente no boundary, NMI vence INT.

## 5. Snapshot e invariantes

O snapshot CPU-local avança para v42 porque `int_accept_pending` é estado necessário para preservar uma decisão já aceita.

Restore rejeita o estado se `int_accept_pending` estiver true e qualquer condição abaixo ocorrer:
- IFF1 ou IFF2 ainda true;
- HALT ainda ativo;
- execução diferente de Ready.

A linha INT externa é preservada independentemente do latch de aceitação. Restore não sintetiza nem desfaz a decisão aceita.

## 6. Testes discriminantes

- INT alto + IFF1/IFF2 altos: aceita no boundary, limpa ambos os IFFs e persiste.
- IFF1 false + IFF2 true: não aceita.
- EI seguido de NOP: não aceita no boundary de EI; aceita no boundary da instrução seguinte.
- EI seguido de instrução prefixada: expira a inibição após a instrução prefixada completa.
- DI com INT alto: limpa IFFs e não aceita.
- NMI e INT presentes no mesmo boundary: NMI tem prioridade; INT permanece como nível externo.
- HALT sem INT permanece em HALT; INT em HALT com IFF1 true aceita e sai de HALT.
- Desasserção de INT depois da aceitação não cancela o latch.
- Snapshot/restore de `int_accept_pending` é round-trip; tentativa de começar outra instrução falha sem mutação nem consumo de transaction ID.

## 7. Limites e classificação

| Afirmação | Classe | Limite |
|---|---|---|
| INT é mascarável por IFF1 | FACT — ZiLOG | Não define sozinho o ciclo de acknowledge |
| NMI tem prioridade sobre INT | FACT — ZiLOG | A borda NMI continua separada do nível INT |
| EI posterga aceitação até após a instrução seguinte | FACT — ZiLOG | Testado no modelo para instrução BASE e prefixada |
| `int_accept_pending` persiste após desasserção externa | OBSERVATION / software contract | Latch interno da decisão já aceita |
| Fronteira elétrica exata de SAMPLE em todos os M-cycles | UNKNOWN nesta etapa | Não inferir bordas de pino a partir do boundary de software |
| M1+IORQ, dois TW automáticos, vetor e efeito device-side | PENDING 07C | Adapter continua rejeitando InterruptAcknowledge |
| IM0/IM1/IM2 service | PENDING 07D/07E | Nenhum modo de serviço foi habilitado por 07B |

## 8. Validação e condição de saída

- SHA validado: `5f890dc77e82b02f19471787fa1814f49ad5d4bd`.
- SUN V2 CI run `51975789151`: jobs Windows workspace, SMS targeted, Linux A08-5, R3 audit source e documentation hygiene concluídos sem falha; combined status `Rust quality and unit regression`: SUCCESS.
- R4 adversarial probes run `51975789109`: SUCCESS.
- Status 07B: IMPLEMENTED=PASS; VALIDATED=PASS; MERGED=PENDING (intencionalmente bloqueado pela PR-mestre #2138).

07B permanece uma etapa validada, não uma declaração de serviço de interrupção concluído. A PR #2138 não será integrada após esta etapa; continuará em Draft até 07C–07E, 08A–08B, E7, RESET, modularização, E8 e BUSREQ/BUSACK estarem concluídos e validados conforme o plano-mestre #2137.

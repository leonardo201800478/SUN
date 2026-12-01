# CHRONOS — execução candidata de P_d / H_d / grants

**Status:** CANDIDATO EXPERIMENTAL — NÃO NORMATIVO, NÃO APROVADO  
**Branch:** `verification/chronos-progress-horizon-candidate-20261201`  
**Base:** `d8c04c72c7852821600f4d7d3e63f203dfc4c25f`  
**Desenho de origem:** PR #1410, arquivo `PARTICIPANT_PROGRESS_HORIZON_PROTOCOL_DESIGN.md`, blob `81348a764c39ae57c925a0575aa2a1d37210c400`.

## 1. Limite da atividade

Este incremento cria um modelo Python isolado de verificação e testes determinísticos. Não modifica os módulos normativos `chronos_reference.py`, `deadline_reference.py` ou `replay_reference.py`; não importa crates Rust; não é implementação de runtime; não escolhe representação temporal de produção.

O modelo usa operações serializadas explícitas para estudar duas ordens:
- commit de progresso antes da admissão: o novo P_d é autoridade e a entrada é reavaliada;
- admissão antes do início/consumo de grant: a geração muda, o grant antigo é fenced e não pode confirmar progresso.

**Não há simulação de threads reais nem prova de uma fronteira física de parada.** Um grant `IN_FLIGHT` faz a admissão e um relatório externo de progresso retornarem `Blocked` até que exista um contrato verificável de safe-boundary. O modelo ainda não implementa esse relatório de fronteira; portanto, não reivindica resolução positiva de PH-22.

## 2. Elementos modelados

Arquivo: `SUN-V2/verification/r2_reference/progress_horizon_candidate.py`.

- `Participant`: progresso efetivo, revisão, geração, horizonte e vínculo de validade do horizonte à geração/revisão.
- `ProgressReport`: identidade, participante, revisão e coordenada de progresso; retry idêntico é idempotente, identidade divergente é inválida.
- `Contract`: participantes declarados para uma classe de entrada.
- `Grant`: identidade, participante, geração/revisão capturadas, intervalo e estado `ISSUED / IN_FLIGHT / COMMITTED / COMPLETED / FENCED`.
- `admit_input`: valida contrato e fronteira efetiva; incrementa gerações afetadas, invalida H e fences grants ainda não iniciados na mesma transição imutável.
- `commit_grant`: exige grant em execução e geração/revisão atuais; não aceita commit de grant fenced.
- `snapshot/restore`: preserva estado imutável e valida o snapshot antes de restaurá-lo.

## 3. Cobertura experimental

O módulo `test_progress_horizon_candidate.py` contém 30 testes exploratórios. Eles cobrem: relatórios de progresso identificados e monotônicos; rejeição de H obsoleto; H abaixo de P; grants limitados ao H atual; transições do ciclo de vida; admissão em/atrás de P ou W; invalidação seletiva segundo o contrato fornecido; fencing de grants emitidos; as duas ordens serializadas commit/admissão; bloqueio conservador diante de grant em execução; e round-trip de snapshot.

Esses testes são uma fatia inicial do desenho, **não uma afirmação de que PH-01–PH-26 estejam todos implementados ou provados**.

## 4. Lacunas explícitas — não cobertas ainda

| Área do desenho | Estado deste candidato |
|---|---|
| PH-01/02: aceitação/rejeição de H por geração/revisão | Parcial: H está vinculado à geração/revisão e o grant valida esse vínculo; publicação de H ainda não possui identidade própria de relatório |
| PH-03: admissão + invalidação atômica | Modelado para os participantes declarados no contrato |
| PH-04/05/06: prova de completude e independência por perfil | Não provado; o modelo recebe o conjunto declarado, mas não prova que o perfil o declarou completo |
| PH-07: H abaixo de P | Rejeitado como violação de invariante |
| PH-08: H abaixo de W | Não implementado |
| PH-09: conversão inválida/ausente | Não implementado; as coordenadas são abstrações racionais comuns |
| PH-10: corrida publicação/admissão | Parcial: as ordens são operações sequenciais explícitas; não há publicação de H identificada nem interleavings concorrentes exaustivos |
| PH-11/12: identidade/idempotência de relatório H | Não implementado; apenas relatórios P têm identidade |
| PH-13: P regressivo | Rejeitado como violação de invariante |
| PH-14: grant com H inválido | Bloqueado |
| PH-15: avanço independente provado pelo perfil | Apenas ilustrado por participante fora do contrato; prova de independência ausente |
| PH-16/25: snapshot de geração/grants/ledger | Round-trip imutável básico; compatibilidade/versionamento e consumo parcial ainda ausentes |
| PH-17: replay determinístico de ordem lógica | Não implementado neste módulo |
| PH-18/19/20: fechamento global W e evidências | Deliberadamente não implementado; não se calcula nem se fecha W |
| PH-21: grant antigo após mudança de geração | Fenced e rejeitado |
| PH-22: grant em execução e safe boundary | Admissão retorna Blocked; não há protocolo de parada/publicação do P_d efetivo |
| PH-23: P_d após safe boundary torna input tardio | Caso commit-first coberto apenas quando o progresso já foi confirmado; não há fronteira de parada em grant ativo |
| PH-24: serialização commit/admissão | Duas ordens sequenciais discriminadas; não prova implementação concorrente |
| PH-26: impossível parar em fronteira segura | Bloqueio conservador, sem classificar causas físicas/operacionais |

## 5. Validação e interpretação

A suíte R2 runner descobre os testes `test_*.py` deste diretório; o candidato adiciona 30 casos experimentais à execução do branch. A contagem esperada neste branch é 291 testes no total, mas a contagem/resultado só será considerada validada após CI no SHA exato deste branch. Os 261 testes históricos do baseline não são evidência para o novo SHA.

Mesmo que todos os testes passem, o resultado demonstra apenas a consistência do modelo abstrato e dos casos implementados. Não demonstra:
- completude do conjunto de participantes do perfil;
- fronteira de parada real de um domínio em execução;
- ausência de corrida em um runtime concorrente;
- semântica física de SMS/Z80/VDP/PSG;
- algoritmo de fechamento global W;
- autorização para código de produção.

## 6. Próximos passos antes de ampliar o candidato

1. Validar este slice no CI Linux/Windows do runner R2 e revisar o relatório JSON e os hashes do modelo.
2. Adicionar identidade de relatório H e testes de retry/conflito.
3. Modelar completude do perfil e conversão como evidências explícitas, não booleanos implícitos.
4. Modelar safe-boundary proof para grants em execução, incluindo os dois resultados: admissão válida após P_d observado e LateInput sem rollback quando P_d já ultrapassou a entrada.
5. Modelar replay/snapshot completo do ledger e somente então estudar fechamento W com evidências compostas.
6. Submeter o candidato a revisão adversarial independente, mantendo a baseline R2 aprovada intacta.

**Decisão:** manter como draft/candidato. Nenhum merge, nenhuma alteração de baseline e nenhuma autorização de implementação de produção são solicitados por este incremento.

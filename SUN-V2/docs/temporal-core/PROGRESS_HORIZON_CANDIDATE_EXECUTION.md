# CHRONOS — execução candidata de P_d / H_d / grants

**Status:** CANDIDATO EXPERIMENTAL — NÃO NORMATIVO, NÃO APROVADO
**Branch:** `verification/progress-horizon-candidate-isolated-20261203`
**Base:** `42e334497dd2869df38d9acf9c37a610c0937736`
**Desenho de origem:** PR #1410, arquivo `PARTICIPANT_PROGRESS_HORIZON_PROTOCOL_DESIGN.md`, blob `81348a764c39ae57c925a0575aa2a1d37210c400`.

## 1. Limite da atividade

Este incremento cria um modelo Python isolado de verificação e testes determinísticos. Preserva como referências históricas o texto R1 v0.3.18 (SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`) e o merge do oracle R2 (SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`). Na governança vigente em 03/12/2026, R1 v0.3.18 e R2 estão aprovados; R3 está encerrado sem candidato selecionado; R4/R5 estão encerrados, com R5 aprovado e limitações aceitas. A conversão afim abstrata usa como referência matemática o `ClockDomain` do artefato histórico do oracle R2 (blob SHA `d644b824c9d7fc182a1c0688f1675d6d39f9c1b4`), sem alterar esse módulo. Não modifica os arquivos de referência `chronos_reference.py`, `deadline_reference.py` ou `replay_reference.py`; não importa crates Rust; não é implementação de runtime; não escolhe representação temporal de produção.

O modelo usa operações serializadas explícitas para estudar duas ordens:
- commit de progresso antes da admissão: o novo P_d é autoridade e a entrada é reavaliada;
- admissão antes do início/consumo de grant: a geração muda, o grant antigo é fenced e não pode confirmar progresso.

**Não há simulação de threads reais nem prova de uma fronteira física de parada.** Um grant `IN_FLIGHT` faz a admissão e um relatório externo de progresso retornarem `Blocked` até que exista um contrato verificável de safe-boundary. O modelo ainda não implementa esse relatório de fronteira; portanto, não reivindica resolução positiva de PH-22.

## 2. Elementos modelados

Arquivo: `SUN-V2/verification/candidates/progress_horizon/progress_horizon_candidate.py`.

- `Participant`: progresso efetivo, revisão, geração, horizonte e vínculo de validade do horizonte à geração/revisão.
- `ProgressReport`: identidade, participante, revisão e coordenada de progresso; retry idêntico é idempotente, identidade divergente é inválida.
- `Contract`: declaração de participantes por classe, vinculada à identidade/revisão do perfil, identidade/referência da declaração e estado explícito `COMPLETE / INCOMPLETE / UNKNOWN`. A referência de fixture é identificador opaco de teste, não evidência técnica de hardware.
- `ClockConversion`: mapeamento afim racional exato por participante (`common = offset + local × ratio`), vinculado ao perfil/revisão e identidade do conversor; somente razão positiva, offset exato e conversão `VALID` atual podem produzir P_d comum.
- `Grant`: identidade, participante, geração/revisão capturadas, intervalo e estado `ISSUED / IN_FLIGHT / COMMITTED / COMPLETED / FENCED`.
- `admit_input`: exige declaração completa e atual do perfil, não vazia, com owner direto incluído e todos os participantes presentes no estado; ausência, declaração incompleta/desconhecida ou revisão/perfil divergente retorna `Blocked` antes de calcular a fronteira. Em seguida exige exatamente uma conversão válida/atual para cada P_d do conjunto; conversão ausente, duplicada, não exata, não positiva, inválida ou incompatível retorna `IndeterminateCausalOrder`, mesmo se W estiver disponível. Só então calcula o máximo completo, incrementa gerações afetadas, invalida H e fences grants ainda não iniciados na mesma transição imutável.
- `commit_grant`: exige grant em execução e geração/revisão atuais; não aceita commit de grant fenced.
- `snapshot/restore`: preserva estado imutável e valida o snapshot antes de restaurá-lo.

## 3. Cobertura experimental

O módulo `SUN-V2/verification/candidates/progress_horizon/test_progress_horizon_candidate.py` contém 62 testes exploratórios. Eles cobrem: relatórios P/H identificados e idempotentes; declaração de conjunto de participantes vinculada ao perfil/revisão; owner e presença dos membros; conversão local→comum racional exata e rejeição de evidência ausente/inválida/obsoleta; H abaixo de P; grants limitados ao H atual; ciclo de vida, invalidação/fencing e ordens seriais de admissão/commit; bloqueio conservador diante de grant em execução; e round-trip básico de snapshot.

Esses testes são uma fatia inicial do desenho, **não uma afirmação de que PH-01–PH-26 estejam todos implementados ou provados**.

## 4. Lacunas explícitas — não cobertas ainda

| Área do desenho | Estado deste candidato |
|---|---|
| PH-01/02: aceitação/rejeição de H por geração/revisão | Parcial: H está vinculado à geração/revisão; relatórios H têm identidade global, retry idempotente e payload divergente com mesma identidade é rejeitado. Ainda faltam pré-condições de conversão do H, vínculo completo à revisão do perfil e corrida concorrente publication/admission |
| PH-03: admissão + invalidação atômica | Modelado para os participantes declarados no contrato |
| PH-04/05/06: completude e independência por perfil | Parcial: a admissão exige estado `COMPLETE`, perfil/revisão compatíveis, declaração identificada/referenciada, conjunto não vazio, owner incluído e todos os participantes presentes; `INCOMPLETE`, `UNKNOWN`, declaração ausente/obsoleta, owner omitido ou membro ausente retornam `Blocked`. O modelo não prova que a declaração `COMPLETE` é verdadeira nem a completude de `Affected(k)`/dependências; silêncio continua não sendo evidência de independência |
| PH-07: H abaixo de P | Rejeitado como violação de invariante |
| PH-08: H abaixo de W | Não implementado |
| PH-09: conversão inválida/ausente | Parcial: a admissão exige conversão afim racional exata e positiva, vinculada ao perfil/revisão; ausência, duplicidade, status inválido, razão não positiva/não exata, offset não exato ou perfil/revisão incompatível retorna `IndeterminateCausalOrder` sem mutação. Não há ainda evidência de conversor físico/medido por perfil nem modelagem explícita de fase/resíduo de hardware |
| PH-10: corrida publicação/admissão | Parcial: as ordens são operações sequenciais explícitas; não há publicação de H identificada nem interleavings concorrentes exaustivos |
| PH-11/12: identidade/idempotência de relatório H | Parcialmente modelado: identidade global, retry idêntico idempotente, identidade reutilizada com payload divergente rejeitada; faltam interleavings concorrentes e replay completo do ledger |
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

A suíte isolada deve ser executada diretamente no diretório candidato; ela não integra nem modifica o runner do oracle R2 aprovado. Comando a partir da raiz: `python -m unittest discover -s SUN-V2/verification/candidates/progress_horizon -p "test_*.py" -v`. Evidência histórica da branch de origem: no SHA `14bae8003e3bb6eee10c38fe4ddefcc2b45d06c0`, o runner executou 299/299 testes (38 candidatos), zero failures/errors, mutation PASS, first divergence ausente e worktree CLEAN antes/depois no Windows Server 2025 / Python 3.14.4. CI #46679432046 terminou SUCCESS; o artefato JSON `chronos-r2-windows-46679432046` (ID `15504099762`) tem digest SHA-256 `cb60fc3940ed7152c69dbd0319551bfe0d2a16dea5431fb9351421ccfb5eb0f4`. Oracle SHA-256 `3e27b3d387b0af3fa30fd78626e8fd3cc00e1ef289e7b68192c5b3d838a494fb`; runner SHA-256 `de284c4ed3da81573468ea294dfdeefb18adf0e72cb9ae894d2ded8e74b2ed76`. Essa evidência pertence apenas àquele SHA/runner e não valida esta cópia isolada.

Evidência histórica adicional: no SHA `11599ef7049f79ce036e3b850e794fcbabf142eb`, o runner executou 310/310 testes (49 candidatos), zero failures/errors, mutation PASS, first divergence ausente e worktree CLEAN no Windows Server 2025 / Python 3.14.4. CI #46680916599 terminou SUCCESS; o artefato JSON `chronos-r2-windows-46680916599` (ID `15504789077`) tem digest SHA-256 `e1c289cce946717533311bc3a82cec8857d62da8c6d194793392c82fedc48579`. Essa evidência pertence apenas àquele SHA/runner e não valida esta cópia isolada.

Mesmo que todos os testes passem, o resultado demonstra apenas a consistência do modelo abstrato e dos casos implementados. Não demonstra:
- completude do conjunto de participantes do perfil;
- fronteira de parada real de um domínio em execução;
- ausência de corrida em um runtime concorrente;
- semântica física de SMS/Z80/VDP/PSG;
- algoritmo de fechamento global W;
- autorização para código de produção.

## 6. Próximos passos antes de ampliar o candidato

1. Confirmar no CI o incremento de conversão no SHA exato, incluindo o resultado R2 e hashes.
2. Ampliar a declaração de perfil para evidência verificável de completude de dependências/Affected(k); o status `COMPLETE` permanece apenas uma afirmação tipada.
3. Modelar safe-boundary proof para grants em execução, incluindo os dois resultados: admissão válida após P_d observado e LateInput sem rollback quando P_d já ultrapassou a entrada.
4. Modelar replay/snapshot completo do ledger e somente então estudar fechamento W com evidências compostas.
5. Submeter o candidato a revisão adversarial independente, mantendo intacto o artefato histórico do oracle R2.

**Decisão:** manter como draft/candidato. Nenhum merge, nenhuma alteração de baseline e nenhuma autorização de implementação de produção são solicitados por este incremento.

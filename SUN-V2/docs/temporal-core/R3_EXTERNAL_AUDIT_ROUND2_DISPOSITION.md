# SUN V2 — Disposição da Auditoria Externa R3 (Rodada 2)

- Repositório: `leonardo201800478/SUN`
- SHA de referência auditado: `b6acdeb1f4cd0e1649b59bc714a57073e2c82266`
- Base desta documentação: branch criada diretamente do SHA de referência acima.
- Natureza: registro de auditoria e limitações; não é closeout de R3 nem aprovação de gate.

## 1. Parecer recebido

A auditoria externa da rodada 2 emitiu **PASS WITH LIMITATIONS**, exclusivamente para o SHA de referência. O auditor examinou o bundle textual combinado e o manifesto, mas declarou que não recebeu no contexto os cinco bundles separados nem os arquivos Rust/Python neles contidos. Também não dispunha de shell para recalcular SHA-256 ou executar testes.

O parecer é aceito como evidência positiva de consistência documental e de leitura dos workflows e documentos normativos efetivamente disponíveis. Não é aceito como certificação independente da implementação dos protótipos, dos oráculos ou de execução de testes.

## 2. Escopo efetivamente corroborado

Conforme o relatório externo:

- Workflows: inspeção estática da configuração de CI, isolamento V1/V2, execução separada de R2/R2-B, validação R3 e regra explícita de que `SKIPPED` não equivale a `PASS`.
- Documentação normativa: leitura de `PROJECT_INSTRUCTIONS.md`, `README.md`, `ROADMAP.md` e trecho de `WORK_STATE.md`.
- Estado de evidência: preservação de FUP-01/W05 como PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; C16 sintético; F-03 limitado à classe de mutação exercitada; F-08 como limitação/escopo.
- Independência: R2 v0.3.22 permanece o único oráculo independente aprovado; R2-B é derivado.
- Governança: R3 permanece HOLD / NÃO APROVADO e nenhum candidato foi selecionado.

Esses pontos são registrados como **conclusões do auditor sobre os materiais que ele efetivamente leu**, não como nova execução ou reprodução independente dos resultados históricos.

## 3. Limitações que permanecem abertas

### F-AUD2-01 — SHA documental e identificação do snapshot

O closeout subsequente deverá identificar inequivocamente o SHA congelado `b6acdeb1f4cd0e1649b59bc714a57073e2c82266`, sem confundi-lo com os SHAs de preflight ou de commits documentais anteriores.

### F-AUD2-02 — Addenda históricos supersedidos

Os documentos centrais preservam registros históricos que mencionam estados antigos de R4/R5, em conflito aparente com os banners atuais. O relatório considera os banners vigentes claros, mas identifica risco de leitura parcial por ferramentas automatizadas.

Disposição: manter o histórico auditável; não apagar nem reescrever decisões históricas nesta alteração. Uma revisão editorial posterior deverá separar visualmente registros supersedidos do estado normativo atual, sem alterar o conteúdo histórico nem promover gates.

### F-AUD2-03 — Cobertura técnica incompleta da auditoria externa

O auditor não leu os módulos Rust, os scripts Python de benchmark/protótipo e os arquivos de referência/candidato listados no manifesto. Não executou testes, benchmarks ou mutações. A verificação criptográfica ponta a ponta também não foi realizada por ele.

Disposição: manter como limitação aberta e solicitar rodada complementar direcionada aos cinco bundles temáticos completos.

## 4. Divergência de transcrição do SHA-256 do ZIP-fonte

O relatório da rodada 2 transcreveu na linha de identificação do ZIP-fonte:

`61672173f375bd60f37a0d1ab69af9babc377c2f832a8d44b3f3d6031895c0db`

O valor registrado na verificação local anterior do pacote foi:

`61672173f375bd60f37a0d1ab69af9babc377c2f832b8a44b3f3d6031895c0db`

Os valores diferem no trecho `...832a8d44...` versus `...832b8a44...`. Portanto, o valor do relatório externo deve ser tratado como provável erro de transcrição, não como confirmação criptográfica. A rodada complementar deve recalcular o hash diretamente do ZIP binário original, quando disponível, e registrar o resultado, tamanho e arquivo exato utilizado. Não substituir o valor em evidência sem essa verificação direta.

## 5. Findings e disposição

| Finding | Disposição | Estado |
|---|---|---|
| F-AUD2-01 — descompasso de SHA documental | Aceitar; closeout deve apontar o SHA congelado exato | Ação documental pendente |
| F-AUD2-02 — addenda históricos supersedidos | Aceitar; preservar histórico e planejar sinalização editorial | Ação editorial pendente |
| F-AUD2-03 — cobertura parcial da auditoria | Aceitar; exigir leitura técnica dos bundles temáticos | Aberto |

## 6. Estado de governança após a rodada 2

- Parecer externo: **PASS WITH LIMITATIONS**.
- Auditoria independente de código/protótipos: **NÃO CONCLUÍDA**.
- Auditoria independente de execução: **NOT RUN**.
- Gate R3: **HOLD / NÃO APROVADO**.
- Candidato: **NO CANDIDATE SELECTED**.
- R4: **NOT STARTED**.
- R5: **NOT APPROVED**.
- Implementação de produção CHRONOS/V2: **NÃO AUTORIZADA**.

Este registro não fecha R3, não aprova candidato, não inicia R4/R5 e não altera contratos R1/R2 nem código de produção.

## 7. Próxima ação

Executar a terceira rodada de auditoria descrita em `R3_EXTERNAL_AUDIT_ROUND3_REQUEST.md`, disponibilizando separadamente os cinco bundles temáticos e o manifesto. A rodada deve produzir matriz de cobertura por arquivo, findings reproduzíveis e distinção explícita entre inspeção estática, hash recalculado e teste realmente executado.

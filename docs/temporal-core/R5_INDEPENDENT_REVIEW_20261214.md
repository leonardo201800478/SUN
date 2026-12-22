# SUN V2 — revisão independente do pacote R5

**Data:** 2026-12-14
**Baseline examinado:** `d33ccec1e00bd29c68033c42240290edba01f6cb`
**Escopo:** semântica de F contra R1/R2; consistência dos gates pós-R5; governança do closeout e rastreabilidade documental.
**Natureza:** três revisões independentes somente de leitura; não alteraram arquivos nem executaram código de produção.

## Vereditos iniciais

| Eixo | Veredito | Resultado |
|---|---|---|
| Semântica de F contra R1/R2 | `NO SEMANTIC BLOCKER FOUND` | F não conflita com os contratos analisados. P-F, C16 e modelos Python não foram promovidos a evidência de runtime ou hardware. |
| Gates pós-R5 | `NO POST-R5 GATE BLOCKER FOUND` | BUS-A01/A04 continuam NOT FIXED; gaps e estados W05–W09/R2 permanecem limitados; operações dependentes e snapshot integral SMS seguem bloqueados. |
| Governança e consistência | `BLOCKED` antes das correções abaixo | Foram identificadas quatro inconsistências que impediam um closeout normativamente coerente. |

## Findings de governança e disposições

### R5-GOV-01 — estados contraditórios no registro do responsável

- **Severidade:** Alta; bloqueador de closeout documental.
- **Localização:** `R5_OWNER_DECISION_RECORD_20261214.md`, §§1, 3–6 e 8–10, comparados ao addendum §§129–148; cabeçalhos dos ADRs 0006–0009.
- **Requisito afetado:** uma única fonte de verdade deve distinguir decisões aceitas, obrigações normativas de R1 e decisões ainda não tomadas.
- **Contraexemplo concreto:** o cabeçalho dizia ADR-0006/0008/0009 ADOPTED enquanto §§1, 4, 5, 6, 8 e 9 estavam PENDING; o addendum afirmava execução serial adotada sem decisão de responsável registrada; outros ADRs diziam que F não aprovava serial nem R5.
- **Correção mínima:** registrar as palavras de aprovação efetivamente dadas, separar decisões do responsável de requisitos já impostos por R1 e alinhar cada ADR ao mesmo estado.
- **Disposição neste branch:** aplicado. F, limites operacionais e aceitação das limitações estão vinculados à aprovação explícita do responsável; serial inicial foi aprovado em resposta posterior. Tempo/deadlines são registrados como requisitos de conformidade com R1, sem antecipar representação concreta. Estados duplicados foram harmonizados.

### R5-GOV-02 — Roadmap contradiz a fronteira R5/gates pós-R5

- **Severidade:** Alta; bloqueador de governança.
- **Localização:** `ROADMAP.md`, §3, itens de precondições e critério de saída; cabeçalhos vigentes do roadmap e de `PROJECT_INSTRUCTIONS.md`.
- **Requisito afetado:** diferenciar aprovação arquitetural de implementação/integração e habilitação por operação, evitando circularidade com a proibição de produção pré-R5.
- **Contraexemplo concreto:** o texto exigia “resolver” BUS-A01/A04 e fechar snapshot como condição para R5, enquanto ADR-0006 e o plano pós-R5 mantinham esses trabalhos em gates de integração posteriores e operações dependentes em `BlockUnresolved`.
- **Correção mínima:** corrigir BUS-A01/A04 e snapshot como gates pós-R5 antes de habilitar operações ou snapshot; manter R5 responsável por aceitar a arquitetura, os limites e o plano verificável.
- **Disposição neste branch:** aplicado no §3 e nos resumos atuais do roadmap. As violações seguem NOT FIXED e não foram convertidas em limitações operacionais aceitas.

### R5-GOV-03 — baseline e SHA do closeout não identificavam o pacote revisado

- **Severidade:** Média; bloqueador de rastreabilidade.
- **Localização:** `R5_CLOSEOUT_20261214.md`, cabeçalho, §§7–8 e 10.
- **Requisito afetado:** vincular parecer, decisão e checks a snapshots exatos; distinguir baseline normativa, baseline examinada e SHA final do pacote.
- **Contraexemplo concreto:** o closeout nomeava `c50ae9638b24d0c86ca7c850b4fe081dc7b894af` como main auditada, mas as revisões independentes foram feitas sobre `d33ccec1e00bd29c68033c42240290edba01f6cb`; o SHA final e os checks do pacote candidato ainda não existiam.
- **Correção mínima:** registrar `d33...` como baseline examinada, manter R1/R2 como baseline normativa e registrar SHA/URL da PR e IDs/resultados dos checks quando disponíveis.
- **Disposição neste branch:** baseline examinada corrigida. Quando este parecer inicial foi redigido, o SHA final e os checks da PR ainda não existiam; o estado atual é acompanhado no HEAD da PR #1711. Cada novo commit exige revisão e checks aplicáveis nesse novo SHA.

### R5-GOV-04 — revisão independente não estava registrada no repositório

- **Severidade:** Média; bloqueador para fechar a condição de revisão.
- **Localização:** `R5_CLOSEOUT_20261214.md`, §8; ausência de artefato de revisão no pacote.
- **Requisito afetado:** demonstrar revisão adversarial independente dos contratos, decisões e limitações.
- **Contraexemplo concreto:** o closeout dizia que segundo revisor independente estava pendente, embora três avaliações separadas já tivessem ocorrido fora do repositório.
- **Correção mínima:** registrar escopo, baseline, vereditos, findings, limitações e disposição em artefato versionado, sem chamar essa revisão de aprovação humana do responsável.
- **Disposição neste branch:** este documento registra as três revisões iniciais. A revisão final deve ser registrada para o HEAD atual da PR #1711; qualquer novo commit exige revalidá-la nesse SHA.

## Limites preservados

As revisões não declaram BUS-A01/A04 corrigidos. BUS-A02..A08 ainda requerem integração por operação. W05 continua PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 candidate-local. R2-T11/T12/R2-B permanecem gaps de cobertura/composição. Snapshot de transação real e snapshot integral SMS permanecem NOT IMPLEMENTED / BLOCKED. P-F não foi prototipado ou medido. C16 continua sintético e não prova runtime Rust, gameplay SUN, frame pacing ou hardware.

## Estado da revisão após as correções

Os findings de governança foram tratados nos documentos do branch. O parecer inicial acima permanece ligado ao baseline `d33ccec1e00bd29c68033c42240290edba01f6cb`.

### Revisão complementar do commit `94a61e2d4bbe06f55502b9a5d2c2fa92441b1747`

**Veredito:** `BLOCKED` para autorização de produção. A revisão estática não encontrou nova inconsistência textual bloqueadora no escopo examinado. A revisão e os checks aplicáveis ainda não foram confirmados no remoto para este SHA; isso significa `NOT RUN/NOT VERIFIED`, não falha de CI. A comparação revisada abrangeu 21 arquivos Markdown, incluindo as instruções, roadmap, closeout, ADRs, gates pós-R5 e escopo SMS.

**Finding operacional:** o relatório inicial não era uma revisão final do HEAD atual, e não havia resultado de checks aplicáveis para o commit `94a61e2`. A revisão complementar registra este commit, mas a atualização deste próprio documento cria um novo SHA. Após publicar essa alteração, repetir a revisão no novo HEAD e registrar/verificar os checks desse mesmo SHA. `SKIPPED` não é `PASS`.

Os riscos e limites técnicos listados acima permanecem inalterados. A aprovação arquitetural R5 do responsável não autoriza produção enquanto a revisão final e os checks aplicáveis não passarem no HEAD atual da PR #1711. Qualquer commit novo exige repetir a validação; a PR deve permanecer aberta e sem merge.

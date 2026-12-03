# CHRONOS — auditoria e plano de consolidação das PRs abertas

**Data:** 2026-12-03  
**Escopo:** PRs #1410, #1411, #1420–#1431, #1434, #1440 e #1446.  
**Baseline de comparação:** `main` em `42e334497dd2869df38d9acf9c37a610c0937736`.  
**Natureza:** auditoria documental e plano de reorganização; não aprova R1 v0.3.19/R2-B e não autoriza código CHRONOS de produção.

## 1. Estado normativo que deve ser preservado

- R0–R5 permanecem encerrados conforme os closeouts canônicos; R1 v0.3.18 e R2 são aprovados, R3 foi encerrado sem candidato selecionado e R5 foi aprovado com limitações aceitas.
- R1 v0.3.19/R2-B é uma linha candidata não aprovada. Não substituir o texto R1 aprovado nem modificar silenciosamente o oracle R2 aprovado.
- A integração SMS permanece a prioridade de produção; a primeira máquina SMS vertical/F2 continua BLOCKED/NOT RUN conforme WORK_STATE.
- CI verde em SHA histórico não valida o HEAD atual nem concede aprovação arquitetural.

## 2. Resultado da auditoria de branches

As 17 PRs listadas abaixo permaneciam abertas e em draft na consulta de 2026-12-03. Os HEADs foram comparados com a baseline indicada. Todas divergiam da main; os números ahead/behind abaixo são medidas de commits, não medidas de conteúdo exclusivo.

| PR | HEAD observado | Relação / conteúdo | Disposição |
|---|---|---|---|
| #1410 | `0f52eca7150b322a12f75800714e65090ee46ad2` | Desenho P_d/H_d, um documento novo; base main. | Preservar como proposta documental; corrigir referências históricas de status e revalidar contra main. |
| #1411 | `022b6ffa564dbedb5d7012bc6e9946439bc8783f` | Protótipo P_d/H_d; adiciona modelo/testes e altera README do oracle aprovado. | Preservar o protótipo, mas realocar para namespace candidato próprio; não alterar README/oracle canônico. |
| #1420 | `1842f7e55c3f2853729aefa079b5fcf1499f28cd` | Documento de resolução dos blockers; base main antiga. | Preservar como análise não normativa; refresh documental. |
| #1421 | `e4506e67cb2e930e75ff499bef0fea7da3c46571` | R1 v0.3.19/R2-B, alterações de workflow, R1, rastreabilidade, README e módulos/testes de referência. | Não integrar como está. Separar R1 candidato e R2-B do conteúdo normativo/oracle aprovado. |
| #1422 | `14072def52b3eaeaedf29715c4fca52841d6eeab` | Primeira extensão de dispatch/proveniência sobre #1421. | Manter somente como ancestral histórico; extrair alterações exclusivas para linha candidata limpa. |
| #1423 | `2f84b16292202f4dc2533c3c8b9561f8f4891121` | Replay valida relação pai/filho única; empilhada sobre #1422. | Extrair incremento exclusivo, sem manter dependência da branch ancestral. |
| #1424 | `a852ecbe83ca652a3133353c44a8b49f03ef8c6f` | Cobertura adversarial A/B, snapshot e restore; empilhada sobre #1423. | Extrair incremento exclusivo e reexecutar mutações na base limpa. |
| #1425 | `c6077a5097cf6f7867a54ff9db62671a82b9a2b7` | Vincula receipt à revisão do perfil; empilhada sobre #1424. | Extrair incremento exclusivo. |
| #1426 | `167bd42f6c417fa91b8c9c3c821d7836b7e7e651` | Vincula receipt ao descritor da relação; empilhada sobre #1425. | Extrair incremento exclusivo. |
| #1427 | `4f7ec01316cb11066ac5ba4408835760a782c942` | Rejeita links pai duplicados; empilhada sobre #1426. | Extrair teste/mutação exclusivos. |
| #1428 | `86c17a2e362c2ffd971b1891906c454c0e0fc691` | Autentica identidade do parent no replay; empilhada sobre #1427. | Extrair teste/mutação exclusivos. |
| #1429 | `d5d40d1c57f048ff6604548a7bd71d0741dca989` | Discrimina atomicidade do batch de renew no restore; empilhada sobre #1428. | Extrair mutação exclusiva. |
| #1430 | `513193301ce8465b8e0454ccbadf314b44c90d13` | Discrimina monotonicidade do allocator de tokens; empilhada sobre #1429. | Extrair mutação exclusiva; CI histórico não substitui execução na nova base. |
| #1431 | `631b550824ccad1d5ef3996cb1810a0d6153315c` | Confirma consumo terminal de token; empilhada sobre #1430. | Extrair teste/mutação exclusivos. |
| #1434 | `8bba10ab3683d7823df03f442d41e753493228ed` | Fencing por restore epoch; empilhada sobre #1431. | Preservar correção candidata e testes; revalidar restore repetido/antigo. |
| #1440 | `a69605987398cf91ba962e6d7cf1d9286edba609` | Estados terminais em snapshot/restore; empilhada sobre #1434. | Preservar testes/mutações não cobertos pela #1474 e validar sobre oracle atual. |
| #1446 | `534cb88fcc031add985fa367738d703f4e88c1f7` | Dispatch snapshot closure/atomicity; base da PR #1444, que foi fechada como superseded pela #1474. | Não integrar a base antiga. Auditar cada finding contra main e reaplicar apenas o que ainda não estiver coberto. |

## 3. Dependências e risco de empilhamento

A cadeia #1422 → #1423 → #1424 → #1425 → #1426 → #1427 → #1428 → #1429 → #1430 → #1431 → #1434 → #1440 é cumulativa e herda a candidata #1421. Portanto, o diff de cada descendente contra main contém grande parte do trabalho ancestral; não se deve contar cada PR como alteração autônoma nem fechar ancestrais antes de inventariar os incrementos exclusivos.

A #1446 tem uma linhagem divergente: sua base é a #1444, encerrada como substituída pela #1474 (merge SHA `5dc9316adb33595bda138d9560c7cf00273e5631`). A #1474 integrou cobertura R2-T11; isso não prova que todos os findings de dispatch da #1446 estejam cobertos. É necessário comparar os testes específicos com a main antes de descartar qualquer parte.

As PRs #1410/#1411 são uma trilha P_d/H_d distinta. A #1411 altera `SUN-V2/verification/r2_reference/README.md`; essa alteração de status do oracle não deve ser carregada para o baseline aprovado.

## 4. Plano de consolidação seguro

1. **Congelar as PRs antigas:** não fazer merge, rebase, retarget ou close em lote antes de extrair seus incrementos exclusivos.
2. **P_d/H_d documental:** refresh de #1410 em branch nova baseada na main; corrigir status normativo e explicitar limites FACT/INFERENCE/UNKNOWN.
3. **P_d/H_d experimental:** mover o modelo/testes de #1411 para namespace candidato independente (por exemplo, `SUN-V2/verification/candidates/progress_horizon/`), sem tocar no oracle aprovado.
4. **Blockers R1:** refresh de #1420 em branch limpa; manter como documento de proposta. R1 v0.3.18 continua imutável como baseline normativa.
5. **R2-B dispatch/restore:** criar uma única branch candidata limpa a partir da main. Reaplicar os incrementos exclusivos #1421–#1440 em ordem, em diretório de verificação candidato separado. Não alterar `SUN-V2/verification/r2_reference/` nem seus README/traceability canônicos. Comparar cada finding com correções já integradas, incluindo #1474 e commits posteriores.
6. **#1446:** fazer triagem independente contra a main; reaplicar apenas casos ainda ausentes. Não usar #1444 como base.
7. **Validação:** executar suíte de referência e mutation runner completos na branch nova, validar isolamento de diretórios, docs hygiene e workflow. Registrar SHA exato e separar PASS/FAIL/BLOCKED/NOT RUN/SKIPPED.
8. **Fechamento histórico:** somente após a nova PR conter e validar todos os incrementos necessários, fechar as PRs antigas como superseded com link para a substituta e preservar os HEADs históricos.

## 5. Critérios para qualquer publicação

- Nenhum merge de R1 v0.3.19/R2-B ou promoção de gate sem revisão formal explícita.
- Nenhuma implementação CHRONOS de produção derivada desses protótipos.
- Nenhuma alteração ao oracle R2 aprovado como efeito colateral da realocação.
- Cada PR nova deve partir da main vigente e ter CI executada no HEAD exato.
- Documentação apenas pode dispensar testes Rust; testes Python/modelo e verificações de workflow continuam obrigatórios quando seus arquivos forem alterados.
- A política de branches/PRs prevalece: publicação na main somente via PR revisada e validada, nunca commit direto.

## 6. Estado desta auditoria

**Concluído:** inventário das 17 PRs, identificação das bases/HEADs, mapeamento do empilhamento, identificação da base obsoleta #1446 e proposta de consolidação.

**Ainda não executado:** extração/reaplicação de código, criação das PRs candidatas de implementação, execução de testes nas novas bases e encerramento das PRs antigas.

**Nenhuma** das PRs antigas foi modificada ou fechada por esta auditoria. Nenhum gate normativo foi alterado.

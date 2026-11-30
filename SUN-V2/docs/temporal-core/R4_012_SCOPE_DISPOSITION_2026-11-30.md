# R4-012 — disposição do limite de escopo dos snapshots P-D/P-E

**Data:** 2026-11-30  
**Escopo da decisão:** evidência dos protótipos descartáveis R3 durante o gate R4  
**Estado:** DISPOSIÇÃO DE ESCOPO REGISTRADA; sujeita à revisão adversarial independente do candidato consolidado  
**R1/R2:** inalterados  
**Produção CHRONOS/V2:** não autorizada

## 1. Decisão

Para fins de R4, os artefatos W09 de P-D e P-E são aceitos exclusivamente como **snapshots candidate-local** dos estados que esses protótipos efetivamente modelam.

A ausência de CPU/Z80, barramento, IRQ/NMI, VDP/VRAM/CRAM, PSG, YM2413 e estado de host nesses artefatos **não é tratada como defeito do protótipo R3 nem como motivo para ampliar artificialmente o escopo de R3**.

Esta decisão não reduz nem satisfaz por antecipação o contrato de snapshot da máquina definido em R1. Em particular:
- R1 §7.4, §11 e §16.10 continuam exigindo snapshots de máquina que preservem os componentes, transações, eventos e efeitos necessários ao corte causal;
- o resultado candidate-local de P-D/P-E não é evidência de que o snapshot integral da máquina SMS esteja implementado ou validado;
- a validação end-to-end do snapshot de máquina permanece requisito explícito para a integração arquitetural e a fatia vertical posterior a R5, com critérios derivados de R1 e sem código de produção antes da aprovação de R5.

## 2. Base factual e classificação

- **FACT:** `r3_candidate_snapshots.py` serializa os campos representados pelos candidatos P-D/P-E, incluindo o TransactionBook W08.
- **FACT:** o módulo declara expressamente que não é snapshot integral da máquina SMS e não representa CPU/VDP/PSG/IRQ ausentes dos candidatos.
- **FACT:** `capture()`, `restore()` e `replay_from_snapshot()` validam o estado candidate-local, a compatibilidade do envelope e a atomicidade da publicação.
- **FACT:** PR #1351 acrescenta rejeição de racionais não reduzidos, preservação do estado ativo e regressões de replay/cursor; PR #1338 já demonstrou rejeição de TransactionBook semanticamente inválido com JSON canônico e digest recalculado.
- **LIMITAÇÃO:** essas evidências demonstram propriedades dos modelos candidate-local, não serialização integral de uma máquina SMS.
- **UNKNOWN:** não há ainda implementação integrada de máquina SMS no V2 que permita testar o contrato completo de R1 §16.10 em uma máquina executável.

## 3. Critérios de aceite para o escopo R4

1. Toda documentação e apresentação de resultados deve chamar os artefatos atuais de snapshots candidate-local P-D/P-E.
2. Nenhum relatório pode afirmar que esses artefatos validam snapshot integral SMS ou satisfazem por si só R1 C11.
3. A correção de canonicalização deve rejeitar frações não reduzidas e tipos numéricos não exatos antes de publicar estado.
4. Restore incompatível deve preservar por identidade o estado ativo e não expor estado restaurado parcial.
5. Replay inválido deve preservar o estado-base, não invocar aplicação de operações inválidas e não avançar cursor.
6. O candidato consolidado deve executar os testes R3 aplicáveis em Linux e Windows e preservar a referência independente R2.
7. O parecer independente deve verificar a fronteira de escopo e registrar o snapshot integral SMS como trabalho futuro, não como PASS atual.

## 4. Não objetivos

- Não implementar snapshot integral SMS dentro do protótipo R3.
- Não alterar R1 v0.3.18, R2 ou o modelo independente.
- Não inferir o estado de componentes ausentes.
- Não tratar digest SHA-256 como autenticação.
- Não introduzir código de produção CHRONOS/V2 nem iniciar R5.

## 5. Rastreabilidade

- Finding: issue #1336.
- Correção candidate-local de canonicalização: PR #1351.
- Teste de restore semântico com digest válido: PR #1338.
- Disposição de irreversibilidade independente: `R4_010_DISPOSITION_2026-11-29.md`.
- Disposição S8/S9/preflight: `R4_011_S10_RESIDUAL_AUDIT.md`.

**Status:** a questão de escopo R4-012 está disposta para o gate R4 nos limites acima. R4-012 só pode ser encerrado após revisão independente do SHA consolidado e aceitação formal do parecer. R4 continua NOT APPROVED; R5 continua BLOCKED.

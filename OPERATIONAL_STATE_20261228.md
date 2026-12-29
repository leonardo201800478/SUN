## Checkpoint operacional — 29/12/2026

- Main confirmado após PR #2213: `ef09fafafc0ad68b0c02c1a6bd2a9bce9ee65c43`.
- PRs #2210–#2213 integradas; #2213 moveu `LD A,(nn)`/`LD (nn),A` para dispatch BASE. CI da PR PASS no HEAD `5c4aa26b10385cc67367857012cbbb4bff502edb`; CI pós-merge: NOT RUN.
- F1 permanece IN PROGRESS: dispatch BASE incremental não é o executor direto completo; cursor geral retomável e migração do fluxo normal ainda pendentes.
- Próxima fatia em implementação: dispatch CPU-local de `LD HL,(nn)` e `LD (nn),HL`, preservando no sequenciador os fetches, transações reais, WAIT, SAMPLE/COMMIT, PC/R, timestamps e snapshot.
- CI da PR #2213: workspace Rust, componentes SMS, Release e A08-5 PASS; R4 PASS; R3 e higiene documental SKIPPED por não aplicabilidade. Pós-merge NOT RUN.
- Nenhum ganho de desempenho, equivalência integral ou gameplay é declarado.

## Checkpoint operacional — 29/12/2026

- Main confirmado: `9cad212c46c792363849ab022062d470ec936131`.
- PR #2210 (loads imediatos BASE) e PR #2211 (aritmética de pares BASE) estão integradas. PR #2211: gates da PR PASS no HEAD `0258b30773da50ff11628785184a394ab6a3d33e`; CI pós-merge no SHA acima: NOT RUN.
- F1 continua IN PROGRESS. A extração de dispatchers BASE não conclui o executor direto nem remove o sequenciador antigo.
- Próxima fatia: preparar por dispatch BASE as operações `LD A,(BC)/(DE)` e `LD (BC)/(DE),A`, mantendo o sequenciador como dono das transações reais, WAIT, SAMPLE/COMMIT, PC/R e fronteiras.
- Esta PR também preserva a limitação: testes condicionais de ROM não executados; nenhum gameplay ou ganho de desempenho é declarado.

# OPERATIONAL_STATE — 28/12/2026

## Main e evidência confirmada

- Main atual: `ae779ea8ec6c8901e5409eacbad95a29c9a7fa9d`.
- PR #2199 MERGED em `ed8beb0e0900265663c3ddf2c7a06b402217dce6`; CI PR #52371119220 e pós-merge #52372057433 SUCCESS.
- PR #2200 MERGED em `2b718d1291eda38d10a45f7ddcce94108a75cc7b`; CI PR #52375570342 e pós-merge #52376311951 SUCCESS; R4 adversarial #52375570373 SUCCESS.
- Main contém 512 workload probes DDCB/FDCB PASS e 92/92 prefix sequences VALIDATED.

## Estado Z80

- F1 — primeira fatia PASS; migração IN PROGRESS. O lote seguro de T-states internos com preview/commit CHRONOS e integração PSG foi integrado por PR #2199. Não substitui o sequenciador por executor direto completo.
- F2 — IN PROGRESS na validação do Z80 atual; migração do executor direto ainda NOT STARTED. DDCB/FDCB tem 512 probes de workload PASS no sequenciador atual; isso não equivale à migração das famílias para o executor novo.
- E7 CLOSED somente para `SMS1_NTSC_JAPAN`; E8/ZEXDOC/ZEXALL NOT RUN até pré-requisitos e ROMs locais verificadas por hash. Nenhuma ROM/BIOS foi usada nesta fatia.
- BASE 253 probes PASS, 2 PREFIX_PENDING (DD/FD), 1 ED prefix EXPECTED_UNSUPPORTED; CB 256; ED 78 implementados e 178 reserved/undefined fail-closed; DD/FD 253 cada; DDCB/FDCB 256 cada.

## Próxima unidade de produção

Branch ativa: `feat/z80-cb-dispatch-module-02`.

A unidade extrai o dispatch estático CB para `crates/z80-core/src/execute/cb.rs`, mantendo M1 SAMPLE como pré-condição, transações tipadas de memória, identidade dos transaction IDs, flags, PC/R e fronteira de instrução. O módulo não acessa CHRONOS, bus ou dispositivos diretamente; continua dentro do único `z80-core`.

## Aceites ainda ausentes

- Executor direto completo e cursor retomável para as sete famílias.
- Equivalência diferencial integral de instruções, bus, WAIT, IRQ/NMI, snapshots e replay no novo caminho.
- Integração real de CPU/memória/mapper/VDP/PSG em sessão SMS.
- Frame efetivamente apresentado, PCM renderizado e áudio físico audível.
- GUI WGPU/Vulkan validada em runtime de produção e gameplay reproduzível.

Jobs ROM/runtime e ferramentas condicionais dos workflows recentes foram SKIPPED; não são PASS. O benchmark #2197/#2199 permanece descartável e não prova desempenho do runtime integrado.

> **SNAPSHOT HISTÓRICO — 20261224.** Este arquivo registra o estado da main no corte indicado. Foi supersedido pelo [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md); preservar os registros e SHAs abaixo como evidência histórica, não como status atual.

---

# SUN V2 — estado operacional (24/12/2026)

**Baseline de produção após PR #2051:** `dde5d8e4e945f4b05a846bb6bfe6b6f17fe4a724`.
**Checkpoint documental posterior:** PR #2052, MERGED por squash no SHA `4acdd12e7750876ca822d9e2301110c82eba6dfa`; CI pós-merge [run #51477722653](https://github.com/leonardo201800478/SUN/actions/runs/51477722653) = SUCCESS nesse SHA.
**Última integração de produção registrada neste documento:** PR #2051 — teste de integração do pipeline de frame SMS.
**Estado de PRs no checkpoint pós-PR #2051:** nenhuma PR aberta. Esta linha é histórica; confirme o estado atual diretamente no GitHub.

## 1. PR #2051 — integração do frame pipeline

- **PR:** [#2051](https://github.com/leonardo201800478/SUN/pull/2051), MERGED por squash.
- **HEAD validado da PR:** `ef631df701d8da8cb764abc3129ac387d908f81f`.
- **Merge SHA / main:** `dde5d8e4e945f4b05a846bb6bfe6b6f17fe4a724`.
- **Escopo:** somente `crates/sms-runtime/tests/frame_pipeline.rs`; nenhum código de produção foi alterado.
- **Cobertura:** percorre as 192 linhas ativas usando `SmsRuntime → CHRONOS → VDP raster dispatch → render RGB8 → SmsRuntimeFrameAssembler`; valida `FrameComplete`, índice do frame, quantidade/índices de scanlines e cursor final.
- **Limites:** fronteiras de linha e timestamps são fixtures sintéticas fornecidas pelo chamador. O teste não define duração física da scanline, fase/epoch/reset, geração raster autônoma ou VBlank; não prova boot, execução de ROM, gameplay, frame pacing ou temporização física.

## 2. CI pós-merge no SHA exato

Run `51476652625`, evento `push`, branch `main`, HEAD `dde5d8e4e945f4b05a846bb6bfe6b6f17fe4a724`:

| Check aplicável | Resultado |
|---|---|
| V2 change impact classification (inclui patch whitespace) | PASS |
| Windows Rust workspace regression (fmt, Clippy, unit + integration tests) | PASS |
| Linux A08-5 canonical byte/digest regression | PASS |
| Windows Rust release build (fmt, Clippy, desktop tests, Release build) | PASS |
| Rust quality and unit regression | PASS |

Jobs condicionais marcados SKIPPED foram mantidos como não aplicáveis e **não** contados como PASS. A execução pós-merge terminou com conclusão SUCCESS.

## 3. Estado de produção e gates

| Área | Estado |
|---|---|
| G0 | PASS |
| G1 — ROM/gameplay | DEFERRED até existir runtime SMS executável |
| G2 — memória/I/O | PARTIAL / OPEN |
| G3 — runtime SMS | IN PROGRESS |
| G4–G7 | NOT RUN |
| Z80 E7 | OPEN |
| Z80 E8 / ZEXDOC / ZEXALL | BLOCKED até fechamento de E7 |
| SMS-MEM-002 mapper writes | OPEN / BLOCKED |
| SMS-IO-001 | UNKNOWN / BLOCKED; produção permanece `BlockUnresolved` |
| SMS-IRQ-001 | OPEN; entrega operacional de IRQ não implementada |
| SMS-TIME-001 | OPEN; phase/epoch/reset e ordenação causal permanecem UNKNOWN |
| Sessão SMS desktop | Não conectada a runtime executável |

PR #2050 (`perf(vdp): specialize sprite scanline capacity`) permanece em HOLD; não foi integrada nem reaberta. Não há PR de produção pendente ou empilhada.

## 4. Restrições vigentes

- CHRONOS é a única autoridade temporal; execução serial.
- GUI é host de apresentação/entrada e não emula, agenda nem avança ciclos.
- Não copiar arquitetura V1.
- Preservar `BlockUnresolved`, UNKNOWNs e resultados explícitos de operação não suportada.
- Não inferir mapper, I/O, IRQ, raster clock, phase, epoch, reset, causal ordering ou microtiming.
- ROMs e BIOS permanecem locais; nunca versionar conteúdo proprietário.
- SG-1000 só após estabilização do SMS.
- Uma PR de produção por vez; revisão final e todos os checks aplicáveis PASS no HEAD exato antes do merge; depois verificar CI pós-merge no SHA resultante.

## 5. Próximas ações

1. Auditar a fronteira entre host/media, `SmsMachine`, `SmsRuntime` e presenter para selecionar uma fatia vertical de sessão SMS que não dependa de mapper, production I/O, IRQ ou raster timing ainda bloqueados.
2. Manter E7 como pendência independente; não iniciar E8 nem selecionar nova família Z80 sem workload/trace permitido e contrato completo. A matriz sintética existente é instrumento de regressão, não evidência de demanda de jogos.
3. Depois da auditoria, implementar somente a menor unidade autorizada em branch/PR, com testes por subsistema e validação integral no HEAD final.

**Classificação de evidência:** FACT = comportamento diretamente sustentado por código/teste/contrato; OBSERVATION = comportamento observado em fixture/referência; HYPOTHESIS = proposta ainda não demonstrada; UNKNOWN = não resolvido. Não promover UNKNOWN a FACT.

## 6. Histórico

Para a linha de base anterior, detalhes de PRs e evidências históricas, consulte [OPERATIONAL_STATE_20261223.md](OPERATIONAL_STATE_20261223.md). O presente documento registra apenas o estado posterior à integração #2051 e substitui o cabeçalho operacional antigo dos documentos raiz.

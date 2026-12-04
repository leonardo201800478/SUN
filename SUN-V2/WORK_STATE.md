# SUN V2 — estado de trabalho e continuidade

**Documento operacional canônico:** este arquivo registra o ponto exato do trabalho ativo e permite retomar em outro chat sem depender de memória conversacional.
**Última atualização:** 2026-12-04
**Branch desta atualização:** `docs/psg-reference-build-closeout`
**Baseline histórica da main após a PR #1494:** `89e9562a792d1e8b0a70dfb74ee6bd9ab4a6ab08` (não é o HEAD atual).
**HEAD da main após SMS-MEM-001:** `7fa9530b2d5d706f50de3774bddb77984441ead1` (merge da PR #1500).
**HEAD da main após closeout documental #1501:** `c9d7eb170ed904c0a6f64f8957bc260bf1f4590e` (base da fatia VDP-SMS1-001).
**HEAD da main após PR #1502:** `826610e144c2cbc367305c5d80a7b26e02993d5f` (VDP device-state core integrado).
**HEAD da main após PR #1505:** `f838fa322042b6b6f85f25ce68f5cc94cdd29cbf` (Z80-IO-001 merge record e limites publicados).
**HEAD da main após PR #1507:** `4fb9e4ae70dc3625f7fe8a9955b131e095bf3ca4` (SMS I/O evidence ledger, VDP mirror regression e status known-mask semantics).
**HEAD da main após PR #1508:** `a5e787cc3f0c8181dfb757087b441d972ea63f82` (closeout documental do SMS I/O evidence ledger).
**HEAD da main após PR #1510:** `634a39559fc6620a7825f874e7c618fb608d8dd3` (SMS1 PSG digital-core contract ledger).
**HEAD da main após PR #1511:** `4eba9aa79448d635714f7ec843ba2374a2d26abf` (closeout documental do contrato PSG SMS1).
**HEAD da main após PR #1512:** `f43af38213499c1890b0b35806cef579a573cb45` (vetores LFSR derivados e discrepância de clock do ruído).
**HEAD da main após PR #1513:** `dbc1c10f84e04b84984dbb676d3e263a7b78aef5` (closeout documental da atualização de evidências PSG).
**HEAD da main após PR #1514:** `97662c75ba44fd741488cc8a737ee4c202ec64a2` (closeout final de SMS-PSG-002).
**HEAD da main após PR #1515:** `7353c09012d7e0a16498fa718a0a337628418bff` (primeiro núcleo digital SMS1 PSG).
**HEAD da main após PR #1516:** `b3b668fd640df217981214544935232df594d3ab` (closeout documental do núcleo digital PSG).
**HEAD da main após PR #1517:** `acff39859deba7b3028bac2ea7c3bf543df08460` (revisão adversarial e testes adicionais do PSG).
**HEAD da main após PR #1518:** `04a672c2e6bde67d07b37f1b82bce71d466a769c` (closeout da revisão adversarial).
**HEAD da main após PR #1519:** `448c8b587302bd4a13b8cfd9f09e74cdebcbb7bc` (domínio de clock Z80/PSG e modelo de tone countdown).
**HEAD da main após PR #1520:** `e13b3b040171aacc115b7fb811a4a0068835e6bf` (PSG write-select e latch-edge evidence).
**HEAD da main após PR #1521:** `d4ea09fa6a7b790f55eb82196997d474239a0975` (correção da classe de endereço da equação Bus Signals).
**HEAD da main após PR #1526:** `fe50a53a1054d9fd6eddca73d2adbcaf03a9e84d` (benchmark Release device-local do PSG SMS1 e relatório de desempenho).
**HEAD da main após PR #1527:** `3e2019ed50e81c20a65cd95d14cc7006a0d70944` (closeout do benchmark PSG e atualização do estado operacional).
**HEAD da main após PR #1530:** `906fb4e88bcfaff3efb8613086134f32ad6df3f5` (benchmark de todos os modos de ruído do PSG SMS1).
**HEAD da main após PR #1547:** `00203221ba4cf223528644f3386beee5f8076bcd` (auditoria diferencial PSG SMS1 GEAR-001–006 e probes ares v148).
**HEAD da main após PR #1548:** `af426831dfaa15c43228fb1da4d6c31b233c0452` (workflow de referência ares-only; MAME source-only).
**Regra:** este registro operacional não substitui contratos, ADRs, closeouts, código ou evidências vinculadas a SHA. A governança normativa V2 versionada em `SUN-V2/PROJECT_INSTRUCTIONS.md` prevalece sobre instruções históricas da V1.

## Atualização operacional — 2026-12-04

### PSG-ARES-OUTPUT-001 — closeout da captura e comparação compilada

- PR #1551, branch `research/psg-pcm-001-capture`, HEAD efetivamente validado pela execução #47341748807: `76a9249dab6303a9b460d1c026980c408fa1de50`. PR permanece OPEN e não integrada. O closeout anterior em `49b19a9afc89912a7e070526c44831d643691901` é histórico, não o HEAD desta execução.
- Ares v148 pinned (`0aafd85789215e84e1e43415c07d4c88461b7899`) build + captura PSG-only PCM/digital trace: workflow [47336421238](https://github.com/leonardo201800478/SUN/actions/runs/47336421238) **PASS**; artifact `15842362120`, SHA-256 `8be11509d990f66fca7ea548e7dbae6090da7dd032d2104eb887f48537490b7e`. O filtro captura apenas stream `PSG`, excluindo `YM2413`; a captura anterior com streams misturados foi rejeitada.
- PCM GEAR-005/006: primeiro sample não-zero 110; transição digital `noise_output` ares tick 511; alinhamento esperado/medido 110, erro 0 samples em ambos.
- Job de replay compilado [145054522770](https://github.com/leonardo201800478/SUN/actions/runs/47336421238/job/145054522770) **PASS**: SUN Release Rust 1.99.1 comparado por 8.191 ticks em cada fixture. Counter/flip/LFSR mismatches = 0 nos dois; output-bit mismatches = 3.520 (GEAR-005 white) e 994 (GEAR-006), primeiro mismatch tick 479.
- Classificação: OBSERVATION de equivalência do estado interno comparado e divergência do bit de saída; HYPOTHESIS/INFERENCE de que ares mantém output latch separado do LFSR pós-shift; fase física de saída permanece UNKNOWN. Ares é a referência primária de compatibilidade de software, não prova de silício.
- Gearsystem 3.9.27 permanece **NON-AUTHORITATIVE** e seu job opcional foi SKIPPED. Não usar Gearsystem para arbitrar diferenças, escolher política ou servir como terceiro voto.
- Nenhuma mudança em código de produção PSG, CHRONOS, mixer, CPAL ou YM2413. `Tone2NoiseClockPolicy::BlockUnresolved` permanece. R2/R3 não foram promovidos; gameplay/F2 continuam NOT RUN.
- Próxima investigação: trace discriminante research-only para old/new LFSR bit, ares latched `noise_output`, saída SUN e semântica de reset/hold do latch nos limites de shift, mute e noise-control write. Só reavaliar produção após revisão explícita de evidência.
- Closeout detalhado: `docs/sms/PSG_SMS1_DIFFERENTIAL_EXECUTION_PLAN_001.md`, seção 13.

### PSG-ARES-OUTPUT-001 — output-latch discriminator audit

- Workflow #47341748807 confirmado no HEAD `76a9249dab6303a9b460d1c026980c408fa1de50`: Ares build/capture PASS; SUN compiled differential PASS; Gearsystem SKIPPED. Artifact `15847040577`, ZIP SHA-256 `ccbf59af1276b5b0a58d74f1d6cf1da228191bbf1c5c99b74425193482661b37`.
- Artifact baixado e inspecionado. ROMs: GEAR-005 `9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3`; GEAR-006 `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a`. Ares v148 commit `0aafd85789215e84e1e43415c07d4c88461b7899`; binary SHA-256 `965a87aa33339b13890a9f3dbbddf56c249b7874a296652c49611af3557c2d47`.
- Trace observado: Ares noise_output acompanha o bit 0 do LFSR anterior ao shift nos eventos de tick 479/511. No tick 479, bit anterior 0, bit pós-shift 1 e saída 0; no tick 511, bit anterior 1, bit pós-shift 0 e saída 1. É OBSERVATION da implementação Ares, corroborada pela inspeção de SN76489::Noise::clock(); não é FACT físico.
- GEAR-006 mute/unmute ocorre nos ticks 98/259, antes de noise_output se tornar 1. O LFSR avança cinco vezes durante mute, mas o fixture não testa retenção de latch não-zero. Nenhum fixture reescreve o controle de ruído após latch=1. O trace atual não instrumenta power().
- Status do discriminador: PARTIAL / BLOCKED. Faltam mute pós-latch=1, noise-control rewrite pós-latch=1, runtime cold-power/reset event, eventos explícitos old/new antes/depois e SHA-256 do patch completo de instrumentação. Não selecionar política nem alterar produção.
- Atualização documental: commit `34f22575224072e7375ab229078dd7285b44afe8` adiciona seção 14 ao plano diferencial com fonte, hashes, observações, lacunas e requisitos do próximo experimento.
- Nenhuma alteração de código de produção. Tone2NoiseClockPolicy::BlockUnresolved preservado; Gearsystem não é autoridade; MAME source-only; nenhum gate promovido.
- Próxima etapa: novo trace versionado e fixtures discriminantes em Ares pinned, com manifest de patch hash e comparação compilada exata. Consultar seção 14 do plano antes de implementar.


---

- PR #1547 foi integrada à `main` por squash merge: `00203221ba4cf223528644f3386beee5f8076bcd`. GEAR-001–006 Gearsystem 3.9.27: PASS; GEAR-003: 2048 offsets × 2 repetições, 4096/4096 pares.
- ares v148: GEAR-004/005/006 runtime captures PASS. Diferenças de implementação observadas em GEAR-004 e GEAR-006; GEAR-005 periodic 21/21 estados iguais, white-noise diverge nos índices 13–15 e volta a coincidir no índice 16. GEAR-006 ares avançou o LFSR cinco vezes no intervalo muted (161 clocks PSG); Gearsystem manteve o estado. PCM/output NOT RUN; hardware UNKNOWN.
- Nenhuma alteração no PSG de produção, CHRONOS, mixer, CPAL ou YM2413. R1–R5 não foram promovidos.
- **MAME permanece SOURCE-ONLY.** PR #1548 foi integrada: `.github/workflows/psg-reference-build.yml` e `build_reference_emulators.sh` agora compilam somente ares v148 (`ARES_CORES=ms`), com `cancel-in-progress: true` e path filter que inclui `reference-pins.json`. A execução legada #47313155767 foi cancelada enquanto a etapa de compilação MAME estava em andamento; o log mostra que a compilação começou, mas foi interrompida antes da conclusão e nenhum executável MAME foi produzido/aceito. O artefato legado contém apenas os arquivos ares e não é evidência de MAME. A nova execução ares-only #47314790123 **PASS**, artefato 15831545207; metadata registra `MAME_SOURCE_ONLY_NOT_BUILT` e `EMULATOR_RUNTIME_NOT_RUN`.

---

## 1. Estado executivo

**Fase ativa:** primeira fatia vertical SMS — fechamento de clock/profile e write-acceptance para PSG, preparando integração temporal; pesquisa SMS-IO-001 continua em paralelo. PR #1515 e revisão #1517 integradas; clock-domain Z80/PSG documentado; seleção de frequência regional e write-acceptance de $7F ainda pendentes.
**Subetapa atual:** Z80-IO-001 e a regressão do modelo de espelhamento VDP estão integrados. PR #1507 renomeou `STATUS_DRIVEN_MASK` para `STATUS_KNOWN_MASK`, documentou `$3E/$3F` e registrou a divergência da discussão de 2000. O VDP permanece sem integração de I/O e sem commit plan; escrita VDP permanece BLOCKED pelo commit edge físico UNKNOWN. O crate `sun-sms-psg` foi integrado ao workspace pela PR #1515, com estado digital explícito e avanço por ciclos inteiros; ainda não está integrado ao CHRONOS/máquina. A revisão `PSG_SMS1_CORE_REVIEW_001.md` aceita apenas o limite device-local; frequência regional e bus commit continuam pré-requisitos para integração. SMS Power documenta CPU e PSG no mesmo domínio de clock de sistema; sem conversão externa Z80→PSG.
**Estado das correções:** findings operacionais integrados em `main` pelas PRs #1466 e #1468. O adapter rejeita IDs terminais e preserva o fence em snapshot/restore; o workflow YM2413 usa o executável Python disponibilizado no Windows. CI Windows x64 das duas PRs: SUCCESS.
**Estado do oracle de referência:** 302/302 testes PASS, 22/22 mutantes KILLED, worktree CLEAN no CI #47097440908 (HEAD validado `05d0b4af5298b46b1795807235c94fa177db039a`). A suíte inclui hardening R2-T11, R2-T12 e o modelo auxiliar Z80-INT-002B; não é prova de gameplay.
**Autoridade temporal:** R1 v0.3.18 e R2 continuam APROVADOS; R3 está CLOSED — NO CANDIDATE SELECTED; R4/R5 estão CLOSED, com R5 aprovado e limitações aceitas. A emenda candidata R1 v0.3.19/R2-B permanece NOT APPROVED e contém blockers de comparabilidade causal e atomicidade de replace. Não importar semântica da emenda candidata para produção; trabalhar contra os contratos aprovados e o R5 dossier.
**Próxima fatia autorizada:** avançar na integração SMS (CPU, barramento/memória/cartucho, VDP SMS e PSG SN76489) sob os limites do R5. F2 segue bloqueada até esses subsistemas estarem integrados e validados em conjunto.
**Gate F2:** `NOT RUN / BLOCKED`. Não declarar máquina SMS integrada, compatibilidade de jogos, 60 FPS ou frame pacing sem as validações correspondentes.

### Resumo do que existe

| Área | Estado | Limite explícito |
|---|---|---|
| R0–R5 | `CLOSED` conforme closeouts | R4/R5 têm limitações aceitas; consultar documentos normativos |
| CHRONOS exact-time | `PASS` na fatia publicada | Representação concreta ainda sujeita a prova/testes |
| CHRONOS coordinator | `PASS` delimitado; lifecycle de deadlines parcial | Fundação e `DeadlineBook`/lifecycle owner-managed publicados; sem agenda/dispatcher operacional, admission/watermark global ou orquestração integrada de participantes |
| R2 reference oracle aprovado | `PASS` como evidência independente | 302 testes, 22 mutações direcionadas; não é produção nem prova de gameplay. R3 continua CLOSED |
| R2-B candidate reference model | `PASS` experimental no SHA validado | 384/384 testes, 23/23 mutantes KILLED, Windows x64; isolado em `verification/r2b_candidate/`, sem autoridade normativa |
| P_d/H_d candidate model | `PASS` experimental no SHA validado | 62/62 testes, Windows x64; isolado em `verification/candidates/progress_horizon/`, sem autoridade normativa |
| Z80 core | `PASS` na fatia mínima | M1, NOP, LD A,n e LD (HL),A; não é CPU completa |
| Bus ledger/adapter | `PASS` como primitiva com fence terminal integrado | PR #1466 merged; IDs completados/cancelados não são reabertos após restore. Sem mapa/decode SMS |
| Integração CHRONOS + Z80 + adapter | `IN PROGRESS` | Bridge e handshake T-state publicados; SMS-MEM-001 exercita opcode fetch, leitura e commit de escrita. sun-sms-vdp possui core de estado isolado e sun-sms-psg possui core digital isolado; ainda sem agenda/dispatcher operacional, admission/watermark global, I/O Z80, renderer VDP, integração PSG ou máquina SMS completa |
| Mapa/memória/cartucho SMS | `PASS (SMS-MEM-001)` | Memória, ROM linear, Sega mapper e RAM SMS integrados/testados; SRAM, BIOS e I/O ainda fora do escopo |
| Snapshot composto | `NOT STARTED` | CPU, adapter e coordenador ainda não compõem uma máquina restaurável |
| VDP SMS1 / PSG SN76489 | `IN PROGRESS (VDP core PASS; PSG digital core initial slice)` | `sun-sms-vdp` device-state core integrado; sem I/O Z80, renderer ou timing sub-line. A known-mask de status não é drive-mask elétrica. `sun-sms-psg` core digital inicial MERGED pela PR #1515 (CI #47201032543 PASS): latch/data, tone counters, fixed-noise observation model, LFSR, /16 phase e snapshot explícito; sem integração CHRONOS/I/O/PCM. Tone-2 noise permanece bloqueado por política default; políticas de fase de escrita permanecem explícitas. Revisão adversarial PASS WITH LIMITATIONS; 19 testes unitários no crate; PSG e Z80 compartilham o clock de sistema conforme SMS Power Clock Rate.
| ZEXDOC / ZEXALL | `NOT RUN` | Não iniciar campanha completa antes dos pré-requisitos semânticos |
| ROMs diagnósticas SMS | `NOT RUN` | ROMs locais; não versionar binários |

---



### Fechamento das integrações incrementais — main (2026-12-03)

**Baseline de código pré-merge da PR #1482:** `dae8dd245dffddd95f1e045d3a8102d15960e99d`.

| PR | Merge SHA | Conteúdo e validação |
|---|---|---|
| #1466 | `e0f6f568ca11326536ce0fee25a437721285809d` | Fence de IDs terminais no Z80 bus adapter; CI #47088286186, oráculo YM2413 #47088286268 e benchmark #47088286188 SUCCESS. |
| #1467 | `b76ddf373db430b215db810a7a72cf7239ac6f9d` | Política permanente: uma PR por fatia independente, merge imediato após validação, próxima branch parte da main atual; CI #47089358313 SUCCESS. |
| #1468 | `3d5f5054256a442b24c213fbb055ef66d7e03efd` | Corrige P1 da #1466: usa `python` em vez de `python3` no Windows YM2413; SUN V2 CI #47089585180 e oracle #47089585487 SUCCESS. |
| #1469 | `14876f7612366020fcda78512d4be79303163fe3` | Auditoria histórica Z80-INT-002A alinhada à autoridade R1 v0.3.18 aprovada; CI #47089913589 SUCCESS. |
| #1471 | `53fc9fb9e6f3295da57704a12476b4de0e2d0e34` | Regressão Road Rash SMS: line-counter VDP separado de Pause/NMI; CI #47090628891 SUCCESS. |
| #1474 | `5dc9316adb33595bda138d9560c7cf00273e5631` | R2-T11: 14 testes novos de snapshot e 13 mutantes; 275/275, 15/15 mutantes KILLED, CI #47092223514 SUCCESS. |
| #1475 | `338848c9c2309ef57e5e29c16d0d56dfa0ecb801` | TIME-REP-002: evidências locais u64/u128 e RationalInstant-key; 25/25 e 54/54 grupos equivalentes; CI #47092972471 SUCCESS. Nenhuma seleção de produção. |
| #1476 | `09f168778248a209344edba696a6bcf04e2c67a0` | R2-T12: 8 testes novos de replay e 6 mutantes; 283/283, 21/21 mutantes KILLED, CI #47093383303 SUCCESS. |
| #1477 | `0a0502a9765945db7f3bfdcc6447695239af8f4c` | Z80-INT-002B: modelo independente de handshake com 16 testes; 299/299, 21/21 mutantes KILLED, worktree CLEAN, CI #47094074207 SUCCESS. |
| #1479 | `340957e4e5dcb98c2a00a4f7a092b3b6506fe4ca` | Corrige CREATED snapshot: progress_common deve igualar admitted_at_common, inclusive em coordenada positiva; HEAD validado `9dbef77925af69c55250ce77ecc35b28742664c3`; 300/300, 21/21 mutantes KILLED, CI #47095662029 SUCCESS. |
| #1480 | `8494c5c029b500929a816503f167a1ee0cba86d4` | Reconcilia estados históricos TIME-REP-002, baseline e handshake Z80; CI #47096263575 SUCCESS. |
| #1481 | `dae8dd245dffddd95f1e045d3a8102d15960e99d` | Corrige accepted timestamps monotônicos e applied_ids como prefixo contíguo; HEAD validado `05d0b4af5298b46b1795807235c94fa177db039a`; 302/302, 22/22 mutantes KILLED, CI #47097440908 SUCCESS. |

**Correção da auditoria #1466:** a revisão posterior encontrou P1 no executável Python do workflow Windows; a #1468 corrigiu e validou o problema. O adapter mantém o fence terminal no snapshot/restore, mas rejeita IDs consumidos em vez de reproduzir um resultado terminal armazenado. Isso impede reabertura/reexecução; não declarar replay de resultado terminal.

**Retificações Codex pós-merge:** P2 da #1474 (CREATED em coordenada positiva) corrigido pela #1479; P2/P3 da #1475/#1478 (estados locais NOT RUN e baseline histórica) corrigidos pela #1480; P2 da #1476 (timestamps accepted decrescentes e applied IDs não-prefixo) corrigido pela #1481.

**Limites de validação:** R3 e workflow validation foram SKIPPED nas execuções aplicáveis; não contam como PASS. Nenhum teste de ROM comercial/diagnóstica SMS, F2, compatibilidade de gameplay, frame pacing, input-to-photon ou áudio integrado foi executado. Road Rash RR-SMS-01/02/03 permanece BLOCKED / NOT RUN até a máquina SMS vertical.

**PRs antigas encerradas como superseded:** #1402–#1405, #1408, #1410/#1411, #1420–#1431, #1434, #1440/#1441–#1444, #1446–#1450, #1452–#1459, #1462, #1464, #1470, #1472 e #1473. As PRs #1410/#1411/#1420 e #1421–#1446 foram consolidadas nas PRs #1484, #1490, #1492 e #1494; as demais mantêm seus respectivos registros de substituição. Nenhum histórico foi apagado.

**PR documental desta atualização:** #1503 — closeout de VDP-SMS1-001 (`docs/vdp-sms1-ci-closeout`). PR #1502 (VDP core), #1501 (closeout SMS-MEM-001) e #1500 (SMS-MEM-001) foram integradas; PRs #1496–#1499 foram encerradas como superseded. As 17 PRs CHRONOS originais permanecem encerradas como superseded.

### Consolidação das PRs CHRONOS — 2026-12-03

- **#1484:** desenho P_d/H_d com governança atualizada; merged, SHA `80fa24d7aeb89fdc53b8e1365654376b3e6282ff`.
- **#1488:** auditoria das 17 PRs e plano de consolidação; merged, SHA `92b4359bf08056cfbc9e4a124e307f6cef628dc3`.
- **#1490:** resolução documental candidata dos blockers de deadline; merged, SHA `532e885311e9fa473de3803691addd46a9343e03`.
- **#1492:** modelo P_d/H_d isolado e etapa Windows específica; merged, SHA `58b7f884a24e16f615d161d4fc2f64eca46857ab`. CI #47108342734: suíte R2 canônica PASS e 62/62 testes candidatos PASS.
- **#1494:** modelo R2-B isolado, com cópia completa do oracle aprovado e overlay candidato de dispatch/restore; merged, SHA `89e9562a792d1e8b0a70dfb74ee6bd9ab4a6ab08`.

**Evidência R2-B candidata:** CI Windows x64 #47109766128 no HEAD `38fc0d3d1a05aea858de61b9d54128606b27bad0`: 384/384 testes PASS, 23/23 mutantes KILLED, worktree CLEAN. O primeiro run detectou um mutante sobrevivente no incremento de `cycle_generation`; foi acrescentada asserção discriminante e a execução final matou o mutante. Rust workspace, PowerShell, isolamento V1, docs hygiene, workflow validation e quality/unit regression PASS. R3 ficou SKIPPED; isso não reabre nem aprova R3.

**Isolamento e autoridade:** R1 v0.3.18 e o oracle R2 aprovado permanecem inalterados em seus paths canônicos. Os documentos R1 v0.3.19, traceability R2-B e os módulos/testes R2-B foram publicados apenas em `verification/r2b_candidate/`; P_d/H_d está em `verification/candidates/progress_horizon/`. Ambos são candidatos de pesquisa, não código de produção e não promovem gates. R3 permanece CLOSED — NO CANDIDATE SELECTED. Nenhuma alteração Rust de produção foi feita por esta consolidação.

**Próximo passo:** retomar a fatia vertical SMS autorizada sob R1 v0.3.18/R2 e limitações do R5. Não implementar semântica R1 v0.3.19/R2-B em produção nem declarar F2, gameplay, áudio integrado ou frame pacing validados.

---

## 2. Registro de marcos

Os estados são deliberadamente estritos:

- `NOT STARTED`: ainda não iniciado.
- `IN PROGRESS`: trabalho em andamento, sem critérios de saída satisfeitos.
- `PASS`: todos os critérios de aceitação foram verificados e a evidência está registrada no SHA indicado.
- `FAIL`: teste/critério executado e falhou; registrar reprodução e impacto.
- `BLOCKED`: não pode avançar por dependência ou evidência ausente; nomear o bloqueador.
- `NOT RUN`: execução não realizada. Nunca converter em PASS.
- `DEFERRED`: decisão explícita de adiar; registrar justificativa e condição de retomada.

| ID | Marco | Estado | Evidência / condição |
|---|---|---|---|
| `ARCH-R5` | Autorização arquitetural | `PASS` | ADR-0004/0005 e closeout R5; PR #1364 |
| `TIME-001` | Primitivas CHRONOS exact-time | `PASS` | Publicadas pela PR #1368; ver crate `sun-chronos-time` |
| `COORD-001` | Fundação do coordenador | `PASS` delimitado | PRs #1371–#1373; cross-check R2 limitado, sem agenda/dispatch |
| `Z80-001` | Fatia mínima de CPU + M1 | `PASS` delimitado | PR #1368; NOP, LD A,n, LD (HL),A e testes de integração |
| `BUS-001` | Ledger e adapter transacional | `PASS` como primitiva | PR #1368; WAIT tipado, sample, commit exactly-once e snapshots locais |
| `Z80-INT-001` | Integrar concessões CHRONOS ao Z80/adapter | `IN PROGRESS` | Bridge parcial publicada pela PR #1377; merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`; ainda faltam obrigações causais/deadlines e integração à máquina SMS |
| `TIME-REP-001` | Oráculo bounded para conversão exata, chunk invariance, restore e bordas racionais | `PASS` delimitado | PR #1382; merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`; CI #46578541352 SUCCESS no HEAD `cacae00298dfc0614362e86147b32b82298215d7`; domínio pequeno, não prova overflow global nem congela representação |
| `TIME-REP-002` | Prova de limites/overflow e equivalência diferencial da codificação temporal candidata | `IN PROGRESS` | PR #1387 merge SHA `9d15b4494e8e73a27612fd6f69e8ee285e353db9`; CI #46579877617 SUCCESS; nove vetores de fronteira e 261 testes R2. O benchmark foi publicado pela PR #1389; ainda faltam intervalo de sessão e mapeamento de perfis |
| `TIME-BENCH-001` | Benchmark Rust de aritmética temporal e candidatos de agenda | `PARTIAL` | PR #1389 HEAD `d729ed484b24ef264a5688c2ae09e8a64bd09f86`; CI #46582515168 e benchmark #46582515139 SUCCESS; três processos por OS, 43/43 digests idênticos Linux/Windows. Resultados em `docs/temporal-core/TIME_BENCH_001_RESULTS_2026-12-01.md`. Sem escolha de agenda; capacidade/OOM não modelados |
| `SMS-MEM-001` | Mapa/decode, RAM e cartucho SMS | `PASS` | PR #1500 MERGED; CI #47139795699 SUCCESS no HEAD validado `6d83ba4f59b33c84d30b11294af0ee638cc64b48`; merge SHA `7fa9530b2d5d706f50de3774bddb77984441ead1`. Escopo não inclui VDP/PSG/gameplay |
| `SNAP-001` | Snapshot/restore/replay composto | `NOT STARTED` | Deve preservar estado e transações pendentes sem reexecutar efeitos |
| `VDP-SMS1-001` | VDP SMS1 device-state core | `PASS` | PR #1502 MERGED; CI #47143509617 SUCCESS no HEAD validado `ed09a087b48ca5c779fd554f1c3951ab8d55427b`; merge SHA `826610e144c2cbc367305c5d80a7b26e02993d5f`. Sem clock/renderer/I/O bridge; commit edge de escrita permanece UNKNOWN |
| `Z80-IO-001` | Z80 I/O M-cycles + bridge/adapter | `PASS (PR #1504 MERGED)` | DB/D3 publicados; sem decoder SMS, VDP/PSG ou snapshot composto |
| `PSG-001` | PSG SN76489 mínimo integrado | `NOT STARTED` | Posterior ao contrato de I/O e à estabilização VDP |
| `F2-SMS-001` | Primeira máquina SMS vertical validada | `BLOCKED` | Só avaliar após CPU, barramento/memória/cartucho, VDP e PSG integrados |

Os estados PASS acima qualificam apenas o escopo explicitamente descrito. Não implicam compatibilidade geral, precisão elétrica, performance ou conclusão de F2.

---

## 3. Evidência de baseline

### Publicações relevantes

- **R5:** PR #1364, merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`.
- **Primeira fatia CHRONOS/Z80:** PR #1368, merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`.
- **Fundação do coordenador:** PR #1371; cross-check e correções delimitadas nas PRs #1372 e #1373.
- **Bridge Z80/CHRONOS:** PR #1377, merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`.
- **Oráculo bounded de tempo exato:** PR #1382, merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`.
- **Baseline histórica consultada nesta atualização (2026-12-01):** `a0506fa99730e0a372fdb992e78f5c125706c1be`. **Baseline atual da main:** `340957e4e5dcb98c2a00a4f7a092b3b6506fe4ca`.

### Arquivos de referência do estado atual

- `crates/z80-core/README.md`
- `crates/z80-core/src/lib.rs`
- `crates/bus-core/src/lib.rs`
- `crates/z80-bus-adapter/README.md`
- `crates/z80-bus-adapter/src/lib.rs`
- `crates/z80-bus-adapter/tests/z80_integration.rs`
- `crates/chronos-coordinator/README.md`
- `docs/z80/Z80_CHRONOS_INTEGRATION_CONTRACT.md`
- `docs/z80/Z80_BUS_ADAPTER_CONTRACT.md`
- `docs/z80/Z80_M1_NOP_SLICE.md`
- `docs/temporal-core/CHRONOS_COORDINATOR_FOUNDATION.md`
- `ROADMAP.md`

### Validação conhecida

A PR #1368 registrou três testes de integração da CPU com adapter: NOP via M1, LD A,n via leitura e LD (HL),A com commit exactly-once. Também registrou 96 vetores diferenciais para a fatia CHRONOS/R2. A CI pré-merge indicada na PR teve os jobs aplicáveis PASS; jobs de VDP, PSG, YM2413, R3, frame pacing, desktop e Z80 focused legado ficaram SKIPPED. A CI pós-merge #46561137759 foi registrada como SUCCESS nos jobs aplicáveis. Não extrapolar esses resultados para validação de hardware ou da máquina SMS.

A execução de CI da main consultada em 2026-12-01 (`46568647117`, SHA `7910c9c...`) teve workspace Rust, qualidade, Windows, isolamento V1, tooling e higiene aplicáveis PASS. Jobs R2/R3 condicionais ficaram SKIPPED. A CI da PR de ROMs diagnósticas #1375 não é evidência de execução das ROMs.

---

## 4. Resultado de TIME-BENCH-001 e próxima tarefa

**Estado:** `PARTIAL` — harness e comparação de candidatos executados e reproduzidos em Linux/Windows; sem decisão arquitetural. `TIME-REP-002` permanece `IN PROGRESS` porque ainda faltam limites máximos de sessão e razões de clock fundamentadas por perfil.

### Evidência publicada

- PR #1382: oráculo bounded para conversão, chunk invariance, snapshot/restore e bordas racionais; merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`.
- PR #1387: nove vetores de fronteira gerados pelo R2 Fraction model; merge SHA `9d15b4494e8e73a27612fd6f69e8ee285e353db9`; CI #46579877617 SUCCESS; 261/261 testes R2 Linux/Windows e mutation PASS.
- PR #1389: harness descartável em `SUN-V2/benchmarks/temporal`; HEAD medido `d729ed484b24ef264a5688c2ae09e8a64bd09f86`; Rust/Cargo 1.99.1; três aquecimentos e 101 amostras por processo; três processos independentes por OS.
- CPU reportada nos runners Linux/Windows: AMD EPYC 9V45 96-Core Processor.
- CI principal #46582515168 SUCCESS: fmt, Clippy, testes e release Linux/Windows; PowerShell, workflow validation, docs hygiene e isolamento V1 PASS. Jobs R2/R3 condicionais ficaram SKIPPED.
- Benchmark #46582515139 SUCCESS em Linux/Windows. Artifacts SHA-256 e análise completa estão em `docs/temporal-core/TIME_BENCH_001_RESULTS_2026-12-01.md`.
- Os 43 digests foram estáveis nos três processos e idênticos entre Linux/Windows. Isso prova somente a equivalência observável dos workloads testados.

### Resultados e interpretação

- Não há vencedor universal: BinaryHeap favorece burst/replacement; BTreeMap favorece dense ties; SortedVec favorece snapshot-heavy e near-u128-limit, além de sparse no Windows.
- SortedVec apresentou menor volume de alocações e menor pico de bytes vivos em todos os workloads medidos.
- BinaryHeap retém entradas obsoletas sob cancelamento lazy; pico de 316 no workload replacement-heavy.
- O custo de `edge_time_after` para a razão sintética `u64::MAX/(u64::MAX-1)` foi um outlier consistente (p50 mediano 41.68 ns Linux, 45.90 ns Windows). Causa interna `UNKNOWN`; não otimizar sem profiling e benchmark A/B.
- Operações temporais medidas não fizeram alocações.
- Nenhuma estrutura foi escolhida ou promovida a produção.

### Lacunas que mantêm TIME-BENCH-001 em PARTIAL

1. Não foi definido limite lógico máximo da agenda nem política de capacidade/OOM.
2. Não foi modelada falha de alocação, reserva antecipada, limite de crescimento ou política de compactação de entradas obsoletas.
3. A estimativa de nós BTreeMap é aproximada; não equivale a medição exata de memória interna.
4. Workloads são sintéticos e não representam distribuição medida de eventos de jogos SMS.
5. Microbench não demonstra frame pacing, 60 FPS, input-to-photon ou compatibilidade de ROM.

### Próxima tarefa: TIME-REP-002

1. Fundamentar clocks/razões por perfil SMS com fontes primárias; emuladores servem apenas para comparação, não como prova isolada.
2. Definir horizonte máximo de sessão e provar que a representação exata cobre o intervalo sem wrap, saturação ou perda de fase.
3. Validar conversão, bordas, snapshot/restore e overflow nos limites derivados do perfil e da sessão.
4. Delimitar capacidade da agenda e semântica de OOM/cancelamento/compactação antes de selecionar estrutura.
5. Investigar o outlier de `edge_time_after` somente com profiling isolado e benchmark A/B, sem alterar produção por hipótese.

Depois de fechar TIME-REP-002, avançar Z80-INT-001 para a integração incremental à máquina SMS. A bridge já possui handshake de fronteira T-state com AdvanceConstraints (PR #1414) e modelo independente Z80-INT-002B; ainda não possui agenda/dispatcher operacional, admission/watermark global ou snapshot composto. F2 permanece NOT RUN/BLOCKED.

---

## 5. Protocolo obrigatório por tarefa

Cada unidade de trabalho deve ter um ID estável e conter:

1. **Objetivo:** resultado observável, sem formulação vaga.
2. **Pré-condições:** contratos, marcos e dependências que precisam estar aprovados.
3. **Escopo / não escopo:** o que será e o que não será alterado.
4. **Arquivos previstos:** paths que podem mudar.
5. **Critérios de aceitação:** condições verificáveis para PASS.
6. **Plano de testes:** testes positivos, negativos, regressão e evidência independente aplicável.
7. **Riscos e UNKNOWNs:** hipóteses explicitamente separadas de fatos.
8. **Resultado:** PASS/FAIL/BLOCKED/NOT RUN/DEFERRED, nunca apenas “feito”.
9. **Proveniência:** branch, PR, commit SHA, CI run, comandos, resultados e limitações.

Uma tarefa não pode ser marcada PASS porque compilou, porque um teste foi pulado ou porque outro emulador apresenta o mesmo comportamento.

### Granularidade

- Preferir tarefas pequenas que caibam em uma revisão e tenham um resultado reproduzível.
- Não misturar mudanças de arquitetura, CPU, VDP, PSG e host em uma única tarefa.
- Uma tarefa pode gerar subtarefas; cada uma recebe ID e estado próprio.
- Mudança de escopo exige atualizar critérios antes de continuar.
- Reabrir um marco PASS somente com defeito, regressão ou evidência nova reproduzível; preservar o resultado anterior no histórico.

---

## 6. Protocolo de fechamento de cada sessão/chat

Ao terminar qualquer sessão de trabalho, atualizar este documento na mesma branch/PR ou em uma PR documental própria, registrando:

- **Última sessão:** data, objetivo e tarefa(s) tocada(s).
- **Estado antes/depois:** o que mudou e o que não mudou.
- **Arquivos alterados:** paths e razão.
- **Comandos/testes:** comandos executados e status individual.
- **SHA exato:** commit testado; nunca atribuir resultado a SHA diferente.
- **PR/CI:** links e estados atuais; SKIPPED separado de PASS.
- **Decisões:** decisão tomada e documento/ADR correspondente.
- **Bloqueios/UNKNOWNs:** o que impede avançar e qual evidência falta.
- **Próxima ação única:** ID da tarefa, primeiro passo concreto e pré-condições.

Se nenhuma implementação ocorreu, registrar explicitamente `NO CODE CHANGE`; não deixar a sessão parecer concluída por inferência.

### Modelo de handoff para copiar no fim da sessão

```text
SUN V2 — HANDOFF
Data:
Baseline main SHA:
Branch / PR:
Tarefa(s):
Estado anterior:
Estado final:
Arquivos alterados:
Testes/comandos e resultados:
CI (run + SHA):
Decisões/documentos:
UNKNOWNs/bloqueios:
Próxima tarefa (ID):
Primeiro passo:
Não fazer / fora de escopo:
```

---

## 7. Histórico de sessões

| Data | Tarefa | Resultado | SHA / PR | Próxima ação |
|---|---|---|---|---|
| 2026-12-01 | `TRACK-001` — criar método de continuidade e registrar baseline | `IN PROGRESS` até merge desta atualização documental | Branch `docs/sun-v2-work-continuity-refresh`; base `a0506fa...` | Revisar/mergear PR documental |
| 2026-12-01 | `Z80-INT-001A` — reconstrução de interfaces e plano de integração | `IN PROGRESS`; plano documental | Branch `feat/sun-v2-z80-chronos-bridge`; plano `Z80_INT_001_INTEGRATION_PLAN.md` | Implementar composição CHRONOS/Z80 |
| 2026-12-01 | `Z80-INT-001B/C/D` — bridge T-state, leitura/escrita e WAIT inicial | `IN PROGRESS`; bridge parcial publicada | PR #1377; HEAD `8d731114812ad2aef27920e2b1ce7da41b504a03`; merge SHA `da455a7b9658616c45fea4f1d00158b92ef1f9c0`; CI #46577212418 SUCCESS | Completar fronteiras causais/deadlines e integração SMS |

| 2026-12-01 | `TIME-REP-001` — oráculo bounded para aritmética exata | `PASS` delimitado; sem congelar representação | PR #1382; HEAD `cacae00298dfc0614362e86147b32b82298215d7`; merge SHA `a0506fa99730e0a372fdb992e78f5c125706c1be`; CI #46578541352 SUCCESS | Executar `TIME-REP-002`: limites, overflow, R2 diferencial e perfis |
| 2026-12-01 | `TIME-REP-002` — nove vetores de fronteira R2 e verificação u128/u64 | `IN PROGRESS`; evidência de limites publicada, sem fechar perfil/sessão | PR #1387; HEAD `29ffb6357c421d54fe163035f482b6ebda4b81c6`; merge SHA `9d15b4494e8e73a27612fd6f69e8ee285e353db9`; CI #46579877617 SUCCESS; R2 261/261 Linux/Windows, mutation PASS | Definir limites de sessão e razões por perfil |
| 2026-12-01 | `TIME-BENCH-001` — benchmark Rust de aritmética temporal e agendas | `PARTIAL`; três processos Linux/Windows, 43/43 digests idênticos; sem decisão arquitetural; capacidade/OOM não modelados | PR #1389; HEAD `d729ed484b24ef264a5688c2ae09e8a64bd09f86`; CI #46582515168 SUCCESS; benchmark #46582515139 SUCCESS; relatório `TIME_BENCH_001_RESULTS_2026-12-01.md` | Fechar TIME-REP-002; definir política de capacidade/OOM antes de congelar tipos ou agenda |

> Ao atualizar este histórico, não apagar entradas anteriores. Corrigir erros por nova entrada de retificação, preservando a trilha de auditoria.


---

## Addendum de continuidade — política Windows x64 e avaliação JIT (2026-12-01)

**Branch:** `governance/windows-x64-only-jit-policy-20261201`
**Base main consultada:** `2a931a1aa241b1e37ea0a63c8fc46ad5513f73d3`
**Estado:** documentação e CI em preparação para revisão; nenhuma alteração de runtime.

### Decisões do responsável

- Windows x64/MSVC passa a ser a única plataforma de testes de runtime, regressão, compatibilidade, benchmarks executáveis e aceitação.
- Testes Linux foram removidos da matriz futura desta CI. Resultados Linux já publicados permanecem apenas como histórico.
- Jobs Linux puramente auxiliares (classificação de paths, higiene documental e lint estático) não representam validação de runtime.
- O interpretador Rust otimizado permanece baseline e fallback.
- JIT somente será adotado conforme `SUN-V2/docs/performance/JIT_ADOPTION_POLICY.md`: >30% pode justificar esforço moderado; até 10% pode prosseguir se simples/rápido/baixo risco; 10–30% exige decisão de custo-benefício.
- Adoção por padrão exige equivalência funcional/temporal, fallback, side exits, invalidação, testes diferenciais e ausência de regressão.
- O protótipo LLVM ORC C++ legado permanece apenas evidência. PR #51 teve falha de configuração CMake em Windows (LLVMConfig.cmake ausente; build/smoke SKIPPED). A PR #71 tem tradutor limitado, mas não há execução Windows aprovada ou benchmark confirmado recuperado nesta auditoria.
- Não existe ainda workload de máquina SMS integrada apto a demonstrar ganho global do JIT. Nenhum código JIT V2 foi iniciado.

### Arquivos preparados

- `.github/workflows/ci.yml`: removidos jobs de teste Rust/R2/R3 Linux e equivalência corpus Linux/Windows; Windows x64 permanece como matriz de runtime.
- `SUN-V2/PROJECT_INSTRUCTIONS.md`: política de plataforma e critérios de adoção JIT.
- `SUN-V2/docs/performance/JIT_ADOPTION_POLICY.md`: critérios, gates, sequência e estado inicial da avaliação.

### Validação

- `NO CODE CHANGE` em runtime.
- CI da branch ainda pendente de execução/revisão após abertura da PR.
- Não declarar aprovação de CI, testes ou desempenho antes de logs vinculados ao SHA desta branch.

### Próxima ação única

Validar a alteração do workflow no Windows x64, revisar dependências e gates condicionais, corrigir qualquer falha de CI e somente então integrar a política. A tarefa técnica do runtime continua `TIME-REP-002`, seguida da ampliação da bridge Z80/CHRONOS. O JIT permanece DEFERRED até existir baseline representativa.


### Resultado de CI da política (2026-12-01)

- PR: #1391 — `governance/windows-x64-only-jit-policy-20261201`.
- CI run #46589356629 executada no snapshot de integração da PR após a correção de whitespace: workflow lint PASS; Windows PowerShell tooling PASS; Windows x64 Rust workspace PASS (fmt, Clippy, testes e build Release); isolamento V1 no Windows PASS; documentação patch hygiene PASS; quality gate PASS.
- R2 e R3 Windows ficaram `SKIPPED` por não haver alteração em seus paths de impacto; não contam como PASS.
- A última revisão da política JIT (commit `42a81d0b608b6ccd3d6bad32061bfc7cce7dfd01`) apenas esclareceu que uma otimização simples de metadados pré-decodificados pode ser avaliada antes do JIT se o profiling identificar decode/dispatch como gargalo. Essa nota não introduz código nem altera o workflow; a validação documental final deve permanecer vinculada ao HEAD definitivo da PR.
- A primeira execução #46589250513 falhou somente em `git diff --check` por whitespace no README/WORK_STATE/política; o whitespace foi removido e a execução subsequente passou.


---

## Retificação de continuidade — política Windows/JIT integrada (2026-12-01)

A PR #1391 foi integrada à `main`.

- **PR:** #1391 — https://github.com/leonardo201800478/SUN/pull/1391
- **Merge SHA:** `db4dbf1dde7f91b377ed8ccd3c6db24ad23c5fed`
- **HEAD da PR validado:** `a528bd2ffa7601a127f71a4a0108d286bbcfb8a0`
- **CI final:** run #46589771667; merge ref validado `0382122c0b745e06f21f38e82c68b5f9e3aaea56`.
- Windows x64 Rust workspace: **PASS** — fmt, Clippy, testes e build Release.
- Windows PowerShell tooling: **PASS**.
- Isolamento V1 no Windows x64: **PASS**.
- Documentation patch hygiene: **PASS**.
- GitHub Actions workflow validation: **PASS**.
- Quality gate: **PASS**.
- R2 e R3 Windows: **SKIPPED** por ausência de alterações nos respectivos paths; não contar como PASS.
- Nenhum teste de runtime ou benchmark Linux foi executado nesta validação.
- Nenhum código de runtime/JIT foi alterado. O JIT V2 permanece **DEFERRED** até profiling de uma máquina SMS representativa e avaliação da baseline interpretada.

**Estado vigente:** política Windows x64-only para testes executáveis e política de adoção JIT estão publicadas na main. A próxima tarefa de runtime continua `TIME-REP-002`, seguida pela ampliação da integração Z80/CHRONOS. A avaliação de JIT só será retomada quando houver baseline suficiente para medir ganho líquido e acurácia.


---

## TIME-REP-002 — consolidação da evidência u128/PAL e A/B u64/u128 (2026-12-01)

**Branch consolidada:** `research/time-rep-002-consolidated-windows-20261201`
**Baseline main:** `7f113e768a8b0c60a2ef51e035514dda94a9335b`
**PR de origem:** #1390 (`feat/sun-v2-time-rep-002-bounds`), ainda aberta e baseada em main anterior; seu conteúdo foi transplantado para esta branch a partir dos arquivos efetivamente revisados. A PR #1393, criada nesta sessão como duplicata, foi fechada sem merge.

### Evidência técnica já produzida na frente #1390

- Teste do horizonte u128 para razão 3/1: avanço até `floor(u128::MAX / 3)`, contador local exatamente `u128::MAX`, snapshot/restore, erro atômico no tick seguinte e cálculo da última borda.
- Teste do candidato PAL service-reference `10,640,684 / 3,546,893` com fase inicial zero e fase máxima legal. O horizonte máximo de fase máxima é `113427402341363411364250564294314787172`; o tick seguinte falha sem mutação parcial.
- Grade de tempo: 15 ticks/T-state não representa meio-T-state como inteiro (7,5); `RationalInstant` pode representá-lo sem selecionar uma grade inteira. A grade de 6 ticks/T-state alinha as relações matemáticas testadas sob fase alinhada; 30 é alternativa mais fina. Nenhuma grade foi selecionada porque fase física/reset permanece UNKNOWN.
- A/B de kernels aritméticos mínimos u64/u128 em cinco razões (1/1, 2/1, 3/1, 3/2 e PAL service candidate), cinco operações e verificação de digest contra o `ClockDomain` de produção. HEAD medido `c120eba66130632da72989beb074863ab7dd8a33`; CI #46586186105 SUCCESS; benchmark #46586186103 SUCCESS em ambos os sistemas históricos.
- 108/108 digests idênticos nos seis processos (648 registros), sem divergências e sem alocações. Layouts: snapshot mínimo 40 B (u64) vs 64 B (u128); RationalInstant mínimo 24 B vs 32 B.
- p50 agregado u64/u128 (ns/op): Linux advance 3.39/5.36, preview 4.28/4.65, future edge 9.25/9.61, snapshot copy 0.62/0.62, rational compare 1.86/2.47. Windows: 3.39/8.03, 4.25/6.24, 9.38/10.28, 0.62/0.62, 1.85/2.48.
- Limite da evidência: kernels mínimos, não cópia integral do `ClockDomain`; snapshot não inclui validação completa de restore nem estado composto da máquina. Os resultados favorecem u64 nesses kernels, mas não selecionam a largura de produção.
- O PAL service candidate é uma razão matemática derivada de fontes discrepantes; não prova frequência/fase física universal. PAL-M TecToy CPU/PSG e fases de reset continuam UNKNOWN.

### Consolidação e política de plataforma

- A PR #1390 tinha base anterior à integração da política Windows x64/JIT (#1391/#1392). Seu conteúdo foi transplantado para esta branch baseada na main atual, preservando os arquivos de benchmark, testes e análise sem sobrescrever os addenda de política já publicados.
- A auditoria encontrou que `.github/workflows/sun-v2-temporal-benchmarks.yml` ainda tinha matriz Linux/Windows. A matriz foi removida nesta branch; o benchmark executável fica somente em `windows-latest`.
- Os resultados Linux anteriores são históricos e não serão usados como validação ou critério de aceitação. A validação desta branch será Windows x64.
- Nenhuma implementação de runtime CHRONOS foi alterada; mudanças em `chronos-time/src/lib.rs` são testes de fronteira, e o A/B permanece código de benchmark descartável.

### Lacunas que mantêm TIME-REP-002 em IN PROGRESS

1. **Benchmark RationalInstant concluído:** 54/54 grupos de digest equivalentes; a seleção de agenda de produção e a validação em workload integrado SMS permanecem abertas.
2. Definir horizonte operacional de sessão com decisão explícita, relacionando-o a snapshot completo/replay. Não inferir um limite de produto a partir de um teste matemático.
3. Delimitar capacidade, reserva, falha de alocação/OOM, atomicidade, cancelamento e compactação antes de selecionar agenda.
4. Fundamentar perfil/fase física por revisão de hardware; PAL/PAL-M e reset phase continuam com UNKNOWNs.
5. Investigar o outlier PAL em `edge_time_after` por profiling isolado e A/B antes de otimizar.

**Próxima ação:** avançar no contrato candidate-local de capacidade/OOM, horizonte máximo de sessão e evidência de fase/clock por perfil; não escolher estrutura ou largura de produção por antecipação.

---

## Retificação operacional — PR #1394 integrada à main (2026-12-01)

- **PR:** #1394 — [consolidate TIME-REP-002 bounds and width evidence](https://github.com/leonardo201800478/SUN/pull/1394).
- **Branch:** `research/time-rep-002-consolidated-windows-20261201`.
- **HEAD validado:** `55be12d59e91d0f1cd99b8dc3666e8376c5f6fda`.
- **Merge SHA / main atual:** `895979a20137cc868ce36326ce87c3aaa8a86a85`.
- **CI Windows x64:** run #46591288395 SUCCESS — workspace fmt/Clippy/tests/release, PowerShell tooling, V1 isolation, docs hygiene, workflow validation e change classification PASS.
- **Benchmark temporal Windows x64:** run #46591288406 SUCCESS.
- **R2/R3:** SKIPPED por path filter; não contabilizados como PASS.
- **Política:** `.github/workflows/sun-v2-temporal-benchmarks.yml` agora executa o benchmark somente em Windows x64. Resultados Linux de PR #1390 permanecem históricos, não aceitação.
- **Escopo:** nenhuma lógica de runtime CHRONOS foi alterada; foram integrados testes de fronteira, harness A/B, documentação e workflow.
- **A/B:** resultados históricos Windows dos kernels mínimos favorecem u64, mas não selecionam largura de produção; falta snapshot completo/replay e teste com chave racional real.
- **PR #1390:** fechada como supersedida por #1394. PR #1393: fechada como duplicata; nenhum conteúdo duplicado foi integrado.
- **Estado TIME-REP-002:** IN PROGRESS, não fechado.

**Retificação:** a comparação de agendas RationalInstant foi concluída e publicada na PR #1475 (54/54 grupos equivalentes). A próxima unidade é definir capacidade/reserva/OOM, compactação e horizonte operacional com workloads SMS; nenhuma agenda de produção foi selecionada.

---

## TIME-REP-002 — protótipo de agendas com chave RationalInstant (2026-12-01)

**Branch:** `bench/time-rep-002-rational-agenda-20261201`.
**Baseline main:** `7bf5ee48f280c74e5c342b09c40942e4141f987b`.
**Estado histórico na primeira execução:** `IN PROGRESS`; CI Windows x64 PASS. A execução em hardware local foi concluída posteriormente em 01/12/2026; resultados finais estão nas seções de retificação abaixo e nos relatórios TIME-REP-002 publicados.

- `benchmarks/temporal/src/lib.rs` adiciona três candidatos descartáveis com `RationalInstant` real como chave: sorted vector, binary heap com remoção lazy por geração e BTreeMap indexado.
- Workloads incluem sparse, dense ties, simultaneous burst, generation replacement, snapshot-heavy e coordenadas próximas do limite u128.
- Cenários de razão incluem NTSC nominal 3:1 com fase zero, pixel/Z80 3:2 com fase candidata e PAL service-reference com fase aritmética máxima legal. Isso não atribui fase física/reset phase.
- Os três candidatos comparam digest de traço, pending/stale e simultaneidade; os testes também verificam que instantes fracionários distintos não são agrupados como iguais e que eventos simultâneos são agrupados independentemente da ordem de inserção.
- `benchmarks/temporal/src/main.rs` mede p50/p95/p99, alocações e estimativa de armazenamento dos três candidatos. `README.md` documenta escopo e limitações.
- Nenhum código de produção CHRONOS foi alterado. Capacidade limitada, `try_reserve`, OOM, atomicidade sob falha e política de compactação continuam fora deste protótipo e não foram resolvidos.
- Não selecionar agenda, largura temporal ou semântica física com base neste benchmark.

**Retificação:** a medição local foi concluída em 01/12/2026. A comparação u64/u128 registrou 25/25 digests equivalentes (relatório BOUNDS, seção 6); a comparação de agendas RationalInstant registrou 54/54 grupos equivalentes (relatório RATIONAL_AGENDA, seção 8). Nenhuma estrutura/largura foi selecionada. Permanecem capacidade/OOM, horizonte, snapshot completo e fase física.

### Retificação — benchmark RationalInstant executado em Windows x64 (2026-12-01)

- **PR:** #1396 (branch `bench/time-rep-002-rational-agenda-20261201`); HEAD medido `a3c05158ca019401665eb9f2616b2bf2e5454f9b`.
- **CI Windows x64:** run #46592864922 SUCCESS — fmt, Clippy, workspace tests, Release build, PowerShell parse/audit, V1 isolation, docs hygiene e quality/unit regression PASS. R2/R3 e workflow lint SKIPPED por path filter.
- **Benchmark Windows x64:** run #46592864923 SUCCESS; artefato SHA-256 `5abf7fe10dea69739d93a7f66b72db2f757845857dc4061e233a3fcd4dc1acc1`.
- **Equivalência:** 54/54 grupos de digest idênticos (18 workloads × 3 processos), três agendas por grupo, 162 linhas CSV; nenhuma divergência.
- **Médias p50 por algoritmo (ns/op):** sorted vector 461,50; binary heap 401,02; BTreeMap 371,37. Não há vencedor universal por workload.
- **Memória estimada média:** sorted vector 33.109 B; heap 98.153 B (pico stale 301); BTreeMap 120.493 B. Storage BTreeMap é estimativa aproximada; alocações incluem snapshots/saídas do workload.
- **Ambiente do runner:** Windows Server 2025 x64, AMD EPYC 7763, rustc 1.99.1. Resultado é comparação relativa de runner hospedado, não seleção de produção.
- **Script local:** `benchmarks/temporal/run_windows_benchmark.ps1` gera três processos Release, 3 warmups/101 amostras e ZIP com metadados. Parse/audit PowerShell PASS; execução local concluída em 01/12/2026, com 54/54 grupos de digest equivalentes (ver relatório companheiro, seção 8).
- **Decisão:** manter os três candidatos descartáveis; nenhuma agenda, largura, grade ou fase foi selecionada. Capacidade/OOM, atomicidade sob falha, compactação, snapshot completo e replay permanecem abertos.

**Próxima ação:** a execução local foi concluída em 01/12/2026 (54/54 grupos equivalentes; relatório companheiro, seção 8). Continuar com contrato candidate-local de capacidade/reserva/OOM/atomicidade e compactação, sem selecionar estrutura de produção.

### Retificação final — HEAD validado e artefato final (2026-12-01)

Os resultados provisórios da retificação anterior (#46592864922/#46592864923) foram substituídos pela execução no HEAD final da PR #1396:

- **HEAD:** `794233cda42aa13c723fc44212e9fd244b15dd8c`.
- **CI Windows x64:** run #46593144586 SUCCESS — fmt, Clippy, workspace tests, Release build, PowerShell parse/audit, V1 isolation, docs hygiene e quality/unit regression PASS. R2/R3 e workflow validation SKIPPED.
- **Benchmark Windows x64:** run #46593144570 SUCCESS; artefato SHA-256 `f3d99aaeede6cc2b34a6d646684143997772adec8435d3547860ce233840beec`.
- **Digest:** 54/54 grupos equivalentes, 162 linhas CSV, zero divergências.
- **p50 médio (ns/op):** sorted vector 461,72; binary heap 402,80; BTreeMap 370,20.
- **Storage estimado médio:** sorted vector 33.109 B; heap 98.149 B (pico stale 301); BTreeMap 120.498 B.
- **Ambiente:** Windows Server 2025 x64, AMD EPYC 7763, rustc 1.99.1. É runner hospedado, não hardware local representativo.
- **Script local:** parse/audit PowerShell PASS no run #46593144586; execução local concluída posteriormente em 01/12/2026; resultados 54/54 no relatório companheiro, seção 8.

A interpretação e as tabelas finais estão em `docs/temporal-core/TIME_REP_002_RATIONAL_AGENDA_BENCHMARK_2026-12-01.md`. Nenhuma agenda foi selecionada.

---

## Retificação — PR #1396 integrada à main e capacidade/OOM em análise (2026-12-01)

- **PR #1396:** [compare RationalInstant agenda candidates](https://github.com/leonardo201800478/SUN/pull/1396), branch `bench/time-rep-002-rational-agenda-20261201`.
- **HEAD validado:** `5a1864ec925b7e3247da9608eb725e111c97f558`.
- **Merge SHA / main atual:** `bb0fe282bfa10d92af837dd4f84ec2f25e1839c1`.
- **CI Windows x64:** run #46593428061 SUCCESS — fmt, Clippy, workspace tests, Release build, PowerShell parse/audit, V1 isolation, docs hygiene e quality/unit regression PASS. R2/R3 e workflow validation SKIPPED.
- **Benchmark temporal Windows x64:** run #46593428055 SUCCESS. A análise de resultado/artefato está em `docs/temporal-core/TIME_REP_002_RATIONAL_AGENDA_BENCHMARK_2026-12-01.md`.
- **Resultado:** 54/54 grupos de digest equivalentes, zero divergências; nenhum candidato vence todos os workloads. Sorted vector tem menor storage estimado, heap vence bursts/replacement e BTreeMap tem melhor média de p50 mas maior storage/alocações.
- **Script local:** `SUN-V2/benchmarks/temporal/run_windows_benchmark.ps1` está na main. Parse/audit PowerShell PASS; execução em hardware local concluída em 01/12/2026 (54/54 grupos equivalentes; relatório companheiro, seção 8).
- **Semântica:** nenhuma agenda, largura, grade ou fase foi selecionada. Nenhum runtime CHRONOS foi alterado.
- **Capacidade/OOM:** novo documento candidate-local `docs/temporal-core/AGENDA_CAPACITY_OOM_CONTRACT_CANDIDATE.md` nesta branch. A documentação Rust 1.99.1 confirma `try_reserve` estável em Vec/BinaryHeap/HashMap; BTreeMap std não lista reserva fallible estável. Isso é evidência de API, não seleção final de estrutura.

**Retificação:** a execução local do benchmark foi concluída em 01/12/2026 (54/54 grupos equivalentes). O contrato candidate-local de capacidade/OOM foi publicado pela PR #1397 e os failpoints foram testados na #1398; ainda faltam workloads SMS integrados para definir max_pending/max_stale e orçamento de memória. OOM real permanece NOT RUN intencionalmente.

---

## TIME-REP-002 — failpoints de capacidade em harness descartável (2026-12-01)

- **PR #1397:** [candidate capacity/OOM contract](https://github.com/leonardo201800478/SUN/pull/1397), merge SHA `f147053a9b6f26084e212a71d86d39c03a219c61`; documento candidate-local integrado, não ADR aprovado.
- **Branch atual:** `bench/time-rep-002-capacity-failpoints-20261201`.
- **Escopo:** módulo somente de teste `benchmarks/temporal/src/capacity_model.rs`; nenhuma estrutura de runtime CHRONOS.
- **Candidatos modelados:** sorted vector e binary heap + índice HashMap, com `max_pending`, `max_heap_entries`, `max_stale`, `try_reserve` e failpoints determinísticos.
- **Falhas cobertas no protótipo:** reserva do vetor, heap, índice ativo, compactação, buffer de dispatch e buffer de snapshot; asserts preservam o conjunto lógico anterior. Também cobre limite de capacidade, substituição por geração e cancelamento exato.
- **OOM real:** NOT RUN (intencional). Falhas são injetadas antes das chamadas de reserva; não exaurir memória no processo de teste.
- **BTreeMap:** permanece candidato de desempenho; não implementado no modelo recoverable-OOM devido à ausência de `try_reserve` estável em BTreeMap std.
- **Estado:** aguardando fmt/Clippy/testes Windows x64. Nenhuma capacidade numérica nem agenda selecionada.
- **Medição local:** benchmark de agenda executado em hardware Windows x64 (54/54 grupos equivalentes). O modelo de failpoints foi validado em CI; OOM real permanece NOT RUN intencionalmente.

**Próximo passo:** usar os resultados locais já registrados e workloads SMS para definir limites de capacidade, reserva, compactação e a política de falha/OOM. OOM real permanece NOT RUN intencionalmente; nenhuma agenda de produção foi selecionada.

---

## Retificação — PR #1398 integrada à main (2026-12-01)

- **PR #1398:** [fallible agenda capacity atomicity tests](https://github.com/leonardo201800478/SUN/pull/1398).
- **HEAD validado:** `75e0b6fbd2b27d367936ad9bbd62e531e39ef6c9`.
- **Merge SHA / main atual:** `4156cfa88e36886f06544028c1cde59f63fd6697`.
- **CI Windows x64:** run #46594761301 SUCCESS — fmt, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, docs hygiene e quality/unit regression PASS. R2/R3 e workflow validation SKIPPED por path filter.
- **Benchmark temporal:** run #46594761366 SUCCESS.
- **Testes do crate temporal:** 13/13 PASS, incluindo os sete testes novos de capacidade/failpoints.
- **Modelo testado:** falha simulada antes de reservas de sorted vector, heap, índice ativo, compactação, buffer de dispatch e snapshot; os testes verificam preservação do conjunto lógico, limites, geração e cancelamento. OOM real não foi provocado.
- **Produção:** nenhuma alteração em runtime CHRONOS; nenhum limite numérico ou agenda selecionada.
- **Retificação:** a execução local na máquina Windows foi concluída em 01/12/2026; os resultados A/B estão publicados no relatório TIME-REP-002 (54/54 grupos equivalentes). A próxima dependência externa é medir workloads SMS após integração da máquina para definir limites de capacidade e memória; não repetir o benchmark já concluído.


---

## Continuidade — 2026-12-01: refresh do handshake Z80/CHRONOS sobre main pós-OBS-01

- **Baseline exata:** `main` em `c40d47d36fea8e1f014d8d9c0e7442110e6e7288`, incluindo OBS-01 (`sun-observability`).
- **Origem:** PR #1406, branch `feat/z80-chronos-endpoint-handshake-20261201`, HEAD `734874c70633cef1ad1b610403e1ad5f6d0525cd`; CI #46632588733 SUCCESS no SHA de origem.
- **Motivo do refresh:** a PR original está 1 commit atrás da main e a metadata indica `mergeable: false`. O HEAD original não inclui o workspace atualizado pós-OBS-01; seu CI não valida a composição exata com a main atual.
- **Branch refresh:** `feat/z80-chronos-endpoint-handshake-main-refresh-20261201`. Código da bridge e contrato foram reaplicados sem alterar semântica; a validação deve ser repetida nesta branch e SHA.
- **Escopo:** bridge Z80/CHRONOS, contrato de integração e este registro operacional. Nenhuma agenda, dispatcher, watermark, lifecycle de deadlines, IRQ/NMI, snapshot composto ou máquina SMS foi adicionada.
- **Estado:** `IN PROGRESS`; não declarar PASS nem merge antes do CI Windows x64 no novo HEAD e revisão do diff combinado.
- **Próxima ação:** abrir PR draft a partir desta branch, verificar CI no SHA exato e revisar o diff combinado antes de promover para ready/merge.


### Resultado da PR #1414 — refresh e validação Windows x64

- **PR:** https://github.com/leonardo201800478/SUN/pull/1414 (draft até revisão final).
- **Baseline:** main pós-OBS-01, SHA `c40d47d36fea8e1f014d8d9c0e7442110e6e7288`.
- **HEAD validado:** `4fd55cbd7fb9a5b2dbad4d336a68e2925ed6fea7`.
- **CI:** run #46712229145 SUCCESS. PASS: Rustfmt, Clippy, workspace tests Windows x64, Release build Windows x64, V1 isolation, PowerShell tooling, change impact classification e documentation patch hygiene. SKIPPED: CHRONOS R2, CHRONOS R3 e workflow validation.
- **Revisão:** diff combinado contém somente bridge, contrato e este WORK_STATE; nenhuma dependência V1, alteração de R1/R2 ou implementação de agenda/dispatcher. Testes locais: NOT RUN.
- **Estado:** CI aplicável PASS no SHA exato; merge ainda depende de revisar observações de contrato, promover a PR para ready e conferir novamente base/HEAD/checks antes da integração.
- **Próxima ação:** revisão final e integração controlada da #1414; depois, planejar o próximo slice do Z80/CHRONOS a partir das dependências explícitas, sem assumir que a #1407 está automaticamente pronta.


---

## Retificação — integração do handshake de endpoint Z80/CHRONOS (2026-12-01)

- **PR #1414:** https://github.com/leonardo201800478/SUN/pull/1414 — MERGED por squash.
- **Merge SHA:** `74343b55658f05a60233730fa1d8ff1a5dcb0baf`.
- **Baseline:** `c40d47d36fea8e1f014d8d9c0e7442110e6e7288` (main pós-OBS-01).
- **HEAD validado:** `8047e775b5122055c15998ed8f1bb7418e04005c`.
- **CI Windows x64:** run #46713207660 SUCCESS no HEAD exato. PASS: fmt, Clippy, testes workspace, Release build, isolamento V1, PowerShell tooling, change classification, docs hygiene e quality/unit regression. SKIPPED: R2, R3 e workflow validation.
- **Testes locais:** NOT RUN. Não houve execução em Windows local; CI Windows x64 é a evidência de validação executável para esta fatia.
- **Implementação:** `grant_next_tstate_with_constraints(AdvanceConstraints)` preserva o endpoint T-state quando deadline/fronteira externa/limite causal coincide com a borda; não concede grant nem admite transação antes da resolução; chamadas repetidas não avançam tempo; após resolução, libera a mesma borda. Fronteiras anteriores param sem consumir ciclo CPU. A API anterior segue como wrapper.
- **Limites:** não cria agenda/dispatcher/lifecycle de deadlines, watermark/admission, snapshot composto, IRQ/NMI, I/O ou máquina SMS integrada. F2-SMS-001 permanece BLOCKED/NOT RUN.
- **PR #1406:** fechada como superseded pela #1414; histórico e CI preservados.
- **PR #1407:** continua draft e requer refresh/revisão independente. Sua branch diverge da main pós-merge e inclui mudanças no mesmo bridge; não integrar sem reconciliar os arquivos compartilhados e revalidar no novo SHA.
- **Próxima ação única:** auditar a implementação owner-managed de deadlines da #1407, separando o módulo novo de alterações concorrentes na bridge/contratos, e preparar refresh em branch baseada neste merge SHA. Não assumir que a validação antiga da #1407 permanece aplicável.


---

## Continuidade — refresh final do lifecycle owner-managed de deadlines (2026-12-01)

- **PR de origem:** #1407 (HEAD histórico `65899089b1775d60b3d9f00cf380cc31062f2a72`), depois refresh #1416 (HEAD `964db95594b792c16f402209e5ca0d136c64f2f6`).
- **Baseline atual:** main após PR #1415, incluindo registro documental do handshake Z80/CHRONOS.
- **Branch atual:** `feat/chronos-owner-deadline-lifecycle-main-refresh-2-20261201`, criada diretamente da main atual para eliminar divergência causada pela alteração concorrente de `WORK_STATE.md`.
- **Reaplicado:** módulo `deadline.rs`, export no coordinator, documentação da fundação e este registro. A bridge e o contrato Z80 permanecem os já integrados pela #1414.
- **Escopo:** lifecycle owner-managed; sem A(E), conjunto/progresso de participantes, watermark global, phase-evidence, dispatcher/agenda de produção, microstep child dispatch ou snapshot composto.
- **Validação:** CI #46640119833 e #46713823250 pertencem a HEADs anteriores; não validam esta branch. Testes locais NOT RUN.
- **Próxima ação:** revisar e validar o HEAD final desta branch em CI Windows x64. Não integrar até os jobs aplicáveis passarem.


---

## Retificação — lifecycle owner-managed de deadlines integrado (2026-12-01)

- **PR:** #1417 — https://github.com/leonardo201800478/SUN/pull/1417 — MERGED por squash.
- **Merge SHA:** `555d5f0584b21b6c824ae80ebdae877fa86184bf`.
- **Baseline:** `7c7726e604b2a747ecdb05ce39c672aca9f05b0c`.
- **HEAD validado:** `e73260590787db6c6908285d4749a7e791a40bfb`.
- **CI Windows x64:** #46714013909 SUCCESS no HEAD exato. PASS: fmt, Clippy, workspace tests, Release build, V1 isolation, PowerShell tooling, change classification, docs hygiene e quality/unit regression. SKIPPED: R2, R3 e workflow validation.
- **Testes locais:** NOT RUN. Nenhuma validação de ROM/máquina SMS foi executada.
- **Implementado:** crate `sun-chronos-coordinator` agora exporta `DeadlineBook` e tipos de registro/lifecycle; estados Scheduled, CancelPending, Cancelled, Superseded, Claimed, Dispatched, Completed e Failed; cancelamento pendente/arbitrado; replace atômico; claim exato via token opaco; microsteps; ties comutativos/não comutativos; dispatch/complete idempotentes; snapshot/restore validado; capacidade explícita e erros de reserva.
- **Limites:** não implementa A(E), conjunto/progresso de participantes, watermark global, phase-evidence, agenda/dispatcher de produção, microstep child dispatch ou snapshot composto. Não declarar R2-T06 completo nem CHRONOS completo. Terminal records permanecem retidos; compactação/reclaim não foi definida.
- **PRs antigas:** #1407 e #1416 fechadas como superseded; #1417 é a implementação integrada.
- **Próxima tarefa:** desenhar e validar o contrato de participantes + A(E) + admission/watermark, com modelo independente R2 executável e casos discriminantes antes de qualquer integração operacional/dispatcher. Não conectar ainda a agenda ou a máquina SMS.


---

## Continuidade — revisão formal R1 v0.3.19 / R2-B (2026-12-01)

- **Baseline normativa preservada:** R1 v0.3.18, conteúdo SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`; R2 aprovado pela PR #1283, merge SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`.
- **Candidato em revisão:** PR #1408 / issue #1409. R1 v0.3.19 e R2-B continuam CANDIDATE / NOT APPROVED; CI #46644554061 SUCCESS valida apenas o HEAD candidato e testes executados (R2 Python 266/266, mutation PASS). R3 e workflow validation SKIPPED.
- **Finding BLOCKER 1:** `deadline_reference.py::_causal_order_is_known()` aceita empates simultâneos não comutativos com `phase_order` distintos e `phase_evidence` não vazios, mas sem provar que as evidências pertencem à mesma relação comparável do perfil. `_cancellation_precedes_deadline()` exige evidência igual; os dois caminhos ficam inconsistentes. Exigir comparador profile-owned/comparável ou retornar IndeterminateCausalOrder; adicionar teste com evidências diferentes.
- **Finding BLOCKER 2 / clarificação requerida:** `replace_deadline()` compõe cancelamento e publicação em uma operação descrita como atômica. A emenda deve deixar explícito como a substituição satisfaz A(E) e quais conjuntos de participantes/classes se aplicam; a API candidata também não expõe microstep/phase evidence separado para cancelamento C=D. Não assumir que a validação isolada de cancelamento + publicação cobre todos os casos de substituição.
- **Comentários registrados:** issue #1409 e PR #1408 em 01/12/2026 com os dois findings e os critérios para resolução.
- **Decisão:** não integrar #1408 nem alterar a autoridade normativa. Não iniciar código de produção admission/watermark enquanto os blockers permanecerem. PR #1410/#1411 continuam desenhos/protótipos não normativos; seus resultados não aprovam R1/R2.
- **Próxima ação:** corrigir os findings no candidato R1/R2, adicionar testes discriminantes e obter nova revisão formal no SHA atualizado; somente depois avaliar aprovação explícita da emenda.

---

## SMS-MEM-001 — primeira fatia de memória/cartucho iniciada (2026-12-03)

- **Branch:** `feat/sun-v2-sms-mem-001-validated`.
- **Baseline:** `674d92535d33d23126433311400d5c53a63a8866`.
- **Estado:** IN PROGRESS; validação Windows x64 pendente.
- **Novo crate:** `crates/sms-memory` (`sun-sms-memory`), sem dependência de path para V1 e sem autoridade temporal própria.
- **Escopo implementado nesta branch:** mapeamento linear explícito; Sega mapper com três slots de 16 KiB, primeira janela de 1 KiB fixa, limite de imagem Sega de 1 MiB, bank shift somente para revisão explicitamente identificada com imagem de exatamente 512 KiB; 8 KiB de RAM com espelhamento C000-FFFF e conteúdo inicial fornecido explicitamente; port 3E ativo baixo para cartucho/RAM; escritas de FFFC-FFFF no mapper e write-through para RAM; leitura não mapeada representada sem valor open-bus inventado. RAM inicial, port 3E, FFFC e seleções efetivas iniciais de bancos são parâmetros explícitos.
- **Integração exercitada por testes:** opcode fetch, leitura de operando e escrita de memória usando grants CHRONOS, Z80 core e transaction ledger já existentes. A escrita ao mapper é aplicada dentro do commit WR-deassertion.
- **Limitações explícitas:** sem SRAM de cartucho, BIOS/card/expansion arbitration, Codemasters/Korean/other mappers, SMS2, Game Gear, Z80 I/O cycles, VDP, PSG, IRQ e snapshot composto. Valores iniciais do port 3E, registrador de controle FFFC, seleções efetivas iniciais de bancos e bytes iniciais da RAM são fornecidos explicitamente; nenhum reset universal é presumido. Bank shift opcional não é presumido para o Sega Mapper padrão.
- **Autoridade:** R1 v0.3.18, R2 aprovado e limitações R5. Nenhuma alteração em contratos normativos ou produção CHRONOS.
- **Testes locais:** NOT RUN (sem toolchain Rust local). CI #47138440444 (SHA `00fe580...`): Rustfmt FAIL; demais validações Rust SKIPPED. CI #47138725719 (SHA `e6da2be...`): Rustfmt PASS, Clippy FAIL por `chunks_exact_to_as_chunks` e `unused_mut`; testes/Release SKIPPED. Correções em `f5363be...`. CI #47139146978 (SHA `7aa7150...`): Rustfmt PASS, Clippy PASS; testes FAIL em uma expectativa incorreta do fixture de port 3E (RAM deveria permanecer habilitada com valor 0x40); Release SKIPPED. A expectativa foi corrigida em `16071aa...`. CI #47138979792 foi CANCELLED durante checkout e não valida o código. CI #47139465863 (SHA `cab02ec...`): Rustfmt PASS, Clippy PASS; 16/16 testes unitários do novo crate PASS, mas 2/3 testes de integração PASS e `z80_commits_mapper_register_write_at_wr_deassertion` FAIL porque o byte de opcode não foi inicializado na janela fixa de 1 KiB do fixture Sega. Os demais testes executados passaram; Release SKIPPED. O fixture foi corrigido em `ee4cf66...` definindo explicitamente o opcode na ROM fixa. Exigir nova execução no SHA final.
- **F2-SMS-001:** permanece BLOCKED / NOT RUN. Esta fatia não constitui máquina SMS integrada nem valida gameplay.


---

## Retificação — SMS-MEM-001 integrada e validada (2026-12-03)

- **PR:** #1500 — https://github.com/leonardo201800478/SUN/pull/1500 — MERGED por squash.
- **Baseline:** `674d92535d33d23126433311400d5c53a63a8866`.
- **HEAD validado:** `6d83ba4f59b33c84d30b11294af0ee638cc64b48`.
- **Merge SHA / main após integração:** `7fa9530b2d5d706f50de3774bddb77984441ead1`.
- **CI Windows x64:** run #47139795699 SUCCESS no HEAD exato. PASS: Rustfmt, Clippy, workspace tests, Release build, V1 isolation, PowerShell tooling, change impact classification e documentation patch hygiene. R2, R3 e workflow validation ficaram SKIPPED; não são contabilizados como PASS.
- **Testes do novo crate:** 16/16 unitários PASS; 3/3 integração Z80/CHRONOS/SMS PASS. A suíte workspace completa terminou PASS.
- **Testes locais:** NOT RUN; não havia toolchain Rust local nesta sessão. A evidência executável é a CI Windows x64 vinculada ao SHA acima.
- **Implementação integrada:** crate `sun-sms-memory`, mapeamento linear, Sega mapper com revisão explícita, RAM de 8 KiB com espelhamento, controle ativo-baixo por port 3E, estado inicial explícito e commit de escrita através da bridge Z80/CHRONOS.
- **Limitações:** sem SRAM de cartucho, BIOS/card/expansion arbitration, mappers não-Sega, SMS2/GG, I/O Z80, VDP, PSG, IRQ ou snapshot composto. Sem validação de ROM comercial, boot, gameplay, áudio ou vídeo.
- **Estado:** SMS-MEM-001 PASS no escopo definido; F2-SMS-001 permanece BLOCKED / NOT RUN.
- **Histórico de PRs:** #1496–#1499 fechadas como superseded; #1500 é a implementação integrada.
- **Próxima fatia:** VDP-SMS1-001, após revisão das fontes SMS Power e dos documentos técnicos anexados, definindo primeiro o contrato de I/O e a integração causal com CHRONOS. Não presumir fase física ou timing de VDP sem evidência.


---

## VDP-SMS1-001 — registro inicial do core de estado (2026-12-03; superseded pelo closeout final abaixo)

- **Baseline main:** `c9d7eb170ed904c0a6f64f8957bc260bf1f4590e` (após PR #1501).
- **Branch:** `feat/sun-v2-vdp-sms1-001`.
- **Escopo:** novo crate dependency-free `sun-sms-vdp`; decode dos ports VDP; command pair; address/code; read buffer; VRAM/CRAM; registers 0-10; status bits com driven mask; IRQ flags/gating; transições lógicas de line counter.
- **Sem integração temporal:** o crate não possui ClockDomain, MachineTime, scheduler ou timestamps. on_scanline_boundary recebe uma transição lógica sem H-counter/sub-line phase.
- **UNKNOWN preservados:** status bits 4-0; H/V counter sampling; HBlank/sub-line phase; fetch arbitration; sprite evaluation; commit edge físico de I/O write do 315-5124.
- **Dependência:** Z80 core ainda não emite I/O actions; adapter/bridge não admitem I/O transactions. R1 v0.3.18 permite sample T3 para I/O read como INFERENCE, mas exige commit device-specific para I/O write. Não ligar VDP writes à bridge até evidência ou revisão formal.
- **Testes no registro inicial:** 16 testes unitários implementados; a CI ainda estava pendente naquele momento. O resultado final vinculado ao SHA exato está no closeout abaixo. Nenhum teste de ROM, renderer, áudio ou gameplay.
- **Limite:** VDP-SMS1-001 é device-state core, não VDP integrado nem F2-SMS-001. PSG permanece NOT STARTED.
- **Próxima unidade após este core:** Z80-IO-001, com ciclo I/O, TW automático, WAIT externo e amostragem T3; a escrita no VDP continua bloqueada pelo commit edge UNKNOWN.


---

## Retificação — VDP-SMS1-001 device-state core integrado (2026-12-03)

- **PR:** #1502 — https://github.com/leonardo201800478/SUN/pull/1502 — MERGED por squash.
- **Baseline:** `c9d7eb170ed904c0a6f64f8957bc260bf1f4590e`.
- **HEAD validado:** `ed09a087b48ca5c779fd554f1c3951ab8d55427b`.
- **Merge SHA / main após integração:** `826610e144c2cbc367305c5d80a7b26e02993d5f`.
- **CI Windows x64:** run #47143509617 SUCCESS no HEAD exato. PASS: Rustfmt, Clippy, workspace tests, Release build, V1 isolation, PowerShell tooling, change impact classification, documentation patch hygiene e quality/unit regression. R2, R3 e workflow validation ficaram SKIPPED; não são contabilizados como PASS.
- **Testes do novo crate:** 16/16 unitários PASS. A suíte workspace completa terminou PASS; SMS-MEM-001 permaneceu 16/16 unitários e 3/3 integração PASS.
- **Testes locais:** NOT RUN; a sessão não possui toolchain Rust. A evidência executável é a CI Windows x64 vinculada ao SHA acima.
- **Implementação integrada:** novo crate dependency-free `sun-sms-vdp`; decode dos ports; command pair; VRAM/CRAM; read buffer; registers 0-10; status known-mask; IRQ flags/gating; transição lógica do line counter.
- **Limitações:** sem Z80 I/O M-cycles, adapter/bridge integration, renderer, H/V counters, fetch pipeline, sprite evaluator, snapshot, PSG ou gameplay. A escrita VDP não está ligada ao barramento de produção porque o commit edge físico do 315-5124 permanece UNKNOWN.
- **Evidência:** EmulationResources é referência secundária de reverse engineering, commit `b7615f379f6685788a42100d71ba9474e82f783e`; não é datasheet Sega nem medição física. A comparação V1/ares permanece OBSERVATION, não prova.
- **Estado:** VDP-SMS1-001 PASS somente no escopo device-state core; F2-SMS-001 permanece BLOCKED / NOT RUN.
- **Histórico de CI:** run #47143022286 (HEAD `b9a62546e1c4fc990c63b51605fa4f8af2e6e59a`) falhou Rustfmt por vírgula ausente no match; run #47143289028 (HEAD `a289a7a830eddad08ea990f6ee831f1ac0749397`) falhou Rustfmt por ordenação de imports. Ambas as correções foram incorporadas antes do HEAD final `ed09a087...`; apenas #47143509617 é a validação final PASS.
- **Próxima unidade:** Z80-IO-001: I/O M-cycles, TW automático, WAIT externo, sample T3 e commit device-specific. Não inventar o commit edge do VDP; manter a integração de escrita bloqueada até evidência ou revisão formal.


---

## Z80-IO-001 — immediate accumulator I/O M-cycles (2026-12-03)

- **Branch:** `feat/sun-v2-z80-io-001`.
- **Baseline main:** `d840f181ecb96cea6c85103ff5e00a796f8c5064` (reconfirmed before branch creation).
- **Validated candidate HEAD:** `abf6a3a608d9a41b13dec0fef648d65e58f03eb0` (PR #1504).
- **Status:** `PASS (PR #1504 MERGED)`; implementation scope and validation are complete. This does not imply SMS I/O device integration or gameplay compatibility.
- **Scope:** implement only Z80 `IN A,(n)` (`0xDB`) and `OUT (n),A` (`0xD3`) as resumable M-cycles. No complete Z80 claim, no SMS I/O decoder, no VDP/PSG integration.
- **CPU behavior:** M1 fetch + immediate memory operand read + I/O M-cycle; 11 base T-states (4+3+4). Port address is A:n. IN samples a resolved byte at R1 `IoReadT3Inference`; OUT retains A as data and requires a peripheral-owned `DeviceSpecific` commit plan.
- **WAIT/automatic TW:** one automatic TW is mandatory for every I/O M-cycle. WAIT is sampled at T2 and at the automatic TW; the automatic TW satisfies the T2 request if WAIT is released by its own sample. WAIT still asserted at the automatic-TW sample requests an external TW, sampled until release. The bus ledger records automatic TW separately from external/fixture WAIT and preserves this state in snapshots.
- **Safety boundary:** OUT without a supported device commit plan returns `BlockedIoWriteBoundary` before advancing time. This increment accepts a DeviceSpecific commit only at the current T3 grant boundary; sub-T-state device edges remain unsupported. SMS VDP writes remain blocked until their acceptance edge is evidenced.
- **Implementation files:** `crates/z80-core/src/lib.rs`, `crates/bus-core/src/lib.rs`, `crates/z80-bus-adapter/src/lib.rs`, `crates/z80-chronos-bridge/src/lib.rs`; contracts/READMEs and `docs/z80/Z80_IO_001.md`.
- **Tests added:** CPU-level IN/OUT and WAIT/snapshot cases; bus-core automatic-TW versus external-WAIT and terminal-state atomicity cases; adapter I/O sample/commit/restore including post-sample snapshot/retry; bridge end-to-end IN/OUT and exactly-once side-effectful read/commit.
- **Evidence:** Zilog UM008011-0816, I/O cycle Figure 7 and instruction descriptions; approved R1 v0.3.18 §7.5. IN T3 remains an R1-bounded inference. No R1/R2/R5 files changed.
- **Dependencies:** none added; no Cargo manifest/lockfile changes.
- **Validation:** CI run [#47154789440](https://github.com/leonardo201800478/SUN/actions/runs/47154789440) on candidate HEAD `abf6a3a608d9a41b13dec0fef648d65e58f03eb0`: Windows x64 `cargo fmt` PASS, workspace Clippy PASS, workspace tests PASS, release build PASS; V1 isolation PASS; PowerShell tooling PASS; documentation patch hygiene PASS; quality/unit regression PASS. R2/R3 prototype jobs were SKIPPED (not part of this change). Local execution NOT RUN. ROM/hardware validation NOT RUN.
- **Merge:** `2b7c348975796e1054ee56ba64f7befe57550a39` (squash merge of PR #1504).
- **Next action:** research SMS I/O decode and peripheral-owned commit edges. Do not connect VDP writes until its acceptance edge is evidenced; keep composite machine snapshot NOT STARTED.


## SMS-IO-001 — evidence triage (2026-12-03)

- **Issue:** [#1506](https://github.com/leonardo201800478/SUN/issues/1506), still OPEN.
- **Branch:** `test/sun-v2-sms-io-decode-evidence`; PR #1507 MERGED into main.
- **Merge SHA:** `4fb9e4ae70dc3625f7fe8a9955b131e095bf3ca4`.
- **Current result:** Sega Mark III Software Reference Manual confirms canonical `$BE` data and `$BF` command/status, plus the direction of `$3E/$3F/$7E/$7F/$DC/$DD`. Charles MacDonald notes and SMS Power 2002 discussion report the A7/A6/A0 mirror model. The 2000 SMS Power mirror post transposes its A0 even/odd function labels, while its parenthetical `$BD/$BE` examples align with the later mapping; this is documented precisely.
- **Schematic boundary:** Sega service manual sheet 13 identifies 315-5216/315-5124 and their external signal connections, but does not expose internal decode logic or the VDP write latch edge.
- **Status semantics correction:** VDP status `known_mask=0xE0` means documented flag bits only. It does not prove electrical drive on D4-D0; bus drive/hold remains UNKNOWN.
- **Code scope:** exhaustive regression of the current 16-bit Z80 I/O VDP mirror model; no runtime decoder behavior change. `STATUS_DRIVEN_MASK` was renamed to `STATUS_KNOWN_MASK` to distinguish semantic status knowledge from electrical drive.
- **Hard blockers:** 315-5124 physical I/O write acceptance edge, per-bit bus drive/hold, profile-specific `$3E/$3F` and FM overlap.
- **Validation:** Windows x64 Rustfmt, Clippy, workspace tests, Release build, V1 isolation, PowerShell tooling, documentation hygiene and quality/unit regression PASS in CI [#47170367467](https://github.com/leonardo201800478/SUN/actions/runs/47170367467) on HEAD `31dec2e075eed3f9c573d4ad9c58168c4aee6542`. R2/R3/workflow-validation jobs SKIPPED, not counted as PASS.
- **Next:** resolve board/profile-specific `$3E/$3F` behavior, electrical bus ownership, and the VDP write acceptance edge. Do not connect VDP writes or create a production SMS I/O decoder from this provisional model.



## SMS-PSG-001 — SMS1 PSG digital-core contract (2026-12-03)

- **Issue:** [#1509](https://github.com/leonardo201800478/SUN/issues/1509), OPEN; hardware acceptance remains incomplete.
- **PR:** [#1510](https://github.com/leonardo201800478/SUN/pull/1510), MERGED.
- **Branch:** `docs/sun-v2-psg-sms1-contract`.
- **Validated PR HEAD:** `1679cdc9968cfb722d65f64b16c26c5a4f26e716`.
- **Merge SHA:** `634a39559fc6620a7825f874e7c618fb608d8dd3`.
- **CI:** run [#47189834634](https://github.com/leonardo201800478/SUN/actions/runs/47189834634) SUCCESS. Windows x64 Rustfmt, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, documentation patch hygiene, change-impact classification and aggregate quality/unit regression PASS. R2/R3/workflow validation SKIPPED (not applicable, not PASS).
- **Deliverable:** `SUN-V2/docs/sms/PSG_SMS1_001.md`, provisional evidence ledger and proposed digital-core boundary.
- **Scope:** SMS1 integrated PSG only. Defines register/latch interface, /16 clock boundary, tone/noise observations, open reset/phase/write-acceptance questions, and strict separation of digital core, electrical output, analog board stage, reconstruction DSP and host sink.
- **Critical correction:** the supplied audio proposal's period-0 ultrasonic-toggle interpretation conflicts with SMS Power's current description and V1 behavior (`period <= 1` constant-high). Keep constant-high as the current OBSERVATION; period 0 and 1 still require separate discriminating vectors.
- **Unresolved:** Tone-2-derived noise phase; noise-divider behavior across noise writes; reset/power-on phase; digital output polarity/absolute amplitude; PSG I/O write acceptance edge; PAL/PAL-M profile clocks; board-specific analog response.
- **V1 boundary:** `native/sn76489` and its A1 audit remain comparison evidence only. No V1 code was copied, no dependency was added, and no V2 PSG runtime behavior was implemented.
- **Analog boundary:** the supplied 35 Hz/12 kHz/7.5 kHz/tanh proposal remains HYPOTHESIS/implementation choice, not a measured transfer function. No DSP or CPAL integration is introduced.
- **Validation:** documentation-only change; no hardware, ROM, PCM or gameplay validation is claimed.
- **Next:** close the digital PSG evidence questions and adversarially review the proposed state/API before implementing `sun-sms-psg`. Do not connect port `$7F` until the device-specific write acceptance boundary is evidenced.



## SMS-PSG-002 — SMS1 PSG evidence vectors and source discrepancy (2026-12-03)

- **Issue:** [#1509](https://github.com/leonardo201800478/SUN/issues/1509), OPEN.
- **PR:** [#1512](https://github.com/leonardo201800478/SUN/pull/1512), MERGED.
- **Closeout PR:** [#1513](https://github.com/leonardo201800478/SUN/pull/1513), MERGED; merge SHA `dbc1c10f84e04b84984dbb676d3e263a7b78aef5`; CI [#47199254267](https://github.com/leonardo201800478/SUN/actions/runs/47199254267) SUCCESS.
- **Validated PR HEAD:** `35f6a9a9f3b09193baee96b061f93152ecb43840`.
- **Merge SHA:** `f43af38213499c1890b0b35806cef579a573cb45`.
- **CI:** [#47198953793](https://github.com/leonardo201800478/SUN/actions/runs/47198953793) SUCCESS. Windows x64 Rustfmt, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, documentation hygiene, change-impact classification and aggregate quality/unit regression PASS. R2/R3/workflow validation SKIPPED (not applicable, not PASS).
- **Deliverable:** `SUN-V2/docs/sms/PSG_SMS1_REFERENCE_VECTORS.md`; updates `PSG_SMS1_001.md`.
- **New evidence detail:** SMS Power documents immediate tone-register update per byte, including the intermediate mixed 10-bit value after latch and before data byte. It also documents data-byte updates for currently latched attenuation/noise registers.
- **LFSR vectors:** added 16 periodic-mode and 32 white-noise state/output transitions from the published SMS Power pseudocode, using seed `0x8000`, right shift, taps `0x0009`, post-transition output bit 0. These are derived software-reference vectors, not independent hardware golden vectors or physical captures.
- **Independent observation:** SMS Power history reports Charles MacDonald sampled SMS1 noise and found the same bit pattern as SMS2/GG/Genesis; raw capture, method and phase alignment are not published.
- **New discrepancy:** Mark III software manual labels fixed noise sources Clock/2, Clock/4, Clock/8, while SMS Power counter model derives input-clock/512, /1024, /2048 from /16 internal clock, reload 0x10/0x20/0x40 and rising-edge LFSR shifts. The clock node naming is unresolved; no V2 rate selection is made.
- **Still UNKNOWN:** Tone 2 noise phase and write interactions, divider reset on noise write, absolute first-shift time, physical clock node/rates, SMS1 reset phase and PSG I/O write acceptance edge.
- **Runtime:** documentation-only; no Rust code, production PSG core, I/O decoder, CPAL or analog DSP changes. No hardware capture, ROM or gameplay validation claimed.
- **Next (supersedes the original capture plan):** run deterministic noise-sequence/rate and Tone-2 phase differentials between SUN and pinned ares v148, the primary software compatibility reference. MAME is source-only secondary audit; Gearsystem is non-authoritative historical diagnostics only. Existing real-hardware recordings remain optional corroboration; no new physical capture is required.



## SMS-PSG-002 closeout record

- PR #1512 merged at `f43af38213499c1890b0b35806cef579a573cb45`; validated HEAD `35f6a9a9f3b09193baee96b061f93152ecb43840`; CI #47198953793 SUCCESS.
- PR #1513 merged at `dbc1c10f84e04b84984dbb676d3e263a7b78aef5`; validated HEAD `1515de97557cf6d17f3c2fb9a70747eca7208776`; CI #47199254267 SUCCESS.
- Both runs: Rustfmt, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, documentation hygiene, change-impact classification and quality/unit regression PASS. R2/R3/workflow validation SKIPPED, not PASS.
- Issue #1509 remains OPEN. No hardware capture or independent hardware golden vector has been added; Tone-2 phase, reset/divider phase, clock-node reconciliation and PSG I/O acceptance remain UNKNOWN.



## SMS-PSG-003 — SMS1 digital PSG core (2026-12-03)

- **Issue:** [#1509](https://github.com/leonardo201800478/SUN/issues/1509), OPEN.
- **PR:** [#1515](https://github.com/leonardo201800478/SUN/pull/1515), MERGED.
- **Validated PR HEAD:** `c16f30041f257463d49d74a2c4482a9819eee215`.
- **Merge SHA:** `7353c09012d7e0a16498fa718a0a337628418bff`.
- **CI:** [#47201032543](https://github.com/leonardo201800478/SUN/actions/runs/47201032543) SUCCESS. Windows x64 Rustfmt, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, documentation hygiene, change-impact classification and quality/unit regression PASS. Temporal microbench [#47201032765](https://github.com/leonardo201800478/SUN/actions/runs/47201032765) SUCCESS (CHRONOS-only benchmark; not a PSG performance benchmark). R2/R3/workflow validation SKIPPED, not PASS.
- **Crate:** `SUN-V2/crates/sms-psg`, package `sun-sms-psg`; registered in `SUN-V2/Cargo.toml` and `Cargo.lock`.
- **Contrato:** `SUN-V2/docs/sms/PSG_SMS1_CORE_001.md`.
- **Escopo implementado:** protocolo latch/data; 3 tone periods de 10 bits; 4 attenuation registers; divisor /16 com fase inteira; 3 tone counters; fixed noise counter model 0x10/0x20/0x40; LFSR de 16 bits, taps 0x0009 e saída bit 0 pós-shift; estado/snapshot explícito e restore atômico.
- **Políticas explícitas:** tone counter preserve/reload on write; noise divider preserve/reload on noise write; Tone-2 noise blocked ou modelo de contador independente opt-in. Não há defaults de power-on/fase.
- **Limites:** Tone-2 noise usa `BlockUnresolved` como política padrão; modelo independente é apenas OBSERVATION comparativa e não declara phase-lock. Divergência de clock manual Mark III/SMS Power permanece UNKNOWN. Sem I/O decoder/commit edge, CHRONOS integration, mixer, PCM, DSP, CPAL ou gameplay.
- **Validação:** 19 testes unitários no crate e validação Windows x64 CI no SHA exato. O primeiro CI identificou ausência do package no lockfile e diferenças de rustfmt; ambos foram corrigidos antes da execução final PASS.
- **Next:** revisão adversarial da API e políticas; depois integrar o PSG como participante temporal sem relógio independente. Não conectar $7F antes do commit edge de I/O estar sustentado pela evidência.



## SMS-PSG-004 — revisão adversarial do core digital (2026-12-03)

- **Issue:** [#1509](https://github.com/leonardo201800478/SUN/issues/1509), OPEN.
- **Base:** main após PR #1516 `b3b668fd640df217981214544935232df594d3ab`.
- **PR:** [#1517](https://github.com/leonardo201800478/SUN/pull/1517), MERGED; merge SHA `acff39859deba7b3028bac2ea7c3bf543df08460`; validated HEAD `5cafdc4b55117d7be49493f96cde5b034f86be86`; CI [#47201990340](https://github.com/leonardo201800478/SUN/actions/runs/47201990340) SUCCESS.
- **Closeout PR:** [#1518](https://github.com/leonardo201800478/SUN/pull/1518), MERGED; merge SHA `04a672c2e6bde67d07b37f1b82bce71d466a769c`; CI [#47202299884](https://github.com/leonardo201800478/SUN/actions/runs/47202299884) SUCCESS.
- **Branch:** `test/sun-v2-psg-adversarial-review`.
- **Deliverable:** `SUN-V2/docs/sms/PSG_SMS1_CORE_REVIEW_001.md`.
- **Review result:** PASS WITH LIMITATIONS — API aprovada somente como device-local digital state core; não aprova integração CHRONOS, machine snapshot, Z80 I/O, PCM ou gameplay.
- **R1 alignment:** clock externo, /16 remainder inteiro, sem host time, estado completo, restore atômico e falhas de avanço sem mutação parcial. O chamador continua obrigado a limitar o avanço ao horizonte seguro R1.
- **New tests:** snapshot round-trip com continuação idêntica; overflow aritmético de input clocks atômico; Tone-2 period 0/1 bloqueado atomicamente. Total: 19 testes unitários.
- **Findings:** policies de tone-counter e noise-divider write devem ser selecionadas explicitamente pelo perfil; Tone-2 noise permanece BlockUnresolved; independent-counter é apenas modelo de comparação. Clock-node Mark III/SMS Power continua UNKNOWN.
- **Next:** selecionar frequência regional e fase racional do perfil, definir commit edge do port $7F; depois integrar o PSG ao CHRONOS/máquina e compor snapshot integral com CPU, bus e CHRONOS.



## SMS-PSG-005 — clock domain e escrita de período (2026-12-03)

- **Base:** main após PR #1518 `04a672c2e6bde67d07b37f1b82bce71d466a769c`.
- **PR:** [#1519](https://github.com/leonardo201800478/SUN/pull/1519), MERGED; merge SHA `448c8b587302bd4a13b8cfd9f09e74cdebcbb7bc`; validated HEAD `3fa96f98b8e412720e9a8d97e0268280cd82aefe`; CI [#47203068170](https://github.com/leonardo201800478/SUN/actions/runs/47203068170) SUCCESS.
- **Branch:** `docs/sun-v2-psg-clock-domain-evidence`.
- **Fonte de clock:** SMS Power [Clock Rate](https://www.smspower.org/Development/ClockRate) afirma que o clock de sistema derivado do master clock é usado por CPU, PSG e demais dispositivos. Classificação OBSERVATION: Z80 e PSG integrado compartilham o mesmo domínio de entrada; não há divisor externo Z80→PSG. O divisor /16 permanece interno ao PSG.
- **Frequência regional:** NTSC/PAL continuam com candidatos de frequência documentados em `AUDIO_CLOCK_RESEARCH.md`; PAL-M continua UNKNOWN para a placa TecToy-alvo. A relação de domínio está esclarecida, mas o perfil absoluto ainda deve ser selecionado.
- **Tone writes:** resposta de Maxim no tópico SMS Power de 2011 diz, “from memory”, que o contador atual continua até zero e então recarrega com o último valor escrito. Classificação OBSERVATION, não medição. `PreserveCurrentCounter` é agora a escolha mais bem sustentada para o perfil SMS1; alternativa de reload on write permanece disponível para comparação.
- **Teste adicional:** verifica que o período é atualizado imediatamente, o countdown ativo continua, e o novo período é usado no próximo reload. Total: 19 testes unitários.
- **Ainda UNKNOWN:** aceitação física do write em $7F, fase absoluta do PSG divider, reset do noise divider, Tone-2 noise e clock PAL-M.
- **Integração:** máquina/CHRONOS pode fornecer o mesmo número de Z80 T-states como PSG input-clock cycles, preservando a frequência regional e a fase racional no owner temporal. Não integrar port $7F até o commit edge estar sustentado.


## SMS-PSG-006 — PSG write-select and latch-edge evidence (2026-12-03)

- **Base:** main após PR #1519 `448c8b587302bd4a13b8cfd9f09e74cdebcbb7bc`.
- **Branch:** `docs/sun-v2-psg-write-acceptance-evidence`.
- **PR #1520:** MERGED; validated HEAD `35f8f3a9c8e2de7d1502a56b91550b92dfaf6775`; merge SHA `e13b3b040171aacc115b7fb811a4a0068835e6bf`; CI [#47203701127](https://github.com/leonardo201800478/SUN/actions/runs/47203701127) SUCCESS.
- **Correction PR #1521:** MERGED; validated HEAD `d0a680e6fae593ea54016aeeb1eb616512fc436c`; merge SHA `d4ea09fa6a7b790f55eb82196997d474239a0975`; CI [#47204318797](https://github.com/leonardo201800478/SUN/actions/runs/47204318797) SUCCESS.
- **Deliverable:** `SUN-V2/docs/sms/PSG_SMS1_WRITE_ACCEPTANCE_001.md`; cross-reference in `SMS_IO_DECODE_EVIDENCE.md`, PSG core contract and adversarial review.
- **OBSERVATION:** SMS Power Bus Signals publishes an active-low PSG write equation using /IORQ, /WR, A7/A6/A0. Under a literal raw-Z80-bit interpretation it selects A7=1,A6=0,A0=0 ($BE VDP-data class), not $7E; an earlier draft's $7E interpretation was corrected because it omitted A7/A6.
- **Source discrepancy:** the published Bus Signals equation conflicts with the cross-corroborated `$40-$7F` address table. The equation is retained as a source anomaly and is not used as the decoder model.
- **Comparator boundary:** TI SN76489AN's discrete CE/WE/READY and ~32-clock transfer are not applied to the Sega integrated PSG. GG official docs' no-wait statement is comparison only, not SMS1 FACT.
- **Address class now corroborated:** Charles MacDonald's 2012 SMS Power address table maps A7:A6:A0 = 010 and 011 to counter reads / PSG writes; the 2002 315-5216 discussion says those three address lines are decoded; 2016 I/O mapping and the SMS I/O Port Map show PSG writes across $40-$7F. Preferred compatibility model: A7=0, A6=1, A0 ignored (OBSERVATION, not Sega chip-level FACT).
- **Source discrepancy:** Bus Signals equation still selects the opposite A7/A6 class under its stated notation; likely transcription/polarity error or undocumented signal convention. It is not used as the decoder model.
- **UNKNOWN:** exact internal PSG latch edge, write pulse width and setup/hold. No T3, /WR edge or 32-clock delay is inferred.
- **Runtime:** documentation-only; no decoder, bus commit plan or PSG runtime change.
- **Correction:** the literal raw-bit interpretation of the equation selects `$BE` VDP-data class, not `$7E`; the previous draft omitted A7/A6 and was corrected by PR #1521.
- **Validation plan (superseded by the 2026-12-03 reference-strategy addendum below):** the two PSG protocols were initially written as physical capture procedures. They have since been rewritten as deterministic emulator-differential procedures; new hardware measurements are not required.
- **Next:** retain `$40-$7F` as provisional SMS1 compatibility address class. Compare pinned independent emulator traces/source and observable results to select a compatibility commit event. The physical silicon latch edge may remain UNKNOWN; it is not a required physical measurement.


---

## Addendum — PSG device-local performance baseline (2026-12-03)

**PR #1526:** [perf(sun-v2): add SMS1 PSG Release microbenchmark](https://github.com/leonardo201800478/SUN/pull/1526) — MERGED.
**Merge SHA:** `fe50a53a1054d9fd6eddca73d2adbcaf03a9e84d`.
**Benchmark source code SHA:** `b4549a9827e2c8b2a4c389e39c03b110fc2a510e`; subsequent commits in that PR changed only the report, not benchmark code.

### Scope and results

The Release benchmark is limited to `sun-sms-psg` device-local digital state advancement. It excludes CHRONOS, Z80, bus, VDP, PCM, DSP, resampling, mixer, CPAL, GUI and frame pacing.

Environment: Windows Server 2025 x64, AMD EPYC 7763 64-Core Processor, Rust/Cargo 1.99.1. Three workflow campaigns (#47209169805, #47209631707 and #47209941113) produced nine independent process repetitions, all using the same benchmark source code. Their raw artifacts are recorded in the performance report; runner variance is explicitly aggregated.

Median throughput across nine independent processes:
- Fixed-noise selection 0: 1,759× realtime in bulk, 1,587× with 256-clock chunks, 566× with 16-clock chunks.
- Fixed-noise selection 1: 1,753×, 1,504×, 617× respectively.
- Fixed-noise selection 2: 1,714×, 1,559×, 590× respectively.

Final state checksums matched across chunk sizes within each tested noise scenario. The 16-clock call path is materially slower than bulk advancement, indicating measurable API-call overhead under extremely fine-grained calls. Do not infer that the user's desktop CPU has the same throughput; hosted-runner scheduling variance was significant. Full data and methodology: [PSG_MICROBENCH_001.md](docs/performance/PSG_MICROBENCH_001.md).

### Validation at merged PR HEAD

For PR HEAD `d71a9b7e1890afe8dbce8ba3731035634b64775a`:
- Dedicated PSG Release benchmark: PASS.
- Windows x64 Rust workspace: rustfmt PASS, Clippy PASS, tests PASS, Release build PASS.
- PowerShell tooling, V1 isolation, workflow validation and documentation patch hygiene: PASS.
- CHRONOS R2/R3 jobs: SKIPPED; not PASS.

### State after the benchmark

- PSG digital state core remains **PASS WITH LIMITATIONS** under the adversarial review; this PR adds performance evidence only.
- Full PSG machine integration remains **IN PROGRESS / BLOCKED**: the `$40-$7F` write-select class is now cross-corroborated by Charles MacDonald's 2002/2012 SMS Power posts, the 2016 I/O mapping and the SMS I/O Port Map. The Bus Signals equation conflicts with these address tables and is retained as a likely source transcription/polarity discrepancy. The physical internal PSG latch-acceptance edge remains UNKNOWN; no emulator-derived compatibility commit boundary has yet been selected. New physical measurements are not required. Complete the pinned emulator differential described in `PSG_SMS1_WRITE_ACCEPTANCE_001.md` and `PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md` before choosing the V2 compatibility commit event.
- Tone-2-derived noise remains blocked: SMS Power supports an independent noise countdown whose reload period comes from Tone 2, but active-countdown/phase behavior across Tone-2 writes and noise-control writes remains UNKNOWN. The discriminating procedure is `PSG_SMS1_NOISE_PHASE_PROTOCOL_001.md`. Reset/divider phase and regional profile scope remain explicit, unresolved questions. For TecToy PAL-M, MAME's 10.726833 MHz master / 3.575611 MHz CPU/PSG model is a candidate; a 2016 SMS Power post reports one 10.746168 MHz XTAL marking and suggests 10.726834 MHz. These are reference-model candidates, not a request for physical measurement; PAL-M remains separately UNKNOWN while SMS1 NTSC is the initial target. See `AUDIO_CLOCK_RESEARCH.md`.
- No PCM output, analog gain, mixer or YM2413 integration was added.
- The benchmark is not proof of game compatibility, integrated frame pacing, audio quality or target-PC CPU usage.

### Next sequence

1. Complete SMS1 PSG profile and I/O acceptance under the existing evidence ledger; do not guess the latch edge or import the discrete SN76489AN wait into SMS1.
2. Integrate PSG under the approved CHRONOS/machine-time owner, then validate snapshots, writes, deterministic traces and gameplay-relevant vectors.
3. Measure PSG again in the integrated machine and identify actual frame-level cost.
4. Only after PSG/audio stability, reimplement YM2413 independently in V2. V1 remains a differential/reference baseline, not a path dependency or code source. Preserve the maintainer's standalone-FM listening observation as a reference target, while reconciling it with the V1 scorecard's unapproved real-game fixtures through controlled FM-source captures.

---

## Addendum — PSG all-noise-mode performance baseline (2026-12-03)

**PR #1530:** [perf(sun-v2): benchmark all SMS1 PSG noise modes](https://github.com/leonardo201800478/SUN/pull/1530) — MERGED.
**Merge SHA:** `906fb4e88bcfaff3efb8613086134f32ad6df3f5`.
**Benchmark runs:** #47212792429, #47212969529, #47213268800 and #47213505634; three independent Release processes per run (12 total). Raw artifacts: `15778995590`, `15777453014`, `15779000530`, `15778261524`.
**Benchmark source:** original scenario/checksum implementation SHA `6418ca5f964dd69d523a3ad66206fd6d860d1c5a`; rustfmt-only follow-up `86a4f9f57c08854d74a6da53220c6696e8c886b8`; subsequent benchmark runs used unchanged source.

### Scenario coverage
- Fixed periodic noise: 0x10 / 0x20 / 0x40 reload.
- Fixed white noise: 0x10 / 0x20 / 0x40 reload.
- Tone-2 periodic and white noise: Tone-2 periods 0x20 / 0x40 / 0x80, using the explicit non-default `IndependentCounterObservation` model.
- Bulk, 256-clock and 16-clock advancement; 40 × ~100 ms samples per scenario/process.

### Median throughput across 12 processes
| Workload | Bulk | 256 clocks | 16 clocks |
|---|---:|---:|---:|
| Fixed periodic | 1,683× | 1,315× | 421× |
| Fixed white | 1,722× | 1,394× | 416× |
| Tone-2 periodic (experimental) | 1,794× | 1,383× | 417× |
| Tone-2 white (experimental) | 1,865× | 1,377× | 415× |

All final-state checksums were identical across chunk sizes and 12 process repetitions for every individual scenario. Fine-grained 16-clock calls remain approximately 4.0–4.5× slower than bulk. Tone-2 comparison mode shows no obvious standalone CPU bottleneck, but phase semantics remain unvalidated and `BlockUnresolved` stays the default.

Validation at exact PR HEAD `5e223b8567cb347fc521b062e51e04465b2e7736`: dedicated benchmark PASS; rustfmt PASS; Clippy PASS; workspace tests PASS; Release build PASS; PowerShell tooling PASS; V1 isolation PASS; documentation patch hygiene PASS. CHRONOS R2/R3 and workflow validation SKIPPED.

These remain device-local digital-core measurements on Windows Server 2025 / AMD EPYC 7763 / Rust 1.99.1. They exclude machine/bus/CHRONOS, PCM, DSP, mixer, CPAL, GUI and frame pacing. Hosted-runner variance is wide; the numbers are not desktop CPU predictions. Full PSG integration remains blocked by write acceptance, Tone-2 phase and divider/reset behavior. SMS1 NTSC is the initial profile; PAL-M clock uncertainty is a separate regional question and does not require new physical measurement or block the initial SMS1 work.
---

## Addendum — validation strategy correction: reference emulators and existing recordings (2026-12-03)

**Project constraint reaffirmed:** SUN has no physical SMS/SG-1000 console, oscilloscope, logic analyzer or other hardware test equipment available. New physical measurements/captures are NOT prerequisites and must not block progress.

### Validation authority and evidence classes
- Primary executable comparison path: deterministic, pinned runs against ares v148 and SUN, with exact ares commit, build options, machine profile, region, clock, BIOS state, test ROM SHA-256, write/input sequence and virtual-cycle spacing recorded. Gearsystem is not accepted as a precision reference or policy arbiter.
- Prefer ares and MAME as independent references where the relevant SMS1 behavior is implemented; Gearsystem and jgenesis may be additional comparators after their exact revisions/profile support are verified.
- Compare software-visible I/O behavior, bus traces where exposed, register effects, deterministic state/output, and lossless PCM/audio captures. Keep native timestamp domains and document conversion before comparing.
- Existing recordings of real hardware may be used as optional external golden references. Preserve provenance, original artifact/hash, console/profile details if known, capture format, edits/compression and temporal limits. Do not require new hardware recordings.
- Emulator agreement is **cross-emulator OBSERVATION**, not chip-level FACT. A single emulator is never sufficient proof. Correlated forks/implementations do not count as independent references.
- Physical internal latch edge, setup/hold and unexposed internal phases remain UNKNOWN unless an authoritative primary source or a sufficiently synchronized real-hardware digital recording directly establishes them. Do not invent them.

### PSG protocol correction
- `PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md` is now a reference-based differential protocol; physical console/probe capture is optional and not required.
- `PSG_SMS1_NOISE_PHASE_PROTOCOL_001.md` now uses deterministic emulator runs, bus/I/O traces where exposed and PCM/audio output. Existing real-hardware recordings are optional corroboration only.
- Audio/video recordings cannot prove hidden internal bus/latch events beyond their capture resolution. If candidate phase models remain indistinguishable, retain `BlockUnresolved` and document the non-discrimination.

### Scope and next actions
- Start with a pinned SMS1 NTSC profile where independent emulator coverage is strongest; do not block SMS1 progress on measuring a TecToy PAL-M board.
- Keep PAL-M/TecToy clock as a separately scoped regional compatibility question. Compare pinned emulator clock models and any existing trustworthy recordings; otherwise leave the physical board clock UNKNOWN rather than assuming the PAL-M color burst is the CPU/PSG clock.
- Build small deterministic PSG test ROMs/traces for write mirrors, high-byte behavior, fixed-noise rates, Tone-2-derived noise, reset/write phase and observable audio sequence. Run the identical ROM/input sequence across references.
- Update acceptance claims only to the strongest evidence actually available: source fact, cross-emulator observation, recording observation, inference or unknown.
- This correction changes validation methodology/documentation only; no PSG production behavior or bus commit edge is authorized by it.


---

## SMS-PSG-007 — independent emulator source audit (2026-12-03)

- **Methodology PR:** [#1532](https://github.com/leonardo201800478/SUN/pull/1532), MERGED; validated HEAD 59b22efe570a6a65084318eeed0363b1fd44760e; merge SHA 45ab1e9a008abbd498e729ff09a96ca6f9227940; CI [#47217337539](https://github.com/leonardo201800478/SUN/actions/runs/47217337539) SUCCESS. Rustfmt, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, documentation patch hygiene and quality/unit regression PASS. R2/R3/workflow validation SKIPPED, not PASS.
- **Source-audit PR:** [#1533](https://github.com/leonardo201800478/SUN/pull/1533), MERGED; validated HEAD `e70aa3e56e6c0d7b1b22b537af397a3b6d485f67`; merge SHA `1b0ea347faf0c613182262677736fee8e77aeabb`; CI [#47219931835](https://github.com/leonardo201800478/SUN/actions/runs/47219931835) SUCCESS. Rustfmt, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, documentation patch hygiene and quality/unit regression PASS. R2/R3/workflow validation SKIPPED, not PASS.
- **Deliverable:** SUN-V2/docs/sms/PSG_SMS1_REFERENCE_IMPLEMENTATION_AUDIT_001.md.
- **ares pin:** release v148, commit 0aafd85789215e84e1e43415c07d4c88461b7899. Inspected master HEAD 99a40a48677075c4b6b120ef69c656fe48fbed98; PSG scheduling and SN76489 implementation blobs are identical between release and current master.
- **MAME pin:** current master 20d278a27f121c8ef0ca561622267775fa9cab9d. Latest inspected release 0.289 is commit f34f02505e32c1993c6a782b6814232cbfc74e36; it predates relevant commit 0392dc17be9b018065f63bace3c2e473a69fb72a, which also changes shared SEGAPSG noise-output state after a noise-register write. Keep release and master results separately identified.
- **Profile:** ares [Sega] Master System (NTSC-U), Model::MasterSystemI, VDP Revision default 2; MAME sms1 / sms1_ntsc, VDP 315-5124. BIOS/reset path and test ROM remain unselected.
- **Clock source audit:** ares PSG thread/stream uses system.colorburst()/16. MAME VDP clock is 10.738635 MHz, SEGAPSG input is VDP/3, and its internal counter update is every 16 PSG input-clock cycles. This is an emulator-source rate mapping, not a physical phase/reset claim.
- **I/O source audit:** both source paths route $40-$7F writes to PSG and include $7F; both are consistent with high-byte-insensitive decode. This remains source-level OBSERVATION, not runtime validation or physical latch-edge proof.
- **Implementation divergences:** initial selected register (ares 0 vs MAME 3); attenuation data-byte update (ares no-op vs MAME update); LFSR output sampled before shift in ares vs after shift in MAME; noise-control output reset differs in current MAME; Tone-2 counter representations differ; both source implementations toggle period 0/1 per internal tick, conflicting with the current SMS Power constant-high OBSERVATION.
- **Classification:** all source behavior is OBSERVATION. Steady-state 2N Tone-2 shift-cadence equivalence is HYPOTHESIS/INFERENCE. Physical behavior remains UNKNOWN where the source models disagree or have not been run.
- **Method corrections:** PSG_SMS1_REFERENCE_VECTORS.md no longer requires raw physical captures or a second board; it now specifies pinned emulator differential tests. PSG_SMS1_CORE_REVIEW_001.md separates an observable compatibility commit event from the physical silicon latch edge. SMS_IO_DECODE_EVIDENCE.md no longer makes physical signal measurement a prerequisite for its VDP write-acceptance method.
- **Runtime status:** source audit PASS; scenario-isolated generator/static validation now PASS locally (16/16 tests); sample ROM SHA and both 2,048-ROM rewrite batch materializations PASS locally. ares build NOT RUN; MAME build NOT RUN; identical emulator execution NOT RUN; bus/internal traces NOT RUN; PCM NOT RUN. These are not PASS.
- **Production boundary:** no PSG semantics, I/O decoder, CHRONOS integration, YM2413 or Rust production code changed. Tone2NoiseClockPolicy::BlockUnresolved remains the default.
- **Next:** validate/merge the corrected generator PR; then build the pinned ares/MAME references, add disposable instrumentation and execute identical fixtures. If they disagree, audit a third independent implementation; do not decide by majority.


## SMS-PSG-008 — differential execution plan (2026-12-03)

- **PR:** [#1535](https://github.com/leonardo201800478/SUN/pull/1535), MERGED; validated HEAD 9536ce73137cd996fb1def9ebe1de25f80a2ef9e; merge SHA cdc18f55368a3ba46005f9f5612e8e7997cf9d5e; CI [#47220885299](https://github.com/leonardo201800478/SUN/actions/runs/47220885299) SUCCESS. Rustfmt, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, documentation patch hygiene and quality/unit regression PASS. R2/R3/workflow validation SKIPPED, not PASS.
- **Deliverable:** SUN-V2/docs/sms/PSG_SMS1_DIFFERENTIAL_EXECUTION_PLAN_001.md.
- **Purpose:** define disposable reference-only instrumentation and a deterministic runtime fixture batch after the ares/MAME source audit.
- **Primary pins:** ares v148 commit 0aafd85789215e84e1e43415c07d4c88461b7899; MAME master commit 20d278a27f121c8ef0ca561622267775fa9cab9d. MAME 0.289 remains a separately identified optional control.
- **Instrumentation:** log I/O writes and PSG internal tick/state in temporary source builds only. No patch is copied into SUN production code. Preserve native tick/counter representations and exact patch hashes.
- **Fixture scope:** cold-start selected register; $40-$7F aliases; high-byte sensitivity; volume data bytes; periods 0/1/2; periodic/white noise; noise-control writes; Tone-2 steady state and controlled rewrite sweeps.
- **Execution status:** plan documented; ares build NOT RUN; MAME build NOT RUN; instrumentation NOT RUN; diagnostic ROM/generator NOT RUN; ROM SHA NOT RUN; runtime differential NOT RUN; internal traces NOT RUN; PCM NOT RUN.
- **Production boundary:** no PSG semantic change, I/O decoder, CHRONOS integration or YM2413 work is authorized. Tone2NoiseClockPolicy::BlockUnresolved remains the default.
- **Next:** validate PR #1535; then implement the disposable fixture generator and reference-only instrumentation, build the pinned emulators and run the same ROM/scenario matrix. If a build or trace field is unavailable, record it as BLOCKED/NOT RUN rather than substituting an unverified proxy.


## SMS-PSG-009 — source-audit review corrections (2026-12-03)

- **Follow-up PR:** [#1537](https://github.com/leonardo201800478/SUN/pull/1537), MERGED; merge SHA `54d0c94a82775a35a8436d034838af9fa8017cba`; CI [#47222513009](https://github.com/leonardo201800478/SUN/actions/runs/47222513009) SUCCESS. Documentation-only.
- Pins the current-master ares CPU I/O decode blob `3b5a746110e23821bec4e2d80c3eb837fa458b5e` at master commit `99a40a48677075c4b6b120ef69c656fe48fbed98`.
- Clarifies MAME `device_start()` versus later reset/software-init behavior and records the source-comment versus `case 3` dispatch discrepancy for `m_last_register = 3`.
- Splits cold-start and reset/software-init fixtures.
- VDP write acceptance remains blocked pending a VDP-specific source audit/differential. The PSG audit cannot select a VDP compatibility commit event.
- No production PSG/VDP semantics, I/O decoder or CHRONOS code changes.


## SMS-PSG-010 — diagnostic ROM generator review corrections (2026-12-03)

- **Prior PR:** [#1540](https://github.com/leonardo201800478/SUN/pull/1540), CLOSED UNMERGED after review. Its changes were not merged; the corrected work is being carried on a new branch. Preserve the review findings; do not reopen the stale PR.
- **Review findings incorporated:** correct SMS ROM header byte to `0x4C` for SMS Export + 32 KiB; separate cold-power-on from reset/software-init first-data scenarios; require exact external reset API/path in the reset manifest; fixed-noise capture continues after CPU HALT until at least 65,536 LFSR shifts or a complete repeated state cycle; add Tone-2 periods 0/1/2 while Tone-2-derived noise is active; add the 2,048-offset noise-control rewrite batch.
- **Corrected PR:** [#1541](https://github.com/leonardo201800478/SUN/pull/1541), MERGED; merge SHA `91a87bef480c899f983d3ff6e7be9b4f5291a4c9`; CI [#47225541396](https://github.com/leonardo201800478/SUN/actions/runs/47225541396) SUCCESS.
- **Local validation:** 17/17 Python tests PASS; address-matrix bytecode smoke interpreter matched all 162 OUT writes; both 2,048-ROM rewrite batches generated and counted; 0x4C header/checksum validation PASS; sample ROM SHA-256 recorded.
- **NOT RUN:** ares/MAME builds, disposable instrumentation, reset/software-init runtime, identical emulator execution, fixed-noise 65,536-shift trace, PSG internal state comparison and PCM corroboration.
- **Production boundary:** no production PSG semantics, SMS I/O decoder, CHRONOS, VDP, mixer, CPAL or YM2413 code changes. `Tone2NoiseClockPolicy::BlockUnresolved` remains default.
- **Next:** manually dispatch the pinned ares/MAME reference build workflow from GitHub Actions. After both builds and smoke checks pass, add disposable digital-state instrumentation. Do not infer physical hardware FACT from source agreement alone.


## SMS-PSG-011 — pinned reference build preparation (2026-12-03)

- **PR:** [#1542](https://github.com/leonardo201800478/SUN/pull/1542), MERGED; merge SHA `731ad6e11c3518d27f5cd5f050d7121556684248`; CI [#47226753015](https://github.com/leonardo201800478/SUN/actions/runs/47226753015) SUCCESS.
- **Source pins:** ares v148 `0aafd85789215e84e1e43415c07d4c88461b7899`; MAME pinned master `20d278a27f121c8ef0ca561622267775fa9cab9d`; optional MAME 0.289 control `f34f02505e32c1993c6a782b6814232cbfc74e36` (not built).
- **Build path:** CMake/Ninja with `ARES_CORES=ms` for ares; driver-scoped MAME build with `SUBTARGET=smspsg`, `SOURCES=src/mame/sega/sms.cpp`, `REGENIE=1`. MAME shortname `sms1`; configuration `sms1_ntsc`.
- **Artifacts:** build script reads `reference-pins.json`, verifies exact commits, captures compiler/CMake/Ninja versions and binary SHA-256, and packages ares staging files plus the MAME driver binary. Manual workflow uploads artifacts for 14 days.
- **Local validation:** build script `bash -n` PASS; reference-pins JSON parse/identity checks PASS.
- **NOT RUN:** ares/MAME source builds, binary smoke checks, ROM execution, disposable instrumentation, reset/software-init, internal PSG traces and PCM.
- **Trace anchors inspected:** ares `CPU::out`, PSG thread, SN76489 write/clock; MAME SMS1 I/O map, VDP `psg_w` forwarding, SN76496 write/tick path, optional Z80 `OUT (C),A` expansion.
- **Production boundary:** no production code changes. The manual build workflow is reference tooling only; a successful compile is not compatibility evidence.
- **Next:** merge the main-only build trigger PR; the pinned ares/MAME workflow will then run automatically. After both builds and smoke checks pass, add version-pinned disposable trace instrumentation. Any unavailable field remains BLOCKED/NOT RUN.


## SMS-PSG-012 — trigger pinned reference build after merge (2026-12-03)

- **PR:** [#1543](https://github.com/leonardo201800478/SUN/pull/1543), MERGED; merge SHA `9f4751d296712b14803c910d25666ddeddb83c78`; CI [#47227226472](https://github.com/leonardo201800478/SUN/actions/runs/47227226472) SUCCESS.
- **Reason:** Keep manual dispatch available while also adding a narrowly scoped push trigger on main when only the workflow definition, reference pin manifest or build script changes. Ordinary pull requests do not trigger the expensive emulator builds.
- **Trigger status:** push trigger is configured, but no workflow run was observed for the merge SHA. Manual dispatch remains the confirmed first-run path.
- **Current build status:** ares and MAME builds NOT RUN; ROM execution, instrumentation, internal traces and PCM NOT RUN.
- **Production boundary:** no production code changes.


## SMS-PSG-013 — first pinned reference build trigger (2026-12-03)

- **PR:** [#1544](https://github.com/leonardo201800478/SUN/pull/1544), MERGED; merge SHA `def3aa2e44b813c64afc17171a02596a3a641ba8`; CI [#47227548601](https://github.com/leonardo201800478/SUN/actions/runs/47227548601) SUCCESS.
- **Change:** add strict validation that the pin manifest contains 40-character commit SHAs and exactly the expected SMS1 profile (ares core ms; MAME subtarget smspsg; source src/mame/sega/sms.cpp; shortname sms1; configuration sms1_ntsc).
- **Trigger:** this changes the build script path watched by the main-only push trigger. No run was observed for the merge SHA; automatic trigger execution remains NOT CONFIRMED.
- **Status:** local bash -n PASS; source builds and runtime smoke checks NOT RUN. Manual workflow dispatch is required for the first build.
- **Production boundary:** no production code changes.


## SMS-PSG-014 — reference build status reconciliation (2026-12-03)

- PR #1544 merged successfully with CI #47227548601 SUCCESS. The build script now rejects malformed commit pins and non-SMS1 profile values before cloning.
- The reference build workflow is present on main and supports manual dispatch. A push trigger is configured for main changes to the workflow/pin manifest/build script, but no run was observed for merge SHA `def3aa2e44b813c64afc17171a02596a3a641ba8`; automatic trigger execution is NOT CONFIRMED.
- ares build, MAME build, binary smoke tests, ROM execution, reset/software-init, instrumentation, internal PSG traces and PCM remain NOT RUN.
- **Next:** manually run Actions → SMS1 PSG pinned reference builds → Run workflow → main. Preserve the resulting artifact and metadata; do not claim emulator compatibility from build success alone.


---

## PSG-005/006 — implementação divergente e preparação de PCM (2026-12-04)

- **Baseline main:** `7309dc2b170e0cb14da710d04a92eeec92dbb991`.
- **Branch:** `research/psg-gear005-006-output-analysis`.
- **Relatório:** `SUN-V2/docs/sms/PSG_SMS1_GEAR005_006_IMPLEMENTATION_DIVERGENCE_001.md`.
- Reabertos PR #1547, os relatórios PSG e os artefatos originais GEAR-004/005/006: #15827438173 e #15829510426 (GEAR-004, mesmo trace interno); #15828845625 (GEAR-005); #15829261719 (GEAR-005/006 combinado). ZIP SHA-256 dos quatro artefatos recalculados; traces GEAR-004 byte-idênticos entre os dois ZIPs e traces GEAR-005 byte-idênticos entre o artefato dedicado e o combinado. ROMs e hashes estão no relatório.
- **GEAR-006:** inspeção dos commits fixados explica a divergência: ares chama `noise.clock()` independentemente da atenuação; Gearsystem define `time = end_time` quando `volume == 0`, antes do loop do LFSR. Trace ares: 161 clock records muted / 5 transições. Gearsystem: LFSR exposto inalterado na janela muted. Isso é OBSERVATION de implementação; hardware UNKNOWN.
- **GEAR-005 white:** modelo exaustivo das recorrências de fonte, seed `0x8000`: período comum de 57.337 shifts, zero divergências do bit 0 e 50.169/57.337 palavras de estado interno diferentes. A ordem de atualização prevê Gearsystem um shift à frente e invertido em relação ao próximo estado de saída ares. A previsão coincide com eventos de transição Gearsystem derivados da fonte após samples 15/16 e mudanças do `noise_output` no trace runtime ares nos ticks 511/543 (ticks ares não convertidos em T-states). O lado Gearsystem continua source-derived; PCM não capturado.
- **PCM:** Gearsystem possui captura AVI/PCM integrada via MCP (`start_video_recording`, headless; PCM s16 stereo a 44,1 kHz); ares pode ser capturado no `Stream::read()` post-resampler com backend consumidor/null sink. **NOT RUN** nesta etapa.
- **Produção:** NO CODE CHANGE. Nenhuma mudança em PSG, CHRONOS, mixer, CPAL, VDP ou YM2413; `BlockUnresolved` preservado; nenhum gate promovido.
- **CI remota existente:** ares-only build #47314790123 PASS; SUN V2 CI #47315608561 PASS. R2/R3, gerador de ROM diagnóstica e validação de workflow foram SKIPPED nesta execução; não contam como PASS.
- **Próxima tarefa única:** `PSG-PCM-001` — capturar saída PCM dos fixtures GEAR-005 white e GEAR-006 nas duas implementações, preservando sample rate, filtros, ganho, canais, tap e hashes originais; comparar silêncio muted, primeira saída pós-unmute, transições e polaridade sem exigir hashes PCM iguais.
- **Governança (nota informativa, não normativa):** o contexto de continuidade fornecido pelo responsável em 04/12/2026 declara R1 em elaboração e R2–R5 não aprovados; `PROJECT_INSTRUCTIONS.md`/`ROADMAP.md` na main registram R1/R2 APROVADOS, R3 FECHADO — NO CANDIDATE SELECTED e R4/R5 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS. Esta anotação não altera, substitui ou adjudica os documentos de autoridade, nem promove/revoga gates. O responsável deve reconciliar a divergência nos documentos versionados antes de trabalhos futuros cujo escopo dependa do status disputado.

### PSG-PCM-001 — captura PCM de referência (04/12/2026)

- **Status:** IN PROGRESS. Branch `research/psg-pcm-001-capture`; relatório `SUN-V2/docs/sms/PSG_SMS1_PCM_CAPTURE_001.md`.
- **Gearsystem AVI/headless — OBSERVATION, método rejeitado:** workflow [#47323818857](https://github.com/leonardo201800478/SUN/actions/runs/47323818857), artifact ID `15836201476`. Ambos os WAVs S16LE 44,1 kHz estéreo tinham 1.274 frames, pico/RMS zero e hashes idênticos, apesar dos estados finais PSG white/periodic corretos. Não é evidência de silêncio do chip.
- **ares v148 PCM — captura PASS:** workflow [#47324226607](https://github.com/leonardo201800478/SUN/actions/runs/47324226607), artifact ID `15834752973`. Tap em `Stream::read`, 48 kHz mono float64; source frequency observada ≈223.721,59 Hz; trace 8.192 clocks. O orçamento de origem é ≈1.757 frames; análise limitada ao prefixo de 1.536 frames. SHA-256 dos PCM/traces e limites estão no relatório.
- **GEAR-006 ares — OBSERVATION:** cinco transições de LFSR nos ticks 127, 159, 191, 223 e 255 dentro do mute (ticks 98–259); primeira transição de noise_output no tick 511. O nível digital de saída permaneceu estável durante a janela muted; PCM sozinho não demonstra estado interno.
- **Gearsystem source tap — implementado, NOT RUN:** novo instrumenter em `Audio::EndFrame` após `Stereo_Buffer::read_samples`, independente do callback SDL/AVI; runner e workflow preparados. A captura direta ainda precisa ser executada.
- Workflow `.github/workflows/psg-pcm-capture.yml` mantém build ares restrito ao core `ms`; MAME permanece source-only. A workflow está temporariamente manual enquanto o método Gearsystem é refinado.
- Nenhuma alteração em PSG de produção, CHRONOS, `Tone2NoiseClockPolicy::BlockUnresolved` ou gates.
- Próxima ação: executar o build Gearsystem instrumentado, preservar o artifact e comparar o prefixo PCM válido ares com os dois fixtures.


## PSG-PCM-001 — hierarquia de referência e correção do tap ares (04/12/2026)

- **Decisão do responsável:** ares v148 (commit `0aafd85789215e84e1e43415c07d4c88461b7899`) é a referência primária de comportamento emulado para compatibilidade do PSG SMS1. Gearsystem 3.9.27 não é considerado preciso; não arbitra divergências, não escolhe política e não é critério de aceitação. Seu material permanece apenas como diagnóstico histórico não autoritativo. Ares continua sendo referência de software, não FACT isolado sobre o chip físico.
- **CI anterior:** SUN V2 CI #47333496639 PASS integral, incluindo fmt, Clippy, workspace tests, Release build, ROM generator tests, workflow validation, documentation hygiene e quality/unit regression. R2/R3 permaneceram SKIPPED.
- **Achado crítico no PCM ares:** artifact 15834752973 foi baixado e inspecionado. O instrumentador anterior gravava todas as instâncias de `Core::Audio::Stream::read()`. A fonte ares v148 confirma que SMS PSG cria stream mono nomeado `PSG` e OPLL cria stream mono `YM2413`; ambos usam o mesmo método de leitura. O arquivo mostra padrão alternado de valores reais e resíduos próximos a 7.07e-26, consistente com mistura do stream YM2413 silencioso. O artifact PCM é **REJECTED** e não pode fundamentar RMS, waveform, silêncio ou alinhamento do PSG. Os traces digitais ares não são invalidados.
- **Correção:** `instrument_ares_psg_pcm.py` agora captura somente `name() == "PSG"`, excluindo explicitamente YM2413. Fonte verificada nos arquivos `ares/ms/psg/psg.cpp`, `ares/ms/opll/opll.cpp`, `ares/ares/node/object.hpp` e `ares/ares/node/audio/stream.cpp`, todos no commit fixado v148.
- **Workflow:** `.github/workflows/psg-pcm-capture.yml` agora dispara em push nesta branch para o experimento Ares. Gearsystem passou a opt-in manual (default false), identificado como diagnóstico não autoritativo. Captura Ares permanece 1.536 frames, abaixo do horizonte seguro de 8.192 clocks PSG.
- **Relatório atualizado:** `SUN-V2/docs/sms/PSG_SMS1_PCM_CAPTURE_001.md`. Relatório de divergência atualizado para não tratar Gearsystem como referência de precisão.
- **Produção:** nenhuma alteração em PSG, CHRONOS, áudio, VDP ou YM2413; `Tone2NoiseClockPolicy::BlockUnresolved` preservado; nenhum gate promovido.
- **Próxima ação:** validar CI da nova revisão, executar a workflow Ares-only disparada no push, baixar o artefato e confirmar isolamento do stream PSG antes de qualquer análise PCM. Em seguida, preparar comparação Ares × SUN; não usar Gearsystem para decidir semântica.


## PSG-ARES-OUTPUT-001 — Ares versus SUN noise-output phase (04/12/2026)

- **Reference policy:** ares v148 remains the primary software compatibility reference. Gearsystem is non-authoritative and excluded from this comparison.
- **Corrected Ares PCM:** workflow #47334445958 PASS; artifact 15840794599; ZIP SHA-256 `380642ece73a37152675722140a866973ecddc04bf58d354ac6edc0a169c2303`. Disposable tap filters `Core::Audio::Stream::read()` by `name() == "PSG"`, excluding `YM2413`. Both fixtures produced 1.536 frames, mono float64 LE at 48 kHz, source rate 223.721,5909 Hz. The old artifact 15834752973 remains REJECTED.
- **Alignment:** GEAR-005/006 first ares `noise_output` transition is tick 511. The rate conversion predicts sample 110; both corrected PCM files first become nonzero at sample 110 (0-sample onset error). This is a deterministic trace/PCM alignment observation, not a physical timing claim.
- **Ares-vs-SUN source-derived replay:** seeded from each fixture's exact ares post-write state at tick 1, current SUN `tick_internal`/LFSR rules reproduce ares `noise_counter`, `noise_flip` and `noise_lfsr` for all 8,191 subsequent ticks (0 internal-state mismatches). This replay is source-derived; the compiled Rust crate has not yet been executed against the imported trace.
- **Output mismatch:** ares latches `noise.output = lfsr.bit(0)` before shifting; SUN currently exposes post-shift `lfsr & 1` in `channel_logic_levels()[3]`. First difference is tick 479 (SUN bit=1, ares output=0); ares output becomes 1 at tick 511, one 32-tick N/512 LFSR interval later. Source-derived output-bit mismatches: 3,520/8,191 white-noise records; 994/8,191 periodic GEAR-006 records.
- **Classification:** OBSERVATION of pinned source and deterministic trace replay; HYPOTHESIS/INFERENCE that an explicit latched output bit is required for Ares-compatible SUN output; physical SMS1 output phase remains UNKNOWN.
- **Production boundary:** no code change to `sun-sms-psg`; `Tone2NoiseClockPolicy::BlockUnresolved` unchanged; no gate promoted.
- **Next:** run a compiled Rust-side differential test seeded from the ares post-write snapshots, then compare the SUN output-bit sequence and (when SUN PCM exists) PCM onset against ares. Do not modify production semantics until the required architectural authorization and review are satisfied.


### PSG V1 baseline preservation — audit note (2026-12-04)

- O responsável relata que o PSG V1 era funcional e tinha sonoridade próxima a outros emuladores, mas sem medição de acurácia precisa. Classificar como OBSERVATION auditiva/funcional histórica, não como equivalência PCM nem prova de hardware.
- Baseline V1 fixada na base main da PR #1551: commit `cfbfdd24bb02826d0454e61328966c9885abb644`; `native/sn76489/src/psg.rs` blob `6e55d83eccf811805a3a7f413fa6c798086e0c68`; `native/sn76489/examples/psg_trace.rs` blob `177e89657bd9ac94d4f7248cd890ec0f4c84ebae`.
- FACT de implementação V1: perfil SMS usa seed `0x8000`, LFSR 16-bit/taps 0/3; `shift_noise_register()` captura bit 0 antes do shift; teste `noise_mixer_outputs_the_bit_shifted_out_of_the_lfsr` cobre essa convenção. Mix soma quatro canais com tabela de atenuação e escala 0,25; FIR e resampler de saída são V1 próprios. O exemplo usa clock 3.579545 MHz e sample rate 48 kHz.
- A convenção pre-shift do V1 coincide com a observação de código Ares v148, mas isso não demonstra equivalência de reset, fase, contadores, escrita, filtro ou PCM.
- Próxima camada de comparação: digital/event-level com mesmas escritas e timestamps; depois amplitude/mix pré-filtro; por fim PCM com metadados de filtro, resampler, ganho, DC e latência. Não usar alinhamento por correlação para ocultar erro de fase. Preservar o V1 sem alterações; não usá-lo para desempatar Ares/hardware.
- Detalhes e limites: seção 15 de docs/sms/PSG_SMS1_DIFFERENTIAL_EXECUTION_PLAN_001.md. Nenhuma alteração de produção ou gate.


---

## PSG-ARES-OUTPUT-001 — fechamento do comparador compilado e próximo discriminador (2026-12-04)

- **Branch / PR:** `research/psg-pcm-001-capture`, PR #1551 OPEN, base `main`. Sem merge.
- **SHA efetivamente validado:** `d0c536b2a649fae58581f979f5722c6e52c6c164`.
- **Workflow Ares + comparador:** #47363669845 SUCCESS. Jobs Ares v148 e comparador compilado Windows x64 concluídos.
- **Ares:** commit `0aafd85789215e84e1e43415c07d4c88461b7899`; binário instrumentado SHA-256 `ed25c3e7329755d6d6af4e754443805312dcea4e4c74dfee069f798471147b59`; patch completo SHA-256 `e8ca60714c4a10aaa2d1cf145b0b644b19459fdd743f3ab2046cb21543052168`.
- **Artefato:** ID `15854564168`; ZIP SHA-256 `1a877408308eb2c0dc64c5f2d035ca11ce782b70f2d7118e9ec2f0c78a402103`; download e digest conferidos. Contém ROM fixture `sun_psg_output_latch.sms` (32 KiB; SHA-256 `84a4bcde585d45406b42223b495fab3583144f7073f176a54975cee0979a11d2`), trace, PCM container/raw, manifesto, patch e logs.
- **Trace:** 17.932 registros; SHA-256 `c17107420753c7c444f8ae40b8f667656459d7e48258f21c6eb8fbb3ca674314`. 256 latch assignments; pré-shift 256/256; pós-shift 152/256; retenção independente sem divergência inexplicada em 17.931 fronteiras.
- **Ares OBSERVATION:** primeira transição de saída não zero no tick 513. Noise-control rewrite tick 516 preservou latch=1 e reinicializou LFSR para `0x8000`; mute tick 517 preservou latch=1; foram observados 33 clocks durante mute e atualização de latch no tick 545 para 0; unmute tick 550 preservou 0. Uma única chamada startup `power()` foi observada com saída posterior 0.
- **PCM OBSERVATION:** PSG-only, YM2413 excluído; 48 kHz mono float64 LE, 1.536 frames; primeiro sample não zero 110; container SHA-256 `83e4e3fd570c5bf981c209829f8fb9634f5db85ba64a39b20b9b17fb166cd521`; raw SHA-256 `a7ca4068eb5445451b9fd19ed5f734b700025150bd7da06be76efeeff275da99`.
- **Comparador Rust:** 8.192 ticks; zero divergências de contador/flip/LFSR; 3.328 divergências de saída (40,625%); primeiro mismatch tick 481 (SUN=1, Ares=0, LFSR pós-shift `0x2001`). Saída integral e interpretação constam na seção 16 do plano. O status PASS significa replay e estado interno comparável sem falha, não equivalência da saída.
- **Testes do crate:** fmt PASS; Clippy Release dos exemplos PASS; `cargo test -p sun-sms-psg --release` 19/19 PASS.
- **CI:** SUN V2 CI #47363680522 PASS; PSG microbenchmarks #47363680494 PASS. CHRONOS R2/R3 SKIPPED. Nenhum gate promovido.
- **Baseline V1:** preservada; comparação de execução V1 contra o mesmo trace ainda NOT RUN. O relato de qualidade sonora V1 continua OBSERVATION do responsável, não prova de equivalência PCM.
- **UNKNOWN crítico:** nenhum `power()` ou reset com latch previamente não zero foi capturado. Não confundir cold power, reset do dispositivo/sistema e escrita de noise control.
- **Próxima tarefa única:** executar auditoria do call graph Ares v148 para separar cold power, reset do sistema/dispositivo e `SN76489::power()`; em seguida criar fixtures descartáveis independentes com latch=1 antes de cada operação e registrar LFSR, latch, contador, flip, divisor e primeiro clock pós-operação. Depois executar V1 no mesmo schedule.
- **Limites:** NO CODE CHANGE em PSG de produção; `Tone2NoiseClockPolicy::BlockUnresolved` inalterado; mixer/CPAL/YM2413/VDP/CHRONOS intocados; PR aberta; nenhum merge.


### PSG-ARES-RESET-LATCH-001 — auditoria do call graph

- Auditoria feita no Ares v148 fixado em `0aafd85789215e84e1e43415c07d4c88461b7899`; nenhum arquivo do repositório Ares foi alterado.
- **FACT — host reset:** hotkey `Reset System` e menu `System → Reset` chamam `emulator->root->power(true)`. O carregamento inicial chama `root->power()`.
- **FACT — encaminhamento:** `Node::System::power(bool)` encaminha ao callback Master System registrado por `std::bind_front(&System::power, this)`. `MasterSystem::System::power(bool reset)` chama `psg.power()` independentemente do argumento `reset`.
- **FACT — dispositivo:** `PSG::power()` chama `SN76489::power()`; o último zera `noise = {}` e `latch = {}`, logo zera também `noise.output` na implementação Ares.
- **FACT — escrita de ruído:** noise-control write reconfigura rate/enable e seed LFSR `0x8000`, mas não atribui `noise.output`. Não é equivalente a power/reset.
- **FACT — controle físico NTSC-U no core Ares:** o input Reset é apenas encaminhado por `platform->input(reset)`; não chama `System::power(true)`. O Pause gera NMI.
- **FACT — save state:** `unserialize()` pode chamar `power()` antes de restaurar o estado serializado; não confundir o estado transitório com reset final.
- Proveniência de arquivos e análise completa: `docs/sms/PSG_SMS1_DIFFERENTIAL_EXECUTION_PLAN_001.md`, seção 17; commit documental `1dfe1cc6bda539491fe6a8535bd4aac5b7196245`.
- **Status:** call graph audit **PASS** (source-level). Reset com latch não-zero e primeiro clock pós-reset ainda **NOT RUN**. Próximo passo: RESET-LATCH-002, acionando a API pública `Node::System::power(true)` por adaptador de teste host; não chamar `SN76489::power()` diretamente como substituto.
- O trace `SUNPSGE1` não registra System::power(reset), chamador, mute externo nem limites de PSG::power. Próxima versão proposta: `SUNPSGE2`, com eventos explícitos e sem reinterpretar o schema antigo.
- Nenhum código de produção SUN alterado; V1 preservado; V2 continua comparador de pesquisa; `Tone2NoiseClockPolicy::BlockUnresolved` mantido; sem promoção R2/R3; PR #1551 permanece OPEN e sem merge.


### PSG-ARES-RESET-LATCH-002 — execução runtime concluída (2026-12-04)

- Workflow [#47391370980](https://github.com/leonardo201800478/SUN/actions/runs/47391370980): **SUCCESS** nos jobs de captura Ares e comparador compilado. Artefato [15872075200](https://github.com/leonardo201800478/SUN/actions/runs/47391370980/artifacts/15872075200), ZIP SHA-256 `fa8d2e0c41e317fd25fb17fb5c548482fe20d32755b44f4d1021cc703ad0383d`.
- Ares v148 `0aafd85789215e84e1e43415c07d4c88461b7899`; binário SHA-256 `c6912cdcfd888158f20fc6368a24419201fcc416db1c813a69ab53195b41c9c7`; perfil SMS1 NTSC-U; ROM reset fixture SHA-256 `f0c227adbb1f7bbf02c2d3c0a6b7fc19f9e3a5bdb763698947161bd2f29a4830`.
- Adaptador de teste sob `Program::Guard` chamou a API pública `emulator->root->power(true)`, a mesma expressão do hotkey/menu host Reset System. Ordem: host request → System power entry → PSG power entry → PSG power exit → System power exit → host return.
- Estado imediatamente antes de PSG power: output=1, LFSR `0x6D34`, counter=15, flip=0. Depois: output=0, LFSR `0x8000`, counter=0, flip=0. Primeiro clock pós-reset no tick 7155: counter 0→16, flip 0→1, LFSR `0x8000`→`0x4000`, output permaneceu 0. Reset solicitado no tick 7154.
- Trace de reset (10 eventos) SHA-256 `cdf721dd9c23abef8a30ab6c070c41a241c43e43fea4cd1436b9382b903b7ddd`; trace combinado SHA-256 `e9fc1bf3abf7eeab9630a58a71d3054f7ca6c6895600b94e7faf7937591a67f2`.
- **OBSERVATION:** o Ares v148 limpou o latch ativo no reset de host e retomou o primeiro clock de ruído conforme o trace. **UNKNOWN:** comportamento elétrico do SMS1; o teste acionou API de host via adaptador, não botão físico nem hardware.
- PCM de reset é PSG-only, 48 kHz mono float64 LE, 1.536 frames, primeiro sample não zero 110; container SHA-256 `6cf31638f1ec70a262a32680b3b64cd28f46a664a31a693f143f8008a5392bd1`; raw SHA-256 `39721a913e421e694e081b8636e5840dd52ced5dd8c7f75c34a1a2c966b2cc1c`.

### PSG-PCM-001 — captura PCM e comparadores atualizados (2026-12-04)

- Workflow PCM [#47391371023](https://github.com/leonardo201800478/SUN/actions/runs/47391371023): **SUCCESS**, artefato [15870851333](https://github.com/leonardo201800478/SUN/actions/runs/47391371023/artifacts/15870851333). GEAR-005 white e GEAR-006 mute/unmute foram capturados na stream PSG Ares apenas, pós-resampler/high-pass, YM2413 excluído; 48 kHz mono float64 LE, 1.536 frames, primeiro sample não zero 110 em ambos.
- Comparador V2: 8.191 ticks por fixture, zero mismatch de contador/flip/LFSR; saída divergente em 3.520/8.191 ticks (GEAR-005 white) e 994/8.191 (GEAR-006), primeiro mismatch tick 479. Comparador de eventos: 8.192 ticks, zero mismatch interno, 3.328 mismatch de saída SUN, primeiro tick 481; não é equivalência.
- SUN V2 CI [#47391378818](https://github.com/leonardo201800478/SUN/actions/runs/47391378818): PASS nos jobs aplicáveis; R2/R3 SKIPPED. Testes Release `sun-sms-psg` 19/19 PASS; fmt e Clippy dos exemplos PASS.
- Microbenchmark PSG [#47391378790](https://github.com/leonardo201800478/SUN/actions/runs/47391378790): SUCCESS; runner Windows Server 2025 / Intel Xeon Platinum 8573C / Rust 1.99.1; 3 processos × 40 amostras por cenário. Medianas agregadas por granularidade (36 observações): bulk p50/p95/p99 55,3/69,4/82,95 µs; chunk 256 68,2/85,85/98,25 µs; chunk 16 179,3/276,2/314,95 µs. Device-local apenas; não é custo de frame e não representa o PC do responsável.
- **Próximo:** comparar baseline V1 congelado sob o mesmo schedule Ares, sem alterar V1 e sem criar dependência de path V1 em SUN-V2. Separar reset/counter/fase/LFSR/latch/amplitude e manter diferenças de PCM pipeline explicitadas.
- Nenhum código de produção V1/V2 alterado; nenhum gate R2/R3 promovido; PR #1551 continua OPEN, sem merge; `Tone2NoiseClockPolicy::BlockUnresolved` permanece default.


### PSG — próximo gate após RESET-LATCH-002 (2026-12-04)

- A comparação V1 fica limitada à inspeção estática do baseline congelado `native/sn76489/src/psg.rs` (blob `6e55d83eccf811805a3a7f413fa6c798086e0c68`). Não compilar, executar, testar, adicionar ao CI ou criar dependência V1→V2; V1 é apenas consulta/evidência.
- O `reset_inner()` V1 limpa `noise_output`, zera fase do divisor, restaura o LFSR do perfil e deixa `noise_counter=0x10`. Ares v148 `SN76489::power()` deixa `counter=0`, LFSR `0x8000`, output=0; o primeiro clock observado recarrega counter=16 e alterna flip. Diferença de implementação, sem arbitragem física.
- Fontes SMS Power consultadas: SN76489 (reloads 0x10/0x20/0x40/Tone2; shift na borda de subida; descrição textual de bit deslocado para fora versus pseudocódigo pós-shift), SMS Official Docs (porta $7F e taxas Clock/2,/4,/8/Tone2) e GG Official Docs (dados imediatamente latched; saída OFF em power-on reset). Nenhuma fecha a semântica de warm reset do SMS1.
- **Próximo gate:** matriz de vetores discriminantes para latch pré/pós-shift, noise-control rewrite, mute/unmute e reset, confrontando documentação SMS Power e traces Ares. Sem prova física, output latch e fase de reset permanecem UNKNOWN; não alterar produção.
- Sem build/test/CI V1. `Tone2NoiseClockPolicy::BlockUnresolved` permanece default. PR #1551 OPEN, sem merge.


### PSG — matriz de vetores discriminantes publicada (2026-12-04)

- Novo documento `docs/sms/PSG_SMS1_DISCRIMINATING_VECTORS_001.md` consolida OUT-001, WRITE-001, MUTE-001, RESET-001, POWER-001, PCM-001 e TONE2-001, com proveniência, hashes, estado de execução e limites.
- Matriz separa output latch, LFSR, contador/divisor, mute, reset host, power-on e PCM pós-resampler. Ares é evidência de compatibilidade de software; SMS1 físico continua UNKNOWN.
- Próximo trabalho: revisão da convenção de bit/índice SMS Power e vetores determinísticos para pré/pós-shift, rewrite, mute e reset. Sem alteração de produção até evidência suficiente.
- V1 segue source-only; `Tone2NoiseClockPolicy::BlockUnresolved` permanece default; PR #1551 OPEN e sem merge.


### PSG — reconciliação BIT-PHASE-001 (2026-12-04)

- Criado `docs/sms/PSG_SMS1_BIT_PHASE_RECONCILIATION_001.md`: formaliza a diferença entre “bit deslocado para fora” e pseudocódigo SMS Power que lê bit 0 após o shift à direita.
- Ares v148 fixado em `0aafd85789215e84e1e43415c07d4c88461b7899`, fonte `sn76489.cpp` blob `f023c0979d4932ab77b3a4518207cb9cde98e153`: saída é copiada do bit 0 pré-shift no evento flip 0→1; noise-control write preserva output/counter/flip no caminho de escrita; power zera a estrutura noise.
- Quatro eventos discriminantes dos traces GEAR-005/006 (ticks 479 e 511) mostram Ares output igual ao bit pré-shift e diferente do pós-shift.
- Resultado: ambiguidade documental de fase explicitada; Ares é compatibilidade de software; fase física SMS1 permanece UNKNOWN. Nenhuma alteração de produção; V1 source-only; `Tone2NoiseClockPolicy::BlockUnresolved` mantido; sem promoção R2/R3.


### PSG — auditoria secundária MAME source-only (2026-12-04)

- Inspecionado MAME fixado `20d278a27f121c8ef0ca561622267775fa9cab9d`, sem build/runtime: `sn76496.cpp` blob `85bae2ff3d26af11460232af3b2472ebe30ec4cd`; VDP 315-5124 blob `e343586abfd580461975e66253ecd194e86d02f4`; driver SMS blob `b494978702c4368f2f18798d883ec21b12bda74b`.
- A implementação Sega-style MAME deriva `m_output[3]` do bit 0 pós-shift e atualiza a saída no noise-register write. Ares v148 captura bit 0 pré-shift em latch separado e o caminho normal de noise-control write não atribui esse latch.
- Resultado: divergência de implementação Ares/MAME documentada; sem votação/maioria e sem conclusão física. SMS1 continua UNKNOWN; nenhuma alteração de produção; `Tone2NoiseClockPolicy::BlockUnresolved` preservado.


### PSG — reexecução completa e CI validada (2026-12-04)

- HEAD documental corrigido `fd8e204ac90f2224657782693e1caf43213716d0`: SUN V2 CI #47399029754 **SUCCESS**; Rust Windows, PowerShell, isolamento V1, ROM generator, docs hygiene, workflow validation e quality/unit regression **PASS**. CHRONOS R2/R3 **SKIPPED**.
- Microbenchmark #47399029774 **SUCCESS**, artefato 15874053126, ZIP SHA-256 `8f6e5cd54a003442128539753cabf30e5c9f417bf6014d2334a8b8a494e5d9e7`. Três processos × 40 amostras; escopo digital PSG isolado. Para fixed periodic div16, mediana das métricas p50/p95/p99 por processo: bulk 50,3/52,8/81,3 µs; chunk256 56,9/58,7/77,1 µs; chunk16 159,8/314,5/324,0 µs. Não é frame benchmark nem PC do usuário.
- OUTPUT-LATCH-001 workflow #47398921951 **SUCCESS**, artefato 15873369026, ZIP SHA-256 `76497d47158e150b6338991f1bbca756fcaa90da87cc027798cd2b767f37a05b`. 256 latch writes: pré-shift 256/256, pós-shift 152/256; noise rewrite tick516 preserva output=1 com LFSR→0x8000; mute tick517 mantém output=1; 33 clocks durante mute; latch muda para0 tick545; unmute tick550 preserva0.
- RESET-LATCH-002 no mesmo workflow: host reset API `emulator->root->power(true)` em tick3420; antes counter5/flip0/LFSR0xB269/output1; depois counter0/flip0/LFSR0x8000/output0; primeiro clock tick3421 counter0→16/flip0→1/LFSR0x8000→0x4000/output0. Reset trace SHA-256 `856a54f2d940c93cdd6bf0bb357feaaf1f56904f918823136a2fce22403e2d27`. Ares software path only, not hardware reset proof.
- PCM-001 workflow #47398921853 **SUCCESS**, artefato 15877077378, ZIP SHA-256 `d3017bf7d77bd44fe2416f3a3ccbf6b8110e809d14399f60af2ec616351157c1`. GEAR-005/006 first nonzero PCM sample=110, 48 kHz, PSG-only; comparator 8.191 ticks each, zero internal counter/flip/LFSR mismatch; output mismatches 3.520/994, first tick479. Gearsystem optional SKIPPED.
- Ares OUTPUT-LATCH event trace SHA-256 `c17107420753c7c444f8ae40b8f667656459d7e48258f21c6eb8fbb3ca674314`; PCM container SHA-256 `83e4e3fd570c5bf981c209829f8fb9634f5db85ba64a39b20b9b17fb166cd521`; raw F64LE SHA-256 `a7ca4068eb5445451b9fd19ed5f734b700025150bd7da06be76efeeff275da99`.
- Conclusão: evidência digital de rewrite/mute/reset host Ares reproduzida; output V2/Ares continua divergente. SMS1 físico permanece UNKNOWN. Nenhuma alteração de produção; V1 source-only; `Tone2NoiseClockPolicy::BlockUnresolved` default; PR #1551 OPEN sem merge.


### PSG — auditoria de fontes primárias/empíricas adicionais (2026-12-04)

- TI SN76489AN datasheet: discrete IC declara shift register XOR, proteção contra zero e clear do shift register quando noise control register muda. Não define bit de saída/phase, latch separado ou reset de host; não é prova direta do Sega PSG integrado SMS1.
- SMS Power history registra que Charles MacDonald amostrou ruído SMS1 (21/04/2003) e encontrou o mesmo padrão de bits de SMS2/GG/Genesis. Isso sustenta sequência, não alinhamento temporal, latch ou reset.
- John Kortink mediu SN76489 discreto no Acorn BBC: sequência 15-bit/32767 e saída descrita como inverso do bit 0 pós-shift. Variante BBC, não transferível automaticamente ao SMS1 de 16 bits.
- Conclusão: evidência empírica de padrão SMS1 existe, mas não fecha fase de saída nem semântica de latch/reset. SMS1 físico continua UNKNOWN nessas dimensões.
undefined

### PSG — ajuste de classificação da fase histórica (2026-12-04)

- A discussão SMS Power de 2002 (Maxim/Heliophobe) publica modelo derivado de ruído SMS amostrado com output bit 0 lido antes do shift; período 57.337. Isso fornece OBSERVATION documental forte para pré-shift na sequência de saída observável.
- A nota histórica SMS Power de 2003 citada anteriormente só afirma igualdade do padrão de bits SMS1/SMS2/GG/Genesis; ela, isoladamente, não fixa fase. A fase pré-shift vem do algoritmo publicado em 2002.
- O manual SUPER PSG (2013–2014) corrobora secundariamente 16-bit Sega, taps 0/3, período 57.337 e reset seed 0x8000. A recorrência mapeia 0x8000→0x4000 em um shift; alinhamento da amostra do fórum é inferência.
- Corrigida a classificação: a sequência pré-shift é a interpretação mais bem sustentada por evidência histórica; arquitetura física de latch, fase absoluta após reset e resposta imediata a noise-control write/reset continuam UNKNOWN. Nenhuma alteração de produção.


### PSG-PCM-DIFF-001 — limite de prontidão para comparação PCM SUN × Ares (2026-12-04)

- Novo documento `docs/sms/PSG_PCM_DIFFERENTIAL_READINESS_001.md` (commit `4cdf043bbd5ba56f996ef4ccc1639ed2efaa0578`) registra o bloqueio técnico: `sun-sms-psg` é núcleo digital, sem renderer PCM, mixer, filtros ou resampler; sua API retorna níveis lógicos e estado digital.
- A captura PCM Ares v148 permanece baseline de software validada: stream PSG isolada, 48 kHz mono float64 LE, 1.536 frames; primeiro sample não-zero 110 e onset digital tick 511, erro zero samples nos fixtures GEAR-005/006.
- Comparação PCM Ares × SUN está **BLOCKED**, não FAIL: não existe atualmente saída PCM SUN comparável. Sintetizar PCM no exemplo exigiria inventar amplitude, mixer, filtro, ganho e resampling, contaminando a evidência.
- Próxima etapa: preservar replay digital e aguardar o caminho de áudio da máquina SMS; então capturar tap pré-filtro/mixer e PCM pós-resampler, com marcadores de tempo virtual e metadados completos. YM2413 deve permanecer excluído da primeira comparação PSG-only.
- Nenhuma alteração em produção; `Tone2NoiseClockPolicy::BlockUnresolved` preservado; nenhum gate promovido. Benchmark device-local PSG não comprova o orçamento integrado de 8,00 ms/frame; frame benchmark permanece NOT RUN/BLOCKED.

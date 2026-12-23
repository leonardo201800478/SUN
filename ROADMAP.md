> **Z80 chain audit — 23/12/2026, verified against GitHub main HEAD `f2fdde3361a678fd531b11627f8c732991c7d053`:** PRs #2012, #2018, #2020, #2022 and #2027 remain OPEN and form one stacked dependency chain; none is merged. #2012 targets main at the verified HEAD; #2018 -> #2012; #2020 -> #2018; #2022 -> #2020; #2027 -> #2022. Exact PR heads: #2012 `3fc8dd01d3e9cda949e47b11bb4686a24a8e56c6`; #2018 `be718e811a0faeab9efce09bd8c3f835bf095c69`; #2020 `7c46dbfb724ec7ce631d2fcf315c07d30dea4be8`; #2022 `a394fcf6e0d6dea209dfe0786d6c6c9b96e23dff`; #2027 `76958d23dd75a8c7aa877da6ae6492ea89f05fe1`. The PRs have code-level technical reviews/comments by the author, not an independent APPROVED review. GitHub rejects approving own PRs. Do not merge any member until the chain is reviewed by an authorized independent reviewer and the applicable checks pass on each exact final head; SKIPPED is never PASS.
>
> **Validation snapshot:** #2012 CI run 51320103938 and R4 probes 51320104018 SUCCESS; targeted Z80 component regression and Rust quality status SUCCESS. #2018 run 51336497399 SUCCESS; targeted SMS component regression, R3 exact-source, docs hygiene and Rust quality PASS. #2020 run 51337415897 SUCCESS on its exact head; same applicable categories PASS. #2022 run 51371834537 SUCCESS; change-impact, targeted component regression, R3 and docs hygiene PASS. #2027 run 51376615123 SUCCESS on its exact head; change-impact, targeted Z80 regression, R3, docs hygiene and Rust quality PASS. Non-scope gates such as full workspace/Release, CHRONOS R2/R3/R4, VDP/PSG/FM/memory integration and diagnostic ROM generators were SKIPPED where reported and are not evidence of their subsystem readiness. Re-run after any code-head change.
>
> **Implemented slices in this chain (scope-limited):** #2012 extracts Z80 unit tests from `lib.rs` to child module `tests.rs`, with token-equivalence review of production and tests code. #2018 implements base DAA (0x27) in one existing M1, with arithmetic tests and X/Y retained as UNKNOWN fallback. #2020 adds serial NMI entry state machine and propagates the internal T-state action through adapter/bridge/SmsMachine; this does not validate Pause-to-NMI, VDP IRQ delivery, HALT, INT acknowledge/modes, DI/EI, RETI, raster IRQ or gameplay. #2022 implements CB BIT/RES/SET only for register forms B,C,D,E,H,L,A (168 forms); (HL) and SLL remain Unsupported. #2027 implements ED ADC/SBC HL,BC/DE/HL/SP (8 encodings), 15T sequence; F3/F5 remain UNKNOWN. E8/ZEXDOC/ZEXALL/differential formal validation remains blocked until E7 closure is explicitly evidenced.
>
> **Coverage-matrix reconciliation required:** PR #2018 inserts base opcode 0x27 into the implemented fixture list and removes it from the unsupported list. The historical matrix table is not automatically a current semantic-coverage claim; refresh quantitative totals only from the exact final workload fixture output/CI artifact. Preserve unsupported instructions and UNKNOWN flags; do not infer missing counts from a diff.
>
> **SMS integration boundaries remain unchanged:** production VDP raster clock/phase/epoch/reset and physical HPos remain UNKNOWN. Runtime line boundaries are caller-supplied and CHRONOS-authorized; renderer samples stable line state, not pixel-clock raster. `SmsMachine` production I/O remains `BlockUnresolved`; VDP port methods require caller-established boundaries and do not authorize bus commits. PSG advances only through the existing CPU/CHRONOS path, with unresolved mode protections; it does not yet expose integrated PCM output. `sun-sms-fm`/YM2413 crate is not present in the main workspace. Production IRQ delivery, controller input/port semantics, complete memory/mapper writes, composite snapshot/replay, boot and gameplay remain NOT IMPLEMENTED/NOT VALIDATED. Keep the BUS-A07 production registry empty until exact per-operation authorization is accepted. No ROM/BIOS may enter Git.
>
> **Next safe order:** obtain independent review of #2012 and reconcile its coverage documentation; review #2018–#2027 in dependency order and request independent review; run applicable CI on final exact heads; merge only in dependency order after all gates/reviews pass. Then select the next Z80 family only from accepted software workload/contract, not opcode-count optimization. For SMS vertical integration, prioritize a synthetic end-to-end runtime slice that uses already accepted caller-supplied CHRONOS boundaries and current contracts; do not enable hardware VDP clock, production I/O, IRQ, controllers, or mapper writes while their accepted evidence/gates are absent. PSG PCM and FM need separate evidence/contracts. This record does not promote G0–G7 or close E7.
>
---

> **Estado Z80 — 23/12/2026:** main HEAD `56eeebefc0f557e8aa8410e378f5af7d877a9a94`; PR #2008 foi integrada por squash no merge SHA acima. A implementação `Z80::set_interrupt_lines(int_active, nmi_active)` captura a transição lógica NMI inativo→ativo e mantém a pendência sticky, sem aceitar/servir a interrupção nem avançar tempo. Validação pré-merge no HEAD `55a501385d1c96bc318436a020f4bb7bfdec1ea5`: 107 testes unitários Z80 + 3 testes fixture PASS; fmt, Clippy, change-impact, R3, higiene documental e R4 bus probes PASS. CI pós-merge run `51310680203` concluiu SUCCESS no merge SHA. Workspace completo, Release, V1 isolation e gates de outros subsistemas ficaram SKIPPED e não contam como PASS. HALT, amostragem/aceitação NMI, acknowledge, push/vector 0066h, DI/EI funcional e INT operacional continuam em aberto; a temporização da entrada NMI permanece UNKNOWN. A API ainda não está ligada ao CHRONOS/host; a publicação deve ocorrer na fronteira causal CHRONOS. Sem ROM/BIOS versionada.
>
> **Estado operacional Z80 — 23/12/2026:** main HEAD após PR #2006: `3223f4105b717e2227dcff5cce6e39c61849ea3a`. PR #2005 e PR #2006 estão MERGED. A PR #2006 integrou RETN (ED 45): dois M1 + duas leituras de pilha, PC restaurado, IFF1 ← IFF2, IFF2 inalterado; 14 T-states (4,4,3,3), snapshot v17. Validação pré-merge no HEAD `634c44968358a211d38c8cad59a53b758e0ee8c7`: 105 testes unitários Z80 + 3 testes de fixture PASS; fmt, Clippy, change-impact, higiene documental, pacote R3 e R4 bus probes PASS. CI pós-merge run `51308291326` concluiu SUCCESS no merge SHA acima; jobs de workspace completo, Release, V1 isolation e subsistemas não afetados ficaram SKIPPED e não contam como PASS. RETN não equivale a aceitação NMI: HALT, entrada NMI, DI/EI funcional e INT operacional continuam em aberto. O manual Zilog documenta os efeitos arquiteturais e o vetor 0066h, mas não fornece total/posicionamento completo dos T-states da entrada NMI; manter essa temporização UNKNOWN, sem inferir uma fase. CHRONOS continua autoridade temporal; sem alteração no barramento/CHRONOS, sem ROM/BIOS versionada.
>
> **Registro P0.1 Z80 — 22/12/2026 (PR #1987):** fixture de workload sintético SMS-like (`crates/z80-core/tests/workload_fixture.rs`) e matriz de cobertura (`docs/sms/Z80_COVERAGE_MATRIX_20261222.md`) integrados. HEAD validado `4ea7378ce6451dfaed6557aa7e5ad7fca1b26f09`; resultado observado: workload de 59 instruções concluídas; sonda base **212 Implemented / 44 UnsupportedOpcode / 0 OtherError** e ED **7 / 249 / 0** (somente `OUT (C),r`). Nenhum código de produção alterado; CB/DD/FD/HALT seguem falha explícita. Isso não mede cobertura de jogos reais nem aprova semântica/timing SMS. Auditoria atualizada em `docs/architecture/AUDIT_Z80_PSG_VDP_20261222.md` §1. Nenhum gate promovido; `BlockUnresolved`/UNKNOWNs preservados.
>
> **Atualização de continuidade — 22/12/2026 (main HEAD confirmado: `51e81b7e4597d9051d7f79f4486dade27c59b086`):** após o snapshot `b72d3002a53f9e60de25e51920567a4c93f0f89c`, foram integrados #1977 (tile-row fetch cache), #1978 (planar row LUT e A/B de renderer) e #1980 (matriz documental SMS-MEM-002). O HEAD atual da main é o merge de #1980. Na auditoria inicial de 22/12, #1981 e #1982 eram as PRs abertas encontradas; esta própria PR #1983 foi criada depois para reconciliar a documentação. As três têm base no HEAD indicado e permanecem Draft/hold, sem reviews formais registradas. #1981 (Desktop) tem CI PASS no HEAD `202cf891c24898ba486dbfcc88612f67b9a1bf4c`, mas UI-5 físico Windows permanece pendente. #1982 (benchmark VDP isolado) tem CI e benchmark dedicado PASS no HEAD `0c17fbfde7eb26f17d02adc79f5050c2bc9ea5ec`, mas aguarda revisão independente. Em ambas, VDP mainline A/B está SKIPPED e não conta como PASS. PRs antigas #1917 e #1929 foram fechadas como supersedidas pelas portagens #1981 e #1982. Nenhuma das duas PRs está autorizada para merge; não alterar main diretamente. Preserve CHRONOS como autoridade temporal, execução serial, `BlockUnresolved`, UNKNOWNs e a proibição de versionar ROM/BIOS. Nenhum gate foi promovido.
>
> **Atualização operacional — 22/12/2026 (main `b72d3002a53f9e60de25e51920567a4c93f0f89c`):** PRs #1972, #1968, #1973, #1974 e #1975 estão MERGED. PR #1975 adicionou somente regressão unitária para os quatro valores de bank shift `FFFC[1:0]` nos três slots `FFFD–FFFF`, com ROM sintética 512 KiB e verificação do espelho RAM; não alterou produção. HEAD validado da PR #1975: `ca2960c994faa608eacdc3dbb65445fd762c17cf`; CI PR #51122469727 e CI pós-merge #51123017639 SUCCESS nos SHAs exatos. Z80, VDP, PSG, SMS memory e SMS machine tiveram fmt, Clippy `-D warnings` e testes direcionados PASS; change-impact, diff hygiene e required quality status PASS. Workspace completo, Release, FM, firmware, R2/R3/R4, V1 isolation e outros jobs não aplicáveis ficaram SKIPPED e não contam como PASS. Mapper writes em `SmsMachine` continuam `BlockUnresolved`; SMS-MEM-002 permanece OPEN/BLOCKED.
>
> **Capacidade atual:** `SmsRuntime` fornece orquestração serial headless até fronteiras CHRONOS fornecidas pelo chamador; `SmsRuntimeFrameAssembler` monta 192 scanlines ativas ordenadas em fixture sintética, sem alegação de raster timing físico. `SmsRuntimeMedia` carrega bytes e identidade em buffer imutável. A GUI Slint mantém o host e a mídia, mas não cria sessão, não executa Z80 e não controla ciclos. Boot, mapper, I/O de produção, IRQ, PCM e gameplay continuam não implementados/validados.
>
> **Governança:** CHRONOS permanece autoridade temporal única; preservar `BlockUnresolved` e UNKNOWNs; não inferir microtiming; nenhum gate foi promovido (G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN). PRs #1967 e #1969 foram fechadas como supersedidas. Permanecem abertas em Draft/hold: #1958, #1961, #1932, #1929 e #1917; nenhuma está apta a merge no estado auditado. ROM/BIOS nunca versionadas.
>
## SMS firmware identity catalogue — 21/12/2026

- **Catalogue scope:** thirteen content identities are represented as metadata: the twelve SHA-256 variants listed by the pinned MesenCE SMS boot-ROM allowlist, plus the separately documented M404 prototype. Each record carries exact size + SHA-256 as its primary identity and the published CRC-32, SHA-1 and MD5 auxiliary fingerprints.
- **Store Display Unit identity — one of the 12 MesenCE allowlist hashes:** 16 KiB; CRC-32 `EE2C29BA`; SHA-1 `fc465122134d95363112eb51b9ab71db3576cefd`; MD5 `b264bef9bda264ffe83afcebac21b81f`; SHA-256 `6f4e6de10f1d07bda695c629c67457bb0248eeb8ffa0c61a2742b8529274de30`. SMS Power describes it as firmware for dedicated retail display hardware, not a standard SMS console BIOS. Its device mapping remains `Unresolved`; the record does not authorize execution on a standard SMS profile.
- **Recognition:** the recursive scanner identifies by exact byte size + SHA-256, ignores filename and extension, and reports duplicate hashes, unknown content, unsupported sizes and read errors. The supported-size set is derived from catalogue entries, so 16 KiB is now included.
- **Synthetic coverage:** tests validate the 13-entry metadata catalogue, all twelve MesenCE reference SHA-256 values, all published auxiliary fingerprints, and arbitrary-named 8/16/128 KiB candidates. Duplicate and unknown-content paths remain synthetic.
- **Execution status:** no real BIOS/firmware image has been loaded or executed by SUN. This is intentional: the SMS runtime cannot yet execute a complete ROM/game. No real BIOS boot tests, game handoff tests or differential firmware traces are claimed. BIOS visibility, reset, slot precedence and firmware handoff remain blocked by SMS-MEM-002 and runtime prerequisites. Firmware bytes remain excluded from Git and CI artifacts.
- **Additional unresolved 128 KiB identity:** SHA-256 `aaf39841be10f9cd6908a95a7451c3a0c8ac77125eb412b7a41cad260c888ab5` is present in MesenCE's pinned SMS boot-ROM hash allowlist as a 128 KiB candidate. The consulted source does not publish a name, CRC-32, SHA-1, MD5, region or built-in-game classification for this exact hash. SUN records it as `UnclassifiedFirmware`, with all those fields UNKNOWN and mapping unresolved; no filename or game identity is guessed.
- **Integration:** PR [#1951](https://github.com/leonardo201800478/SUN/pull/1951) MERGED por squash no SHA `29a878d651d3764cfbcc77fef39bc822302f6219`. CI pré-merge #50825654477 e pós-merge #50826073594 SUCCESS nos SHAs exatos: 7 PASS, 10 SKIPPED, zero falhas. CI SMS firmware: fmt, Clippy `-D warnings`, testes unitários; também change-impact, workflow lint, higiene documental, R3 exact-source e V1 legacy isolation PASS. O job completo de workspace e outros jobs condicionais ficaram SKIPPED por não serem aplicáveis.
---

## Decisão arquitetural — SMS firmware-first boot (21/12/2026)

- **FIRMWARE-001 / BOOT-001 / MEDIA-001:** decisão normativa registrada em [FIRMWARE_BOOT_001_SMS.md](docs/architecture/FIRMWARE_BOOT_001_SMS.md).
- Nos perfis SMS cujo hardware possui BIOS/OS-ROM, power-on/reset sempre inicia pelo firmware nativo. Com cartucho, a própria BIOS detecta/valida e transfere o controle conforme sua revisão. Sem cartucho, a BIOS segue seu caminho nativo, que pode executar um jogo interno quando presente ou apresentar o comportamento de espera/tela/erro próprio daquela revisão. Perfis fisicamente sem BIOS (por exemplo, Mark III) reproduzem o caminho nativo de seleção de mídia do hardware, sem firmware artificial.
- Jogo interno permanece conteúdo do firmware; não extrair, sintetizar cartucho, aplicar HLE ou saltar diretamente para sua entrada.
- BIOS ausente/inválida/incompatível bloqueia o boot de fidelidade quando o perfil físico exige BIOS. Em hardware BIOS-less, o caminho sem BIOS é o comportamento nativo. Boot direto em perfil BIOS-equipped é somente modo explícito de compatibilidade.
- Firmware e cartucho são imagens independentes, identificadas por conteúdo e mantidas em buffers imutáveis do processo antes do reset; nenhum I/O de storage no caminho crítico.
- **Produção host-side na PR #1941:** catálogo SHA-256 com nove identidades SMS; scanner recursivo de firmware; revalidação antes do load; buffers imutáveis de BIOS e cartucho; ROM com SHA-256 + CRC-32 + SHA-1; parser No-Intro DAT versionado (20261013-064924) com rejeição de match ambíguo. Nenhuma ROM/BIOS proprietária foi versionada.
- **Fundação host-side integrada:** PR #1941 (squash `cb02da96f0657fe7caaf67c6cc685056a5e0f664`) adicionou catálogo de nove identidades, scanner/revalidação de firmware, imagens imutáveis e parser No-Intro DAT. Não foram versionadas ROMs/BIOS proprietárias.
- **BOOT-PROFILE-001 integrado pela PR #1942** (merge SHA `885b979483d407f331cda0be6f0f01b787a0dd7b`): `BootProfile`, `FirmwarePresence`, `ProfileEvidence`, `BootPlan` e `resolve_boot_plan` formam um contrato puro e fail-closed. Perfis unresolved, modelo/revisão/mercado/padrão de vídeo/presença UNKNOWN, BIOS obrigatória ausente, allowlist vazia ou identidade incompatível são bloqueados. Mark III permanece BIOS-less conforme FIRMWARE-001/BOOT-001. O bypass de firmware exige política explícita, permanece não-fidelidade e não seleciona cartucho/jogo.
- **Limite de integração:** `SmsMachine` ainda recebe `SmsMemory` já construída. `BootPlan` não mapeia BIOS/cartucho, não altera reset e não executa firmware. Nenhum perfil físico real ou allowlist de firmware foi registrado; os testes são sintéticos.
- **Bloqueios preservados:** SMS-MEM-002, SMS-IO-001, SMS-IRQ-001 e SMS-TIME-001 mantêm seus estados. Não habilitar mapper, I/O ou timing sem evidência aceita; `BlockUnresolved` e UNKNOWNs permanecem.
- **Próxima execução:** manter BOOT-PROFILE-001 fail-closed; somente admitir perfis físicos e allowlists com proveniência aceita. A integração do mapa BIOS/cartucho continua condicionada ao SMS-MEM-002 e à evidência de slot/precedência, reset e efeitos.

---

## Atualização operacional — 21/12/2026

- **Integrado:** BOOT-PROFILE-001 (#1942); catálogo BIOS protótipo identity-only (#1943); CI direcionado por pacote/cache (#1936); VDP sprite status latch explícito (#1934); perfil SMS1 Japan NTSC, parser read-only de cabeçalho e dispatch de fronteira VDP/CHRONOS externa (#1921).
- **Correção normativa integrada:** #1937 restaura o bloqueio de mapper/cartridge writes em `SmsMachine`. O modelo unit-level de `sun-sms-memory` não autoriza efeito integrado.
- **SMS-MEM-002:** OPEN/BLOCKED até identity/profile, mapper/revisão, endereço, boundary, efeito e reversibilidade estarem aceitos.
- **SMS-TIME-001:** BLOCKED para VDP clock/phase até phase/epoch/reset e causal ordering serem demonstrados. Fronteiras externas não são gerador raster.
- **SMS-IRQ-001 / SMS-IO-001:** pendentes; production I/O permanece `BlockUnresolved`.
- **FM:** crate `sun-sms-fm` ainda não existe; CI preparado, sem cobertura executável.
- **Gates:** nenhum gate foi promovido; G1 DEFERRED, G2 PARTIAL/OPEN, G3 IN PROGRESS, G4–G7 NOT RUN. E8 não começa antes de E7.
- **CI:** Windows targeted testa Z80, VDP, PSG e, em integração SMS, memory/machine. Workspace completo, Release e A08-5 não executam em SMS-only quando não aplicáveis. `SKIPPED != PASS`.

Estado detalhado e SHAs: [OPERATIONAL_STATE_20261221.md](OPERATIONAL_STATE_20261221.md).

---

> **VDP control-port first-byte latch regression — integrated — 20/12/2026:** PR [#1912](https://github.com/leonardo201800478/SUN/pull/1912) MERGED por squash. HEAD revisado e validado: `badd9bd1bd93b39a4601a41c80be1dd2dc248c76`; merge SHA / main HEAD: `4c848c7a891faa3eb2896203d2a3c3b762616875`. CI pré-merge #15344 / run `50646536068` e CI pós-merge #15345 / run `50648076521` SUCCESS nos SHAs exatos. A PR adiciona somente dois testes em `sms-vdp/src/lib.rs`: latch imediato de A7..A0 no primeiro byte de controle e uso do endereço atualizado no acesso seguinte ao data port, preservando o code existente. A implementação de produção já possuía esse comportamento; nenhum código de produção foi alterado. Change-impact, Windows Rust workspace (fmt, Clippy, testes e Release) e Linux A08-5 PASS. Jobs condicionais SKIPPED não foram contados como PASS. Nenhum clock, raster, I/O ou gate foi habilitado/promovido.
>
> **Continuidade após #1912:** não há outra unidade de produção selecionada que possa ser implementada sem uma decisão/evidência adicional. VDP raster stepping continua bloqueado por phase/epoch/reset e ordenação causal UNKNOWN; I/O de produção permanece `BlockUnresolved` com registries vazios; A08-7 depende do contrato BUS-A06/G5; nova família Z80 exige workload/trace e contrato aceitos. Não fabricar microtiming nem promover UNKNOWNs. Manter execução serial, SMS antes de SG-1000 e ROM/BIOS fora do Git.
>
---

> **BUS-A08 A08-6 — integrado — 20/12/2026:** PR #1907 MERGED por squash no SHA `87151b528b5c1d4e366e75a8755384535a832557`; HEAD final validado `1005c50f0b2b30c1557871e49ca6c54cad05fab4`. CI da PR #15330 / run `50640644532` e CI pós-merge #15331 / run `50640814898` SUCCESS nos SHAs exatos. Windows x64 fmt, Clippy `-D warnings`, testes workspace e Release; Linux A08-5 canonical byte/digest; V2 change-impact, documentação, R3 exact-source e quality aggregate = PASS. Jobs condicionais SKIPPED não foram contados como PASS.
>
> **Implementação:** A08-1..A08-6 estão integrados. A08-6 adiciona `WatermarkLedger` serial, monotônico e atômico; exige `VerifiedAdmissionProfile` com profile/timeline/conjunto exato de participantes compatíveis com o candidate; reexecuta o preflight A08-4, recalcula o digest A08-5 e emite o `VerifiedWatermark` existente somente após validação. 14 testes sintéticos cobrem publicação, bloqueios, idempotência, refresh, regressão, precedência e mismatches.
>
> **Limites:** issuer de closures e registry de admission de produção continuam vazios. Nenhum W de produção é publicado/consumido; `VerifiedWatermark` não autoriza dispositivos. Não há dispatcher global, integração SMS, snapshot/replay composto ou fechamento BUS-A06/G5. A08-7 permanece DEFERRED até o contrato BUS-A06/G5 ser demonstrado. Falhas preservam o estado anterior; `BlockUnresolved` e UNKNOWNs permanecem.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 IN PROGRESS, sem runtime SMS completo; G4–G7 NOT RUN. Nenhum gate foi promovido.
>
> **Clock evidence (20/12):** VDP input/Z80 nominal 3:1 é FACT somente no perfil/revisão do service manual; VDP pixel/Z80 3:2, 342 pixels/linha e 228 Z80 T-states/linha são OBSERVATION de medição publicada. PSG input/Z80 1:1 e divisor interno /16 são OBSERVATION/documented model. O código atual avança PSG por input clock a cada T-state concedido, mas não avança VDP. Fase, epoch, reset e clock específico da placa MK-2000 permanecem UNKNOWN.
>
> **VDP VCounter (PR #1910):** função pura `v_counter_value_for_scanline` integrada para NTSC 192/224 e PAL 192/224/240, com índice de linha explícito. NTSC 240 é rejeitado; PAL-M não é representado. Não é live port read, não armazena scanline e não avança raster.
>
> **Próxima seleção NOT SELECTED:** não habilitar VDP raster clock nem assumir fase inicial até haver evidência específica de profile para phase/epoch/reset e ordenação causal. A08-7 permanece DEFERRED até BUS-A06/G5. SMS antes de SG-1000; ROM/BIOS nunca versionadas.
>
---

> **Z80-T1 — concluído e integrado — 20/12/2026:** PR #1898 MERGED por squash no SHA `46320d7b106accf15fd7f473ea8d6eac4d09d730`; HEAD validado `fe376465d254187fd12ce747f4c679512e06dc25`. CI PR #15256 / run `50585129905`, R4 probes #300 / run `50585129897` e CI pós-merge #15257 / run `50585281383` SUCCESS nos SHAs exatos. PR #1897 (reconciliação documental) MERGED no SHA `6a9f1151ceaa30b0f3a45187a85fbd47a38ccdc8`; CI pós-merge #15253 / run `50584688299` SUCCESS.
>
> **FACT:** os quatro opcodes absolutos `LD (nn),HL`, `LD HL,(nn)`, `LD A,(nn)` e `LD (nn),A` já existiam no `z80-core`; T1 não reimplementa decoder nem semântica. **OBSERVATION:** testes SMS/CHRONOS usam RAM C000–C002 habilitada; fixture composta = 68 T-states sintéticos; WAIT na escrita baixa preserva transaction ID, não escreve antes da liberação e tem uma fronteira de commit; snapshots CPU-local são round-tripped em cada request absoluto pendente. Não existe snapshot/replay composto SmsMachine. Não é timing físico, clock profile, compatibilidade de jogos nem gameplay.
>
> **Limites e gates:** CHRONOS autoridade temporal, execução serial, `BlockUnresolved` e UNKNOWNs preservados. Production I/O segue bloqueado; registries BUS-A07 vazios. VDP possui renderers puros de background e sprites SMS1 Mode 4/192 linhas, com composição por scanline e sem avanço de clocks; PSG possui avanço digital parcial somente pelo driver explícito `run_sms_until`/`step_sms_tstate`. Mapper/IRQ runtime/frame/PCM/gameplay não habilitados. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. Nenhum gate promovido.
>
> **PR #1903 — SMS1 Mode 4 background scanline renderer — MERGED:** PR HEAD `f04afec5bed5992e5c6b04fb9a9aab42438217de`; squash merge SHA `a80212e7540c6bcd86ee596c33898b92b3590d3a`. CI pré-merge #50632526431 SUCCESS no HEAD exato; CI pós-merge #50632787558 SUCCESS no merge SHA exato. fmt, Clippy `-D warnings`, 495 testes workspace, Release, Linux A08-5, V2 change-impact, `git diff --check`, higiene documental, R3 exact-source e quality aggregate PASS. 14 novos testes VDP. O renderer produz pixels de background Mode 4 em scanlines SMS1 de 192 linhas, com palette indices, prioridade e backdrop; VScroll latched é entrada explícita. Não implementa sprites, timing raster, writes mid-scanline, frame ou RGB. Nenhum gate promovido.
>
> **PR #1904 — SMS1 Mode 4 sprite scanline renderer — MERGED:** PR HEAD `d9c127186a41f698b3433429c4c17f8c4017fa09`; squash merge SHA `4f3ef234c05038fcb9df8c52fe6295b6f4e27a06`. CI pré-merge #15305 / run `50636803215` e CI pós-merge #15306 / run `50637002665` SUCCESS nos SHAs exatos. fmt, Clippy `-D warnings`, testes workspace, Release, Linux A08-5, V2 change-impact, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS. Adiciona renderer puro de sprites e compositor background/sprites SMS1 Mode 4/192 linhas, com 16 testes sintéticos. Não avança clocks nem modifica status/snapshot; raster timing, H/V counters, writes mid-scanline, frame, RGB e gameplay continuam fora de escopo. Nenhum gate promovido.
>
> **Próxima seleção:** NOT SELECTED. SWL-10 fecha a integração de caminhos absolutos existentes, não seleciona nova família. Exigir workload de software permitido/trace aceito e contrato completo conforme seção 6 da matriz. Não retomar ADC/SBC HL,ss sem autorização expressa.
>
> **PR #1899 — reconciliação final dos cabeçalhos operacionais:** MERGED por squash no SHA `79df4b2811dac77ab87744ab68b69e3617cfa53e`; CI pós-merge #15260 / run `50585757792` SUCCESS no merge SHA. Alteração exclusivamente documental.
>
> > **PR #1901 — PSG/CHRONOS partial clock path — MERGED:** squash merge SHA `5d2d117a0ad731d398630fc547b7587e92e61b3e`; PR HEAD `22ccd7c46eae11f0fc60e2e9ccd22f8f07c966da`. CI pré-merge #50629725074 e pós-merge #50629978561 SUCCESS nos SHAs exatos. fmt, Clippy, 481 testes, Release, Linux A08-5, docs, change-impact, R3 e quality aggregate PASS. `run_sms_until`/`step_sms_tstate` avança estado digital PSG por ciclos Z80 efetivamente transcorridos; fase inicial explícita. VDP e I/O de produção seguem bloqueados. Nenhum gate promovido.
>
---

> **PÓS-MERGE — PRs #1894, #1895 e #1896 / estado SMS — 20/12/2026:** baseline confirmado em `main` no merge SHA `2c544e2eecf97970b307315bdfff850996fd568f`. PR #1894 (contrato temporal de primeira escrita VDP) foi integrada no merge SHA `f8f234825ee8413ce932ffcbd9a26feb90123ec2`; CI pós-merge run `50560305146` SUCCESS nesse SHA. PR #1895 (paridade dos drivers SWL-08) foi integrada no merge SHA `f4d76185c7ffd4dd5e5fdcb66ea9b98de0a11010`; CI pós-merge run `50571812999` SUCCESS nesse SHA. PR #1896 (continuação de WAIT em PUSH/POP, SWL-06) foi integrada no merge SHA `2c544e2eecf97970b307315bdfff850996fd568f`; CI da PR run `50580612435` SUCCESS no HEAD validado `d9bb4ad817566bac7e2d5029d5448fad72efc002`, e CI pós-merge run `50580958879` SUCCESS no merge SHA `2c544e2eecf97970b307315bdfff850996fd568f`. Checks aplicáveis PASS; jobs SKIPPED não foram contabilizados como PASS.
>
> **Cobertura adicionada:** SWL-08 compara `step_instruction`, `run_cpu_until` one-shot e execução particionada sob fixture sintética 1:1, incluindo retenção/consumo de WAIT sample. SWL-06 cobre WAIT na escrita alta de PUSH BC e leitura alta de POP DE, identidade estável da transação, SP durante WAIT, RAM/registradores finais e estado terminal do adapter. São testes sintéticos de integração CPU/CHRONOS/memória autorizada; não estabelecem timing físico nem compatibilidade de jogos.
>
> **Contrato temporal VDP:** o contrato da PR #1894 exige avanço raster pelo tempo virtual de CHRONOS, independente de CPU, renderização, Pause/NMI e callbacks da GUI; exige fronteiras observáveis e snapshots locais incluindo deadlines/callbacks/generation desde a primeira implementação. A PR não implementou clocks VDP nem runtime. A fronteira física de reload/phase/HPos permanece UNKNOWN; HPos 12 de MAME é somente probe de comparação, não verdade de hardware.
>
> **Limites e gates preservados:** `SmsMachine::run_cpu_until` continua limitado ao Z80/CHRONOS e à memória autorizada. Não há avanço integrado dos clocks VDP/PSG, frame/PCM, decoder/I/O de produção, mapper, IRQ runtime ou gameplay. Production `IoRead`/`IoWrite` permanecem `BlockUnresolved`; registries BUS-A07 vazios. Não existe snapshot/replay composto da máquina. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. Nenhum gate foi promovido. Não iniciar clocks VDP/PSG ou selecionar nova família Z80 sem workload/contrato e evidência aceita. Preservar UNKNOWNs, execução serial, CHRONOS como autoridade temporal e SG-1000 posterior à estabilização SMS. ROM/BIOS não versionadas.
>
---

> **PÓS-MERGE — PR #1882 / execução CPU SMS — 19/12/2026:** PR #1882 foi MERGED por squash na `main` pelo SHA `0e0482bb79ddb36ddd1ccd1f0674213abccc7e6e`; HEAD da PR revisado/validado `41ab6c08194dd6e2cd0647a09d5f66195e58a20e`. CI pré-merge #15192 (run `50517435604`) e CI pós-merge #15193 (run `50519043428`) SUCCESS nos SHAs exatos. Windows Rust workspace (fmt, Clippy, testes SUN V2 e Release), Linux A08-5, R3 exact-source, documentação/diff hygiene, change-impact e quality aggregate = PASS. Jobs SKIPPED não foram contados como PASS. PRs #1880 e #1881 foram encerradas sem merge como superseded pela #1882.
>
> **Capacidade integrada:** `SmsMachine::run_cpu_until` e `SmsMachine::step_instruction` compartilham a mesma continuação de instrução e `pending_wait_sample`; WAIT só é consumido após `TStateCompleted`. Execução limitada por CHRONOS/AdvanceConstraints, com retenção ao parar por horizonte/boundary/endpoint. O caminho permanece CPU + CHRONOS + memória já autorizada.
>
> **Limites e gates:** esta entrega NÃO fecha G3. Não avança clocks VDP/PSG, não implementa frame/PCM, decoder/I/O de produção, mapper, IRQ runtime ou gameplay. Production `IoRead`/`IoWrite` continuam `BlockUnresolved`; registries BUS-A07 permanecem vazios. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. SG-1000 continua posterior à estabilização SMS. Nenhum gate foi promovido.
>
> **Próxima fronteira bloqueada por evidência:** não integrar clocks VDP/PSG nem criar `SMS-TIME-001` com ratio/fase presumidos. A auditoria vigente exige perfil-alvo e evidência aceita de frequência/tolerância, razão, fase/epoch e semântica de reset antes de alterar clocks. O dossiê MK-2000 registra zero dos nove campos de identidade aceitos para uma unidade física; silicon revision, clock profile e active BIOS state permanecem UNKNOWN. Também não selecionar outra família Z80 sem workload e contrato documentados. Manter UNKNOWNs e `BlockUnresolved` intactos.
>
> **VDP SMS1 — estado pós-PR #1876 — 19/12/2026:** PR #1876 MERGED no merge SHA `cdfb5d8a20a9f0909ea9395ef54a878f5d925512`; código validado no HEAD `1bfa6de05d2bc233236f0b90696acd404f170db5`. `SmsVdpSnapshotV1` v1 captura todos os campos mutáveis do core VDP local e `restore` valida versão/endereço/código antes de qualquer mutação. CI da PR #50494024431 SUCCESS no HEAD exato: Windows Rust workspace (fmt, Clippy, testes e Release), Linux A08-5, classificação, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS. CI pós-merge #50494163783 SUCCESS no merge SHA `cdfb5d8a20a9f0909ea9395ef54a878f5d925512`: change-impact, Windows Rust workspace, Linux A08-5, R3 exact-source, documentation hygiene e quality aggregate PASS; jobs SKIPPED não foram contados como PASS.
>
> **Limite do snapshot VDP:** é um objeto tipado in-memory e device-local. Não é codec serializado, snapshot composto da máquina, ledger de efeitos, rollback externo ou prova de replay exactly-once. VDP-SNAP01 diferencial externo e replay composto máquina/barramento permanecem NOT IMPLEMENTED. Nenhum gate foi promovido; VDP I/O, commit edge 315-5124, clocks, renderer, H/V counters e gameplay continuam fora desta alteração.
>
> **REGISTRO HISTÓRICO — estado pós-PR #1874 (supersedido pela atualização operacional acima):** baseline de `main` antes desta PR = `5c9925c4dc07fc7aff61e04c4e9ed9df3e2ff62e`. PR #1873 (enforcement das nove dimensões) e PR #1874 (reconciliação documental) estão MERGED. PR #1802 permanece rejeitada. Nove dimensões obrigatórias; registries de produção vazios; production `IoRead`/`IoWrite` continuam `BlockUnresolved`; nenhum gate foi promovido.
>
> **Z80 — estado de código confirmado no HEAD atual:** `DJNZ e` (opcode `0x10`) já está implementado pela PR #1860 e integrado ao stepper SMS/CHRONOS pela PR #1862. Semântica documentada: decremento wrapping de B em ambos os caminhos, flags preservadas, 8T não tomado e 13T tomado; M1=5T, M2=3T e M3=5T quando tomado. B e PC sequencial são commitados no boundary modelado M2 T1; essa escolha é OBSERVATION/model convention, não edge física universal. WAIT, snapshot/restore, wraparound e testes de integração estão cobertos. PR #1860 CI #50442753726 + R4 #50442753186 PASS; PR #1862 CI #50443761630 e pós-merge #50443937277 PASS. PR #1861 reconciliou a documentação, com CI #50443181560 e pós-merge #50443301280 PASS. Jobs SKIPPED não são PASS.
>
> **Cobertura Z80 atual:** além de `DJNZ`, `JR e`, `JR cc`, `CALL nn`, `RET` e `PUSH/POP BC/DE/HL/AF` estão integrados conforme suas slices. `Z80_SNAPSHOT_VERSION = 14` no candidato Z80-ARCH-001; WZ/MEMPTR, Q e previous-Q são carriers opcionais, `None = UNKNOWN`, sem atualização por instruções. Isso não significa CPU completa nem gameplay compatibility. Não reimplementar DJNZ. Não retomar PR #1871/#1864 (ADC/SBC HL,ss) sem autorização expressa. Não selecionar outra família/instrução sem workload e contrato documentados. G1 continua DEFERRED, G2 PARTIAL/OPEN, G3 não fechado; G4–G7 NOT RUN.
>
> **Continuidade imediata:** revisar o próximo incremento a partir de workload/contrato existente e das pendências reais da fatia vertical SMS. Não habilitar I/O, decoder, clocks VDP/PSG, mapper ou gameplay por inferência; CHRONOS permanece autoridade temporal, execução serial, UNKNOWNs e `BlockUnresolved` preservados. SG-1000 somente após SMS estabilizado. Nunca versionar ROM/BIOS.
>
> **PÓS-MERGE PR #1873 — 19/12/2026:** PR #1873 foi MERGED em 2026-12-19 (merge SHA 86d8fefff64979d67f83c1456139c4ffd5b1380d; HEAD integrado 76178320786eb4985359749ab7ab9cf8eb736fae). A decisão vigente rejeita a máscara de sete dimensões da PR #1802; as nove dimensões permanecem obrigatórias. Checks aplicáveis da PR passaram no HEAD final; jobs SKIPPED permaneceram não aplicáveis e não foram contados como PASS. main foi confirmado no merge SHA. Nenhum gate foi promovido.
>
> **SMS hardware evidence status — 2026-12-19:** revision-level research for Japanese MK-2000 / M4J MAIN / 837-6418 is consolidated in `docs/sms/SMS_MK2000_NINE_FIELD_EVIDENCE_DOSSIER_20261219.md`. Public catalogs corroborate the candidate board composition, but zero of nine identity fields are accepted for a concrete physical unit. Silicon revision and unit-specific clock profile remain UNKNOWN; active BIOS state is unverified. Documentary research is complete; physical evidence acquisition and admission remain BLOCKED. Do not infer unit identity, clock/phase, or BIOS active state. Nine dimensions remain mandatory; production registries stay empty and production I/O remains `BlockUnresolved`.
>
> **DECISÃO BUS-A07/N02 — 19/12/2026:** o responsável REJEITOU a máscara de sete dimensões da PR #1802. As nove dimensões de `SmsHardwareProfileIdentity` permanecem obrigatórias para N02: board part, board revision, silicon revision, I/O ASIC, VDP, CPU, region/video, clock profile e active BIOS state. Cada campo exige valor explícito e evidência própria Accepted; HYPOTHESIS/UNKNOWN/Pending/Rejected bloqueiam. A ADR normativa é [ADR_BUS_A07_N02_REJECT_SEVEN_FIELD_MASK_20261219.md](docs/temporal-core/ADR_BUS_A07_N02_REJECT_SEVEN_FIELD_MASK_20261219.md). O resolver da máquina já exigia [true; 9]; a PR #1873 também endurece os resolvers centrais de leitura/escrita para rejeitar qualquer máscara parcial antes da consulta ao registry. Os registries de produção seguem vazios; production IoRead/IoWrite seguem BlockUnresolved. O candidato MK-2000 continua inelegível: silicon revision, clock profile e active BIOS state são UNKNOWN; demais observações ainda não aceitas. Caminho alternativo: completar evidência atribuível à unidade física para os nove campos; se qualquer campo permanecer sem evidência aceita, manter bloqueado. PR #1802 rejeitada e não deve ser integrada. Nenhum gate é promovido; nenhum clock, edge, fase ou microtiming é inferido.
>
> **REGISTRO HISTÓRICO — baseline pós-PR #1869 (supersedido pelo estado pós-PR #1873 no topo):** baseline de `main` = `3ead7195daae08c4c99923a7840a1850dafb71bd`. PR #1869 foi integrada (merge SHA acima); HEAD validado da PR `4ad7c16931d01b627f5df4e02bee41fbcc954879`, CI #50479180839 SUCCESS. CI pós-merge #50479388438 também SUCCESS no SHA de `main`.
>
> **MemoryWrite — regressão de efeito parcial integrada:** o teste `call_keeps_committed_high_stack_write_when_low_target_is_unresolved` executa CALL com `SP=C001`. Após 14 T-states, o byte alto `0x01` já foi committed em RAM `C000`; o byte baixo seguinte teria destino `BFFF` e retorna `BlockUnresolved(MemoryWriteTargetUnresolved)` antes de outro T-state. PC, SP, tempo e efeito anterior permanecem; terminal-through = 3, effect ID = 4 e `EffectReversibility::Unknown`. É evidência do contrato software/ledger, não edge física, rollback ou transação atômica de dois bytes.
>
> **N02:** permanece aceita somente a operação software-visible Tone-0 volume-latch/DATA, sequência `9F,00,9F,05,9F,0A`, endereços completos `0x9F7E/0x9F7F`, com 12 T-states entre OUT starts. `CompletedIoWriteOperation` é o evento de compatibilidade; não é edge física. A equação conflitante de Bus Signals continua registrada.
>
> **BUS-A07:** Option C está aceita na ADR #1793 e implementada pela PR #1794: `sun-device-contracts` é a autoridade do contrato I/O e `sun-sms-machine` resolve pelo contexto ativo, owner e generation. O resolver ainda exige as nove dimensões; o registry de produção permanece vazio.
>
> **Escopo preservado:** a mudança da PR #1869 é test-only. RAM habilitada `C000–FFFB` continua sendo o único destino de MemoryWrite aceito. Mapper/cartridge e I/O permanecem bloqueados. CHRONOS continua autoridade temporal única; execução serial; VDP/PSG não avançam clocks sob o stepper SMS.
>
> **BUS-A07 / N02 — estado vigente:** PR #1802 foi rejeitada e encerrada; PR #1873 implementou o enforcement central da exigência de nove dimensões em IoRead e IoWrite. Não existe exceção operation-local. Os registries de produção permanecem vazios e as operações production IoRead/IoWrite continuam BlockUnresolved.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 não fechado (sem runtime SMS integrado/executável); G4–G7 NOT RUN. Não selecionar outra família Z80 sem workload/contrato documentado. Não inferir edge, clock, fase, epoch ou microtiming. SG-1000 somente após estabilização SMS; ROM/BIOS nunca versionadas.
> ---
>
---

> **REGISTRO HISTÓRICO — estado pós-PR #1858 (supersedido pela atualização operacional no topo):** baseline de `main` = `e1de84635271dc811e20330915ef2abb22022f4a`. PR #1858 (`JR cc`: JR NZ/Z/NC/C, opcodes 20/28/30/38) MERGED por squash nesse SHA. CI pós-merge #50390339398 = SUCCESS no SHA exato; status agregado `success`. Windows x64 quality/workspace (fmt, Clippy `-D warnings`, testes e Release), Linux A08-5 canonical tests e change-impact classification PASS. Jobs condicionais SKIPPED não foram contados como PASS. Auto-revisão técnica SOLO registrada na PR.
>
> **Z80 — cobertura atualizada:** `JR e` (0x18) e `JR cc` (0x20/0x28/0x30/0x38) implementados no `z80-core`, com displacement assinado, PC com wrapping, flags preservadas, WAIT na leitura do operando e continuação/snapshot/restore. `JR cc` não tomado termina após M1 + leitura do displacement (7T nominais); tomado mantém cinco T-states internos adicionais (12T nominais). Isso não declara CPU completa nem compatibilidade de gameplay.
>
> **Próxima fatia em avaliação:** `DJNZ e` (0x10), ainda NÃO implementado. Referência [ZiLOG UM008001-1000, seção DJNZ,e](https://www.zilog.com/docs/z80/z80cpu_um.pdf): B decrementa em ambos os resultados, flags não são afetadas; 8T quando B=0 e 13T quando B!=0. A implementação deve modelar a microsequência específica documentada: M1 de 5T + M2 de leitura do displacement (3T) totalizam 8T; quando B!=0, M3 acrescenta 5T, totalizando 13T. O decremento de B e a decisão de branch devem ser posicionados no modelo sem inventar uma edge física de latch. Snapshot, WAIT, wraparound e restore exigem testes dedicados.
>
> **Limites e gates preservados:** R5/Modelo F; execução serial; CHRONOS como única autoridade temporal; `BlockUnresolved` e UNKNOWNs intactos; nenhuma autorização nova de I/O, decode SMS ou gameplay. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento sem runtime SMS integrado/executável; G4–G7 NOT RUN. SG-1000 permanece posterior à estabilização SMS. Não versionar ROM/BIOS. Esta atualização supersede os snapshots operacionais anteriores neste arquivo; os registros abaixo permanecem como histórico.
>
---

> **BASELINE DE CÓDIGO — 18/12/2026:** PR #1842 (`JR e`, opcode `0x18`) MERGED; code merge SHA `49642c229a9d491113b249c4f0c95170ceb428e7`. HEAD validado `72b9edaa5cc97c054a1e917ba53c6a53a2543e6d`; SUN V2 CI #50320437420, R4 bus probes #50320437433 e pós-merge CI #50320822937 SUCCESS. PR #1843 reconciliou a documentação operacional e também foi MERGED.
>
> **IoRead estrutural — etapas concluídas:** PR #1812 MERGED (`IoReadAuthorization` opaca e registry privado vazio em `sun-device-contracts`); PR #1823 MERGED (enforcement em `bus-core`, adapter e CHRONOS bridge). A bridge faz preflight antes de `plan_advance`, clock preview/commit, grant ID e publicação de endpoint/plan; `sample_read_with` é bloqueado para IoRead; stateful read exige staged sample. O guard da SMS machine continua bloqueando antes do decode. `PRODUCTION_READ_REGISTRY` permanece vazio; nenhuma leitura de produção é autorizada.
>
> **Limites de IoRead:** VDP data/status, counters, controllers e FM continuam `BlockUnresolved`. `IoReadT3Inference` permanece INFERENCE. Semantic known bits, electrical drive mask e bus resolution continuam separados; nenhum bit undriven, open-bus, keeper ou pull-up é inventado. Nenhum decoder SMS foi habilitado.
>
> **HISTÓRICO SUPERSEDIDO — PR #1802:** a proposta documental de máscara operation-local foi rejeitada pelo responsável em 19/12/2026 e encerrada sem merge. A ADR ADR_BUS_A07_N02_REJECT_SEVEN_FIELD_MASK_20261219.md e a PR #1873 MERGED são normativas: nove dimensões obrigatórias, sem exceção N02. Este registro histórico não representa estado aberto ou proposta vigente.
>
> **Gates:** R5 / Modelo F aprovado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 não fechado, sem runtime SMS executável; G4–G7 NOT RUN. BUS-A07 authority/capability e enforcement fail-closed estão implementados (#1793/#1794/#1812/#1823/#1873), mas os registries de produção continuam vazios e production `IoRead`/`IoWrite` seguem `BlockUnresolved`. BUS-A08 A08-1..A08-5 estão integrados; A08-4 permanece preflight diagnóstico/read-only. A08-5 canonical encoding v1 + SHA-256 foi integrada pela PR #1850, merge SHA `92e51f470a5d2ce82a0978e66c5b13ebd9956dd6`; CI final da PR #50360413064 SUCCESS no HEAD `acea5947454a1dbadc5d2034b75ece6ba2f20286` e CI pós-merge #50360827491 SUCCESS no merge SHA. Windows x64 fmt/Clippy/workspace tests/Release e Linux x64 canonical tests passaram; jobs SKIPPED não foram contados como PASS. A08-6 (ledger/publication) permanece DEFERRED; não existe issuer real, ledger ou publicação de W; W de produção ausente/UNKNOWN. BUS-A06/G5 permanece separado; gaps de marker capacity, irreversibilidade e INT acknowledge continuam independentes. Nenhum gate foi promovido.
>
> **Próximo trabalho permitido:** A08-5 está integrada e validada na PR #1850; não reabrir essa implementação. A08-6 foi integrada posteriormente na PR #1907; A08-7 permanece DEFERRED e exige autorização/contrato próprio, closures reais verificáveis e re-preflight serial; a aprovação de A08-5 não autoriza ledger nem publicação de W. W permanece ausente/UNKNOWN; não publicar W. PR #1802 foi rejeitada e encerrada; não reabrir nem integrar a proposta de sete dimensões. A próxima fatia Z80 não está pré-selecionada; escolher por workload/contrato documentado. Não habilitar I/O, decoder, clocks ou gameplay por inferência.
>
> ---
>
>
>
>
>
>
> **ATUALIZAÇÃO OPERACIONAL — 17/12/2026, pós-merge PR #1830:** `main` = `205efc301672a8dbfb83a580c72ede748f9f8df3` (merge commit de #1830). A implementação ALU-8 com fonte `(HL)` foi integrada após CI aplicável e R4 bus probes SUCCESS no HEAD exato `70562dca1ecd5b946479f673ec02105d41dc9577`. Não declarar CI pós-merge PASS sem workflow executado no merge SHA.
>
> **PR #1830 — MERGED:** branch `feat/z80-alu8-hl-source-20261217`, HEAD integrado `70562dca1ecd5b946479f673ec02105d41dc9577`, merge SHA `205efc301672a8dbfb83a580c72ede748f9f8df3`. Implementa ADD/ADC/SUB/SBC/AND/XOR/OR/CP com fonte `(HL)` (`86/8E/96/9E/A6/AE/B6/BE`) usando M1 + MemoryRead existente; A/F mudam somente no sample T3. Caminho nominal 7T; WAIT reutiliza o contrato atual. Snapshot v3 rejeita v1/v2. `MemoryReadT3` permanece INFERENCE. INC/DEC `(HL)` continua bloqueado para fatia read-modify-write separada.
>
> **PR #1831 — follow-up de cobertura:** aberta e em Draft, branch `review/z80-alu8-hl-findings-20261217`, agora baseada em `main` no merge SHA `205efc301672a8dbfb83a580c72ede748f9f8df3`; HEAD de código antes desta reconciliação documental `04aae05e3e25a43439bf3014172b1c065e6eae5a`. Acrescenta 15 vetores explícitos, preservação F3/F5 para os oito opcodes, WAIT com múltiplos Tw e rejeição de identidade transacional estrangeira. A revisão independente foi favorável, sem findings adicionais. CI `50178521264` concluiu SUCCESS nesse HEAD antes do retarget; a validação após a mudança de base ainda precisa ser executada no HEAD final. `SKIPPED` não é PASS. O status GitHub COMMENTED não invalida o parecer independente.
>
>
> **Limites e gates preservados:** nenhum código CHRONOS, adapter, SMS machine, VDP, PSG ou I/O de produção alterado; `BlockUnresolved` intacto; UNKNOWNs não promovidos; ROM/BIOS não versionadas. R5 / Modelo F aprovado; G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 em andamento, sem runtime SMS jogável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> ---
>
> **ATUALIZAÇÃO OPERACIONAL — 17/12/2026, pós-PR #1825, #1827 e #1828:** baseline funcional de `main` após #1828 e antes desta atualização documental = `fe90448609ef1925ee4ac505b4d7c8fadf585da4`.
>
> **PR #1825 — Z80-ARCH-001:** MERGED por squash em `c3204e3a1b0b0e42b3ed590ee6fbfc33a3640e61`; HEAD validado `7ae45771678ee5496720d4364a43eb40c1e2ca19`. CI pós-merge [#14851](https://github.com/leonardo201800478/SUN/actions/runs/50105101023) SUCCESS no merge SHA exato. Formatação, Clippy `-D warnings`, testes workspace, Release, change impact, documentação, pacote R3 e quality aggregate = PASS. V1 isolation e suites CHRONOS/ROM não relacionadas foram SKIPPED por não aplicabilidade; não são PASS.
>
> **PR #1827 — regressão WAIT:** MERGED por squash em `ac9b8637aed59c40b0bba891682925210116d854`; HEAD validado `7ff43a760192e557668b0dcc863465f9718377b9`. Teste dedicado com estado arquitetural não-zero restaura M1 durante WAIT externo em Tw e compara execução restaurada/ininterrupta após liberação de WAIT, amostra do opcode e T4; snapshots, `next_action`, registradores e estado arquitetural finais coincidem. PR CI [#14854](https://github.com/leonardo201800478/SUN/actions/runs/50106168778), R4 probes [#164](https://github.com/leonardo201800478/SUN/actions/runs/50106168838) e CI pós-merge [#14855](https://github.com/leonardo201800478/SUN/actions/runs/50106534675) SUCCESS nos SHAs exatos. O primeiro fixture tinha owner/generation incorretos; corrigido para `0/0`. Somente o HEAD corrigido foi aceito.
>
> **PR #1828 — ALU-8 register-source:** MERGED por squash em `fe90448609ef1925ee4ac505b4d7c8fadf585da4`; HEAD validado `814185e67fd1ea014cc30306fa555bfab546f2a6`. Implementa ADD/ADC/SUB/SBC/AND/XOR/OR/CP com fonte em B/C/D/E/H/L/A e INC/DEC nesses registradores. As operações concluem no M1 T4, sem novo M-cycle. CI PR [#14863](https://github.com/leonardo201800478/SUN/actions/runs/50109231556), R4 probes [#170](https://github.com/leonardo201800478/SUN/actions/runs/50109231546) e CI pós-merge [#14865](https://github.com/leonardo201800478/SUN/actions/runs/50109962978) SUCCESS. No CI pós-merge, fmt, Clippy `-D warnings`, testes workspace, Release, change impact, documentação, pacote R3 e quality aggregate = PASS. V1 isolation e suites CHRONOS/ROM não relacionadas foram SKIPPED por não aplicabilidade; não foram contadas como PASS.
>
> **Flags e UNKNOWNs:** somente S/Z/H/PV/N/C são atualizados conforme ZiLOG UM008001-1000. Bits F3/F5 são preservados verbatim, sem afirmar comportamento de silício não comprovado. ADC/SBC consomem C; INC/DEC preservam C; CP não grava A. Testes cobrem carry/borrow, half-carry, overflow, paridade par/ímpar, snapshot/restore no M1 T4 e restauração de InstructionBoundary. Formas `(HL)`, imediatas e indexadas permanecem UnsupportedOpcode.
>
> **Limites preservados:** ALU-8 está parcial: somente formas com operando em registrador estão implementadas. Não foram implementadas formas imediatas, `(HL)`, IX/IY indexadas, DAA/NEG, aritmética 16-bit, rotate/shift, IRQ/NMI, HALT/EI/DI, reset físico, boot de ROM ou runtime SMS executável. Snapshot permanece local à CPU e não fecha snapshot/replay composto SMS nem G5. Nenhuma operação `BlockUnresolved` foi liberada; UNKNOWNs permanecem UNKNOWN; ROM/BIOS não são versionadas. Não foi produzido um artefato separado de trace golden pré/pós-merge.
>
> **Próximo passo serial:** completar ALU-8 com operandos imediatos e `(HL)` em incrementos separados, definindo M-cycles, amostragem, WAIT, snapshots e fronteiras de barramento próprios. Só depois avançar para outras famílias Z80. Não habilitar IRQ/NMI, HALT/EI/DI ou I/O por inferência. Gates permanecem inalterados: G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 em andamento, sem runtime SMS executável; G4–G7 NOT RUN. R5 / Modelo F continua aprovado.
>
> ---
>
> **BASELINE OPERACIONAL VIGENTE — 17/12/2026:** `main` = `14fa2550af5512098e05889204f4e17da749632d`. Esta nota supersede snapshots operacionais anteriores abaixo; os registros antigos permanecem como histórico. A fonte operacional detalhada é [WORK_STATE.md](WORK_STATE.md).
>
> **PRs recentes:** #1793 (ADR BUS-A07) e #1794 (vínculo contextual owner/generation) estão MERGED, assim como #1798–#1801. PR #1804 (CI fail-closed) está MERGED em `097ddb27d88494b00970d52b8a0ae4febad455e3`; CI #14789 passou no HEAD exato `f7d608fa0bcc78f5d6b41e50ba195c6942b6c9eb`. PR #1807 (teste estrutural de bloqueio IoRead) está MERGED em `14fa2550af5512098e05889204f4e17da749632d`; CI #14806 passou no HEAD exato `b9575e07f9061c4ef9868b655424c4363baa23d8`. PR #1805 foi encerrada como supersedida por #1807. PR #1802 foi rejeitada e encerrada; a proposta de sete dimensões não foi adotada. PR #1808 é esta reconciliação documental. PR #1806 continua OPEN com o ADR de autorização de leitura em revisão técnica; nenhuma leitura de produção foi autorizada.
>
> **CI #1804:** change impact classification, V1 isolation, workflow validation, Windows Rust workspace (fmt, Clippy `-D warnings`, workspace tests e Release), R3 exact-source package e quality aggregate = PASS. Jobs condicionais SKIPPED não são PASS.
>
> **CI #1807:** change impact classification, Windows Rust workspace (fmt, Clippy `-D warnings`, workspace tests e Release) e quality aggregate = PASS. Jobs documentais, CHRONOS, V1, PowerShell e ROM generators foram SKIPPED por escopo; não são PASS.
>
> **Limites de produção:** BUS-A07 production registry permanece vazio; production `IoRead` e `IoWrite` continuam `BlockUnresolved`. PSG N02 permanece test-only; VDP separado. Nenhuma edge física, fase, clock ratio, WAIT ou microtiming foi inferida. Nenhuma ROM/BIOS é versionada.
>
> **Gates:** R5 / Modelo F aprovado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento, ainda sem runtime SMS executável; G4–G7 NOT RUN. A primeira fatia continua SMS; SG-1000 somente após estabilização SMS.
>

> ---
>
> **ATUALIZAÇÃO OPERACIONAL — 16/12/2026, pós-PR #1790:** `main` = `3bc3ee4741cde35eee65f003885ee44b063b1061`. PR #1790 MERGED; CI pós-merge #14708 / run [49934765105](https://github.com/leonardo201800478/SUN/actions/runs/49934765105) SUCCESS no SHA exato. V2 change impact, documentação patch hygiene, pacote R3 exact-source e quality/unit aggregate = SUCCESS. Jobs de Windows workspace, V1 isolation, PowerShell, CHRONOS R2/R3/R4, workflow validation e ROM generators = SKIPPED, não PASS.
>
> **Z80 / N02:** PR #1788 implementa sete encodings `ED 41/49/51/59/61/69/79` (`OUT (C),B/C/D/E/H/L/A`), dois M1, R incrementado por fetch, endereço BC e ciclo total nominal de 12T sem WAIT externo; `ED 71` segue não suportado. PR #1789 reproduz em `cfg(test)` o fast-burst N02 com os dois aliases completos `0x9F7E/0x9F7F`, bytes `9F,00,9F,05,9F,0A` e 12 T-states sintéticos entre inícios. Não executa a ROM completa nem demonstra timing físico.
>
> **Limite de produção:** PSG fixture path somente `cfg(test)`; BUS-A07 production registry vazio; production `IoRead`/`IoWrite` permanecem `BlockUnresolved`. VDP/PSG não avançam clocks sob CHRONOS. Edge física, PSG latch, /WR, clock ratio/fase, VDP scheduling físico e reversibilidade continuam UNKNOWN.
>
> **Auditoria BUS-A07:** [BUS_A07_ACTIVE_SMS_CONTEXT_AUTHORITY_AUDIT_20261216.md](docs/temporal-core/BUS_A07_ACTIVE_SMS_CONTEXT_AUTHORITY_AUDIT_20261216.md) registra os bloqueios atuais: contexto SMS é identidade, não prova de admissão; registries de admission e I/O estão vazios; revisão de hardware UNKNOWN não pode ser promovida; owner/generation ainda exigem contrato de autoridade; os dois namespaces de profile não têm ponte autoritativa. A próxima unidade é ADR de autoridade (sem escolher A/B/C implicitamente), antes de qualquer I/O de produção.
>
> **Gates:** R5 aprovado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento, sem runtime SMS executável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> ---
>
> **REGISTRO HISTÓRICO — 16/12/2026 (supersedido para A08-5 pelo estado de 18/12/2026), baseline de código revisado:** `main` = `0c99c1b6b0e29795db175dc63ff3e2d63b4486c4`. PR #1788 (Z80 `ED OUT (C),r`) e PR #1789 (replay test-only do N02) estão MERGED. PR #1788: HEAD exato `2af01facfeb5e0b10091fd0fb77de20d6ef663ea`, CI #14699 SUCCESS, pós-merge #14700 SUCCESS. PR #1789: HEAD exato `d99d936537a773a654f30226ab30c13b22984655`, CI #14705 SUCCESS, pós-merge #14706 / run [49933790071](https://github.com/leonardo201800478/SUN/actions/runs/49933790071) SUCCESS. SKIPPED nunca é contado como PASS.
>
> **Z80:** sete encodings documentados `ED 41/49/51/59/61/69/79` (`OUT (C),B/C/D/E/H/L/A`) implementados. Prefixo e subopcode usam dois M1; R incrementa em cada fetch; BC fornece o endereço I/O completo; payload é capturado do registrador selecionado. Ciclo I/O nominal de 4T, total 12T sem WAIT externo. `ED 71` permanece não suportado.
>
> **PSG N02 — integração de máquina somente em testes:** PR #1789 substitui o harness sintético `OUT (n),A` pela sequência de instruções do fast-burst N02: `LD BC,$9F7E/$9F7F`, `LD DE,$009F`, `LD HL,$059F`, `LD A,$0A`, depois `OUT (C),B/D/E/H/L/A`. Exercita ambos os aliases e bytes `9F,00,9F,05,9F,0A`, com atenuações `15,0,15,5,15,10` e 12 T-states sintéticos entre os inícios. Tokens fixture são de uso único; ausência/mismatch, data sem latch e stepper read-only continuam bloqueados. O teste reproduz a sequência de instruções, não a ROM binária completa nem gameplay.
>
> **Limites de produção:** o caminho de PSG permanece `cfg(test)`; BUS-A07 production registry segue vazio; `IoRead` e `IoWrite` de produção permanecem `BlockUnresolved`. VDP/PSG não avançam clocks sob CHRONOS. `CpuBridgeCompletion` é somente rendezvous de receipt, não edge física. Latch PSG, `/WR`, clock ratio/fase e scheduling físico VDP continuam UNKNOWN; reversibilidade do efeito continua UNKNOWN. Não generalizar os dois aliases testados para a matriz completa.
>
> **Gates:** R5 aprovado/publicado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento, ainda sem runtime SMS executável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> **Próximo gate:** fechar evidência/contrato do resolver BUS-A07 no contexto ativo e os contratos temporais específicos de dispositivos antes de qualquer I/O de produção. Não inferir edges, ratios, fases, epochs ou microtiming; não versionar ROM/BIOS.
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** `main` = `b00e82b70ce9327a5e1d04a7be273f5bf2016c22`. PR #1784 (auditoria de fontes I/O/VDP/PSG e reconciliação N02) MERGED; CI exata #14682 / run [49910479171](https://github.com/leonardo201800478/SUN/actions/runs/49910479171) SUCCESS no HEAD da PR; CI pós-merge #14683 / run [49910702505](https://github.com/leonardo201800478/SUN/actions/runs/49910702505) SUCCESS no merge SHA acima. Jobs condicionais SKIPPED não são PASS.
>
> **PSG N02 — incremento em revisão:** PR #1786 adiciona somente um caminho unit-test `cfg(test)`, com token sintético da feature `test-fixtures` como dev-dependency. Ausência/mismatch de profile/device/owner/port bloqueia antes de T1; o efeito PSG ocorre uma vez no `IoWriteOperationCompletion` e o receipt é entregue ao Z80 em `CpuBridgeCompletion`. A reversibilidade do efeito continua UNKNOWN. O caminho é compilado fora de builds normais; registry BUS-A07 de produção permanece vazio e `IoWrite`/`IoRead` de produção seguem `BlockUnresolved`.
>
> **Limitação explícita do harness:** o Z80 implementado suporta `OUT (n),A` (`0xD3`), ainda não `OUT (C),r` do ROM N02. Os testes usam endereços sintéticos `0x9F7F` e `0x057F`; apenas o low byte `0x7F` coincide com o port N02, e o high byte é acoplado ao A. O harness verifica o caminho machine/bridge/PSG de uma operação, não reproduz a sequência original de 12T, não prova high-byte decode e não habilita decoder de produção.
>
> **Evidência N02 preservada:** PSG Tone-0 volume-latch/DATA 12T: Gearsystem 12/12, Mesen2 12/12, ares 6/12 (DATA continuation ignorado no writer genérico ares). VDP: cinco fixtures, três cold starts por referência, 30/30 resultados software-visible esperados. R4 aceitou completed I/O write operation somente nesses cenários. Edge física, clock ratio, fase, VDP slot físico, bus-drive mask e outros registradores permanecem UNKNOWN.
>
> **Gates:** R5 aprovado/publicado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em progresso, sem runtime SMS completo; G4–G7 NOT RUN. VDP/PSG não avançam clocks sob CHRONOS. SG-1000 somente após estabilização SMS.
>
> Esta nota supersede os snapshots operacionais anteriores abaixo.
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** `main` = `f23ea5563b37a9c3e139b47588e55a9e4960afb9`. PR #1775–#1783 MERGED. PR #1782 CI exata #14660 SUCCESS no HEAD `326416b87a7a51733258f526e1df5c8ed27d951e`; CI pós-merge #14661 / run [49907333028](https://github.com/leonardo201800478/SUN/actions/runs/49907333028) SUCCESS no merge SHA `b898d05922c02f20632847816146d79759a8169f`. PR #1783 CI pós-merge #14663 / run [49907763710](https://github.com/leonardo201800478/SUN/actions/runs/49907763710) SUCCESS no merge SHA `f23ea5563b37a9c3e139b47588e55a9e4960afb9`. Checks SKIPPED não são PASS.
>
> **G3 / estado executável:** `sun-sms-machine` compõe contexto ativo, identidade de modelo/hardware, owner/generation Z80, bridge CHRONOS, memória, VDP e PSG. Há stepping M1/MemoryRead e `step_tstate` permite MemoryWrite somente na RAM espelhada C000–FFFB quando habilitada. Mapper/cartridge writes, RAM desabilitada, IoRead e IoWrite permanecem `BlockUnresolved` antes do grant. `step_read_only_tstate` continua bloqueando todas as escritas. Ainda não existe runtime SMS executável.
>
> **Efeitos e evidência:** MemoryReadT3 permanece INFERENCE. MemoryWrite usa o boundary lógico `MemoryWriteWrDeassert`, sem edge física. O ledger conserva `EffectReversibility::Unknown`; não existe cancel/snapshot/rewind/rollback. Falhas após commit são terminais. Nenhuma precisão elétrica é alegada.
>
> **I/O — auditoria de fontes pinadas:** [SMS_IO_PINNED_SOURCE_AUDIT_20261216.md](docs/sms/SMS_IO_PINNED_SOURCE_AUDIT_20261216.md) e [PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md](docs/sms/PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md) comparam Gearsystem 3.9.27, ares v148 e Mesen2 2.1.1 por commits exatos. Os três classificam os ports N02 selecionados 7E/7F e BE/BF de modo compatível (OBSERVATION), mas não fecham a matriz completa de mirrors/drive mask. O commit VDP diverge: Gearsystem/ares aplicam no handler; Mesen2 usa write pendente e slot VDP posterior. PSG tem divergência de parser já reconciliada: Gearsystem/Mesen2 aplicam DATA após volume latch; ares v148 ignora DATA continuation no writer genérico. O N02 runtime differential já foi concluído (PSG 12T: 12/12, 12/12, 6/12; VDP: cinco fixtures, três cold starts por referência, 30/30 resultados esperados). O evento operation-completion foi aceito somente nesses cenários; scheduling interno VDP e edge física permanecem UNKNOWN.
>
> **Dispositivos:** BUS-A07 registry de produção continua vazio. IoRead e IoWrite permanecem `BlockUnresolved`. VDP continua limitada às cinco fixtures N02; PSG à sequência volume-latch/DATA 12T. VDP/PSG ainda não avançam clocks sob CHRONOS; nenhum write de produção foi habilitado.
>
> **Gates:** R5 aprovado/publicado pela PR #1711; G0 PASS; G1 DEFERRED até runtime SMS funcional/executável (sem ROM/gameplay/capturas); G2 PARTIAL/OPEN; G3 em progresso, sem runtime completo; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> **Próximo incremento:** PR de código separada para um caminho test-only da operação PSG N02 volume-latch/DATA, usando token sintético da feature não-default `test-fixtures`. Token ausente/mismatched deve bloquear antes de T1 e sem mutação; token válido aplica `SmsPsg::write_data` exatamente uma vez em `CpuBridgeCompletion` (rendezvous interno, não edge física), com receipt para Z80. Não adicionar entrada ao registry de produção nem avançar clock PSG. Depois, integrar VDP por efeitos N02 pequenos no completed-I/O-operation boundary; leituras VDP exigem plano destrutivo separado e bus-drive mask. Preservar UNKNOWNs, `BlockUnresolved`, sem ratios/fases/epochs/microtiming. ROM/BIOS nunca versionadas.
>
> **Evidências recentes:** [PR #1781](https://github.com/leonardo201800478/SUN/pull/1781) · [PR #1782](https://github.com/leonardo201800478/SUN/pull/1782) · [PR #1783](https://github.com/leonardo201800478/SUN/pull/1783) · [CI pós-merge #14663](https://github.com/leonardo201800478/SUN/actions/runs/49907763710).
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** `main` = `b898d05922c02f20632847816146d79759a8169f`. PR #1775–#1782 MERGED. PR #1782 (RAM write limitado sob CHRONOS) teve HEAD final `326416b87a7a51733258f526e1df5c8ed27d951e`; CI exata #14660 / run [49906672824](https://github.com/leonardo201800478/SUN/actions/runs/49906672824) SUCCESS no HEAD exato. V2 change impact, Documentation patch hygiene, R3 exact-source package, Windows Rust workspace regression (fmt, Clippy `-D warnings`, workspace tests, Release) e Windows x64 quality/unit aggregate = SUCCESS. PowerShell, V1 isolation, CHRONOS R2/R3/R4 e ROM generator jobs foram SKIPPED, não PASS. CI pós-merge para `b898d05922c02f20632847816146d79759a8169f` ainda não observado.
>
> **G3 / estado executável:** `sun-sms-machine` compõe contexto ativo, identidade de modelo/hardware, owner/generation Z80, bridge CHRONOS, memória, VDP e PSG. Há stepping M1/MemoryRead e `step_tstate` permite MemoryWrite somente na RAM espelhada C000–FFFB quando habilitada. Escritas mapper/cartridge, RAM desabilitada, IoRead e IoWrite permanecem `BlockUnresolved` antes do grant. `step_read_only_tstate` continua bloqueando todas as escritas.
>
> **Efeitos e evidência:** MemoryReadT3 permanece INFERENCE. MemoryWrite usa o boundary lógico `MemoryWriteWrDeassert` existente, sem modelar edge física. O ledger conserva `EffectReversibility::Unknown`; não existe cancel/snapshot/rewind/rollback. Falhas após commit são terminais. M1OpcodeT3 e MemoryWriteWrDeassert são boundaries do modelo de software, não precisão elétrica.
>
> **Contexto:** PR #1781 adicionou `SmsMachineContext::validate_candidate` e testes para contexto ausente, identidade incompatível e geração obsoleta. Essa barreira verifica igualdade de identidade; não é registry de compatibilidade entre modelos distintos.
>
> **Auditoria:** `docs/sms/SMS_BUS_COMPLETION_AND_MEMORY_WRITE_AUDIT_20261216.md` registra o fluxo V2, falhas terminais, N02, efeitos VDP/PSG e custo. Não há clone de Z80 por T-state nem alocação por marker no ledger fixo. Consultas repetidas à memória e futuras operações VDP só devem ser otimizadas após benchmark integrado. Nenhum código V1 foi copiado.
>
> **I/O e dispositivos:** registry BUS-A07 de produção continua vazio. IoWrite exige `IoCommitAuthorization`; IoRead permanece bloqueado por decode/efeitos. VDP continua limitada às cinco fixtures N02; PSG à sequência de volume-latch/DATA 12T. VDP/PSG ainda não avançam clocks sob CHRONOS; nenhum write de produção foi habilitado.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS funcional/executável (sem ROM/gameplay/capturas); G2 PARTIAL/OPEN; G3 em progresso, sem runtime SMS completo; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> **Próximo incremento:** integração de uma operação N02 VDP/PSG por vez, com token tipado, identidade/generation validada, efeito específico e teste de ausência/mismatch. Para VDP, não clonar o estado completo de VRAM; preparar efeito pequeno por operação. Definir clock-domain mapping apenas com evidência suficiente. Não inferir ratios, fases, epochs ou microtiming; não versionar ROM/BIOS.
>
> **Evidências recentes:** [PR #1779](https://github.com/leonardo201800478/SUN/pull/1779) · [PR #1781](https://github.com/leonardo201800478/SUN/pull/1781) · [PR #1782](https://github.com/leonardo201800478/SUN/pull/1782) · [CI #14660](https://github.com/leonardo201800478/SUN/actions/runs/49906672824).
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** baseline main desta PR = `53a7d18ccb2bddf43e422fa9a98e305d4a4f66f5`. PRs #1775–#1781 estão MERGED. PR #1781 adicionou a barreira `SmsMachineContext::validate_candidate` e testes para contexto ausente, incompatível e geração obsoleta; CI exata #14655 / run [49904602440](https://github.com/leonardo201800478/SUN/actions/runs/49904602440) passou V2 change impact, Rust workspace regression (fmt/Clippy/tests/Release) e quality/unit aggregate. Jobs condicionais SKIPPED não foram contados como PASS. CI pós-merge no SHA de merge ainda não observado.
>
> **G3 / memória:** `sun-sms-machine` agora tem composition root, stepping M1/MemoryRead e uma janela limitada de escrita RAM via `step_tstate`. Só permite endereços C000–FFFB quando system RAM está habilitada; mapper/cartridge writes, RAM desabilitada e I/O permanecem `BlockUnresolved`. O commit usa o boundary lógico existente do modelo e effect ID determinístico não-zero. O ledger conserva `EffectReversibility::Unknown`; não há cancel/snapshot/rewind nem alegação de reversibilidade. `step_read_only_tstate` continua bloqueando todas as escritas.
>
> **Auditoria de barramento:** `docs/sms/SMS_BUS_COMPLETION_AND_MEMORY_WRITE_AUDIT_20261216.md` registra os boundaries FACT/INFERENCE, semântica terminal de falhas, limites N02, custos do caminho V2 e ausência de clones/alocações por marker no ledger. O fluxo legado `dispatch_cpu_event_inner`/`BusCompletion` da V1 não foi copiado. O preflight ainda faz consultas repetidas a `SmsMemory::read`; cache/otimização aguardam benchmark integrado.
>
> **Limites preservados:** MemoryReadT3 continua INFERENCE; M1OpcodeT3 e MemoryWriteWrDeassert são boundaries do modelo de software, não edges físicas. IoRead continua bloqueado por decode/efeitos; IoWrite exige `IoCommitAuthorization` e registry de produção continua vazio. VDP/PSG seguem sem stepping/clock integrado e sem writes de produção. N02 VDP limita-se às cinco fixtures documentadas; PSG limita-se à sequência de volume-latch/DATA 12T. Nenhuma extrapolação.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável (sem ROM/gameplay/capturas); G2 PARTIAL/OPEN; G3 em progresso, ainda sem máquina SMS executável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> **Próximo incremento:** integrar uma única operação N02 VDP/PSG com token tipado e efeito específico, após validar a autorização, o boundary e a política de estado. VDP não pode usar clone integral de 16 KiB por operação; preparar efeito pequeno por operação. Definir clock-domain mapping só com evidência suficiente. Não inferir ratios, fases, epochs ou microtiming; não versionar ROM/BIOS.
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026, pós-PR #1779:** `main` = `a7e43ff2ef4636f9f4fd921803c233215f10f5ec`. PRs #1775–#1779 estão MERGED. PR #1779 (stepping Z80 read-only sob CHRONOS) teve HEAD final `40c9f73a4c185d8e9ccb339592d2e0755a1675c1`; CI exata #14650 / run [49903346522](https://github.com/leonardo201800478/SUN/actions/runs/49903346522) SUCCESS no mesmo SHA. V2 change impact, Windows PowerShell tooling, Rust workspace regression (fmt, Clippy `-D warnings`, workspace tests e Release build), V1 isolation e quality/unit aggregate = SUCCESS. PSG microbench #138 / run [49903346518](https://github.com/leonardo201800478/SUN/actions/runs/49903346518) e temporal microbench #184 / run [49903346807](https://github.com/leonardo201800478/SUN/actions/runs/49903346807) também SUCCESS. R3 exact-source package, documentation hygiene, CHRONOS R4-N02/R3/R2 e ROM generators foram SKIPPED; não são PASS.
>
> **Correção de rastreabilidade da PR #1777:** no CI #14645 / run [49901638942](https://github.com/leonardo201800478/SUN/actions/runs/49901638942), o job R3 audit source package foi SKIPPED (não SUCCESS). Os checks aplicáveis de V2 impact, PowerShell, Rust workspace, V1 isolation e quality/unit aggregate passaram. A correção foi registrada em comentário posterior na PR #1777. Nunca contar SKIPPED como PASS.
>
> **SMS / G3:** `sun-sms-machine` compõe contexto ativo, identidade canônica de perfil/hardware, modelo de software, owner/generation Z80, bridge CHRONOS, memória, VDP e PSG. PR #1779 adicionou `step_read_only_tstate`: M1 opcode fetch e MemoryRead passam pelo `SmsMemory` sob `AdvanceConstraints`; WAIT exige observação explícita e preserva fonte/transaction/sample IDs. `M1OpcodeT3` mantém o contrato existente; `MemoryReadT3` mantém classificação INFERENCE, sem promoção para FACT. `BusRead::Unmapped` bloqueia sem valor de open bus. MemoryWrite permanece `BlockUnresolved` por política de efeito/reversibilidade UNKNOWN; IoRead permanece bloqueado por decode não autorizado; IoWrite por ausência de autorização tipada. VDP/PSG continuam read-only e seus clocks não são avançados. Isto ainda não é runtime SMS executável nem gameplay.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS funcional/executável (sem ROM/gameplay/capturas); G2 PARTIAL/OPEN; G3 em progresso, com composition root e caminho limitado de fetch/read Z80, sem máquina SMS completa; G4–G7 NOT RUN. Registry de produção vazio; nenhuma escrita VDP/PSG habilitada; UNKNOWN permanece `BlockUnresolved`. SG-1000 continua posterior à estabilização SMS.
>
> **Próximo incremento:** auditar as evidências N02 exatas para VDP/PSG, os contratos de efeitos para MemoryWrite e a integração de clock dos dispositivos. Implementar somente uma operação comprovada por PR, com testes adversariais e sem promover INFERENCE/OBSERVATION a FACT. Não inferir microtiming, ratios, fases ou edges; não versionar ROM/BIOS.
>
> **Evidência:** [PR #1777](https://github.com/leonardo201800478/SUN/pull/1777) · [PR #1779](https://github.com/leonardo201800478/SUN/pull/1779) · [CI #14650](https://github.com/leonardo201800478/SUN/actions/runs/49903346522) · [PSG #138](https://github.com/leonardo201800478/SUN/actions/runs/49903346518) · [temporal #184](https://github.com/leonardo201800478/SUN/actions/runs/49903346807).
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026, pós-PR #1777:** `main` = `d421f13603cac281e3db8d381004550b756d61e9`. PRs #1775 (fronteira de contexto I/O SMS), #1776 (G1 deferred não bloqueia G3) e #1777 (crate `sun-sms-machine`) estão MERGED. PR #1777 teve HEAD final `d685696f2638af32037133765c41ba0015596eac`; CI exata #14645 / run [49901638942](https://github.com/leonardo201800478/SUN/actions/runs/49901638942) SUCCESS no mesmo SHA. Rustfmt, Clippy `-D warnings`, workspace tests, Release build Windows x64, V1 isolation, PowerShell tooling e quality/unit aggregate = SUCCESS. PSG microbench #135 / run [49901638963](https://github.com/leonardo201800478/SUN/actions/runs/49901638963) e temporal benchmark #182 / run [49901638926](https://github.com/leonardo201800478/SUN/actions/runs/49901638926) também SUCCESS. Jobs condicionais SKIPPED não foram contados como PASS. Revisão técnica final registrada no HEAD exato. CI pós-merge no merge SHA ainda não observado; não declarar PASS pós-merge sem run/status explícito.
>
> **SMS / G3:** o workspace agora inclui `sun-sms-machine`, que reutiliza `sun_device_contracts::ProfileIdentity` e `DeviceIdentity/DeviceRevision`, mantém `DeviceModelIdentity` separado, valida owner/generation e compõe Z80 + adapter + CHRONOS bridge + memória + VDP + PSG com estados/clock fornecidos explicitamente. O acesso aos componentes é read-only. Isso é somente o composition root/ownership boundary: não há bus routing, scheduler/step de máquina, decode I/O SMS, avanço de dispositivos, runtime executável ou gameplay. G3 continua INCOMPLETE; não declarar máquina SMS integrada/executável.
>
> **Gates preservados:** G0 PASS conforme evidência local registrada na issue #1712; G1 DEFERRED até runtime SMS funcional/executável (sem ROM/gameplay/capturas antes disso); G2 PARTIAL/OPEN; G3 em progresso, composition root inicial integrado mas sem execução; G4–G7 NOT RUN. Registry de produção vazio; nenhuma escrita VDP/PSG liberada; UNKNOWN permanece `BlockUnresolved`. SG-1000 continua posterior à estabilização SMS.
>
> **Próximo incremento:** auditar os contratos concretos de ações Z80, adapter, bus-core e CHRONOS bridge; então implementar uma operação limitada de integração temporal/barramento por PR separada, com testes sintéticos adversariais. Não expor mutabilidade que contorne a autorização; I/O sem token/evidência permanece `BlockUnresolved`. Não inferir clocks, ratios, fases, edges ou microtiming; não versionar ROM/BIOS.
>
> **Evidência:** [PR #1775](https://github.com/leonardo201800478/SUN/pull/1775) · [PR #1776](https://github.com/leonardo201800478/SUN/pull/1776) · [PR #1777](https://github.com/leonardo201800478/SUN/pull/1777) · [CI #14645](https://github.com/leonardo201800478/SUN/actions/runs/49901638942) · [PSG #135](https://github.com/leonardo201800478/SUN/actions/runs/49901638963) · [temporal #182](https://github.com/leonardo201800478/SUN/actions/runs/49901638926).
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** `main` base da PR documental #1774 = `59f0f84fdc7bb5f0d20a70b8d30b2bb0ae4b0d4d`. PRs #1767–#1773 MERGED. [PR #1773](https://github.com/leonardo201800478/SUN/pull/1773) (BUS-A07 ledger integration) teve HEAD revisado `1e87198e839459aa66b7a9e973e71ad69cda48a8`, merge SHA `59f0f84fdc7bb5f0d20a70b8d30b2bb0ae4b0d4d` e CI exata #14621 / run `49890309497` SUCCESS. Consulte o link da PR para histórico e checks; não reutilize SHAs intermediários como validação final.
>
> **BUS-A07 — autorização tipada de I/O:** PR #1772 (contrato neutro) e PR #1773 (integração ledger/adapter/bridge) estão MERGED. `IoWrite` exige exatamente um marker 0, boundary `IoWriteOperationCompletion` e `IoCommitAuthorization` opaco vinculado a profile/device/operation/port/evidence/owner. O bridge valida owner/port antes de avançar MachineTime; bus-core revalida; descriptor/retry/terminal snapshot/restore preservam o mesmo token; Z80 aceita somente o receipt operation-local. `CpuBridgeCompletion` é rendezvous interno, não edge física T3/WR nem sub-T-state. CI #14621 passou fmt, Clippy, testes, Release, isolamento V1, PowerShell, hygiene documental, R3 exact-source e quality/unit; R4 bus probes #117, PSG microbench #121 e temporal benchmark #169 também SUCCESS. Jobs CHRONOS R2/R4-N02 e ROM generators VDP/PSG foram SKIPPED e não são contados como PASS. Registry de produção continua vazio; o coordinator ainda não resolve tokens a partir de `VerifiedAdmissionProfile` nem valida profile/device ativos na máquina SMS composta. Nenhuma entrada VDP/PSG ou operação SMS de produção foi habilitada. `test-fixtures` é não-default e restrita a testes. UNKNOWN permanece `BlockUnresolved`. Gaps independentes de capacidade de markers, irreversibilidade e INT acknowledge continuam separados.
> **BUS-A08:** A08-1, A08-2, A08-3 e A08-4 integrados. A08-4 expõe `WatermarkClosurePreflightReport::inspect(&WatermarkClosureCandidate, &DeadlineBook)`, reutiliza `DeadlineBook::closure_blockers_through(target)` e permanece estritamente read-only/diagnóstico. A matriz sintética cobre os cinco estados bloqueadores em D<T, D=T e D>T, estados terminais, arbitragem de cancelamento, causalidade indeterminada, ordenação determinística e imutabilidade. Não autentica locators, não prova fechamento causal global, não cria issuer/registry real, digest, ledger, publisher ou W de produção. Naquele snapshot de 16/12/2026, A08-5 e A08-6 permaneciam DEFERRED. Esse estado foi supersedido em 18/12/2026 pela implementação de A08-5 na PR #1850; A08-6 foi integrada posteriormente na PR #1907; A08-7 permanece DEFERRED. BUS-A06/G5 continua independente. Issue #1445 permanece OPEN; W de produção ausente/UNKNOWN.
>
> **Gates:** G0 PASS conforme evidência local registrada na issue #1712. G1 DEFERRED até existir runtime SMS executável; ROM/gameplay/capturas externas continuam proibidos antes desse marco. G2 PARTIAL/OPEN; G3 sem máquina SMS integrada; G4–G7 NOT RUN. Operações sem contrato/evidência suficiente continuam `BlockUnresolved`.
>
> **SMS / próximo foco:** SMS continua primeiro; SG-1000 somente após estabilização SMS. Issue #1506 permanece OPEN: não há decoder SMS I/O de produção nem integração de escrita VDP/PSG autorizada; edge de aceitação VDP e latch PSG permanecem UNKNOWN. Preparar e validar a fatia vertical com os caminhos já sustentados por evidência; não inventar decode, bus drive mask, commit edge, clocks, fases ou microtiming.
>
> **Regra operacional:** toda mudança em branch/PR dedicada, revisão técnica final registrada e checks aplicáveis PASS no HEAD exato. `SKIPPED` nunca equivale a PASS. Preservar determinismo, UNKNOWNs e `BlockUnresolved`; ROMs/BIOS não são versionadas.
>
> **Evidência:** [PR #1767](https://github.com/leonardo201800478/SUN/pull/1767) · [PR #1769](https://github.com/leonardo201800478/SUN/pull/1769) · [CI #14588](https://github.com/leonardo201800478/SUN/actions/runs/49871810265) · [PR #1770](https://github.com/leonardo201800478/SUN/pull/1770) · [CI #14590](https://github.com/leonardo201800478/SUN/actions/runs/49874817405) · [PR #1772](https://github.com/leonardo201800478/SUN/pull/1772) · [CI #14611](https://github.com/leonardo201800478/SUN/actions/runs/49887208163) · [PR #1773](https://github.com/leonardo201800478/SUN/pull/1773) · [CI #14621](https://github.com/leonardo201800478/SUN/actions/runs/49890309497) · [R4 bus probes #117](https://github.com/leonardo201800478/SUN/actions/runs/49890309516) · [PSG microbench #121](https://github.com/leonardo201800478/SUN/actions/runs/49890309494) · [temporal benchmark #169](https://github.com/leonardo201800478/SUN/actions/runs/49890309501) · [PR #1774](https://github.com/leonardo201800478/SUN/pull/1774).

---

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `e3af9d79e885d62379f2edf36a3608ba20e5fc47`; CI pós-merge #49652338187 SUCCESS (escopo documental). PR #1749 integrada. PRs #1745–#1748 também integradas. **G0 IN PROGRESS**: falta confirmação do clone Windows limpo, Rust 1.100.1 e rollback/disable path pelo responsável; nenhum novo código de produção antes da saída explícita de G0. **G1 BLOCKED** para gameplay; **G2 PARTIAL** (BUS-A06/A07/A08 abertos); G3 sem máquina SMS integrada; G4–G7 NOT RUN. Esta nota supersede os snapshots operacionais anteriores abaixo.

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `430c47373b9fe986f278d88336e00bf948ee59b3`; CI pós-merge #49651669053 SUCCESS. PRs #1745–#1748 integradas. **G0 IN PROGRESS**: aguarda confirmação do clone Windows limpo, Rust 1.100.1 e rollback/disable path pelo responsável; não iniciar novo código de produção antes da saída explícita de G0. **G1 BLOCKED** para gameplay: manifesto Kenseiden #1722 Draft, captura/input/checkpoints e mapa de operações pendentes. **G2 PARTIAL**: BUS-A06/A07/A08 abertos; dependentes `BlockUnresolved`. G3 em componentes, sem máquina SMS integrada; G4–G7 NOT RUN. Esta nota supersede os snapshots operacionais anteriores abaixo.

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `b2e0fe950f5edc5a14207e8c7417d96bf7d8b895`; CI pós-merge #49650321471 SUCCESS. PRs #1745 (`LD (nn),HL`), #1746 (cálculo puro A(E)) e #1747 (admissão A(E) de cancelamento/substituição) estão MERGED. PR #1748 hardena a fronteira de API: tokens crate-private e publicação bruta não pública. G2 permanece PARTIAL/OPEN (BUS-A06/A07/A08 pendentes); G3 em andamento por componentes, sem máquina SMS integrada; G0 local-clone UNKNOWN; G1 ROM/gameplay adiado até runtime SMS executável; G4–G7 NOT RUN. Esta nota supersede os snapshots operacionais anteriores abaixo.

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `b7e220039855b63f3a92efe05e3f63d7c25ba962`; CI pós-merge #49648244039 SUCCESS. PR #1745 (`LD (nn),HL`) e PR #1746 (primitivo puro A(E)) estão MERGED. PR #1747 (admissão de cancelamento/substituição com A(E)) está OPEN; merge condicionado à revisão final e aos checks aplicáveis PASS no HEAD exato. G0 local-clone UNKNOWN; G1 ROM/gameplay adiado até runtime SMS executável; G2 PARTIAL (BUS-A06/A07/A08 permanecem abertos); G3 em andamento por componentes, sem máquina SMS integrada; G4–G7 NOT RUN. Esta nota supersede os snapshots operacionais anteriores abaixo.

# SUN V2 — roadmap de execução

> **ESTADO OPERACIONAL — 15/12/2026:** main `2c3e922e635cfe86ddcab584b11d8a3ea6c39866`; CI pós-merge #49570510212 SUCCESS. PRs #1724–#1737 integradas. BUS-A01/A04 corrigidos (#1724), BUS-A02/A03/A05 implementados (#1725), Z80 ampliado até `LD r,(HL)` (#1737). G0 local-clone UNKNOWN; G1 ROM/gameplay ADIADO até runtime SMS executável; G2 PARCIAL com BUS-A06/A07/A08 pendentes; G3 EM ANDAMENTO por componentes, sem máquina SMS composta; G4–G7 NOT RUN.

**Sistema inicial:** Sega Master System (SMS)

**Arquitetura temporal selecionada:** CHRONOS híbrido mínimo F — avanço limitado, sincronização sob demanda e deadlines seletivos; execução serial na primeira fatia. Tipos concretos e estrutura física de agenda permanecem adiados.
**Status vigente:** R0–R5 aprovados nos escopos registrados; PR #1711 MERGED. A primeira fatia SMS está em construção incremental. BUS-A01/A04 foram corrigidos (#1724) e BUS-A02/A03/A05 implementados (#1725), mas BUS-A06/A07/A08 continuam abertos. O trabalho Z80 integrado pelas #1726–#1737 permanece subconjunto, incluindo cargas/armazenamentos imediatos e indiretos via HL, sem CPU completa nem máquina SMS composta. G0 local-clone UNKNOWN; G1 ROM/gameplay adiado até runtime SMS executável; G3 em andamento por componentes; G4–G7 NOT RUN. UNKNOWNs e operações sem contrato seguem `BlockUnresolved`.

**Estratégia:** fechar os gates na ordem mandatória, reutilizando evidência válida e aplicando [governança proporcional ao risco](docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md). Não há calendário artificial; prazo nunca é critério para aprovar gate. Não repetir campanhas exaustivas sem mudança de contrato, contraexemplo, regressão ou risco material novo.

**Estratégia de produto e compatibilidade:** o SUN otimiza em conjunto compatibilidade de jogos, fidelidade funcional observável, desempenho/frame pacing e determinismo. A precisão é gameplay-led e proporcional à evidência; não é uma busca por detalhe interno sem benefício demonstrável. O corpus deve crescer para incluir comerciais, homebrew, ports, conversões, traduções e hacks, cada qual identificado por SHA-256 e perfil. Consulte [estratégia de produto](docs/product/PRODUCT_AND_COMPATIBILITY_STRATEGY.md), [matriz de jogos](docs/testing/GAME_COMPATIBILITY_MATRIX.md) e [política de referências](docs/research/REFERENCE_EMULATOR_RESEARCH_POLICY.md). Essa estratégia não altera a sequência SMS → SG-1000 → sistemas futuros nem os gates R0–R5.

**Snapshot histórico de 25/11/2026 (anterior ao fechamento R3):** R0 APROVADO; R1 APROVADO em 24/11/2026 (v0.3.18, PR #1281); R2 APROVADO E MERGED em 25/11/2026 (256/256 Linux/Windows, mutation PASS, CI #10798, merge SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`); R3 EM ANDAMENTO — CI #11116 no HEAD `3955ddd9ed15d35dbd5bc4c6fabec7c1da0fa667`: 206/206 testes R3 e 256/256 R2 por OS; 351 pontos por OS; corpus canônico 119/1.483 e replayável 25/134, equivalência byte a byte Linux/Windows. W06 físico UNKNOWN; W07 relação B/C UNKNOWN. Este registro é histórico; o estado vigente está em [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md).

**Branch de trabalho:** `architecture/sun-v2-foundation`

**R0:** [parecer de fechamento](docs/temporal-core/R0_CLOSEOUT.md) · [Issue #1267](https://github.com/leonardo201800478/SUN/issues/1267)

---

## Plano operacional vigente — R5

**Estado de execução em 14/12/2026:** R0–R5 aprovados nos escopos dos closeouts; PR #1711 MERGED. A preparação da primeira fatia está registrada em `docs/production/PRODUCTION_WORKFLOW_20261214.md` e issue #1712. G0 IN PROGRESS; G1 NOT RUN; G2 BLOCKED/NOT RUN. N02 permanece limitada aos casos PSG/VDP testados. BUS-A01/A04 seguem NOT FIXED; operações dependentes permanecem `BlockUnresolved` até G2.

### 1. R3 — protótipos descartáveis

**Estado formal: APROVADO COM LIMITAÇÕES ACEITAS.** O closeout vigente está em [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md), vinculado ao snapshot main `96facb4635fd0b4a7f014df153633d1a9df88de1`. A auditoria externa rodada 3 permanece registrada como inconclusiva por falha de entrega, mas não é dependência ativa sob a política atual de inspeção externa por fase.

PRs #1634, #1636 e #1639 foram supersedidas pela #1642; preservar seus históricos e não retomar branches antigas sem inspeção de base, HEAD e dependências. A auditoria externa da rodada 3 está disposta em [R3_EXTERNAL_AUDIT_ROUND3_DISPOSITION_20261212.md](docs/temporal-core/R3_EXTERNAL_AUDIT_ROUND3_DISPOSITION_20261212.md); o brief atualizado usa o artifact exato do GitHub e acesso direto ao snapshot, em vez de anexos repetidos. Executar a sequência V1–V6/F-01–F-08 definida no plano pós-auditoria. Não incorporar conteúdo documental como se fosse evidência funcional.

Disposições e pendências vigentes — triagem pós-auditoria 11/12/2026:

1. **AUD-W05-01 — COMPLETE:** `schedule_microstep` mantém cobertura funcional separada R2→P-A e P-A→P-D; além disso, a admissão de microstep possui agora benchmark pareado P-A/P-D no C16 (seis profundidades, incluindo o limite ResourceExhausted). A medição é sintética e não estabelece relação física W07.
2. **AUD-W05-02 — COMPLETE:** testes separados validam a cadeia `0 → 1 → 2` em P-A/R2 e P-D/P-A. A terceira solicitação com limite 2 retorna `ResourceExhausted`, sem mutação/alteração da identidade do estado de entrada. Ambos rodam na suíte R3, fora do corpus W05.
3. **Descritores malformados — RESTRICTED / DISPOSED WITH LIMITS:** a cobertura diferencial é afirmada apenas para formas representáveis e testadas em P-A/P-D. Casos específicos de wrappers R2 sem projeção equivalente permanecem NOT COMPARABLE; não se declara paridade universal. Ver FUP-01 §13.4 e as exclusões justificadas.
4. **Corpus W05 — REGENERATED:** Windows x64, código/testes SHA `982d322be9c0295d6c69130481ae7c0e0c4e10d4`, CI [#48562742052](https://github.com/leonardo201800478/SUN/actions/runs/48562742052) SUCCESS. Sete testes, 87 fixtures, 116 cortes (33 diferenciais, 83 propriedades), `all_equal=true`, trace digest `0acbb725545a736be79498daa7da970419ac4645d4a4d6ecd678dd64e78efd3a`. SHA-256 JSON `5ee4bfae9bb923292f87e832bccc11ded324db2951f32adc41a831e7927fc00a`; ZIP `960e458012a5d9196fa57d47872fbe7ac3908688b7a2145c52009813408efb1f`. Sem runtime Linux novo.
5. **FUP-01 — PARTIAL:** matriz, relatório e closeout atualizados para separar cobertura direta, diferencial separada, exclusões deliberadas, limitações e evidência candidate-local. A suíte R3 Windows x64 executou 234 testes; change-impact, higiene documental, protótipos R3 e quality/unit meta-gate passaram. Jobs R2 full-suite, Rust, PowerShell, PSG, V1 isolation e workflow validation ficaram SKIPPED e não contam como PASS.
6. **Limites residuais:** FUP-01 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; C16 SYNTHETIC_EXPERIMENT. CPU-time SKIPPED por resolução grosseira; tracemalloc não mede churn total/native heap/RSS; nenhum resultado implica desempenho de runtime Rust, hardware SMS, frame pacing ou gameplay. NO CANDIDATE SELECTED.

**Critério de saída R3:** findings materiais resolvidos ou formalmente dispostos; corpus e proveniência reconciliados; testes pertinentes e CI aplicável vinculados aos SHAs exatos; limitações e UNKNOWNs explícitos; parecer de engenharia que permita decisão formal. R3 só muda de estado por closeout/decisão explícita, nunca por CI verde isolada. A conclusão pode manter **NO CANDIDATE SELECTED** se nenhum candidato demonstrar vantagem suficiente.

### 2. R4 — revisão adversarial e encerramento

**Estado formal: CLOSED — APPROVED WITH ACCEPTED LIMITATIONS (14/12/2026).** A aprovação decorre da decisão explícita do responsável e está registrada no [closeout R4](docs/temporal-core/R4_CLOSEOUT_CANDIDATE_20261213.md) e na [disposição N02](docs/temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md). PRs #1696–#1699 consolidaram evidências e documentação na `main`; consulte os closeouts para SHAs, workflows e proveniência exatos.

**Limite da aprovação N02:** PSG cobre a sequência diagnóstica 12T de volume-latch/DATA; VDP cobre cinco cenários de readback, com três cold starts por referência. O resultado 6/12 do ares v148 foi reconciliado como divergência de implementação de software no tratamento de DATA após volume-latch, não como prova de timing físico. Gearsystem e Mesen2 apresentaram 12/12 no mesmo diagnóstico. Isso não prova comportamento elétrico, não generaliza para todos os registradores/aliases e não fecha fases internas.

**Gaps transferidos para R5:** BUS-A01 e BUS-A04 foram reproduzidos e permanecem não corrigidos. BUS-A01 trata da ordenação/admissão de marcadores SAMPLE/COMMIT após snapshot/restore; BUS-A04 trata da repetição de transação terminal e da classificação de descritores conflitantes. Os critérios verificáveis estão na [matriz de precondições R5](docs/temporal-core/R4_R5_PRECONDITIONS_MATRIX_20261214.md). Operações e perfis dependentes permanecem em `BlockUnresolved`; a aprovação de R4 não os declara conformes.

R4-A..F e N02 foram encerrados somente nos escopos documentados, preservando W06/W07 UNKNOWN, snapshot candidate-local, observações sintéticas C16 e runtime/frame pacing NOT RUN quando aplicável. Não há seleção de candidato temporal nem autorização de produção decorrente da aprovação de R4.

**Critério de saída R4:** satisfeito por closeout e aceitação explícita das limitações. R4 não deve ser reaberta sem contraexemplo, regressão ou evidência material nova.

### 3. R5 — decisão arquitetural final

**Estado: R5 APROVADO E PUBLICADO NA MAIN. MODELO F SELECIONADO; EXECUÇÃO SERIAL INICIAL.**

R5 foi encerrado com a aprovação do responsável e publicação pela PR #1711. O Modelo F é a arquitetura semântica inicial e a primeira fatia será serial. O closeout registra, com evidências rastreáveis: representação e conversões; estrutura de agenda/dispatch; causalidade e simultaneidade; fronteiras de barramento e WAIT/TW; lifecycle de transações; snapshot/restore/replay; IRQ/NMI/acknowledge; interfaces entre CHRONOS, Z80, bus, VDP e PSG; tratamento de UNKNOWNs; e plano da primeira fatia SMS. Tipos concretos e estrutura física da agenda permanecem adiados.

**Precondições técnicas prioritárias:**
1. Corrigir BUS-A01 e BUS-A04 e validar no adapter antes de habilitar operações dependentes; ambos continuam NOT FIXED.
2. Validar a composição de snapshot/restore/replay antes de habilitar snapshot integral, incluindo identidade, cursor, registry, eventos e transações pendentes.
3. Consolidar WAIT/TW, cancelamento, SAMPLE/COMMIT exactly-once e efeitos irreversíveis.
4. Definir IRQ/NMI/acknowledge nos pontos de observação suportados pela evidência.
5. Delimitar mapa/decode de I/O SMS, ownership de barramento e integração PSG/VDP; manter operações sem evidência em `BlockUnresolved`.
6. Formalizar ADRs, interfaces e plano de validação; F está selecionado, mas propostas e protótipos históricos não se tornam evidência de runtime.

A baseline CHRONOS e ADRs anteriores são insumos de avaliação, não escolhas automaticamente vigentes. Não selecionar `MachineTime(u128)`, `BinaryHeap`, dispatcher, codificação temporal, fases físicas ou commit edges sem decisão sustentada. R2-B é derivado e não constitui segundo oracle independente.

**Critério de saída R5:** satisfeito pelo closeout aprovado e mergeado na PR #1711. A execução pós-R5 segue G0–G7; a aprovação não habilita operações ainda em `BlockUnresolved`.

**Regra de execução:** R5 foi publicado; seguir G0–G7 na issue #1712. A aprovação arquitetural autoriza apenas o início controlado; operações bloqueadas não são habilitadas. Alterações documentais/protótipos descartáveis não podem ser promovidos automaticamente a runtime.

### 4. Depois de R5 — execução da primeira fatia SMS

A ordem de implementação permanece a definida nas seções 4 e 5 deste roadmap: CHRONOS mínimo aprovado; integração Z80/bridge/barramento; mapa de memória, cartucho e I/O; VDP SMS e PSG SN76489; composição da `sms-machine`; snapshot/replay composto; validação de ROMs, determinismo, desempenho headless, frame pacing e áudio. A primeira fatia deve integrar os componentes, não criar protótipos de dispositivos isolados destinados a descarte.

F3 (expansão funcional), F4 (refinamento temporal seletivo), F5 (áudio/YM2413), F6 (hardening e experiência de jogo) e F7 (generalização SG-1000) permanecem posteriores e condicionadas aos gates de produto descritos neste roadmap.

### Regras de execução

- R1 e R2 estão concluídos e não devem ser reabertos sem defeito, contraexemplo ou evidência material nova.
- R3 e R4 estão encerrados conforme seus closeouts; R5 foi aprovado e publicado pela PR #1711. A preparação G0/G1 está autorizada; implementar e habilitar operações conforme G2–G7 e revisão técnica registrada/checks no SHA exato de cada PR de produção.
- Uma PR por fatia coerente, branch derivada da base correta, CI aplicável vinculada ao SHA exato e revisão antes do merge.
- Aplicar a [governança proporcional ao risco](docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md). Não repetir campanhas integrais sem mudança de contrato, contraexemplo, regressão ou risco material.
- `SKIPPED`, `NOT RUN`, `BLOCKED`, `NOT COMPARABLE` e `CANDIDATE-LOCAL` mantêm significados distintos; nenhum equivale automaticamente a `PASS`.
- Toda implementação deve ocorrer em branch/PR própria, com revisão técnica registrada e checks aplicáveis PASS no SHA exato. Por ser um projeto solo, não há exigência de review formal de terceiro; registrar findings, limitações e disposição da revisão. Protótipos descartáveis não podem ser promovidos para runtime.
- Sem datas-limite que incentivem aprovação prematura. O avanço depende de evidência e decisão, não do calendário.

---


## 1. Decisão de execução

O SUN V2 será construído por **fatias verticais pequenas e mensuráveis**, não por uma longa sequência de componentes isolados e tampouco por uma implementação monolítica de toda a máquina.

A proposta do usuário — CPU, VDP e áudio mínimos com base sólida, refinados progressivamente — é adotada com um ajuste importante:

> Os componentes serão mínimos em escopo funcional, mas nascerão integrados aos contratos temporais, de barramento, snapshot e observabilidade. Não serão protótipos atômicos que precisem ser reescritos quando a sincronização real começar.

A primeira fatia executável de produção deverá conter CPU Z80 mínima, barramento/memória/cartucho mínimos, VDP SMS mínimo e PSG SN76489 mínimo, todos sob a autoridade temporal CHRONOS Modelo F aprovada. A execução é serial. A publicação CHRONOS/Z80 (#1368) permanece uma fatia técnica histórica parcial e não equivale à máquina SMS integrada nem ao Gate G3.

O YM2413 entra depois que o caminho PSG, os contratos de áudio multi-fonte e as evidências específicas do perfil Japanese SMS estiverem definidos. Não será usado para atrasar a primeira fatia, mas sua integração futura será prevista desde o desenho do contrato de áudio.

## 2. O que muda em relação à V1

A V1 já contém muito conhecimento funcional aproveitável: semântica Z80, memória/cartucho, I/O, VDP SMS, PSG, mixer, resampler, runtime e testes. Isso reduz o risco de pesquisa e fornece referências comparativas. Não significa que seus componentes possam ser copiados como blocos prontos para o V2.

A diferença fundamental é a ordem de construção e o contrato de integração:

| Dimensão | V1 — conhecimento existente | V2 — direção |
|---|---|---|
| CPU | `Z80::step` continua atômico; a V1 também possui `Z80MicroSequencer` retomável, ativo em `SmsTemporalMachine`, mas com cobertura delimitada e não equivalente a precisão elétrica universal | Estado arquitetural e semântica correta desde o início; microsequência apenas nas operações temporalmente observáveis |
| Barramento | Handshake com request ID, WAIT acumulado e conclusão agendada; WAIT adicional é fixture, I/O/INT têm TW automáticos e WAIT físico não é amostrado pela máquina SMS V1 | Contrato explícito de transação, timestamp, observação, WAIT quando exigido por evidência e efeito exactly-once |
| VDP | SMS1 integrado ao Scheduler em scanline/span; 228 T-states/342 HPos, boundaries T13–T17 e HBlank seletivo; sem fetch por dot universal; SMS2 HBlank/raster-write não caracterizado | Núcleo funcional mínimo conectado a limites causais desde o primeiro protótipo; granularidade adicional só por evidência |
| PSG | Core digital integrado; divisor /16, fase e LFSR; período de tom <=1 tratado como nível alto; perfil PAL-M V1 usa clock NTSC em conflito com modelo MAME | Core isolável, avanço por tempo explícito, fase preservada e saída temporizada que permita comparar blocos |
| FM | Caminho opcional Japanese SMS, core/serviço serial e PCM de compatibilidade já existem; qualidade sonora não aprovada e C-Sync/DAC/placa ainda pendentes | Core separado e integração posterior, condicionada ao perfil físico, clock/fase, $F0–$F2, MO/RO e mixer |
| Scheduler | MachineTime u128, razões racionais, ordenação e snapshot do Scheduler existem; snapshot isolado não é save state completo da máquina; stress histórico precisa ser vinculado ao SHA executado | CHRONOS especificado/testado antes de virar dependência de todos os componentes |
| Validação | Testes por subsistema e integração acumulados em diferentes etapas | Modelo de referência independente, testes por componente e testes cruzados em cada fatia vertical |
| Performance | Otimizações sobre runtime integrado | Baseline desde a primeira fatia, atribuição de custo por componente e orçamento antes de adicionar mecanismos |

**O que não muda:** o conhecimento da V1 continua valioso. Testes, vetores, ROMs de diagnóstico, resultados reproduzíveis e documentação podem orientar o V2, desde que origem, licença, SHA e limitações sejam registrados. O código legado não será dependência nem será copiado sem análise e reimplementação independente.

## 3. Regras de construção

1. **Mínimo não significa improvisado.** Cada componente começa com um contrato estável e uma lista explícita de funcionalidades incluídas/excluídas.
2. **Integração na primeira fatia pós-R5.** Não deixar CPU, VDP e áudio isolados por meses depois da autorização de produção; conectá-los conforme os contratos e ADRs aprovados.
3. **Uma autoridade temporal.** Nenhum componente avança seu próprio relógio de máquina de forma independente.
4. **Precisão proporcional.** Modelar detalhe temporal quando ele altera gameplay, interação observável ou resultado de teste; manter o restante atômico quando seguro.
5. **Sem falsa completude.** “Compila”, “renderiza uma tela” e “emite áudio” não significam fidelidade temporal.
6. **Oráculos de emulação sob demanda.** BlastEm, ares, Gearsystem, Genesis Plus GX, PicoDrive e outras referências especializadas não serão executados como bateria rotineira nem tratados como verdade absoluta. Acioná-los quando houver impasse semântico/técnico, divergência difícil, bug ou incompatibilidade reproduzível em jogo; selecionar a implementação pertinente ao sistema/subsistema e registrar versão/commit e cenário. Divergências devem ser confrontadas com documentação, testes independentes e outras implementações quando necessário. Não há exigência de comparação com console físico.
7. **Sem hardware físico como pré-requisito.** O projeto não dispõe de consoles, instrumentos de captura ou orçamento para medições físicas. A validação usará documentação, testes reproduzíveis, emuladores de referência acionados seletivamente e capturas públicas de áudio/vídeo/imagem quando disponíveis. Essa limitação deve ser explícita; não alegar precisão elétrica ou física que não foi medida.
8. **Sem duplicação permanente.** Protótipos são descartáveis; cada componente terá uma única implementação ativa no V2 após aprovação.
9. **Medição desde cedo.** Cada fatia terá custo de CPU, memória, eventos, sincronizações, alocações, áudio e frame time medidos.
10. **Sem host no caminho causal.** Slint, WGPU, CPAL, VSync e o SO não comandam o tempo virtual.
11. **Sem expansão prematura.** SMS fecha primeiro; SG-1000 será o segundo piloto de generalização.

## 4. Roadmap por fases

### Fase 0 — inventário V1 e fechamento de evidências (R0)

**Status: concluída — 24/11/2026**

O gate R0 foi aprovado no escopo documental. O parecer completo está em [R0_CLOSEOUT.md](docs/temporal-core/R0_CLOSEOUT.md); a issue [#1267](https://github.com/leonardo201800478/SUN/issues/1267) foi encerrada.

Entregas:
- baseline V1 congelada em 207ccc4cebbc4f8c0aed45c68262eae963491689;
- inventário V1→V2 e matriz de evidências revisados;
- fontes primárias Z80, clocks, áudio e limites observáveis VDP documentados;
- comparação arquitetural com snapshots de MAME, Ares, Gearsystem, BlastEm e Genesis Plus GX;
- incertezas PAL-M, WAIT externo, fases elétricas, microtiming VDP e pipeline analógico classificadas como UNKNOWN/adiáveis por perfil;
- testes discriminantes definidos para R2 e para protótipos dependentes.

**Limites da aprovação:** R0 não certifica fidelidade física universal, não escolhe representação temporal nem estrutura de agenda e não autoriza código de produção.

**S0 da V1:** encerrado como não executado e fora dos gates. Não procurar ROM OutRun, executar/corrigir script, repetir medições ou criar benchmark substituto.

### Fase 1 — contratos temporais (R1)

**Status vigente: APROVADO — R1 v0.3.22.** O registro abaixo sobre v0.3.21/PR #1572 é histórico e não substitui o closeout vigente `docs/temporal-core/R1_V0_3_22_CLOSEOUT.md`.

O closeout vigente é R1 v0.3.22, com EXIT-01/02/03 aprovados e revisão complementar do objeto exato registrada. A versão v0.3.21/PR #1572 e o registro v0.3.18/PR #1281 são históricos. A baseline de implementação CHRONOS continua proposta para deliberação R5, sem substituir a autoridade normativa de R1.

Entregas:
- contratos verificáveis de monotonicidade, conversões, progresso local, H_d, watermark e avanço limitado;
- sincronização sob demanda e dependências causais;
- deadlines, simultaneidade, microsteps e UNKNOWN sem precedência inventada;
- transações retomáveis, amostragem/commit exactly-once e WAIT;
- IRQ/NMI/acknowledge, snapshot/restore, replay, erros e independência do host;
- classificação FACT/OBSERVATION/HYPOTHESIS/INFERENCE/UNKNOWN e rastreabilidade;
- revisão adversarial e critérios formais de saída.

**Registro histórico:** em 05/12/2026 o Gate R1 foi registrado como APROVADO sobre v0.3.21 (blob `052187cb417d51fd9c3a3b91541a66621f19156e`; merge `8315d78acb2105be9b02a005d5a2eebb12e2b81a`). Esse registro está supersedido pelo estado atual do projeto: R1 v0.3.21 é baseline contratual de trabalho, mas Gate R1 NÃO APROVADO; R2–R5 também não aprovados.

### Fase 2 — modelo de referência independente (R2)

**Status vigente: APROVADO — v0.3.22**, no escopo do oracle independente SMS-NTSC. Closeout [R2_CLOSEOUT_V0_3_22_20261209.md](docs/temporal-core/R2_CLOSEOUT_V0_3_22_20261209.md), base auditada `ddfb19b7688f45e47aaed84d0968a998b202c231`, CI #48209502800 e merge PR #1629 `fae7501cb2b56149211ad9f525e7b98f1ff09e41`. R2-B permanece derivado, não um segundo oracle. Consulte também [R2_TRACEABILITY.md](docs/temporal-core/R2_TRACEABILITY.md).

Entregas:
- oráculo simples e independente do algoritmo/representação candidata;
- propriedades executáveis de monotonicidade, conversão, chunk invariance, avanço seguro, causalidade, deadlines, transações, WAIT, IRQ/NMI, snapshot/restore e replay;
- cenários adversariais com seeds, perfil, entradas, primeira divergência e estado mínimo reproduzível;
- UNKNOWN físico preservado como indeterminação/restrição, nunca promovido a FACT.

**Gate R2 vigente:** APROVADO — v0.3.22, no escopo do oracle independente. A aprovação não declara R2-B como oracle independente nem equivalência integral de snapshot/replay.

### Fase 3 — protótipos temporais descartáveis (R3)

**Status formal: APROVADO COM LIMITAÇÕES ACEITAS.** O closeout R3 vigente permanece em [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md); FUP-01 PARTIAL, W06 UNKNOWN, W07 UNKNOWN/BLOCKED, W09 CANDIDATE-LOCAL e NO CANDIDATE SELECTED permanecem limites aceitos.

Entregas:
- comparar P-A, P-D e P-E sob semântica, cenários e cargas equivalentes;
- implementar P-F apenas se os modelos simples demonstrarem lacuna real;
- comparar custo de avanço, sincronização, deadlines, cancelamento, dispatch, microsteps, snapshot/restore, alocações e memória;
- medir p50/p95/p99 e pior caso em cargas esparsas/densas;
- descartar alternativas sem ganho demonstrável e registrar hipóteses falsificadas/sustentadas.

Protótipos R3 são descartáveis: não são a primeira fatia integrada, não viram código de produção e não autorizam integração permanente de CPU/VDP/PSG.

**Gate R3 vigente:** APROVADO COM LIMITAÇÕES ACEITAS conforme closeout `R3_CLOSEOUT.md`; preservar os limites residuais e não inferir aprovação de candidato temporal.

### Fase 4 — revisão adversarial e aprovação arquitetural (R4/R5)

- **R4 — APROVADO COM LIMITAÇÕES ACEITAS (14/12/2026):** closeout em [R4_CLOSEOUT_CANDIDATE_20261213.md](docs/temporal-core/R4_CLOSEOUT_CANDIDATE_20261213.md). N02 cobre somente o PSG 12T e cinco fixtures VDP. BUS-A01/A04 permanecem gaps reproduzidos e não corrigidos; operações dependentes ficam `BlockUnresolved` conforme a matriz R5.
- **R5 — APROVADO E PUBLICADO:** F e execução serial da primeira fatia foram aceitos. Closeout em [R5_CLOSEOUT_20261214.md](docs/temporal-core/R5_CLOSEOUT_20261214.md); execução segue G0–G7 e gates por operação.

**Gate R5 vigente:** APROVADO PELO RESPONSÁVEL E PUBLICADO. A habilitação de cada operação continua condicionada aos gates pós-R5.

### Fase 5 — primeira fatia vertical mínima de produção (pós-R5)

**Snapshot histórico supersedido — 07/12/2026:** naquele momento a preparação estava em andamento, G0 IN PROGRESS e G2 BLOCKED/NOT RUN até correção BUS-A01/A04. O estado operacional vigente em 17/12/2026 está no cabeçalho deste documento e em `WORK_STATE.md`: G0 PASS, G1 DEFERRED, G2 PARTIAL/OPEN e G3 em andamento sem runtime SMS executável.

A primeira fatia completa será pequena, mas conterá os quatro elementos conectados:

| Elemento | Escopo mínimo inicial | O que fica fora inicialmente |
|---|---|---|
| CPU Z80 | Registradores essenciais, fetch/decode/execute de um subconjunto documentado, flags e duração nominal correta; bus requests explícitos nas operações que precisam ser observadas | Cobertura ampla de opcodes/prefixos não necessários ao cenário inicial; fases internas sem consumidor |
| Barramento/memória | ROM de teste, RAM mínima, mapa de memória e I/O essencial; transações com timestamp e conclusão exactly-once | Catálogo amplo de mappers, periféricos e wait states sem evidência |
| VDP SMS | Perfil SMS1 inicial, VRAM/CRAM, registradores/portas essenciais, raster mínimo, frame determinístico e IRQs requeridas pelo cenário | Todos os modos legados, revisões de ASIC, fetch por dot e quirks sem teste discriminante |
| PSG SN76489 | Tone/noise, latch/data writes, divisores, atenuação, clock/fase e saída digital determinística | Modelagem analógica de placa, filtros complexos e FM |
| Máquina SMS mínima | Integra CPU, barramento, VDP, PSG e CHRONOS; ROM sintética/homebrew de teste; input reproduzível | Launcher completo, biblioteca e recursos de produto |

A seleção de instruções Z80 deve ser dirigida pelos cenários de teste da fatia. O subconjunto é uma etapa de desenvolvimento, não uma promessa de compatibilidade de jogos. A semântica adicionada deve ser correta; não criar instruções falsas ou placeholders silenciosos.

**Gate F2:** a máquina executa uma sequência reproduzível; CPU lê/escreve memória e portas; VDP produz frame esperado; IRQ/entrada seguem o contrato; PSG produz sequência digital determinística; trace e snapshot identificam o estado de cada componente.

### Fase 6 — expansão funcional orientada por compatibilidade (F3, após F2)

**Prioridade: alta, após a primeira fatia passar.**

Ordem:
1. expandir cobertura Z80 e prefixos conforme matriz semântica e ROMs alvo;
2. expandir mapa de memória, cartucho e mappers exigidos pelos jogos selecionados;
3. completar registradores, modos e comportamentos funcionais do VDP;
4. expandir portas, controles e periféricos com impacto em jogos;
5. fechar regressões de cada ampliação antes de iniciar a próxima.

A expansão será guiada por uma matriz de compatibilidade e não por contagem de features. A cobertura CPU e a fidelidade temporal serão acompanhadas como eixos diferentes.

**Gate F3:** jogos de referência executam sem falhas funcionais conhecidas atribuíveis às funcionalidades implementadas; cada lacuna restante está documentada e priorizada.

### Fase 7 — refinamento temporal seletivo (F4)

**Prioridade: máxima para fidelidade, após base funcional estável.**

- transformar operações de barramento que exigirem em microsequências retomáveis;
- manter WAIT no contrato genérico, mas ativar apenas fontes comprovadas; não inventar WAIT interno de VDP/PSG SMS. Investigar WAIT externo do cartridge port e manter PSG discreta SG-1000/SC-3000 em perfil separado;
- refinar H/V counter, raster, IRQ, latches, acesso a VRAM/CRAM e efeitos mid-scanline onde jogos/testes observarem;
- revisar alinhamento de CPU, VDP e PSG em NTSC/PAL;
- introduzir deadlines seletivos somente para eventos autônomos necessários;
- comparar execução em blocos com traces de referência e cenários discriminantes.

**Gate F4:** cada refinamento tem evidência, teste antes/depois e custo atribuído; nenhuma precisão adicional entra apenas por simetria ou estética arquitetural.

### Fase 8 — áudio completo e YM2413 (F5)

**Prioridade: alta, mas posterior ao caminho PSG estável.**

1. validar SN76489 por vetores, clocks, fase, chunking e comparação PCM/eventos;
2. definir o contrato de áudio multi-fonte e o alinhamento comum de timestamps;
3. implementar o core YM2413 puro em Rust como componente isolado;
4. validar registradores, latch, temporização de escrita, slots, operadores, envelopes, modulação, feedback, presets e rhythm;
5. integrar apenas no perfil Japanese SMS com evidência de placa e clock;
6. fechar $F0/$F1/$F2, C-Sync, mute/roteamento e saídas MO/RO;
7. testar mixer, headroom, conversão de taxa, snapshot/restore e replay.

**Gate F5:** PSG e FM não alteram o clock da máquina; mute não pausa síntese sem evidência; mistura e restore são determinísticos; regressões de vídeo/CPU permanecem PASS.

### Fase 9 — hardening, performance e experiência de jogo (F6)

**Prioridade: obrigatória antes de declarar SMS estável.**

- testes longos, overflow e estado pendente;
- save state/restore e replay diferencial;
- catálogo de ROMs de diagnóstico e jogos reais;
- benchmark headless com e sem YM2413;
- profiling de alocações e hot paths;
- 60 FPS estáveis na apresentação, medidos separadamente de throughput headless;
- input-to-photon ponta a ponta;
- áudio sem underruns recorrentes e sem filas excessivas;
- validação Windows x64 com Slint 1.18, WGPU 30/Vulkan e CPAL 0.18.2;
- revisão adversarial e documentação de suporte/limites.

**Gate F6:** fidelidade, desempenho, restore/replay, host e experiência real aprovados no mesmo SHA candidato.

### Fase 10 — generalização e segunda máquina (F7)

Somente após SMS estável:
- testar primitivas temporais com SG-1000;
- separar requisitos genéricos dos específicos do SMS;
- medir o custo de adaptação e alterações no CHRONOS;
- rejeitar abstrações que só existam para antecipar um console ainda não validado.

## 5. Ordem prática de implementação após R5

A política de validação e auto-revisão SOLO, validação sem hardware físico e uso seletivo de emuladores de referência está em [VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md). O objetivo futuro de compatibilidade inclui homebrew, ports, conversões e hacks recentes, com atenção especial à atividade atual de Mega Drive e 32X. Isso não altera a sequência de gates nem antecipa o desenvolvimento desses sistemas: SMS continua primeiro, seguido do SG-1000 após estabilização.

R5 / Modelo F foi publicado na `main` pela PR #1711 (merge SHA `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`), com revisão estática independente e checks aplicáveis registrados no HEAD da PR. O trabalho ativo segue a sequência G0–G7 da issue #1712: concluir baseline/rollback/toolchain em G0, fixar o manifesto local de gameplay em G1 e corrigir BUS-A01/A04 no adapter Rust em G2 antes de habilitar operações dependentes. Cada PR de produção exige revisão técnica final registrada e checks aplicáveis PASS no HEAD exato; não habilitar operações `BlockUnresolved`.

Após R5, seguir a ordem operacional da baseline CHRONOS aprovada e dos ADRs:

1. implementar a agenda seletiva, dispatcher/lifecycle e coordenação CHRONOS mínimos, sem eventos por T-state;
2. completar a integração Z80 + bridge + bus com avanço limitado e transações retomáveis;
3. integrar mapa de memória, cartucho e roteador de I/O SMS, preservando explicitamente os endereços/fronteiras ainda UNKNOWN;
4. conectar VDP SMS e PSG SN76489 ao mesmo tempo virtual, com amostragem/commit apenas em fronteiras aprovadas;
5. compor `sms-machine` e expor somente a API coarse-grained (`load_rom`, `reset`, `start`, `pause`, `stop`, `step_frame`);
6. implementar snapshot/replay composto quando os estados reais da máquina e das transações estiverem integrados;
7. validar ROMs diagnósticas/jogos e medir headless, frame pacing e áudio separadamente.

As tarefas podem ser paralelizadas apenas depois de R5 congelar interfaces e contratos. Cada PR deve ser pequena, integrada e validada. Não inferir comportamento para portas ou commit edges UNKNOWN; deixar a capacidade correspondente explicitamente bloqueada até evidência suficiente.

## 6. Política de uso da V1

### Pode ser reutilizado como conhecimento e evidência auxiliar
- documentação de hardware e auditorias;
- listas de casos de teste e ROMs de diagnóstico;
- vetores de referência com proveniência e licença verificadas;
- comportamento funcional observado em jogos;
- benchmarks e metodologias, se revalidados;
- resultados de comparação, sempre vinculados ao SHA original.

### Não será reutilizado automaticamente
- implementação de CPU, VDP, PSG, Scheduler ou barramento;
- estruturas de dados ou APIs;
- decisões temporais sem nova análise;
- testes que apenas confirmem a própria implementação V1;
- resultados de CI antigos como evidência do V2.

Cada componente V2 terá implementação independente e testes próprios. Quando a V1 divergir de documentação, teste independente ou evidência física, a divergência será investigada, não copiada.

## 7. Métricas obrigatórias desde a primeira fatia

| Métrica | Uso |
|---|---|
| Tempo de CPU por frame/instrução | Custo por componente |
| Custo do CHRONOS por avanço e evento | Overhead temporal |
| Eventos e sincronizações por frame | Complexidade operacional |
| Alocações no hot path | Estabilidade de performance |
| Memória de estado e agenda | Custo de snapshot e execução |
| p50/p95/p99 e pior caso | Jitter e cauda de latência |
| Hash de frame e estado | Determinismo/regressão |
| Hash ou comparação de sequência PCM/eventos | Continuidade de áudio |
| Frames/s headless | Throughput sem host |
| Frame pacing de apresentação | Experiência real a 60 FPS |
| Input-to-photon | Latência ponta a ponta |
| Divergências por ROM/caso | Progresso de compatibilidade |

Não estabelecer limites numéricos de overhead sem baseline. Uma regressão abaixo da meta interrompe novas features até o gargalo ser medido e corrigido.

## 8. Gates e governança

Nenhuma etapa é concluída somente por compilação.

- Mudança de CPU: testes semânticos, barramento e integração CPU/máquina.
- Mudança de VDP: testes de vídeo/raster e integração CPU/VDP.
- Mudança de áudio: testes de chip/DSP e integração de áudio.
- Mudança temporal: invariantes, simultaneidade, determinismo e restore/replay.
- Mudança de host: validação da integração exposta sem contaminar o core.
- Mudança documental: revisão de links, consistência e escopo; não executar testes de código sem motivo.

Toda decisão estrutural deve ter ADR. Protótipos de pesquisa podem ser descartados. R1–R5 estão concluídos nos escopos aprovados. A implementação pós-R5 segue G0–G7; cada PR de produção exige review e checks aplicáveis PASS no SHA exato.

## 9. Estado inicial e próxima ação

> **Registros históricos:** os addenda de execução e closeouts a seguir registram decisões da sequência anterior. Qualquer referência neles a R4/R5 aprovados ou não aprovados descreve somente o estado da data indicada e não substitui o estado atual do cabeçalho e do closeout R5.

Estado atual:
- SUN V2 é a única linha ativa na raiz do repositório; V1 permanece isolado em `legacy/v1/`.
- R0, R1 v0.3.22 e R2 v0.3.22 APROVADOS; R3 APROVADO COM LIMITAÇÕES ACEITAS.
- **R4 APROVADO COM LIMITAÇÕES ACEITAS** por decisão registrada em 14/12/2026. N02 limitada aos casos testados; BUS-A01/A04 seguem confirmados e não corrigidos, com critérios de fechamento na [matriz R5](docs/temporal-core/R4_R5_PRECONDITIONS_MATRIX_20261214.md).
- **R5: F e execução serial inicial aprovados e publicados** pela PR #1711 (merge SHA `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`). Operações em `BlockUnresolved` continuam sem habilitação.

**Próxima ação vigente (15/12/2026):** concluir G0 no clone Windows até main `ece8cc1ea43cdef8602fd980f53865e2d9c49cee`; concluir G1 pelo manifesto Draft #1722, fixando perfil efetivo, referência, inputs por frame, checkpoints e operation map. Depois, criar branch nova de implementação a partir do main vigente. BUS-A01/A04 continuam NOT FIXED e devem ser corrigidos/validados em G2 antes de habilitar operações dependentes. Hardware físico não é critério de validação.


## Addendum de status — PR #1353 publicada em main (30/11/2026)

A PR #1353 foi mesclada com autorização explícita do responsável. O merge commit é `b4a3659a98cfd7efdae27e0f68591fca34f2fc40`; o HEAD de conteúdo revisado e validado pela CI pré-merge é `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`. CI #46420151895: SUCCESS nos gates R2/R3, corpora, hygiene, change-impact e quality aplicáveis. Jobs de runtime/hardware SKIPPED/NOT RUN não contam como PASS.

A revisão Gemini disponível avaliou o HEAD da PR `d2425744`, com veredito CONDITIONAL. Ela não foi executada contra o merge commit publicado e não substitui a revisão obrigatória do ZIP completo do SHA exato em `main`. O relatório identificou W05/FUP-01 PARTIAL, W06 UNKNOWN, W07 UNKNOWN/BLOCKED e ADV-R4-03 parcialmente mitigado. O relatório também não continha diff bruto integral nem logs JSON completos de CI.

**Próxima ação histórica (30/11/2026; supersedida em 14/12/2026):** obter/revisar o ZIP completo do merge SHA `b4a3659a98cfd7efdae27e0f68591fca34f2fc40` com Gemini; triagem e registro dos findings; aceitação explícita das disposições R4; somente então emitir closeout R4 e iniciar R5. Até lá: R4 NOT APPROVED; R5 BLOCKED; nenhuma implementação de produção CHRONOS/V2.


### Addendum — aceite formal do parecer Gemini (30/11/2026)

O responsável aceitou formalmente, com limites, as disposições R4-010/C, R4-011 e R4-012. O aceite e o manifesto de proveniência de CI/diff estão registrados em [R4_ADVERSARIAL_REVIEW.md](docs/temporal-core/R4_ADVERSARIAL_REVIEW.md).

O parecer Gemini é CONDITIONAL; não aprova R4/R5 nem seleciona candidato. W05/FUP-01 permanece PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; snapshots P-D/P-E permanecem candidate-local e não satisfazem R1 C11 isoladamente. Hardware, runtime Rust e frame pacing permanecem NOT VALIDATED.

**Estado histórico supersedido:** R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS; R5 foi posteriormente CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS pela decisão de 30/11/2026 e publicado pela PR #1364.


---

## Decisão de closeout R4 — 30/11/2026

O responsável encerrou R4 como **APPROVED WITH ACCEPTED LIMITATIONS** e R5 como **APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS**. Os addenda históricos abaixo permanecem como trilha de auditoria; os estados vigentes são os registrados no cabeçalho deste roadmap e no closeout R5.

**R5:** CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS. ADR-0004/0005 aceitos; PR #1364 merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`.


---

## R5 — proposta de decisão (registro histórico supersedido pelo closeout R5 abaixo)

A deliberação R5 foi iniciada após o closeout formal de R4. O dossiê e os ADRs propostos estão em:

- [R5_ARCHITECTURE_DECISION_DOSSIER.md](docs/temporal-core/R5_ARCHITECTURE_DECISION_DOSSIER.md)
- [ADR-0004 — CHRONOS híbrido mínimo](docs/decisions/ADR-0004-chronos-minimal-hybrid.md)
- [ADR-0005 — política de tempo exato](docs/decisions/ADR-0005-exact-time-representation.md)

**Recomendação em deliberação:** híbrido mínimo como arquitetura-alvo conceitual: avanço limitado, sincronização sob demanda e deadlines seletivos; caminho causal serial inicialmente; ownership de estado nos dispositivos.

**Limitações não ocultadas:** P-F não foi prototipado/medido; representação numérica concreta e estrutura da agenda continuam abertas; W05 permanece PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; snapshots P-D/P-E candidate-local; nenhum candidato de implementação selecionado.

**Estado histórico supersedido:** R5 foi aprovado em 30/11/2026 e publicado pela PR #1364. Ver registro vigente no início deste documento e seção de execução pós-R5.

## Registro de implementação pós-R5 — 01/12/2026

- **R5:** aprovado e publicado pela PR #1364; merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`.
- **Primeira fatia técnica CHRONOS/Z80:** publicada pela PR #1368; merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`.
- **CI da PR #1368:** run #46552335496 no HEAD `97a87c2c67935b7c12fca75fc104720013c060fc`; Rust workspace regression, Rust quality, workflow validation, R2 independente Linux, R2 Python Windows, change impact e higiene documental PASS. VDP/PSG/YM2413, R3, frame pacing, desktop e Z80 focused legado SKIPPED.
- **Não concluído:** máquina SMS integrada, F2, compatibilidade de ROMs, precisão elétrica, frame pacing e benchmark de produção.
- **Próximo marco:** coordenador temporal e integração SMS com mapa/memória/cartucho, snapshot composto, VDP SMS1 e PSG SN76489. Não iniciar SG-1000, YM2413 ou otimizações sem gates próprios.

## Registro de consolidação GitHub — estado final

- #1364 MERGED (R5); #1368 MERGED (CHRONOS/Z80); #1369 MERGED (documentação).
- #1366 e #1367 CLOSED por consolidação em #1368, com histórico preservado.
- #1334 CLOSED por consolidação; os casos específicos S8 CANCELLED são cobertos pela política S8 atual na main.
- #1362 e #1363 CLOSED como DEFERRED; branches e conteúdos de GUI/assets e CLI foram preservados para avaliação futura.
- Todas as PRs auditadas foram fechadas ou merged; nenhuma PR permanece aberta. Não foram apagadas branches nem reescrito histórico.


## Implementação CHRONOS — fundação do coordenador

A primeira fatia do coordenador foi iniciada no crate independente `sun-chronos-coordinator`. Ela seleciona o menor limite entre alvo, horizonte seguro, deadline, fronteira externa e limite causal, preservando empates sem atribuir precedência. Também valida monotonicidade, limite concedido e a distinção normativa entre `Reached(T)` e `StoppedAt(T)`.

**Limite desta fatia:** não há agenda física, dispatch, cancelamento/substituição, microsteps, coordenação efetiva de participantes, avanço da CPU, snapshot composto ou integração da máquina SMS. A escolha da agenda continua aberta e exige benchmark Rust direcionado. F2 permanece NOT RUN/BLOCKED.

A conformidade da fundação do coordenador com a interseção R2-A/R2-T04 foi validada pela PR #1372; ela não cobre lifecycle de deadlines, clock conversion, WAIT, IRQ/NMI, snapshots, replay ou performance. A validação de `Reached(T)` também precisa rejeitar qualquer obrigação pendente que empate o endpoint, sem confundir isso com o horizonte seguro inclusivo isolado. Após esta correção, a próxima fatia é integrar a concessão de avanço CHRONOS às transações retomáveis do Z80/adapter; em seguida, implementar mapa/memória/cartucho e snapshot composto. VDP SMS1 e PSG devem entrar na mesma primeira máquina vertical; F2 só poderá ser avaliado após todos os quatro elementos estarem conectados e testados.


## Z80-IO-001 — validated candidate (2026-12-03)

- **Branch:** `feat/sun-v2-z80-io-001`; PR #1504 MERGED.
- **Validated HEAD:** `abf6a3a608d9a41b13dec0fef648d65e58f03eb0`.
- **CI:** [#47154789440](https://github.com/leonardo201800478/SUN/actions/runs/47154789440) SUCCESS — Windows x64 Rust format, Clippy, workspace tests and Release build; V1 isolation, PowerShell tooling, documentation hygiene and quality/unit regression PASS.
- **Scope:** only `IN A,(n)` and `OUT (n),A`; no SMS I/O decoder, VDP/PSG connection, full Z80 claim or composite machine snapshot. R2/R3 jobs SKIPPED because this change does not modify those reference/prototype suites.
- **Evidence boundary:** IN data sample uses the R1-bounded `IoReadT3Inference`; OUT accepts only a peripheral-owned `DeviceSpecific` plan at the supported T3 grant boundary. SMS VDP commit edge remains UNKNOWN and blocked.
- **Merge SHA:** `2b7c348975796e1054ee56ba64f7befe57550a39`.
- **Next:** investigate the SMS I/O decoder and device-specific commit edges without enabling VDP writes by assumption.


## SMS-IO-001 — I/O decode evidence (2026-12-03)

- **Issue:** [#1506](https://github.com/leonardo201800478/SUN/issues/1506).
- **Current baseline:** Z80-IO-001 merged; `sun-sms-vdp` remains device-state-only, not connected to Z80 I/O.
- **Canonical ports (FACT, Sega Mark III Software Reference Manual Rev. 1):** `$3E` memory enables, `$3F` joystick control, `$7E/$7F` gun/counter inputs and PSG output at `$7F`, `$BE` VDP data, `$BF` VDP command/status, `$DC/$DD` controller inputs.
- **Mirror model (OBSERVATION):** A7/A6/A0 decode and high-byte-insensitive I/O are reported by Charles MacDonald notes and SMS Power's 315-5216 thread. The 2000 mirror post transposes the A0 even/odd function labels, while its parenthetical `$BD/$BE` examples align with the canonical even=data/odd=control mapping. The model is regression-tested, not physically measured.
- **Electrical status:** `known_mask=0xE0` describes semantic flags, not a drive mask. D4-D0 electrical ownership, pull-ups/keepers and bus resolution remain UNKNOWN.
- **Timing:** 16/29 T-state access intervals are throughput constraints, not proof of the 315-5124 write-acceptance edge. VDP OUT remains BLOCKED until device-specific evidence exists.
- **Next:** resolve 315-5216 profile/board differences, `$3E/$3F` and FM overlap; specify bus drive/hold evidence; measure or establish the VDP write edge. No production decoder, VDP write integration, PSG/FM work or snapshot composition is authorized by this research note.


### Publication record — PR #1507

- **Status:** MERGED.
- **Merge SHA:** `4fb9e4ae70dc3625f7fe8a9955b131e095bf3ca4`.
- **Validated HEAD:** `31dec2e075eed3f9c573d4ad9c58168c4aee6542`.
- **CI:** [#47170367467](https://github.com/leonardo201800478/SUN/actions/runs/47170367467) SUCCESS — Windows x64 fmt, Clippy, workspace tests, Release build, V1 isolation, PowerShell tooling, documentation hygiene and quality/unit regression PASS. R2/R3/workflow validation SKIPPED.
- **Scope:** evidence ledger, exhaustive VDP port-mirror regression, and semantic rename to `STATUS_KNOWN_MASK`; no runtime decoder behavior change or physical bus claim.



## SMS-PSG-001 — SMS1 PSG digital-core contract

Issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509) tracks the evidence and contract required before a V2 PSG implementation. The provisional ledger is [PSG_SMS1_001.md](docs/sms/PSG_SMS1_001.md). The documentation milestone was published by [PR #1510](https://github.com/leonardo201800478/SUN/pull/1510), merge SHA `634a39559fc6620a7825f874e7c618fb608d8dd3`; validated PR HEAD `1679cdc9968cfb722d65f64b16c26c5a4f26e716`; CI [#47189834634](https://github.com/leonardo201800478/SUN/actions/runs/47189834634) SUCCESS.

The first V2 PSG increment must be a pure digital state core with fixed-size state, integer clock/divider phase, deterministic chunk-invariant advancement, and no host clock, CPAL, PCM queue, floating-point DSP or analog filter in its hot path. The chip core must not decide I/O write timing; the device owner supplies an evidenced commit boundary.

The attached audio proposal is not treated as a hardware authority. In particular, its period-0 ultrasonic-toggle interpretation conflicts with SMS Power's documented constant-high behavior for period 0/1 and the V1 comparison implementation. Its unipolar output, amplitude constants, 35 Hz/12 kHz/7.5 kHz filters and tanh clipping remain unverified hypotheses. Tone-2-derived noise phase, reset phase, PSG write acceptance edge, PAL/PAL-M clocks and board-specific analog response remain open.

V1's `native/sn76489` is a comparison source only; do not copy it or introduce a path dependency. The SG-1000 discrete PSG remains a distinct profile. No production PSG core, analog stage, CPAL integration or gameplay validation is claimed by this research increment.



## SMS-PSG-002 — evidence vectors and noise-clock discrepancy

The follow-up evidence update is tracked by issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509). [PSG_SMS1_REFERENCE_VECTORS.md](docs/sms/PSG_SMS1_REFERENCE_VECTORS.md) records model-derived LFSR state/output vectors and the clock-source discrepancy between the Mark III manual's Clock/2, Clock/4, Clock/8 labels and the SMS Power counter model's derived input-clock/512, /1024, /2048 rates.

The vectors are generated from the published SMS Power transition convention (seed 0x8000, right shift, taps 0x0009, post-transition bit-0 output). They are test fixtures for that convention, not independent hardware golden vectors. SMS Power's history reports an SMS1 noise sample by Charles MacDonald matching SMS2/GG/Genesis, but the raw capture, acquisition method and phase alignment are not supplied.

SMS Power also states that tone register writes update immediately per byte, so the intermediate 10-bit value after a latch byte is observable in its documented model. This still does not identify the integrated PSG's physical write-acceptance edge.

No runtime implementation is authorized by this research. Tone-2-derived noise phase, reset/divider phase, clock-node reconciliation and I/O write acceptance remain open; issue #1509 remains OPEN.



## SMS-PSG-002 publication closeout

The evidence-vector follow-up was merged by [PR #1512](https://github.com/leonardo201800478/SUN/pull/1512), merge SHA `f43af38213499c1890b0b35806cef579a573cb45`, validated PR HEAD `35f6a9a9f3b09193baee96b061f93152ecb43840`. CI [#47198953793](https://github.com/leonardo201800478/SUN/actions/runs/47198953793) completed successfully: Windows x64 format, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, documentation hygiene, change-impact classification and aggregate quality/unit regression PASS. R2/R3/workflow validation were SKIPPED, not PASS.

The published [PSG_SMS1_REFERENCE_VECTORS.md](docs/sms/PSG_SMS1_REFERENCE_VECTORS.md) contains model-derived LFSR vectors, the SMS Power report of SMS1 noise sampling, immediate per-byte tone-register update semantics, and the unresolved clock naming discrepancy between the Mark III software manual and the reverse-engineering counter model. The vectors are not hardware captures.

Issue #1509 remains OPEN. Tone-2 phase, reset/divider phase, physical clock-node/rate reconciliation and PSG write acceptance remain unresolved. No production PSG core or I/O integration is authorized by this documentation milestone.



### SMS-PSG-002 publication record

PR #1512 published the SMS1 PSG derived reference vectors and clock-source discrepancy ledger (merge SHA `f43af38213499c1890b0b35806cef579a573cb45`, CI #47198953793 SUCCESS). PR #1513 recorded that closeout (merge SHA `dbc1c10f84e04b84984dbb676d3e263a7b78aef5`, CI #47199254267 SUCCESS). Both CI runs passed the applicable Windows x64, PowerShell, V1-isolation, documentation and quality checks; R2/R3/workflow validation were skipped.

Issue #1509 remains OPEN. The reference vectors are algorithm-derived, not hardware captures. Tone-2 noise phase, reset/divider phase, clock-node reconciliation and the PSG write-acceptance edge remain UNKNOWN. No production PSG implementation or port integration is implied.



## SMS-PSG-003 — primeira fatia do núcleo digital SMS1 PSG

O primeiro crate de PSG V2 está em desenvolvimento na branch `feat/sun-v2-sms1-psg-digital-core`, baseado na main após PR #1514 (`97662c75ba44fd741488cc8a737ee4c202ec64a2`). O package `sun-sms-psg` foi adicionado ao workspace e sua fronteira está descrita em [PSG_SMS1_CORE_001.md](docs/sms/PSG_SMS1_CORE_001.md).

A fatia implementa o estado digital SMS1: latch/data, três tone periods, quatro attenuation registers, divisor /16 com fase inteira, counters, fixed-noise counter model SMS Power, LFSR e snapshot explícito. Não há clock independente; o chamador fornece ciclos inteiros de entrada.

As incertezas são políticas explícitas no snapshot: reload/preserve de tone counter em escrita, reload/preserve do noise divider em escrita e Tone-2 noise bloqueado por padrão. O modelo Tone-2 independente é opt-in e não afirma phase-lock. A discrepância do clock de ruído e o commit edge do port $7F permanecem UNKNOWN.

Esta etapa não inclui integração CHRONOS, decoder I/O, mixer, PCM, DSP, CPAL ou gameplay. Issue #1509 permanece OPEN; a próxima etapa depende de revisão adversarial e CI do crate.



## SMS-PSG-003 — closeout do núcleo digital SMS1 PSG

A primeira fatia do núcleo digital foi integrada pela [PR #1515](https://github.com/leonardo201800478/SUN/pull/1515), merge SHA `7353c09012d7e0a16498fa718a0a337628418bff`, validada no HEAD `c16f30041f257463d49d74a2c4482a9819eee215`. CI [#47201032543](https://github.com/leonardo201800478/SUN/actions/runs/47201032543) passou: Rustfmt, Clippy, testes do workspace, Release build, PowerShell tooling, isolamento V1, documentação, change-impact e quality/unit regression. O temporal microbench [#47201032765](https://github.com/leonardo201800478/SUN/actions/runs/47201032765) também concluiu com sucesso, mas não é benchmark de PSG. R2/R3/workflow validation foram SKIPPED.

O crate `sun-sms-psg` oferece estado digital SMS1, protocolo latch/data, counters, /16 phase, fixed-noise observation model, LFSR e snapshot/restore explícito. Não possui clock independente e ainda não está integrado ao CHRONOS/máquina.

Issue #1509 permanece OPEN. Tone-2 noise é bloqueado por padrão; políticas de escrita de counters continuam explícitas; a discrepância de clock e o commit edge de $7F continuam UNKNOWN. Sem mixer/PCM/DSP/CPAL, I/O decoder, hardware ou gameplay validation. Próxima etapa: revisão adversarial do core e planejamento de integração temporal.



## SMS-PSG-004 — revisão adversarial da API

A revisão [PSG_SMS1_CORE_REVIEW_001.md](docs/sms/PSG_SMS1_CORE_REVIEW_001.md) avalia o núcleo contra R1 v0.3.18 e R5. Resultado: **PASS WITH LIMITATIONS**, exclusivamente para o estado digital local do dispositivo. Não autoriza integração CHRONOS/máquina, decoder I/O, snapshot integral ou áudio.

Foram adicionados testes de round-trip de snapshot com continuação determinística, overflow aritmético atômico e bloqueio de Tone-2 period 0/1. O crate passa a ter 18 testes. O avanço continua dependendo de ciclos fornecidos pelo owner temporal e deve respeitar o horizonte seguro R1.

A integração ainda depende da seleção baseada em evidência das políticas de escrita, do clock ratio/phase do perfil, do commit edge do port $7F e do fechamento/isolamento das incertezas de Tone-2 noise e clock de ruído.



## SMS-PSG-004 publication closeout

A revisão adversarial foi publicada e integrada pela [PR #1517](https://github.com/leonardo201800478/SUN/pull/1517), merge SHA `acff39859deba7b3028bac2ea7c3bf543df08460`, validated HEAD `5cafdc4b55117d7be49493f96cde5b034f86be86`. CI [#47201990340](https://github.com/leonardo201800478/SUN/actions/runs/47201990340) passou: Rustfmt, Clippy, testes do workspace, Release build, PowerShell, isolamento V1, documentação e quality/unit regression PASS. R2/R3/workflow validation foram SKIPPED.

O resultado é PASS WITH LIMITATIONS para o estado digital local. O crate possui 19 testes unitários, incluindo continuação determinística após snapshot, overflow aritmético atômico, bloqueio de Tone-2 period 0/1 e preservação do countdown após tone write.

Próxima etapa: selecionar a frequência regional e fase racional do perfil, e definir o commit edge do port $7F antes da integração CHRONOS/máquina. Issue #1509 permanece OPEN.



## SMS-PSG-005 — domínio de clock e semântica de tone write

A pesquisa atualiza [AUDIO_CLOCK_RESEARCH.md](docs/temporal-core/AUDIO_CLOCK_RESEARCH.md) e o contrato do core PSG. SMS Power [Clock Rate](https://www.smspower.org/Development/ClockRate) afirma que o clock de sistema é compartilhado por CPU, PSG e demais dispositivos. Isso sustenta a OBSERVATION de que o Z80 e o PSG integrado usam o mesmo domínio de entrada; o PSG aplica internamente /16. A frequência regional exata continua dependente do perfil NTSC/PAL/PAL-M e das incertezas já registradas.

O tópico SMS Power [SN76489 timing](https://www.smspower.org/forums/13337-SN76489Timing) contém resposta de Maxim (qualificada “from memory”) de que o contador de tom continua até zero e então recarrega do último valor escrito. Isso torna `PreserveCurrentCounter` a escolha de modelo mais bem sustentada para SMS1, sem promovê-la a medição física.

Foi adicionado teste para o countdown preservado após escrita; o crate possui 19 testes. O write-acceptance edge do port $7F, reset/phase do noise divider e Tone-2 noise continuam abertos. Sem integração CHRONOS/I/O nesta etapa.


## SMS-PSG-006 — write-select e latch edge do PSG

A nova evidência está em [PSG_SMS1_WRITE_ACCEPTANCE_001.md](docs/sms/PSG_SMS1_WRITE_ACCEPTANCE_001.md). SMS Power [Bus Signals](https://www.smspower.org/Development/BusSignals) publica uma equação ativa-baixa de PSG write baseada em /IORQ, /WR e A7/A6/A0; pela convenção declarada, assumindo bits A7/A6/A0 brutos do Z80, a equação seleciona A7=1/A6=0/A0=0, classe $BE (VDP data), não $7E. A versão anterior omitiu A7/A6; a interpretação foi corrigida pela PR #1521. Isso conflita ainda mais com o port PSG $7F dos manuais e com a documentação SN76489 que reporta aliases em $40-$7F.

A documentação TI SN76489AN de chip discreto (CE/WE/READY, ~32 clocks) não é transferida para o PSG integrado Sega. A nota “immediate latch/no wait” do manual Game Gear é apenas comparação de outro perfil. O edge interno de aceitação, pulse width, setup/hold e espelhamento efetivo do SMS1 permanecem UNKNOWN.

Sem alteração runtime ou decoder. Port $7F permanece desconectado até a discrepância ser resolvida com evidência de board/trace.


### Correction — Bus Signals equation interpretation

The literal active-low interpretation of `#(psg write) = #IOREQ + !A7 + A6 + A0 + #WR`, assuming raw Z80 address bits, selects A7=1/A6=0/A0=0, i.e. the `$BE` VDP-data class. An earlier draft called it `$7E` by considering only A0; that was incorrect. The source's A7/A6/A0 polarity remains ambiguous and the equation still conflicts with the documented PSG $7F/$40-$7F write descriptions. No production decode is inferred.


O closeout de SMS-PSG-006 foi publicado por [PR #1520](https://github.com/leonardo201800478/SUN/pull/1520), merge SHA `e13b3b040171aacc115b7fb811a4a0068835e6bf`, CI #47203701127 SUCCESS. A correção da interpretação literal da equação foi publicada por [PR #1521](https://github.com/leonardo201800478/SUN/pull/1521), merge SHA `d4ea09fa6a7b790f55eb82196997d474239a0975`, CI #47204318797 SUCCESS. O resultado permanece UNKNOWN para o latch edge interno; nenhuma integração de I/O foi feita.


## Atualização de autoridade — PR #1569 integrada e Sprint S1 (05/12/2026)

A PR [#1569](https://github.com/leonardo201800478/SUN/pull/1569) foi squash-merged na `main` com autorização explícita do responsável. Merge SHA: `038604d2925cc832d04cff47fe0af1077e2a1114`; HEAD validado da PR: `92b78506d4cd2656d4839f07c3a7e68c446edd01`; workflow SUN V2 CI #47514196899: SUCCESS, incluindo o status obrigatório `Rust quality and unit regression`. A integração publica `CHRONOS_IMPLEMENTATION_BASELINE.md` como proposta técnica para R5; não altera o status dos gates.

**Registro histórico supersedido:** a Sprint S1 foi definida como uma Sprint de referência de 10 dias úteis para fechar R1–R5 sequencialmente. Esse calendário e essa sequência operacional foram substituídos pelo plano vigente R3 → R4 → R5, pois R1 e R2 já estão aprovados. A primeira entrega de produção continua condicionada à aprovação explícita de R5. A baseline CHRONOS não aprova por si só `MachineTime(u128)`, BinaryHeap, dispatcher, snapshot composto ou qualquer comportamento físico; essas escolhas devem constar da decisão R5. Não iniciar código de produção antes dessa decisão.

### Atualização S1 — correção e revalidação do executor R2-B (07/12/2026)

A campanha de mutação R2-B foi corrigida para executar somente os testes-alvo fully-qualified declarados por cada mutante, mantendo o classificador estrito. A CI #47830273489 no SHA `09fd9d1554e6b01cb2fe80ceab02da37bd0783f8` terminou SUCCESS: R2 378/378 e 57/57 mutantes KILLED; R2-B 401/401 e 23/23 KILLED; P_d/H_d PASS; zero falhas/erros; worktree CLEAN. Rust, PowerShell, isolamento V1, change-impact e agregador PASS. PSG, R3, workflow validation e docs hygiene SKIPPED. PR #1578 foi incorporada apenas à branch da PR #1575 (merge SHA `d9eb58fc7fc8b74ab955e8043e795828aee12294`). **R2 permanece BLOCKED / NÃO APROVADO** até revisão adversarial independente, closeout e aprovação explícita; R3–R5 e código de produção seguem bloqueados.

### Publicação da candidata R2 para auditoria independente (07/12/2026)

A candidata de referência R2 e o executor R2-B foram publicados na `main` pela PR [#1580](https://github.com/leonardo201800478/SUN/pull/1580), merge SHA `ff187dd4b59b93593282bd7698078c4faf8df3ea`. A publicação inclui o brief `verification/r2_reference/ANTIGRAVITY_AUDIT_BRIEF.md` para revisão adversarial independente no Antigravity/VS Code.

A CI pós-merge [#47833816043](https://github.com/leonardo201800478/SUN/actions/runs/47833816043) terminou SUCCESS no próprio merge SHA: R2 378/378 testes e 57/57 mutantes KILLED; R2-B 401/401 testes e 23/23 mutantes KILLED; P_d/H_d PASS; Windows Rust fmt/Clippy/testes/build Release, PowerShell, isolamento V1, change-impact, higiene documental e agregador PASS. PSG, R3 e workflow validation SKIPPED.

**Disposição:** publicação concluída; auditoria Antigravity independente ainda NÃO EXECUTADA. R2 permanece BLOCKED / NÃO APROVADO até revisão adversarial, closeout e aprovação explícita. R3–R5 e produção CHRONOS/V2 continuam bloqueados.


## R2 correction cycle — 07/12/2026

A auditoria operacional posterior à publicação #1580 abriu correções para R2-AUD-001–007. Todas as seis PRs funcionais #1582–#1587 foram integradas após CI PASS; AUD-002 (#1583) passou em 397/397 testes e 58/58 mutantes KILLED. AUD-008 (#1588) reconcilia os documentos e aguarda CI final. R2 continua BLOCKED / NÃO APROVADO até auditoria independente, closeout e aprovação explícita. Não iniciar R3 nem produção CHRONOS/V2.


## Integração transversal — RetroAchievements

**Requisito de produto registrado em 08/12/2026:** RetroAchievements deve ser suportado por todas as máquinas Sega do SUN, começando pelo SMS e generalizado conforme cada máquina for estabilizada. A preparação arquitetural ocorre desde já; a implementação funcional deve entrar tão cedo quanto viável, sem comprometer a estabilização do SMS nem os gates temporais.

Escopo inclui serviço comum de conta/autenticação/sessão, runtime de avaliação, adaptadores por máquina, identificação de jogos/conjuntos, conquistas/progresso/desbloqueios, leaderboards e Rich Presence quando suportados, HUD em jogo, notificações, configurações, estado Casual/Hardcore e conformidade com as regras oficiais vigentes.

- Especificação: [RETROACHIEVEMENTS.md](docs/integrations/RETROACHIEVEMENTS.md).
- Acompanhamento: [Issue #1619](https://github.com/leonardo201800478/SUN/issues/1619).
- O runtime RA não controla o tempo virtual nem altera o hardware; CHRONOS permanece autoridade temporal.
- A SRAM funcional da V1 é preservada; não será reimplementada neste escopo.
- Snapshot/Save State/Rewind exigem política explícita de elegibilidade e persistência do estado RA.
- **Slint:** login, conta e configurações RA serão integrados ao host desktop Slint. O HUD em jogo será composto com a imagem do emulador via pipeline WGPU; Slint 1.18.x oferece renderizadores WGPU para textura, mas o caminho de composição deve ser prototipado e medido.
- **Menu de jogo:** HUD próprio do SUN, com painéis opacos, fontes pixel art, ícones e abas; direcional navega, botão Menu abre/fecha, Confirmar/Voltar executam ações e L/R alternam abas. Cada aba oferece rolagem vertical e conteúdo com overflow horizontal navegável. O jogo permanece em fullscreen. **Abrir o HUD pausa integralmente a emulação**: CPU/dispositivos/CHRONOS param, frame de jogo congela, áudio é silenciado/limpo e input de gameplay é bloqueado; apenas a UI permanece ativa. Retomar continua do mesmo estado. A compatibilidade dessa pausa com Hardcore deve ser verificada nas regras oficiais vigentes.
- Preparação documental e contratos podem ocorrer antes de R5; produção CHRONOS/V2 depende da aprovação e dos gates de publicação/checks vigentes.


## Addendum histórico — aprovação limitada de R4 e abertura de R5 (14/12/2026)

Na data deste addendum, o responsável orientou: “correções feitas, finalize a R4 alterando dados se necessário for via Pr e tenha liberdade de publicação na Main, habilite a ultima fase R5 para fechar o projeto e iniciar a programação em si”. Naquele momento, a decisão foi registrada como **R4 APROVADO COM LIMITAÇÕES ACEITAS** e **R5 IN PROGRESS — NÃO APROVADO**. O estado atual consta no cabeçalho e no closeout R5 vigente.

A aprovação limitada cobre a disposição N02 no escopo exato do diagnóstico PSG 12T e dos cinco fixtures VDP. Não abrange as operações/perfis UNKNOWN, estado ativo de flags VDP, read-ahead exaustivo, edges físicos, runtime Rust, integração da máquina ou desempenho. BUS-A01/A04 continuam reproduzidos e não corrigidos; a matriz R5 registra os bloqueios `BlockUnresolved` e testes de aceitação.

Naquele momento, R5 podia avançar em arquitetura, ADRs, interfaces e plano de validação, enquanto produção permanecia bloqueada até o closeout e a aprovação formal. Esse status foi supersedido. A main-base daquela revisão documental era `4eb1c6ffa0a1e99ca3aeb0975477550bd3009436`; a CI final daquela etapa deveria ser vinculada ao HEAD da PR #1697.


## Registro histórico — A08-5/A08-6 e G3 (16/12/2026; supersedido em 18/12/2026)

Naquele snapshot de 16/12/2026, A08-5/A08-6 permaneciam DEFERRED e não bloqueavam preparação de componentes que não publicassem W. A08-5 foi posteriormente aceita e implementada na PR #1850; A08-6 foi integrada posteriormente na PR #1907; A08-7 permanece DEFERRED. A08-5 exige decisão de encoding canônico e projeção completa das obrigações de deadline relevantes; A08-6 exige A08-5, closures reais de owners e publicação serial atômica. W de produção não existe; registry SMS de produção vazio; issue #1445 OPEN; BUS-A06/G5 independente.

R4/N02 já aceitou somente cinco fixtures VDP readback/control e a sequência PSG 12T volume-latch/DATA. Esses resultados não provam edge física nem autorizam operações fora do escopo. Antes de conectar I/O VDP/PSG, fechar a lacuna de provenance no `CommitPlan` (`DeviceSpecific(u16)` sem binding a operação/dispositivo/profile/evidência). A proposta está em [BUS-A07_DEVICE_IO_COMMIT_AUTHORIZATION_DESIGN_20261216.md](docs/temporal-core/BUS_A07_DEVICE_IO_COMMIT_AUTHORIZATION_DESIGN_20261216.md).

G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 sem máquina SMS composta; G4–G7 NOT RUN. Próximo incremento: revisar o contrato tipado e só então implementar em PR de código separada. Nenhuma ROM/gameplay antes de runtime SMS executável; não inferir clocks/ratios/fases/epochs/edges; UNKNOWN continua `BlockUnresolved`.


## Reconciliação pós-PR #1775 — fronteira G1/G3 (16/12/2026)

PR #1775 foi integrada por squash: PR HEAD `59de43621f6b3bacbf944b3c6010d6fec4a64eb9`, merge SHA `a6940d4e6f8f874f7eba630a2471071409bfca99`. CI PR #14629 / run `49897313459` concluiu SUCCESS no HEAD exato: classificação V2, higiene documental, pacote R3 exact-source e quality/unit Windows x64 passaram; jobs condicionais SKIPPED não são PASS. O CI pós-merge ainda não foi observado no merge SHA.

**Interpretação normativa:** G1 é a validação ROM/gameplay e permanece DEFERRED até existir runtime SMS funcional/executável. G1 não bloqueia a implementação da primeira fatia G3. Até o runtime existir, limitar validação a testes unitários, integração entre subsistemas e fixtures sintéticas; não executar ROMs, gameplay ou capturas externas.

**Próxima fatia G3:** composição `sun-sms-machine` com contexto ativo imutável e generation, integrando serialmente os crates existentes. G2 permanece PARTIAL/OPEN; nenhum registro de produção nem write VDP/PSG é liberado; UNKNOWN continua `BlockUnresolved`. G4–G7 permanecem NOT RUN. SG-1000 somente após estabilização SMS.


## Atualização operacional — BUS-A07 e contexto SMS (17/12/2026)

A ADR `ADR_BUS_A07_ACTIVE_CONTEXT_AUTHORITY.md` foi aceita pelo responsável e integrada pela PR #1793 (merge SHA `5489cec7abb0e5e76dda0e3a0d78ed734c2ff420`). Alternativa C: `sun-device-contracts` é autoridade única da admissão I/O; CHRONOS permanece autoridade temporal; `sun-sms-machine` medeia a resolução a partir do contexto ativo. A PR #1792 foi fechada como supersedida, sem merge.

PR #1794 implementa a primeira unidade contextual: software model separado do hardware físico; capability vinculada a owner/generation; alocador monotônico de generation por linhagem; validação de owner/generation no bus-core; testes sintéticos para mismatches e fail-closed. A PR #1794 foi MERGED em `008d05f97e0582dff84cb5329dc7371fbe156c17`; checks aplicáveis no HEAD da PR e CI pós-merge #49942457339 PASS. R4 bus probes #49942249053 PASS. Jobs SKIPPED não foram contabilizados como PASS.

**Gates vigentes:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento (composition root existe, runtime SMS ainda não executável); G4–G7 NOT RUN. Registry BUS-A07 de produção vazio; `IoRead`/`IoWrite` continuam `BlockUnresolved`. PSG N02 permanece test-only; VDP separado. Não executar ROM/gameplay/capturas externas até existir runtime SMS executável. Não inferir hardware revision, edges, clocks, ratios, fases, epochs ou microtiming. SG-1000 somente após estabilização SMS.


---

# SMS V2 — Roadmap de execução vertical (adendo operacional 17/12/2026)

**Escopo:** primeira máquina de produção SUN V2: Sega Master System. Este adendo organiza a sequência de engenharia após a aprovação R5/Modelo F e após a integração da PR #1823. Ele supersede qualquer sequência histórica que trate a conclusão isolada de todo o Z80 como pré-condição para iniciar VDP, PSG ou a composição SMS.

## 1. Decisão de arquitetura e desenvolvimento

- **Modelo de execução:** manter Modelo F e execução serial. CHRONOS é a única autoridade temporal; CPU, barramento, memória, VDP e PSG nunca avançam relógio por conta própria.
- **Estratégia de desenvolvimento:** completar o Z80 por famílias de instruções e contratos, mas integrar cada fatia à máquina SMS assim que houver uma fronteira demonstrável. Não criar um projeto de CPU isolado que bloqueie os demais subsistemas.
- **Ordem de produção:** uma PR funcional por vez, branch própria baseada no `main` atual, revisão e checks aplicáveis PASS no HEAD exato. `SKIPPED` não é `PASS`.
- **Precisão:** não inferir clocks, ratios, fases, edges, WAIT/TW, reset values ou microtiming ausentes. Preservar `BlockUnresolved` e estados `UNKNOWN`.
- **Evidência:** cada regra deve ser rotulada `FACT`, `OBSERVATION`, `HYPOTHESIS` ou `UNKNOWN`, com origem, perfil, revisão e escopo.
- **Produto:** priorizar runtime jogável e determinístico. A meta de 60 FPS só passa a ser critério após existir workload integrado mensurável; otimização vem depois da correção funcional.
- **Fora da primeira fatia:** YM2413/FM, SG-1000, Mega Drive, RetroAchievements e otimizações especulativas.

## 2. Baseline técnico observado

PR #1823 foi integrada em `fe4f962cc06b2fca1e9356f4c11857863b271215`. No workflow pós-merge #50077305154, os jobs de classificação V2, regressão Windows Rust workspace, isolamento V1, PowerShell tooling e quality/unit regression concluíram SUCCESS. Os jobs condicionais SKIPPED não foram contabilizados como PASS.

A árvore já contém:
- `sun-sms-machine` como composition root com contexto imutável, owner/generation e stepping serial por T-state;
- bridge Z80–CHRONOS, adapter e ledger transacional;
- leitura de opcode e memória via `SmsMemory`, WAIT explícito e escrita limitada à RAM de sistema habilitada;
- cores device-local de VDP e PSG com APIs e testes próprios;
- capability opaca `IoReadAuthorization` propagada por `device-contracts`, `bus-core`, adapter e bridge, com preflight antes de avanço temporal.

Limites que continuam bloqueando uma máquina executável:
- o Z80 implementa um subconjunto explícito de instruções; opcodes não suportados faultam;
- estado arquitetural Z80 ainda não é completo (incluindo F/AF, bancos alternativos, IX/IY e estado de interrupções);
- ainda não existe runtime capaz de executar jogos: há fetch/leitura de memória no stepping, mas a CPU suporta apenas um subconjunto explícito; mapper writes, I/O de produção e operações VDP/PSG continuam bloqueados;
- o registry de produção para autorizações I/O permanece vazio; `IoRead` e `IoWrite` sem capability exata permanecem `BlockUnresolved`;
- VDP não possui clock raster autônomo nem avança por deadlines gerados internamente. PSG recebe input-clock advancement na composição SMS como relação de software explícita/parcial; isso não caracteriza um clock físico universal nem produz PCM. Nenhum ratio/fase VDP deve ser escolhido por conveniência;
- snapshot/replay composto, diferencial de gameplay, performance integrada e host lifecycle ainda não foram aprovados.

A PR #1823 fecha a propagação estrutural da capability de leitura, **não** a semântica de leitura dos dispositivos nem a autorização de qualquer operação de produção.

## 3. Sequência de entregas

### SMS-R0 — Reconciliar baseline e contratos (documentação / gate contínuo)
- Atualizar README, PROJECT_INSTRUCTIONS, ROADMAP e WORK_STATE com os SHAs/PRs integrados após o último closeout documental.
- Manter #1712 como índice G0–G7; não duplicar gates em novas issues.
- Reconciliar PRs/issues ainda abertas com a matriz de operações realmente necessária ao primeiro runtime.
- Aceite: documentação aponta para o mesmo baseline e não contém status contraditórios. Nenhuma permissão de hardware é ampliada por esta etapa.

### Z80-ARCH-001 — Estado arquitetural e snapshot da CPU
- Modelar F/AF, registradores alternativos AF'/BC'/DE'/HL', IX/IY, I/R, IFF1/IFF2, IM, HALT, EI inhibition/delay e estados de IRQ/NMI.
- Distinguir estado definido por RESET, estado não especificado pelo hardware e valor determinístico escolhido pelo perfil SUN. Não preencher UNKNOWN com zero por conveniência.
- Tornar snapshots completos para o estado efetivamente modelado, versionados e validados atomicamente no restore.
- Preservar a microsequência pendente: M1, refresh, memória, I/O, WAIT/TW, receipts e identidade da transação.
- WZ/MEMPTR, Q e outros estados internos só entram quando houver evidência e necessidade demonstradas; caso contrário ficam explicitamente fora do contrato/UNKNOWN.
- Aceite: testes de round-trip e restore em cada fase suspensível, rejeição de snapshots inconsistentes sem mutação e nenhuma alteração de timing/opcode behavior nesta PR.

### Z80-EXEC-BASE — Caminho executável de CPU, em incrementos pequenos
Implementar em sequência, sem saltar famílias e com matriz de cobertura por opcode:
1. ALU de 8 bits e flags: ADD/ADC/SUB/SBC/AND/XOR/OR/CP; INC/DEC; lógica de half-carry, overflow e carry.
2. Operações de 16 bits e flags correspondentes: ADD HL,rr; ADC/SBC HL,rr e incrementos/decrementos de pares.
3. Fluxo de controle: JP/JR/DJNZ, condições, CALL/RET/RST.
4. Pilha e transferências: PUSH/POP, EX/EXX, LD SP,HL, operações indiretas e absolute load/store restantes.
5. CB: rotações, shifts, BIT/RES/SET, incluindo variantes (HL).
6. ED: I/O, aritmética de 16 bits, transferências e blocos; aliases e encodings sem efeito tratados conforme evidência.
7. DD/FD e DDCB/FDCB: IX/IY e deslocamentos indexados.
- Cada grupo deve manter microsequência retomável, ciclos de barramento, WAIT e snapshots em qualquer fronteira permitida.
- Não implementar um decoder monolítico que esconda ciclos; decompor semanticamente sem fragmentar prematuramente em novos crates.
- Aceite por grupo: matriz explícita de opcodes suportados/não suportados, testes de flags e estados, testes temporais por ciclo, snapshots intermediários e diferenciais contra referências pinadas quando comparáveis.
- A ordem interna poderá ser ajustada somente por evidência do workload; não declarar cobertura total antes de cobrir os encodings documentados.

### SMS-MEM-002 — Caminho de memória e cartucho
- Conectar leituras ROM/cartucho e mapeamento efetivo ao stepping da máquina.
- Integrar writes de mapper, memory control e SRAM apenas quando identidade de hardware, mapper, endereço, boundary, efeito e reversibilidade estiverem definidos.
- Preservar as janelas RAM/ROM e o comportamento de mapeadores já testados em `sun-sms-memory`.
- Aceite: testes de integração CPU–bus–memory para cada operação liberada; endereço/valor/boundary/WAIT determinísticos; operação não caracterizada continua bloqueada antes de mutação.

### SMS-IRQ-001 — Interrupções e fronteiras de instrução
- Integrar o estado arquitetural de IRQ/NMI ao Z80 e ao contrato de acknowledge do barramento.
- Implementar HALT, DI/EI, EI delay e modos de interrupção em etapas verificáveis.
- Conectar fontes VDP somente após a fronteira temporal e a disposição por perfil estarem caracterizadas.
- Não inferir vetor, prioridade, latência ou edge de interrupção a partir de uma implementação de referência isolada.
- Aceite: testes de aceitação, acknowledge, WAIT, cancelamento/bloqueio e retomada com ordem causal preservada.

### SMS-IO-001 — Autorizações operation-local de I/O
- Revisar independentemente a proposta documental #1802 antes de qualquer alteração de máscara PSG.
- Autorizar somente operações com identidade física/software, perfil, endereço completo, payload, boundary, efeito, disposição elétrica e evidência compatíveis.
- PSG N02 é o único candidato inicial com evidência de software já aceita no escopo limitado; não generalizar aliases, portas, payloads ou timing.
- Para VDP, separar data read/write, control write, status read e demais operações. Bits semanticamente conhecidos não equivalem a drive mask elétrica.
- `PartialDriveUnresolved`, hardware UNKNOWN e `IoReadT3Inference` fora de um contrato aprovado permanecem bloqueados.
- Aceite: registry de produção continua vazio até aprovação explícita de cada registro; testes provam autorização exata e rejeição pré-grant de mismatch.

### SMS-TIME-001 — Composição temporal de VDP e PSG
- Integrar VDP e PSG como participantes de CHRONOS, sem clocks locais autônomos.
- Definir domínios, razões, fases, deadlines e boundaries somente a partir de fontes aceitas para o perfil SMS selecionado.
- Avançar estado de VDP/PSG em ordem serial e causal, preservando eventos simultâneos sem precedência inventada.
- Separar a geração de áudio do host: CPAL não determina o tempo virtual.
- Aceite: testes de chunk-invariance, replay temporal, frame/scanline boundaries, IRQ e sequência PCM; qualquer domínio sem ratio/fase comprovados permanece não habilitado.

### SMS-VS-01 — Primeiro runtime SMS executável
- Compor CPU, CHRONOS, bus, memória/cartucho, VDP, PSG, interrupções e entrada em um único ciclo de máquina.
- Fornecer configuração explícita de perfil, hardware, reset/initial state e clock domains; não presumir BIOS, variante de placa ou valores de power-on.
- Executar inicialmente fixtures sintéticas e programas pequenos versionados como fonte, nunca ROM/BIOS proprietária.
- O runtime deve iniciar, avançar frames, receber input, produzir framebuffer e áudio e parar/reiniciar sem alterar o tempo virtual.
- Aceite: execução determinística repetível, traces causais, nenhum `BlockUnresolved` no cenário sintético aprovado e bloqueios explícitos fora dele. Isso fecha a condição para iniciar G1 com ROM local; não fecha G1 automaticamente.

### G1 — Manifesto Kenseiden (somente após runtime executável)
- Reabrir o manifesto #1722 quando o runtime SMS conseguir executar software.
- Fixar ROM local por tamanho/hash, perfil e hardware efetivo owner-confirmed, estado inicial, inputs por frame, checkpoints e captura de referências.
- Criar operation map a partir da execução observada; classificar cada requisito FACT/OBSERVATION/HYPOTHESIS/UNKNOWN.
- ROM/BIOS não entram no Git. Não antecipar campanha de gameplay enquanto não houver runtime executável.

### G4 — Diferencial de compatibilidade
- Comparar apenas operações e cenários efetivamente exercitados, com referências, versões/commits, executáveis, perfil, estado inicial e inputs pinados.
- Não usar maioria de emuladores como prova; divergências ficam registradas.
- Preservar UNKNOWN quando o comportamento não for observável no software ou nas fontes aceitas.

### G5 — Snapshot e replay composto
- Compor CPU/microsequência, bus/transactions/receipts, WAIT/TW, IRQ/NMI, VDP, PSG, CHRONOS deadlines/watermarks e input cursor.
- Restore atômico; comparar execução contínua com snapshot/restore/replay em múltiplas fronteiras.
- Até aprovação, não anunciar save state, rewind ou replay integral como suportados.

### G6 — Performance integrada
- Medir workload determinístico no mesmo SHA, perfil e ambiente; registrar p50/p95/p99, throughput, alocações, memória e custos por subsistema.
- Separar headless throughput, frame pacing, renderização, input-to-photon e underruns/overruns de áudio.
- Meta de 60 FPS só é declarada após medição integrada. Otimizações exigem baseline A/B e equivalência funcional/temporal.

### G7 — Host e release
- Slint/WGPU/CPAL/SDL3 permanecem host; não executam instruções nem controlam ciclos.
- Validar start/pause/stop/reset/load_rom/step_frame, input, áudio/vídeo, rollback e release.
- O host nunca altera o tempo virtual; lifecycle e erro precisam ser determinísticos e observáveis.

## 4. Ordem operacional imediata — 21/12/2026

O estado vigente é o registrado em [OPERATIONAL_STATE_20261221.md](OPERATIONAL_STATE_20261221.md). Esta sequência substitui a ordem histórica anterior. Executar serialmente, sem PRs funcionais concorrentes.

1. **SMS firmware — catálogo de 12 hashes de referência concluído, mais M404 prototype:** os treze registros de identidade, fingerprints publicados e reconhecimento size+SHA-256 independente de nome/extensão estão implementados com fixtures sintéticas. Nenhum teste real de boot foi executado ou exigido nesta etapa porque o runtime SMS ainda não executa ROMs. Manter BIOS convencional, firmware com jogo interno e firmware dedicado Store Display como categorias distintas; não inferir mapeamento de hardware a partir do hash.
2. **SMS-MEM-002 — caminho de leitura — integrado em PR #1954:** teste de `sun-sms-machine` executa `LD A,(nn)` pelo stepping Z80/CHRONOS e cobre a região fixa `0000–03FF` e os três slots `0400–3FFF`, `4000–7FFF`, `8000–BFFF`, com ROM sintética de 256 KiB e bancos iniciais explícitos `[5, 7, 9]`. PR HEAD `8dcecdca8148718679464f170a354f5d9a197488`, CI pré-merge #50836936642 SUCCESS; merge SHA `1575bd16118a9fd7e814f677a8241f120de74c54`, CI pós-merge #50837447345 SUCCESS. O diff adiciona somente fixture/testes, não muda comportamento de produção. Valida apenas o contrato de software; não estabelece reset físico, mapper write ou compatibilidade de jogo.
3. **Z80-ARCH-001 — preservação de estado:** PR #1956 integrada com carriers opcionais WZ/MEMPTR, Q e previous-Q; snapshot v14, `None = UNKNOWN`, sem semântica por opcode. Isso fecha somente a representação/preservação desses campos, não a execução Z80 completa. HALT/EI/DI e aceitação/acknowledge INT/NMI permanecem separados; reset físico e transições WZ/Q por opcode continuam UNKNOWN. A matriz sintética atual não seleciona a próxima família de instruções.
4. **SMS-MEM-002 — efeitos de escrita e boot mapping:** manter mapper/cartridge writes, memory-control, SRAM e BIOS mapping em `BlockUnresolved` até identity/profile, mapper/revisão, endereço, boundary, efeito e reversibilidade estarem aceitos. Não generalizar o Sega mapper para Codemasters ou outros mapeadores. A execução firmware-first e os caminhos com/sem cartucho só podem ser integrados após o contrato de perfil/reset e a evidência de visibilidade/precedência por variante.
5. **SMS-TIME-001:** continuar a investigação documental de phase/epoch/reset do VDP e ordenação causal. Não criar raster clock, HPos ou microtiming presumido.
6. **Áudio/FM:** definir o contrato YM2413/FM e validar fontes antes de criar crate ou integrar o chip. Separar fatos digitais do PSG de hipóteses sobre estágio analógico.
7. **SMS-VS-01:** compor runtime sintético executável somente quando memória, IRQ, I/O, VDP e PSG tiverem contratos aceitos e testes por subsistema. G1/gameplay só após runtime executável.

R5 / Modelo F permanece aprovado; CHRONOS é a autoridade temporal única; execução serial; preservar `BlockUnresolved` e UNKNOWNs; SMS antes de SG-1000; nunca versionar ROM/BIOS. A meta de 60 FPS não autoriza alterar semântica temporal.

## 5. Gate de conclusão por PR

Toda PR funcional deve:
- declarar objetivo, operações afetadas, evidências e UNKNOWNs;
- listar opcode/boundary/operation coverage e casos negativos;
- preservar atomicidade, receipts, WAIT/TW, identidade owner/generation e retomada;
- incluir testes unitários, integração do subsistema e testes temporais pertinentes;
- executar fmt, Clippy `-D warnings`, testes/doctests e Release Windows x64 aplicáveis;
- executar `git diff --check`;
- registrar SHA exato da PR e status de cada job; SKIPPED permanece SKIPPED;
- não incluir ROM/BIOS, dumps proprietários ou artefatos não redistribuíveis.

**Estado de gates após PR #1954:** G0 PASS; G1 DEFERRED até runtime executável; G2 PARTIAL/OPEN (read path ROM/cartucho coberto por teste integrado; mapper writes, memory-control, SRAM e produção I/O permanecem bloqueados); G3 composição existente, ainda sem runtime SMS executável; VDP sem clock raster autônomo e PSG com input-clock advancement parcial de software; G4–G7 NOT RUN. SG-1000 continua condicionado à estabilização SMS.


## 6. Sprint S01 — resultado da auditoria de execução (21/12/2026)

O snapshot operacional desta execução está em [OPERATIONAL_STATE_20261221.md](OPERATIONAL_STATE_20261221.md), e a evidência diferencial VDP está em [SMS-TIME-001 counter source crosswalk](docs/temporal-core/SMS_TIME_001_COUNTER_SOURCE_CROSSWALK_20261221.md).

- **S01-0:** PR #1958 HOLD por branch benchmark divergente/dependência tile-row cache fora de main; PR #1963 integrada para publicar o required status; PR #1959 deve ser revalidada no novo HEAD antes do merge; PR #1961 HOLD por falta de workload/contrato DI/EI. Não houve merge de PR de produção nesta execução.
- **S01-1:** G1 DEFERRED até runtime SMS executável. A etapa de manifesto Kenseiden permanece subordinada a essa condição; não criar campanha/manifesto nem versionar ROM/BIOS antes do runtime.
- **S01-2:** ares v148 está pinado por source commit e executable SHA-256 verificado; Gearsystem 3.9.28 está pinado por source tag. O crosswalk encontrou HCounter table equivalence após transformação de coordenadas, divergência PAL-224 VCounter em 0x100–0x102 e divergência de TH latch conforme direction/region. O protocolo sintético runtime ainda não foi executado; phase/epoch/reset e IRQ timing permanecem UNKNOWN.
- **S01-3:** PSG device-local é parcial; Tone-2 noise default BlockUnresolved, write-interaction/reset phase e hardware behavior permanecem UNKNOWN. O N02 de 12T só autoriza o fixture documentado.
- **S01-4:** I/O production registry vazio; bus drive masks/ownership UNKNOWN; identidade física M4J 0/9; mapper writes, memory-control, SRAM e BIOS mapping BlockUnresolved.
- **S01-5:** nenhuma unidade de produção selecionada. Sem workload G1 executável e sem contratos aceitos de I/O/memória/IRQ/tempo, qualquer incremento de gameplay seria inferência. Não abrir PR de runtime até remover uma dessas dependências com evidência.

Esta atualização não promove gates, não altera código de runtime e não muda a autoridade temporal CHRONOS. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN.

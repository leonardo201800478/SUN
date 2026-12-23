> **Atualização VDP SMS1 — 23/12/2026 (main HEAD: `0834993ee806cc0cd11e7fde5fdccadce5c70616`):** três incrementos VDP foram integrados por PR, sempre com branch direta da `main`, revisão técnica registrada e checks aplicáveis PASS no HEAD exato.
>
> - **PR #2035 — decoder físico Mode 4:** merge SHA `4970ae3586b771b4eee7c6a681ba896f773207a4`; CI pré-merge `51434175440`, throughput `51434175316` e CI pós-merge `51434537886` SUCCESS. R0.2=M4, R0.1=M2, R1.4=M1, R1.3=M3; SMS1 permanece Mode 4/192 linhas para todas as combinações M1/M2/M3. SMS2/315-5246 continua fail-closed.
> - **PR #2038 — zoom horizontal SMS1:** merge SHA `bd0e94eb7b3c0c194088fd5530392e44cb8d9568`; CI pré-merge `51434719982`, throughput `51434720085` e CI pós-merge `51435037936` SUCCESS. Testes 1..8 sprites intersectando a scanline exigem `BlockUnresolved` e preservação do snapshot. Issue #898 permanece OPEN/UNKNOWN: nenhuma regra `first-four` ou `first-(N-4)` foi escolhida. A antiga PR #2021 foi fechada como supersedida após portagem direta para main.
> - **PR #2039 — fine scroll SMS1:** merge SHA `0834993ee806cc0cd11e7fde5fdccadce5c70616`; CI pré-merge `51436115062`, throughput `51436114908` e CI pós-merge `51436659122` SUCCESS. Os primeiros `R8 & 7` pixels usam o seletor de paleta do tile `$100` (plane 1/pixel 4), linha `(scanline + (latched R9 & 7) - 1) & 7`, respeitando o mask R3. O resultado é pixel funcional de background, não backdrop R7. Sem alegação de fetch dot-accurate.
> - Matriz de rastreabilidade V1→V2: `docs/sms/SMS_VDP_V1_V2_BEHAVIOR_MATRIX_20261223.md` (FACT/OBSERVATION/HYPOTHESIS/UNKNOWN por subsistema; sem promoção de gate).
>
> **Estado funcional do VDP:** renderer estático SMS1 Mode 4/192 linhas com background, sprites e composição por scanline; SAT X/Y addressing, gate R5, pattern bank/mask R6, 8x16, prioridade/transparência e limite/overflow têm regressões direcionadas. A V1 é referência de comportamento observável, não arquitetura a copiar. O line buffer temporal de sprites da V1 ainda não está integrado na V2; a V2 não simula writes no meio da scanline nem arbitragem/fetch por dot. A temporização de overflow/colisão permanece UNKNOWN; divergências entre comentários, código V1 e documentação de HBlank não autorizam escolher uma edge.
>
> **Scroll/parallax:** OBSERVATION — a análise estática do Scroll Test identifica alterações de R8/R9 para scroll de background, sem animação da SAT; não prova a causa do efeito visual de um jogo específico. HYPOTHESIS — raster writes em R8 podem explicar alguns efeitos de parallax. O latch temporal R8/R9, HCounter, phase/epoch/reset e ordenação causal continuam sob SMS-TIME-001; não inventar microtiming nem habilitar raster stepping.
>
> **Limites de runtime e gates:** `SmsRuntime` avança CPU/PSG sob CHRONOS até fronteiras de linha fornecidas pelo chamador e renderiza depois do dispatch; o frame assembler foi exercitado com fixture sintética, não com ROM de jogo. Boot, mapper, I/O de produção, IRQ delivery, PCM e gameplay continuam não implementados/validados. SMS-IO-001 mantém UNKNOWN/BLOCKED a edge de aceitação de escrita VDP e o drive mask elétrico; SMS-MEM-002 mantém mapper writes bloqueados; SMS-TIME-001 e SMS-IRQ-001 permanecem abertos. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. Nenhum gate foi promovido. Não usar ROM comercial/BIOS nem declarar gameplay; ROM/BIOS não são versionadas. `SKIPPED != PASS`.
>
> **Z80 RETI — integrado em 23/12/2026 (PR #2031):** RETI (ED 4D) compartilha a sequência serial de retorno por duas leituras de pilha, preserva IFF1/IFF2 e flags, e mantém ED-4D identificável na fronteira prefixada. RETN (ED 45) continua copiando IFF2→IFF1. FACT — ZiLOG UM008011-0816 p.288: 4 M-cycles / 14 T-states (4,4,3,3); RETI não habilita automaticamente interrupções desabilitadas. **PR HEAD:** `4ca5152884da426203de0ad1bff349e610be544e`; **merge SHA / main:** `4ce0894dc065c74a71bf35cc289901a306636fe2`. CI pré-merge `51409174076` e R4 probes `51409173927` SUCCESS no HEAD exato; CI pós-merge `51411169401` SUCCESS no merge SHA. Revisão técnica solo registrada como COMMENT no HEAD revisado. E7 permanece aberto; E8/ZEXDOC/ZEXALL bloqueados. Sem aceitação INT, daisy-chain, VDP IRQ→Z80 ou gameplay.
>
> **SMS/CHRONOS — NMI entry, RETN e retomada dos drivers (PR #2032, MERGED):** PR #2032 foi integrada por squash no merge SHA `eb84bb26eba9442848ed8798f48f3946f87782cf`; CI pós-merge `51415517182` SUCCESS no mesmo SHA. A regressão `pending_nmi_entry_and_retn_run_through_sms_chronos` exercita uma pendência NMI explicitamente inicializada no fixture através de `SmsMachine`, Z80ChronosBridge, adapter e system RAM. OBSERVATION: entrada NMI de 11 T-states, PC→0066h, push do PC interrompido, IFF1 limpo/IFF2 preservado; handler RETN (ED 45) executa em 14 T-states e restaura PC/SP e IFF1←IFF2. `next_action_or_begin_after_nmi_entry` permite que `step_instruction` e `run_cpu_until` iniciem o fetch do handler quando a entrada NMI devolve o Z80 a Ready sem fronteira normal; WAIT observations explícitas de fixture. Total sintético: 25 T-states e uma instrução RETN concluída. Clock 1:1 e WAIT desassertado são fixtures. VDP/PSG permanecem inalterados no teste de stepping. HEAD de código validado `b5ab145628d4761d2d99d6b5e5252d85993735ae`; CI pré-merge `51414936739` SUCCESS no HEAD documental final `ed9fba1c5b892d5888d1e60784345fb460ca4cd2`; CI pós-merge acima SUCCESS. Change-impact, SMS targeted regression, R3 exact-SHA, diff-check e Rust quality/unit regression PASS; SKIPPED condicionais não contados. Não há publicação causal Pause→NMI, entrega INT/VDP IRQ, saída HALT, IM0–IM2, snapshot composto ou gameplay.
>
> **Z80 DI/EI — implementação em PR independente, 23/12/2026:** branch `feat/z80-di-ei-architectural-state-20261223`, baseada na main após #2029 (`d8f0e0ec654dd2d9c6e5e1266300bb17a80c4db0`). DI (F3) e EI (FB) concluem em um M1/4 T-states conforme ZiLOG UM008011-0816 pp. 182–183; DI limpa IFF1/IFF2; EI seta ambos e preserva `ei_delay` até a conclusão da instrução seguinte. O acknowledge da própria EI não consome o atraso; instrução seguinte base ou prefixada consome; EI consecutiva reinicia o atraso. Flags permanecem inalteradas. Snapshot já transportava `ei_delay`, sem novo campo/schema. Probe da tabela base: 251 Implemented / 5 Unsupported / 0 OtherError; Unsupported: 76 (HALT), DD/FD (prefixos IX/IY), E3 (EX (SP),HL) e ED (prefixo, com subopcodes ED classificados separadamente). Não há aceitação/acknowledge INT, HALT, integração VDP IRQ ou gameplay. Evidência do manual não autoriza microtiming além de 1 M-cycle/4 T-states. **Validação no HEAD `ba20ad1e836e3f48a90b489bfd320e428edd2bf9`:** SUN V2 CI run `51400980840` SUCCESS (change-impact, R3 audit, documentação, regressão direcionada dos pacotes SMS no Windows e Rust quality/unit regression); R4 bus adversarial probes run `51400981197` SUCCESS. Jobs não aplicáveis marcados SKIPPED não foram contados como PASS. Após esta atualização documental, os checks serão repetidos no novo HEAD antes da revisão final e do merge. E7 permanece aberto; E8/ZEXDOC/ZEXALL bloqueados.
>
> **Atualização Z80 — 23/12/2026:** as tentativas #2011 e #2019 foram fechadas sem merge; #2011 registrou a portagem inicial para #2019, e #2019 foi fechada após rebase para a implementação final desta cadeia, PR #2020. A #2020 implementa a entrada NMI serial no core compartilhado: M1 de acknowledge com byte ignorado/PC preservado, IFF1 limpo e IFF2 preservado, T5 interno, push de PC alto/baixo e vetor `0066h`; sequência documentada de 11 T-states (5+3+3), com base no Zilog UM008011-0816 e Z80 Family Product Specifications Handbook, Fig. 9. Snapshot v18. `NmiInternalTState` passa pelo adapter/CHRONOS bridge/SmsMachine sem relógio independente. Código validado anteriormente no HEAD `7c46dbfb724ec7ce631d2fcf315c07d30dea4be8`, CI `51337415897` SUCCESS; após alinhamento com a nova base #2018, o HEAD atualizado exige nova CI. A entrada NMI não reivindica saída de HALT, NMI durante HALT, INT acknowledge/IM0–IM2, DI/EI funcional, integração Pause→NMI→RETN/VDP ou gameplay. O comportamento físico específico do SMS e amostragem subciclo permanecem UNKNOWN. CHRONOS continua autoridade temporal única; `SKIPPED != PASS`; sem ROM/BIOS versionada.
>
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
## Estado confirmado — 21/12/2026 (snapshot após PR #1954, antes da sincronização documental #1955)

> **Nota de migração de caminhos (22/12/2026):** este arquivo é um histórico operacional cronológico. Referências `SUN-V2/...` dentro de entradas datadas descrevem a localização que existia quando cada evento foi registrado; após a reorganização, os mesmos conteúdos ativos estão nos caminhos equivalentes a partir da raiz do repositório. Essas referências históricas não são instruções para usar o diretório removido `SUN-V2/`.

Main HEAD no snapshot após PR #1954: `1575bd16118a9fd7e814f677a8241f120de74c54`. PR #1955 foi documental e está integrada no SHA base atual `404971dbabf006d7c77c38125fb1add0cce68c12`.
Runtime baseline: `ce683394acbb908a0e53d7742a6b01200a915e58`.

- #1936 MERGED: CI direcionado por pacote, classificador fail-closed e cache Rust.
- #1934 MERGED: latch sticky de sprite collision/overflow a partir de observação explícita.
- #1921 MERGED: perfil SMS1 Japan NTSC, parser read-only TMR SEGA e dispatch externo VDP/CHRONOS.
- #1937 MERGED: mapper/cartridge writes bloqueados em `SmsMachine` até autorização de SMS-MEM-002.
- #1942/#1943 MERGED: BOOT-PROFILE-001 fail-closed e identidades de firmware protótipo identity-only.
- #1951 MERGED: catálogo de 13 identidades de firmware SMS; merge SHA `29a878d651d3764cfbcc77fef39bc822302f6219`.
- #1952 MERGED: documentação operacional da sessão de firmware; merge SHA `7602c7d24a90184bb16c396116736a4aebea32ea`.
- #1953 MERGED: correção da referência ao baseline do catálogo; merge SHA `a326026b915ee1bc6cd09b9f496b8a9cb8009584`.
- #1954 MERGED: teste integrado de leitura ROM/cartucho via Z80/CHRONOS; merge SHA `1575bd16118a9fd7e814f677a8241f120de74c54`. Cobertura da região fixa `0000–03FF` e dos slots `0400–3FFF`, `4000–7FFF`, `8000–BFFF`, com bancos sintéticos explícitos `[5, 7, 9]`. Nenhum comportamento de produção ou mapper write foi habilitado.
- #1955 MERGED (documentação apenas): reconciliação de README/ROADMAP/WORK_STATE/OPERATIONAL_STATE/PROJECT_INSTRUCTIONS; merge SHA `404971dbabf006d7c77c38125fb1add0cce68c12`; CI pré-merge #50838612471 SUCCESS e pós-merge #50839044773 SUCCESS.
- #1956 MERGED: carriers opcionais WZ/MEMPTR, Q e previous-Q em `Z80ArchitecturalState`; snapshot v14, `None = UNKNOWN`, sem semântica por opcode; merge SHA `b58aa80187878ee3701298c4c5b16db92c80c515`. CI pré-merge #50842253905 SUCCESS e pós-merge #50842756756 SUCCESS; 314 testes direcionados PASS; Release/workspace completo SKIPPED.
- A08-6 ledger/publication integrada na PR #1907; A08-7 permanece DEFERRED até o contrato BUS-A06/G5.
- CI #1951: pré-merge #50825654477 PASS; pós-merge #50826073594 SUCCESS.
- CI #1952: pré-merge #50826540671 SUCCESS; pós-merge #50826801179 SUCCESS.
- CI #1953: pré-merge #50827053811 SUCCESS; pós-merge #50827289835 SUCCESS.
- CI #1954: PR HEAD `8dcecdca8148718679464f170a354f5d9a197488`, run #50836936642 SUCCESS; pós-merge no SHA `1575bd16118a9fd7e814f677a8241f120de74c54`, run #50837447345 SUCCESS. fmt, Clippy `-D warnings`, testes direcionados e quality aggregate PASS; jobs condicionais SKIPPED não foram contados como PASS.
- G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN.
- Sem boot real de BIOS, execução de ROM comercial, gameplay, IRQ VDP→Z80, VDP raster clock ou PCM. Mapper writes, memory-control e production I/O permanecem `BlockUnresolved`.

Ver [OPERATIONAL_STATE_20261221.md](OPERATIONAL_STATE_20261221.md) para limites, evidências e próximas ações.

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
> **Limites e gates:** CHRONOS continua autoridade temporal e execução serial; `BlockUnresolved` e UNKNOWNs preservados. Production I/O segue bloqueado; registries BUS-A07 vazios. VDP possui renderers puros de background e sprites SMS1 Mode 4/192 linhas, com compositor por scanline e sem avanço de clocks; PSG possui avanço digital parcial somente em `run_sms_until`/`step_sms_tstate`; os drivers CPU-only anteriores permanecem inalterados. Mapper/IRQ runtime/frame/PCM/gameplay não habilitados. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. Nenhum gate promovido.
>
> **PR #1903 — SMS1 Mode 4 background scanline renderer — MERGED:** PR HEAD `f04afec5bed5992e5c6b04fb9a9aab42438217de`; squash merge SHA `a80212e7540c6bcd86ee596c33898b92b3590d3a`. CI pré-merge #50632526431 SUCCESS no HEAD exato; CI pós-merge #50632787558 SUCCESS no merge SHA exato. fmt, Clippy `-D warnings`, 495 testes workspace, Release, Linux A08-5, V2 change-impact, `git diff --check`, higiene documental, R3 exact-source e quality aggregate PASS. 14 novos testes VDP. O renderer produz pixels de background Mode 4 em scanlines SMS1 de 192 linhas, com palette indices, prioridade e backdrop; VScroll latched é entrada explícita. Não implementa sprites, timing raster, writes mid-scanline, frame ou RGB. Nenhum gate promovido.
>
> **PR #1904 — SMS1 Mode 4 sprite scanline renderer — MERGED:** PR HEAD `d9c127186a41f698b3433429c4c17f8c4017fa09`; squash merge SHA `4f3ef234c05038fcb9df8c52fe6295b6f4e27a06`. CI pré-merge #15305 / run `50636803215` e CI pós-merge #15306 / run `50637002665` SUCCESS nos SHAs exatos. fmt, Clippy `-D warnings`, testes workspace, Release, Linux A08-5, V2 change-impact, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS. Adiciona renderer puro de sprites e compositor background/sprites SMS1 Mode 4/192 linhas, com 16 testes sintéticos. Não avança clocks nem modifica status/snapshot; raster timing, H/V counters, writes mid-scanline, frame, RGB e gameplay continuam fora de escopo. Nenhum gate promovido.
>
> **Próxima seleção:** NOT SELECTED. SWL-10 fecha a integração de caminhos absolutos existentes, não seleciona nova família. Exigir workload de software permitido/trace aceito e contrato completo conforme seção 6 da matriz. Não retomar ADC/SBC HL,ss sem autorização expressa.
>
> **PR #1899 — reconciliação final dos cabeçalhos operacionais:** MERGED por squash no SHA `79df4b2811dac77ab87744ab68b69e3617cfa53e`; CI pós-merge #15260 / run `50585757792` SUCCESS no merge SHA. Alteração exclusivamente documental.
>
> > **PR #1901 — avanço digital PSG/CHRONOS — MERGED:** squash merge SHA `5d2d117a0ad731d398630fc547b7587e92e61b3e`; PR HEAD `22ccd7c46eae11f0fc60e2e9ccd22f8f07c966da`. CI pré-merge #50629725074 SUCCESS no HEAD exato e CI pós-merge #50629978561 SUCCESS no merge SHA. fmt, Clippy `-D warnings`, 481 testes workspace, Release, Linux A08-5, change-impact, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não contados como PASS. `run_sms_until`/`step_sms_tstate` avança o PSG por ciclos Z80 efetivamente transcorridos, com fase inicial explícita. Nenhum gate promovido.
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

> **Execução CPU integrada — pós-merge PR #1882:** `SmsMachine::run_cpu_until` e `SmsMachine::step_instruction` estão na main, com continuação compartilhada e retenção WAIT até `TStateCompleted`. CI PR #15192 e pós-merge #15193 passaram nos SHAs registrados no topo deste arquivo. A implementação continua limitada a CPU/CHRONOS/memória; não avança VDP/PSG nem habilita I/O. G3 permanece IN PROGRESS.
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
> **ATUALIZAÇÃO OPERACIONAL — 17/12/2026, após PR #1807:** `main` = `14fa2550af5512098e05889204f4e17da749632d`. PRs #1798–#1801 permanecem MERGED, com as evidências exatas registradas abaixo. PR #1804 foi MERGED em `097ddb27d88494b00970d52b8a0ae4febad455e3`; CI #14789 PASS no HEAD `f7d608fa0bcc78f5d6b41e50ba195c6942b6c9eb`. O classificador fail-closed cobre paths não classificados e preserva a regressão Windows Rust.
>
> **PR #1807 — SUN-04 IoRead pre-grant invariants:** MERGED em `14fa2550af5512098e05889204f4e17da749632d`; HEAD validado `b9575e07f9061c4ef9868b655424c4363baa23d8`, CI #14806 SUCCESS. O teste verifica `IN A,(n)` em `IoRead T1`, port sintético completo `0x66BE`, `BlockUnresolved(IoReadDecodeUnresolved)` antes de grant e invariância de MachineTime, CPU, adapter/ledger, PSG e VDP; repete pela API gravável. Não implementa decode, sample ou efeito de dispositivo. PR #1805 foi encerrada como supersedida por #1807.
>
> **PR #1806 — SMS I/O read authorization ADR:** OPEN, branch `docs/sms-io-read-disposition-20261217`, HEAD atual `bc747fe5da19d5e598da25d644532831ed4db20c`. A proposta separa capability de leitura da autorização de escrita, mantém registry de produção vazio, distingue semantic known bits / electrical drive / bus resolution e mantém `IoReadT3Inference` como INFERENCE. A revisão técnica acrescentou duas garantias: `sample_read_with` não pode ser usado para IoRead por permitir closure com estado mutável; bridge deve preflightar a capability antes de `plan_advance`. CI para o HEAD atualizado ainda pendente; não há autorização de leitura de produção.
>
> **HISTÓRICO SUPERSEDIDO — PR #1802:** a matriz operation-local PSG N02 foi rejeitada e a PR encerrada. A regra vigente é a exigência das nove dimensões, aplicada nos resolvers centrais por PR #1873; registries de produção vazios e BlockUnresolved preservado.
>
> **PR #1808 — reconciliação documental:** OPEN, branch `docs/reconcile-operational-baseline-mainline-20261217`, criada diretamente sobre `main` HEAD `14fa2550af5512098e05889204f4e17da749632d` para manter a PR atualizada. PR #1803 foi encerrada como supersedida por #1808; CI #14811 na antiga branch passou os checks documentais aplicáveis, mas não foi usada para merge por estar atrás da base.
>
> **Gates e limites:** R5 / Modelo F aprovado; G0 PASS (evidência local no closeout G0, baseline `86ccc3ecd1964594084d10f91b20df9042517a2d`); G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento, sem runtime SMS executável; G4–G7 NOT RUN. Production BUS-A07 registry vazio; production `IoRead`/`IoWrite` continuam `BlockUnresolved`; PSG N02 test-only; VDP separado; VDP/PSG não avançam clocks sob CHRONOS. Nenhum UNKNOWN é promovido; ROM/BIOS nunca versionadas; SG-1000 somente após estabilização SMS.
>
> **SMS-MEM-001 — contagem atual:** `sms-memory/src/lib.rs` contém 16 testes unitários; `sms-memory/tests/z80_memory_integration.rs` contém 20 testes de integração. A contagem 3/3 é o registro histórico da aceitação original da PR #1500; a suíte de integração foi ampliada posteriormente. O workspace passou na CI Windows x64 #14789.
>
> **Mesen2 — F6 revalidado:** as fontes pinadas e os documentos atuais identificam Mesen2 v2.1.1 (incluindo o commit comparativo `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`); a alegação de v2.1.11 não foi reproduzida em `main` nem na branch #1802. Não alterar a referência sem nova fonte.
>
> **Identidade física:** `SmsHardwareProfileIdentity` continua com nove dimensões e o código/guard test-only ainda exige todas. O candidato MK-2000 documenta board/chip markings como OBSERVATION pendente; silicon revision permanece UNKNOWN. Não aprovar o candidato nem inserir no registry.
>
> **Operação PSG N02:** escopo software-visible restrito a Tone-0 volume-latch/DATA, bytes `9F,00,9F,05,9F,0A`, endereços completos `0x9F7E/0x9F7F`, sequência diagnóstica com espaçamento sintético de 12T entre inícios e boundary de conclusão da escrita I/O. `CpuBridgeCompletion` é rendezvous interno, não edge física. A proposta de excluir clock profile/BIOS state só vale para a mutação digital isolada se for aceita; esses campos continuam UNKNOWN e necessários para outras operações.
>
> **Bloqueios preservados:** production registry BUS-A07 vazio; production `IoRead`/`IoWrite` `BlockUnresolved`; PSG fixture path somente em testes; VDP/PSG não avançam clocks sob CHRONOS. Sem inferir latch físico, `/WR`, WAIT, clock ratio/fase, reversibilidade ou microtiming.
>
> **Próximo passo serial — vigente após PR #1873:** não implementar máscara operation-local. Preservar nove dimensões e BlockUnresolved; continuar o trabalho de runtime SMS somente por fatias comprovadas, sem habilitar I/O, clocks, decoder ou gameplay por inferência. G1/G2/G3 permanecem nos estados registrados acima; SG-1000 continua posterior à estabilização SMS.
>
> ---
>
> **BUS-A07 — correção da sequência técnica (17/12/2026):** a antiga proposta de emitir `IoCommitAuthorization` via `VerifiedAdmissionProfile` no coordinator está SUPERSEDED pela ADR `ADR_BUS_A07_ACTIVE_CONTEXT_AUTHORITY.md` (PR #1793, merge SHA `5489cec7abb0e5e76dda0e3a0d78ed734c2ff420`). A alternativa C é normativa: `sun-device-contracts` é autoridade única de autorização I/O; CHRONOS mantém autoridade temporal; `sun-sms-machine` é o composition root contextual. PR #1794 MERGED em `008d05f97e0582dff84cb5329dc7371fbe156c17`; `SmsMachine::resolve_io_write_authorization` deriva profile/model/hardware/owner/generation do contexto ativo e o bus valida owner+generation. CI pós-merge #49942457339 PASS. Não criar método/registry duplicado no coordinator.
>
> **G2 residual após #1794:** o resolver de produção segue BLOCKED porque o registry `sun-device-contracts` está vazio; nenhum I/O SMS foi liberado. O método da máquina usa atualmente a máscara conservadora das nove dimensões; a proposta operation-local da PR #1802 foi rejeitada e não pode ser implementada. O decoder/decode matrix SMS e seleção de operação baseada em evidência ainda não existem. `MAX_MARKERS=4` permanece capacidade fixa sem suficiência demonstrada para o workload Kenseiden; não aumentar sem operation map. `InterruptAcknowledge` possui enumeração no bus-core, mas não há disposição por perfil/efeito SMS demonstrada; não habilitar. Irreversibilidade por efeito é representada por `EffectPolicyPlan`, mas a classificação de efeitos reais continua operation-specific/UNKNOWN; issue #1445 é hardening G5, não autorização para regra universal.
>
> **Próximo trabalho permitido:** não duplicar BUS-A07 nem criar registros de produção. A proposta de máscara da PR #1802 foi rejeitada; nenhuma alteração operation-local é permitida; em paralelo, preparar o mapa de operações do cenário G1 a partir de capturas de referência. Só então avaliar capacidade de markers, I/O decode, INT acknowledge e operações G3 realmente exercitadas. Sem clocks/ratios/epochs/edges físicas inventados.
>
> **ESTADO OPERACIONAL VIGENTE — 17/12/2026:** PR #1798 MERGED em `82e8485f2600374cf2604eef7d3d0c866d9e3282`; PR #1799 MERGED em `20c79f0dca498828354bfe97c1c8062234a98b6b`; PR #1800 MERGED em `f29069a98c5102cbea5705a0ad3b2824345f571e`. PR #1798 CI #14765 / run [49951950573](https://github.com/leonardo201800478/SUN/actions/runs/49951950573) SUCCESS no HEAD exato; pós-merge #14766 / run [49952193755](https://github.com/leonardo201800478/SUN/actions/runs/49952193755) SUCCESS. PR #1799 CI #14771 / run [49952978115](https://github.com/leonardo201800478/SUN/actions/runs/49952978115) SUCCESS no HEAD exato. PR #1800 CI #14773 / run [49953480791](https://github.com/leonardo201800478/SUN/actions/runs/49953480791) SUCCESS no HEAD exato. Rustfmt, Clippy, workspace tests, Release, `git diff --check`, R3 source package e quality/unit passaram nas PRs de código; documentação passou hygiene/source package/quality. SKIPPED nunca é PASS.
>
> **BUS-A07 / identidade física:** `SmsHardwareProfileIdentity` tem nove dimensões independentes com evidência por campo. O contexto SMS vincula a identidade a profile/model/hardware/owner/generation. PSG N02 test-only exige a identidade estruturada e máscara do contexto; identidade ausente, campos requeridos UNKNOWN, perfil divergente e máscara divergente bloqueiam antes de T1. Descriptor, pending/terminal snapshot, restore e retry preservam a capability completa. Registry de produção continua vazio; production `IoRead`/`IoWrite` seguem `BlockUnresolved`.
>
> **Perfil físico candidato:** PR [#1801](https://github.com/leonardo201800478/SUN/pull/1801), branch `docs/sms-japanese-mk2000-hardware-profile-20261217`, adiciona `SMS1_JAPANESE_MK2000_HARDWARE_PROFILE_EVIDENCE_20261217.md`. O candidato é Japanese Master System MK-2000, placa M4J MAIN 837-6418 / 171-5541; I/O 315-5297; VDP 315-5124; CPU Zilog Z0840004PSC; BIOS MPR-11124 v2.1; FM YM2413. A distinção crítica é 315-5297 (Japan) versus 315-5216 (export SMS1). A maior parte dos part numbers é OBSERVATION de inventário/scans; Japão/MK-2000 é FACT Sega; NTSC/clock profile permanece OBSERVATION geral e não aceito. Silicon revision permanece UNKNOWN. O candidato não é perfil aprovado nem entrada de registry.
>
> **Limites:** as nove dimensões são obrigatórias por decisão explícita do responsável; não reduzir nem criar exceção operation-local. Não inferir revisão de silício, clock específico, fase, edge, WAIT ou microtiming. BIOS não versionado; nenhum ROM/BIOS em fixtures. YM2413 não tem campo dedicado no perfil atual; não autorizar FM até existir identidade/contrato explícito para o chip. VDP permanece etapa separada; clocks VDP/PSG não avançam sob CHRONOS.
>
> **Próximo incremento:** revisão de evidência do candidato MK-2000 e matriz de requisitos físicos para a primeira operação PSG N02. Não avaliar selector/registro operation-local: as nove dimensões continuam obrigatórias para N02 e para produção. Se a evidência não sustentar um campo, mantê-lo UNKNOWN e bloquear. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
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

> **ESTADO OPERACIONAL VIGENTE — 16/12/2026 (atualização após CI #14569):** `main` = `fd872a18b124d71a627054af68ebd2e75a773fd3`; PR #1761 (A08-1), #1762 (A08-2) e #1763 (sincronização documental) estão MERGED. PR #1764 (A08-3 candidate builder) permanece OPEN na branch `production/bus-a08-3-watermark-candidate-20261216`, HEAD `0dafff6c0409085817ddc74455346bbeded7a20f`. CI exata #14569 / run #49789783943 concluiu SUCCESS nesse HEAD: classificação V2, higiene documental, pacote R3 exact-source, Rust workspace Windows x64 (toolchain pinned, root Cargo isolation, fmt, Clippy, workspace tests, Release build) e quality/unit aggregate PASS. Jobs condicionais SKIPPED (workflow validation, R3 prototype, V1 isolation, PSG/VDP diagnostic generators e R2/R4 reference tests) permanecem SKIPPED, nunca PASS. `git diff --check` e revisão final do diff ainda precisam ser registrados para o HEAD final; nenhuma aprovação formal de terceiro é exigida pelo modelo solo, mas a revisão técnica interna deve ser registrada.
>
> **BUS-A08:** A08-1 e A08-2 integrados. A08-3 está implementado e passou CI no SHA acima, mas ainda não foi integrado; seu estado de encerramento permanece PENDING até revisão final/documental e validação aplicável no HEAD final. Naquele snapshot de 16/12/2026, A08-4/A08-5/A08-6 não haviam sido iniciados; A08-5 foi posteriormente implementada na PR #1850, enquanto A08-6 foi integrada posteriormente na PR #1907; A08-7 permanece DEFERRED. BUS-A06/G5 continua independente. Registry de produção permanece vazio; W de produção UNKNOWN; não existe issuer real, digest, ledger ou publisher. Todas as operações dependentes permanecem `BlockUnresolved`.
>
> **Gates SMS:** G0 PASS histórico, sem inferir nova validação local; G1 ROM/gameplay DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 somente componentes, sem máquina SMS integrada; G4–G7 NOT RUN. A08-3 não autoriza iniciar A08-4 nem habilitar execução SMS. SG-1000 continua posterior à estabilização SMS.
>
> **Evidência:** CI #14569: https://github.com/leonardo201800478/SUN/actions/runs/49789783943 ; PR #1764: https://github.com/leonardo201800478/SUN/pull/1764 . O snapshot anterior que identificava main como `99071301fd178efa25e688d856727c7515807f94` está supersedido; a ref `main` consultada no GitHub aponta atualmente para `fd872a18b124d71a627054af68ebd2e75a773fd3`.

---

> **ESTADO OPERACIONAL VIGENTE — 16/12/2026 (America/Sao_Paulo):** `main` = `99071301fd178efa25e688d856727c7515807f94`. PR #1761 (A08-1) e PR #1762 (A08-2) estão MERGED. CI da PR #1762 #14555 SUCCESS no HEAD `50338af24cb19b78cf6cb88c679b84787435817`; CI pós-merge #14556 SUCCESS no merge SHA acima. Gates aplicáveis de classificação, higiene documental, regressão Rust Windows SUN V2, pacote R3 e quality/unit concluíram SUCCESS; jobs condicionais SKIPPED não são PASS.
>
> **BUS-A08 A08-1 + A08-2 integrados:** manifesto tipado/validação estrutural e contrato opaco `VerifiedParticipantClosure` com binding exato de profile/revisão/contrato, participante, timeline, target e referência de evidência. O issuer permanece exclusivo de fixture sintética em testes; não existe issuer de produção, owner real conectado ou emissor SMS. A08-2 não prova sozinho as condições locais de fechamento.
>
> **ADR BUS-A08:** D0–D6 ACEITOS PELO RESPONSÁVEL. A08-3 (candidate builder), A08-4 (deadline/effect preflight), A08-5 (canonicalização/digest) e A08-6 (ledger) permanecem etapas separadas, não implementadas por A08-2. BUS-A06/G5 permanece independente.
>
> **G0:** PASS histórico no baseline `86ccc3ecd1964594084d10f91b20df9042517a2d`. Para A08-2, CI Windows x64 executou fmt, Clippy, testes do workspace e Release build no HEAD exato; higiene documental, pacote R3, `git diff --check` e status agregado também PASS. Não exigir repetição local sem dependência ambiental ou lacuna de cobertura. **G1:** DEFERRED até runtime SMS executável. **G2:** PARTIAL/OPEN. **G3:** sem máquina SMS integrada. **G4–G7:** NOT RUN.
>
> **Limites:** registry de produção vazio; W de produção ausente/UNKNOWN; nenhum digest ou autoridade de fechamento é emitido. Participantes/dependências SMS, clocks, razões, fases, epochs, edges e microtiming não são inferidos. Operações dependentes continuam `BlockUnresolved`.

> **HISTORICAL SNAPSHOT — 16/12/2026 (superseded by the current state above):** `main` is `41f91d5ecf74c8b7383c99964480a22d08244141`. PR #1754 (verified A(E) routing), PR #1755 (operation-specific cancellation/replacement proof tokens) and PR #1756 (BUS-A08 watermark lifecycle design proposal) are MERGED. PR #1755 exact-HEAD CI #14517 SUCCESS on `85c4f1e9c170b5d21d68f5563c08c9b2581fc3da`; PR #1756 exact-HEAD CI #14525 SUCCESS on `413e5b7798b8a1e2d88fad0898a7cf76e1a2e232`; post-merge CI #14518 and #14526 SUCCESS on their exact merge SHAs. Conditional jobs marked SKIPPED were not counted as PASS. G0 local-clone validation has not been reconfirmed on this latest main SHA; do not begin production code until the responsible person confirms the local clone is synchronized, clean, and passes the G0 toolchain/check baseline. G1 ROM/gameplay remains DEFERRED until an executable SMS runtime exists. G2 remains PARTIAL/OPEN: BUS-A06 open; BUS-A07 has typed profile provenance, verified progress, verified A(E), and operation-specific proof issuers, but production registry remains empty and no SMS operation is authorized; BUS-A08 has a merged design proposal only, no implementation or production watermark. G3 is component-level only; no composed SMS machine/runtime. G4–G7 NOT RUN. Next production step after G0 reconfirmation: create a fresh implementation branch from this main and implement only the reviewed BUS-A08 closure guard/lifecycle increment, preserving `BlockUnresolved`, UNKNOWNs, determinism, and restrictions against inferring participants, clocks, ratios, phases, epochs, or physical microtiming.

> **ATUALIZAÇÃO OPERACIONAL — 16/12/2026 (prevalece sobre snapshots históricos abaixo):** main `02e2c240ca3e4828dfd37b90aa25d9afcc6f98a0`; PR #1752 (registry/proveniência tipada) e PR #1753 (VerifiedParticipantProgress) MERGED por squash. CI PR #14487 SUCCESS no HEAD `049d189b2e521223c0f197b930b4230a48ce4b3e`; CI PR #14497 SUCCESS no HEAD `8c3ef2f9055cd24c4225cf8e81199ff9972de06e`; checks aplicáveis de fmt, Clippy, workspace tests, release build, documentation hygiene, R3 source package e quality gate SUCCESS; SKIPPED não contado. CI pós-merge #14498 está em execução. G0 PASS. G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN (A06/A08 abertos; A07 parcial); G3 em componentes, sem máquina SMS composta; G4–G7 NOT RUN. A próxima implementação está na branch `production/bus-a07-ae-routing-20261216`, baseada no merge SHA acima. Registry de produção permanece vazio; classes sem evidência continuam `BlockUnresolved`. Nenhum participante, revisão de hardware, clock, razão, conversão, fase ou edge SMS foi inferido.

> **ATUALIZAÇÃO OPERACIONAL — 16/12/2026 (prevalece sobre snapshots históricos abaixo):** main `50a0a9aace3bc7fe32df5e8fac1d34c698f48c76`; PR #1751 (design BUS-A07) e PR #1750 (baseline documental) MERGED; CI pós-merge #49682482073 SUCCESS. G0 PASS — responsável confirmou no clone Windows: main sincronizada no SHA 50a0a9aace3bc7fe32df5e8fac1d34c698f48c76, worktree limpa, diff --check PASS; rustc/cargo 1.100.1; fmt --check, Clippy workspace/all-targets --locked -D warnings e testes workspace/all-targets --locked PASS. CI pós-merge #49682482073 SUCCESS no mesmo SHA; SKIPPED não contado como PASS. G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN (A06, A07 e A08 abertos); G3 em componentes, sem máquina SMS composta; G4–G7 NOT RUN. A branch de trabalho é `production/bus-a07-provenance-20261216`, criada a partir do SHA acima; BUS-A07 implementation em andamento, ainda não integrada. O registry de produção permanece vazio e todas as classes sem evidência continuam `BlockUnresolved`. Nenhum participante, revisão de hardware, clock, conversão, fase ou edge SMS foi inferido.

# SUN V2 — estado de trabalho e continuidade

> **ESTADO ATUAL — 15/12/2026:** main `2c3e922e635cfe86ddcab584b11d8a3ea6c39866`; PRs #1724–#1737 MERGED; CI pós-merge #49570510212 SUCCESS. R5 / Modelo F e execução serial inicial aprovados. Issue operacional: [#1712](https://github.com/leonardo201800478/SUN/issues/1712).

> **GATES PÓS-R5:** G0 local-clone UNKNOWN (GitHub não inspeciona o filesystem Windows); G1 ROM/gameplay ADIADO até existir runtime SMS executável; G2 PARCIAL; G3 EM ANDAMENTO por incrementos de componentes, sem máquina SMS composta; G4–G7 NOT RUN. BUS-A01/A04 corrigidos na #1724; BUS-A02/A03/A05 implementados na #1725; BUS-A06/A07/A08 permanecem abertos. Operações dependentes continuam `BlockUnresolved`. Snapshot/replay composto, gameplay e desempenho integrado não foram validados.

> **REVISÃO / CI:** PRs #1726–#1737 validadas em seus HEADs exatos com fmt, Clippy, testes Windows e build Release SUCCESS; R4 bus probes SUCCESS. PR #1737 HEAD `f3c9d867ccc299f407f30943bb478251eea37735`, merge SHA `2c3e922e635cfe86ddcab584b11d8a3ea6c39866`; CI pós-merge #49570510212 SUCCESS. Jobs SKIPPED não foram contados como PASS.

> **INCREMENTOS Z80 INTEGRADOS:** #1726 `LD A,(HL)` (0x7E); #1727 `LD A,(BC)` (0x0A); #1728 `LD A,(DE)` (0x1A); #1729 `LD (BC),A` (0x02) e `LD (DE),A` (0x12); #1731 `LD r,n` para A/B/C/D/E/H/L; #1734 `LD (HL),n` (0x36); #1735 `LD rr,nn` para BC/DE/HL; #1736 `LD (HL),r` para B/C/D/E/H/L; #1737 `LD r,(HL)` para B/C/D/E/H/L. Z80 continua subconjunto; a temporização total de `LD r,(HL)` permanece UNKNOWN devido à inconsistência da tabela ZiLOG p.83.

> **ROM / G1:** não executar ROM, gameplay, captura externa ou campanhas Kenseiden antes de runtime SMS funcional e executável. Até lá, usar testes unitários, integração de subsistemas e fixtures sintéticas. ROM/BIOS nunca são versionadas.

> **HIGIENE:** toda nova branch parte do HEAD atual de main. Produção segue em PRs coerentes, sem limite artificial de quantidade, integradas após revisão final e checks aplicáveis PASS no HEAD exato.

> **ARQUIVO HISTÓRICO:** todo o conteúdo a partir do próximo bloco preserva snapshots e decisões antigas para rastreabilidade. Não usar status R1–R5, bloqueios de produção ou próximas ações desses snapshots como estado atual; prevalecem exclusivamente o resumo executivo acima, `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md` e `PRODUCTION_WORKFLOW_20261214.md`.

> **Snapshot histórico — 12/12/2026:** PR #1673 integrada à `main` por squash, merge SHA `10ed37bbe6850da9afd36d82744cc6dad7bfdfb1`; PR CI #48974759777 e push CI #48977685827 SUCCESS. PR #1674 também integrada por squash, merge SHA `29018765f33e5da80677ac454fefd3450df8d339`; PR CI #48978019291 e push CI #48978074306 SUCCESS, ambos nos SHAs exatos correspondentes. A documentação de estratégia de produto, pesquisa comparativa, auditoria GPGX e matriz de compatibilidade está publicada na `main`. Nenhum código Rust foi alterado.
> **GATE:** R0/R1 v0.3.22/R2 v0.3.22 APROVADOS; R3 APROVADO COM LIMITAÇÕES ACEITAS; **R4 IN PROGRESS / BLOCKED — NÃO APROVADO**; R5 BLOCKED. N01 PASS WITH LIMITATION; N02 OPEN/HIGH; N03 PASS WITH ACCEPTED LIMITATION; N04 ACCEPTED CANDIDATE-LOCAL ONLY; N05 SYNTHETIC/NO CANDIDATE WINNER; N06 PASS WITH SCOPE; N07 PASS BY STRUCTURAL SEPARATION; N08/N09 PASS WITH SCOPE; R4-011/012 candidate-local. W06 UNKNOWN, W07 UNKNOWN/BLOCKED, W09 CANDIDATE-LOCAL, C16 SYNTHETIC, NO CANDIDATE SELECTED.
> **N02:** o modelo abstrato A(E)/boundary local foi validado e a matriz documental SMS1 operation/device/profile foi integrada pela PR #1673. O inventário físico permanece PARTIAL: não estabelece edges internos de VDP/PSG/gate array/mapper/I/O/INT acknowledge. N02 continua OPEN/HIGH; A(E) permanece global e distinto da boundary local. Ver `R4_N02_BOUNDARY_SEMANTICS_20261212.md` e `R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md`.
> **Próximo trabalho permitido:** revisar adversarialmente a matriz SMS1 recém-integrada e continuar o mapeamento por operação/dispositivo/perfil onde a evidência possa alterar N02. **PSG emulator-evidence stage: CLOSED WITH LIMITATIONS** — oito registradores capturados em quatro emuladores; Gearsystem GEAR-001..006 PASS; GEAR-003 full sweep PASS (2.048 offsets × 2 repeats, 4.096/4.096 pares; revalidação no workflow #49067827399); ares GEAR-004/005/006 PASS. MAME permanece SOURCE-ONLY. Issue #1509 permanece OPEN para os limites explicitamente desconhecidos: cross-emulator Tone-2 phase, noise-control divider reset, period 0/1 no modo Tone-2-noise, reset/divider phase, regional clock-node reconciliation e latch edge físico. Não há produção PSG, decoder/commit integration, mixer/CPAL ou YM2413 autorizados; manter `BlockUnresolved` como default. Não iniciar R5, não selecionar candidato e não alterar R1/R2. Nenhum código de produção CHRONOS/V2 antes de R5 vigente aprovado.
>
> **Triagem Etapa A:** F-01/V6 inventário documental dos 11 membros; F-02/V3 PARTIAL (R2→P-A e P-A→P-D diretos nos casos nomeados; P-D→R2 transitivo); F-03 disposto para a mutação persistente de `watermark_common` exercitada (CI #48864924040) e controle restaurado 538/538 (CI #48865472824), sem generalização; F-04 proveniência rastreada; F-05 publicado na `main`; F-06 CPU-time C16 SKIPPED por resolução grosseira; F-07 riscos de overflow/horizonte registrados sem decisão de representação; F-08 ratificado no SHA congelado `992581ced068d0f243355013aba553c20d12d46d`. FUP-01 PARTIAL.
>
> **Próximo trabalho:** resolver R4-N02 OPEN/HIGH conforme `docs/temporal-core/R4_N02_BOUNDARY_SEMANTICS_20261212.md`: COMMIT reversível, irreversibilidade coincidente e fronteira posterior, separando A(E) global da boundary local. N01 disposto com limitação; N03–N09 triados; N08 WAIT/TW/IRQ/NMI/ack e N09 transaction lifecycle/exactly-once PASS WITH SCOPE; R4-011/012 revalidados. Depois revisar transações de barramento retomáveis/exactly-once e restore/replay. Inspeção externa somente no final de R4 e se materialmente necessária.
>
> **Barreiras:** R3 está aprovado com limitações aceitas; R4 precisa de aprovação formal antes de R5; R5 precisa de aprovação vigente antes de qualquer nova produção CHRONOS/V2. Preservar W06 UNKNOWN, W07 UNKNOWN/BLOCKED, W09 CANDIDATE-LOCAL, FUP-01 PARTIAL, C16 sintético e NO CANDIDATE SELECTED. SKIPPED não é PASS.
>
> **PRs:** #1634, #1636 e #1639 foram supersedidas pela #1642; preservar histórico e não retomar branches antigas sem inspeção de base/HEAD/dependências.

> **Snapshot anterior — 10/12/2026:** main baseline na publicação do pacote R3: `6ebb8049aa81b1a317a78308155c74d2c05341b7`; HEAD documental validado da PR #1642: `78ed831ec106ae82044d3827d6912755362a845a`. Incremento executável/código-testes: `982d322be9c0295d6c69130481ae7c0e0c4e10d4`. CI #48562742052 e #48563541894 SUCCESS, Windows x64 somente. O bloco histórico abaixo preserva os detalhes daquela publicação; a triagem pós-auditoria acima prevalece em caso de divergência.

> **REGISTRO HISTÓRICO — 09/12/2026:** a especificação [SUN_V2_ARCHITECTURE_SCOPE_FINAL.md](docs/architecture/SUN_V2_ARCHITECTURE_SCOPE_FINAL.md) consolida o escopo SMS, o modelo CHRONOS, a separação Slint/WGPU/CPAL, VRR, HDR, input lag, compatibilidade e a sequência de implementação. R0, R1 v0.3.22 e R2 estão aprovados nos closeouts vigentes; R3–R5 permanecem NÃO APROVADOS. O closeout R2 está em [R2_CLOSEOUT_V0_3_22_20261209.md](docs/temporal-core/R2_CLOSEOUT_V0_3_22_20261209.md), com base auditada `ddfb19b7688f45e47aaed84d0968a998b202c231` e CI #48209502800. Nenhum código de produção CHRONOS/V2 antes do R5 vigente.

> **REGISTRO HISTÓRICO DE GOVERNANÇA — 09/12/2026:** R0, R1 v0.3.22 e R2 estão APROVADOS; R3–R5 permanecem NÃO APROVADOS. A correção C16 da PR #1613 foi confirmada pela revisão complementar do objeto exato. AUD-005 continua ratificado: R2 é o único oracle independente e R2-B é derivado, sem equivalência diferencial integral de snapshot/replay. Nenhum código de produção CHRONOS/V2 antes de R5.

**Política vigente de validação:** [RISK_PROPORTIONAL_GOVERNANCE.md](docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md) — evidência suficiente, testes discriminantes, benchmarks orientados a decisão e tratamento de UNKNOWN; gates e invariantes permanecem inalterados.

**Documento operacional canônico:** este arquivo registra o ponto exato do trabalho ativo e permite retomar em outro chat sem depender de memória conversacional.

**PSG evidence closeout — 2026-12-13:** O corpus de oito registradores e as campanhas Gearsystem/ares estão documentados em `docs/sms/PSG_SMS1_REGISTER_SWEEP_PROTOCOL_001.md` e `docs/sms/PSG_SMS1_NOISE_PHASE_PROTOCOL_001.md`. GEAR-003 foi repetido integralmente em run #49067827399 no HEAD `2dc038c...`: 2.048 offsets × 2 fresh-load repeats = 4.096/4.096 PASS; os dois scripts do sweep/instrumentação são byte-idênticos no HEAD posterior `ef5a0d9...`. A revalidação duplicada #49111429623 é suplementar. Esta etapa fecha apenas a campanha de observações de emuladores; issue #1509 continua aberta para UNKNOWN/NOT PERFORMED. Nenhum código de produção foi alterado.
**Última atualização:** 2026-12-14
**Branch do último closeout R1:** `docs/r1-v0.3.22-closeout-20261209`
**Branch da política de governança proporcional:** `docs/governance-risk-proportional-20261209`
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
**Registro histórico — HEAD da main após PR #1572 (05/12/2026):** `8315d78acb2105be9b02a005d5a2eebb12e2b81a` (R1 v0.3.21 foi declarado aprovado à época; esse status foi supersedido em 07/12/2026. Gate R1 atualmente NÃO APROVADO).
**HEAD da main após PR #1573:** `876558c061eeec387a75facb153035f265619b98` (sincronização de governança da Sprint S1).
**HEAD da main após PR #1580:** `ff187dd4b59b93593282bd7698078c4faf8df3ea` (candidata R2 e brief Antigravity publicados; CI pós-merge #47833816043 SUCCESS).
**Regra:** este registro operacional não substitui contratos, ADRs, closeouts, código ou evidências vinculadas a SHA. A governança normativa V2 versionada em `SUN-V2/PROJECT_INSTRUCTIONS.md` prevalece sobre instruções históricas da V1.

## Atualização operacional — 2026-12-05

- **Sprint S1, dias 1–2 / R1: CONCLUÍDOS.** Candidata aprovada: R1 v0.3.21.
- R1-EXIT-01/02/03: PASS. R1-S1-001 (C06 com W ausente) e R1-S1-002 (fronteira de observação NMI) resolvidos.
- PR #1572 integrada: merge SHA `8315d78acb2105be9b02a005d5a2eebb12e2b81a`; contrato blob SHA `052187cb417d51fd9c3a3b91541a66621f19156e`.
- CI #47516641020: SUCCESS — fmt, Clippy, testes do workspace, build Release Windows x64, PowerShell, isolamento V1, change-impact, documentação e quality/unit regression. R2/R3/PSG/workflow validation SKIPPED, não tratados como PASS.
- Relatório: `docs/temporal-core/S1_R1_V0_3_21_CLOSEOUT_REVIEW.md`. Issue #1270 encerrada após aprovação.
- PR #1571 fechada sem merge por trailing whitespace no relatório v0.3.20; nenhuma alteração normativa foi perdida. O relatório final da v0.3.21 foi publicado pela PR #1572.
- R2 é o próximo gate permitido, mas **não iniciado** nesta execução. R2–R5 continuam não aprovados. Nenhum código de produção CHRONOS/V2 foi alterado; a implementação continua bloqueada até R5.

## Atualização operacional — 2026-12-04

- `SMS-PERF-BUDGET-001` registrado em `docs/performance/SMS_PERF_BUDGET_001.md`: SMS sem FM, com PSG ativo, tem teto rígido de 8,00 ms por frame; 16,67 ms é apenas deadline externa de 60 Hz. O microbenchmark executável disponível continua sendo PSG device-local; benchmark integrado Z80 + barramento/memória + VDP + PSG + CHRONOS e custo total por frame permanecem BLOCKED / NOT RUN até existir a máquina SMS vertical. O limite de FM + PSG ainda precisa de definição explícita antes da aprovação desse perfil.

- PR #1547 foi integrada à `main` por squash merge: `00203221ba4cf223528644f3386beee5f8076bcd`. GEAR-001–006 Gearsystem 3.9.27: PASS; GEAR-003: 2048 offsets × 2 repetições, 4096/4096 pares.
- ares v148: GEAR-004/005/006 runtime captures PASS. Diferenças de implementação observadas em GEAR-004 e GEAR-006; GEAR-005 periodic 21/21 estados iguais, white-noise diverge nos índices 13–15 e volta a coincidir no índice 16. GEAR-006 ares avançou o LFSR cinco vezes no intervalo muted (161 clocks PSG); Gearsystem manteve o estado. PCM/output NOT RUN; hardware UNKNOWN.
- Nenhuma alteração no PSG de produção, CHRONOS, mixer, CPAL ou YM2413. R1–R5 não foram promovidos.
- **MAME permanece SOURCE-ONLY.** PR #1548 foi integrada: `.github/workflows/psg-reference-build.yml` e `build_reference_emulators.sh` agora compilam somente ares v148 (`ARES_CORES=ms`), com `cancel-in-progress: true` e path filter que inclui `reference-pins.json`. A execução legada #47313155767 foi cancelada enquanto a etapa de compilação MAME estava em andamento; o log mostra que a compilação começou, mas foi interrompida antes da conclusão e nenhum executável MAME foi produzido/aceito. O artefato legado contém apenas os arquivos ares e não é evidência de MAME. A nova execução ares-only #47314790123 **PASS**, artefato 15831545207; metadata registra `MAME_SOURCE_ONLY_NOT_BUILT` e `EMULATOR_RUNTIME_NOT_RUN`.

---

## 1. Estado executivo

**Fase ativa (registro histórico anterior ao reset de 04/12/2026; supersedido):** primeira fatia vertical SMS — fechamento de clock/profile e write-acceptance para PSG. O trabalho vigente está descrito no bloco operacional do topo: R3, depois R4 e R5. PR #1515 e revisão #1517 integradas; clock-domain Z80/PSG documentado; seleção de frequência regional e write-acceptance de $7F ainda pendentes.
**Subetapa atual (snapshot histórico anterior ao reset; supersedido):** Z80-IO-001 e a regressão do modelo de espelhamento VDP estão integrados. PR #1507 renomeou `STATUS_DRIVEN_MASK` para `STATUS_KNOWN_MASK`, documentou `$3E/$3F` e registrou a divergência da discussão de 2000. O VDP permanece sem integração de I/O e sem commit plan; escrita VDP permanece BLOCKED pelo commit edge físico UNKNOWN. O crate `sun-sms-psg` foi integrado ao workspace pela PR #1515, com estado digital explícito e avanço por ciclos inteiros; ainda não está integrado ao CHRONOS/máquina. A revisão `PSG_SMS1_CORE_REVIEW_001.md` aceita apenas o limite device-local; frequência regional e bus commit continuam pré-requisitos para integração. SMS Power documenta CPU e PSG no mesmo domínio de clock de sistema; sem conversão externa Z80→PSG.
**Estado das correções:** findings operacionais integrados em `main` pelas PRs #1466 e #1468. O adapter rejeita IDs terminais e preserva o fence em snapshot/restore; o workflow YM2413 usa o executável Python disponibilizado no Windows. CI Windows x64 das duas PRs: SUCCESS.
**Estado do oracle de referência:** 302/302 testes PASS, 22/22 mutantes KILLED, worktree CLEAN no CI #47097440908 (HEAD validado `05d0b4af5298b46b1795807235c94fa177db039a`). A suíte inclui hardening R2-T11, R2-T12 e o modelo auxiliar Z80-INT-002B; não é prova de gameplay.
**Autoridade temporal (snapshot histórico supersedido em 04/12/2026):** R1 v0.3.18/R2 aprovados e R3–R5 fechados eram o status anterior. O reset vigente revogou essa autorização para a sequência atual: R0 APROVADO; R1 v0.3.19 EM ELABORAÇÃO — NÃO APROVADO; R2–R5 NÃO APROVADOS.
**Próxima fatia (registro histórico, não autorização vigente):** integração SMS sob o R5 anterior. Após o reset de 04/12/2026, nenhuma nova implementação de produção CHRONOS/V2 está autorizada antes de R5 vigente.
**Gate F2:** `NOT RUN / BLOCKED`. Não declarar máquina SMS integrada, compatibilidade de jogos, 60 FPS ou frame pacing sem as validações correspondentes.

### Resumo do que existe

| Área | Estado | Limite explícito |
|---|---|---|
| R0–R5 | Snapshot histórico de gates (pré-aprovação R5) | R0/R1 v0.3.22/R2 v0.3.22 APROVADOS; R3 e R4 APROVADOS COM LIMITAÇÕES ACEITAS; R5 ainda aparecia IN PROGRESS neste snapshot. **Supersedido:** R5 aprovado/publicado pela PR #1711; ver closeout e estado vigente no topo. BUS-A01/A04 continuam gaps separados. |
| CHRONOS exact-time | `PASS` na fatia publicada | Representação concreta ainda sujeita a prova/testes |
| CHRONOS coordinator | `PASS` delimitado; lifecycle de deadlines parcial | Fundação e `DeadlineBook`/lifecycle owner-managed publicados; sem agenda/dispatcher operacional, admission/watermark global ou orquestração integrada de participantes |
| R2 reference oracle | `APROVADO — v0.3.22` | Oracle independente SMS-NTSC aprovado no closeout `R2_CLOSEOUT_V0_3_22_20261209.md`; R2-B permanece derivado, não segundo oracle. |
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

**Isolamento e autoridade (snapshot histórico supersedido em 04/12/2026):** R1 v0.3.18/R2 aprovado e R3 CLOSED eram o status anterior. A sequência vigente é R1 v0.3.19 em elaboração/não aprovado e R2–R5 não aprovados; artefatos anteriores permanecem históricos e não autorizam produção.

**Próximo passo (snapshot histórico supersedido em 04/12/2026):** a fatia vertical SMS sob R1 v0.3.18/R2 e R5 anterior não está atualmente autorizada. Aguardar R5 vigente antes de novas implementações de produção.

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
| `ARCH-R5` | Autorização arquitetural | `PASS — HISTÓRICO / SUPERSEDED` | ADR-0004/0005 e closeout R5; PR #1364. Não representa autorização vigente após o reset de governança de 04/12/2026; R5 atual permanece NÃO APROVADO. |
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
- **Limitações:** sem Z80 I/O M-cycles, adapter/bridge integration, renderer, H/V counters, fetch pipeline, sprite evaluator, snapshot serializado/composto, PSG ou gameplay. Existe snapshot tipado device-local `SmsVdpSnapshotV1`; a escrita VDP não está ligada ao barramento de produção porque o commit edge físico do 315-5124 permanece UNKNOWN.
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
- **Evidence:** Zilog UM008001-1000, I/O cycle Figure 7 and instruction descriptions; approved R1 v0.3.18 §7.5. IN T3 remains an R1-bounded inference. No R1/R2/R5 files changed.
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
- **Next (supersedes the original capture plan):** run deterministic noise-sequence/rate and Tone-2 phase differentials against pinned, independently developed SMS1 emulators. Existing real-hardware recordings are optional corroboration only; no new physical capture is required.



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
- Full PSG machine integration remains **IN PROGRESS / BLOCKED** in this historical benchmark snapshot. **Superseded by R4/N02:** the pinned Gearsystem/Mesen2/ares differential for the Tone-0 volume-latch/DATA 12T sequence is complete (12/12, 12/12, 6/12); R4 accepted `CompletedIoWriteOperation` only for that exact scenario. The physical internal PSG latch edge remains UNKNOWN. Production integration still requires BUS-A07 resolution and an effect-specific machine path; no broader register/alias behavior is authorized.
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
- Primary executable comparison path: deterministic, pinned runs against at least two independently developed SMS1-capable emulators, with exact emulator release/commit, build options, machine profile, region, clock, BIOS state, test ROM SHA-256, write/input sequence and virtual-cycle spacing recorded.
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
- **Deliverable:** SUN-V2/`docs/sms/PSG_SMS1_REFERENCE_IMPLEMENTATION_AUDIT_001.md` *(existe em docs/sms/ na raiz atual, sem o prefixo SUN-V2/; ver AUDIT_SUN_V2_20261222)*.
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
- **Deliverable:** SUN-V2/`docs/sms/PSG_SMS1_DIFFERENTIAL_EXECUTION_PLAN_001.md` *(existe em docs/sms/ na raiz atual, sem o prefixo SUN-V2/; ver AUDIT_SUN_V2_20261222)*.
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
- **Governança (nota informativa histórica, não normativa; SUPERSEDIDA):** o contexto de continuidade fornecido pelo responsável em 04/12/2026 divergia de documentos então versionados. Essa divergência foi posteriormente resolvida pelo reset vigente de 07/12/2026: R1 v0.3.21 é baseline de trabalho, Gate R1 NÃO APROVADO; R2–R5 não aprovados. Não utilizar esta anotação histórica para determinar o estado atual.


---

## Reset de governança dos gates temporais — 2026-12-04 (REGISTRO HISTÓRICO SUPERSEDIDO)

**Decisão do responsável em 04/12/2026 — HISTÓRICA, não vigente:** naquele momento R0 permanecia APROVADO e R1/R2–R5 estavam NÃO APROVADOS. O registro de aprovação de R1 em 05/12/2026 (PR #1572) também é histórico e está supersedido pelas instruções atuais do projeto em 07/12/2026. O estado vigente é o resumo executivo no início deste arquivo: R0 APROVADO; R1 v0.3.21 baseline de trabalho, Gate R1 NÃO APROVADO; R2 BLOCKED / NÃO APROVADO após auditoria independente Manus; R3–R5 NÃO APROVADOS. Nenhum código de produção CHRONOS/V2 antes de R5 vigente.

- Branch de documentação: `governance/reset-r1-r5-status-2026-12-04`.
- A atualização preserva os registros históricos, SHAs, CI runs, closeouts e decisões anteriores; não apaga commits, não reescreve fatos passados e não reverte automaticamente o código já publicado.
- Documentos reconciliados nesta branch: `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md`, `R1_TEMPORAL_CONTRACTS.md`, `R2_CLOSEOUT.md`, `R3_CLOSEOUT.md`, `R4_ADVERSARIAL_REVIEW.md`, `R5_ARCHITECTURE_DECISION_DOSSIER.md`, ADR-0004 e ADR-0005.
- A inconsistência anterior entre ROADMAP e R4_ADVERSARIAL_REVIEW foi tratada: os estados de R4/R5 dos registros antigos são históricos, não aprovações atuais.
- A versão R1 v0.3.18/PR #1281 é baseline histórica a revisar. O gate R1 atual exige revisão do contrato, rastreabilidade, critérios de saída e aprovação explícita.
- R2/PR #1283 e CI #10798 permanecem artefatos históricos. Aderência ao R1 atual deve ser reavaliada antes de qualquer aprovação de R2.
- R3/P-A/P-D/P-E, R4 waivers/limitações e ADR-0004/0005 permanecem registros técnicos históricos. Não autorizam transição de gate ou produção na sequência atual.
- Componentes já presentes na main permanecem preservados para auditoria; este reset bloqueia novas ampliações de produção, não determina rollback automático.
- CI/merge da PR documental não promove gate técnico. Para arquivos Markdown, executar higiene documental e classificação de impacto; testes Rust não são pertinentes.

**Próxima etapa autorizada à época (04/12/2026; HISTÓRICA):** revisão e atualização do R1. Esta instrução foi concluída e supersedida pela aprovação de R1 v0.3.21 em 05/12/2026; não usar como próximo passo atual.


---

## R1 — auditoria inicial de lacunas (2026-12-04)

- Documento: `docs/temporal-core/R1_GAP_AUDIT_001.md`.
- R1-EXIT-02 foi identificado como critério existente sem ID e recebeu identificação explícita na seção 14; a rastreabilidade aponta para R2/R3/F6 conforme o tipo de requisito (C16 não recebe propriedade R2 artificial). Correção documental, ainda não aprovação do critério.
- README.md foi incluído na reconciliação: estados R1–R5 e autorização de produção atualizados; addenda antigos identificados como registros históricos.
- R1-AUD-005 identificado e corrigido documentalmente: R1-EXIT-03 agora admite HYPOTHESIS/INFERENCE com justificativa/limites explícitos, coerente com a §7.5; revisão integral permanece pendente.
- R1-AUD-004 foi resolvido documentalmente: §18 referencia o orçamento de 8,00 ms/frame como critério da máquina SMS integrada; R3 sintético e PSG device-local não contam como validação. Medição integrada permanece BLOCKED / NOT RUN.
- Issue #1270 reaberta para revisão R1; R1 permanece EM ELABORAÇÃO — NÃO APROVADO.
- Não iniciar R2/R3 nem código de produção antes dos gates vigentes.


---

## R1 v0.3.19 — auditoria de snapshot, replay e admissão (2026-12-04)

- Documento de auditoria: `docs/temporal-core/R1_GAP_AUDIT_002.md`.
- Rascunho R1 v0.3.19 atualizado em `R1_TEMPORAL_CONTRACTS.md`, ainda EM ELABORAÇÃO — NÃO APROVADO.
- Portada para o draft a emenda de publicação de deadline da issue #1409/PR #1408: conjunto `deadline_publish` separado de `deadline_cancel`, exceção D=P_owner estrita e sem reabrir W. Código/testes R2 da PR #1408 não foram transplantados.
- Snapshot/replay agora exige identidade/log/cursor compostos, payloads tipados/versionados por componente, WAIT/TW completo e consistência de INT acknowledge.
- Restore retry/fork agora tem proposta de `restore_operation_id` e `causal_line_id`, com tokens escopados à linha.
- **Decisão pendente do responsável:** issue #1451 — `accept_batch()` deve ser lote atômico ou prefixo durável? Recomendação técnica registrada: lote atômico. Nenhuma implementação alterada.
- R2 continua NÃO APROVADO; issues #1435/#1439/#1451/#1456/#1460/#1463 ficam como backlog de revalidação do modelo independente após R1.
- Nenhum código de produção foi alterado.


---

## Auditoria de rotina — continuidade após R1 v0.3.19 (2026-12-04)

**Main HEAD:** `b50350b731859af4aa5ebd25cc493c88d5e34447` (merge PR #1562).
**CI pós-merge:** NOT OBSERVED para esse SHA; CI de PR #1562 `47422812082` foi SUCCESS no HEAD exato `84cff84f5d0ac8bd2432d1aa6d23d5b1fcd1c90a4`. Jobs aplicáveis: change impact, V1 isolation, PowerShell, docs hygiene, Rust fmt/Clippy/tests/Release e quality/unit regression PASS. R2/R3/ROM-generator/workflow-validation SKIPPED; não contam como PASS.

### Publicações recentes

- #1552 MERGED: orçamento SMS base sem FM, teto de 8,00 ms/frame. Requisito registrado, não medição alcançada.
- #1555 MERGED: reset de governança R0–R5; main SHA `13e868ac1ad94c50ae038c0451fe769ae3f1da1e`.
- #1559 MERGED: README/PROJECT_INSTRUCTIONS/ROADMAP e auditoria inicial R1 reconciliados.
- #1560 MERGED: contrato documental do mixer SMS1 PSG/FM; sem implementação de mixer/DSP/CPAL/YM2413.
- #1562 MERGED: rascunho R1 v0.3.19 com emenda de deadline publication, snapshot/replay, WAIT/TW, IRQ acknowledge e restore lineage. R1 permanece EM ELABORAÇÃO — NÃO APROVADO.
- #1541 MERGED: correção do gerador de ROM diagnóstica; PR antiga #1540 encerrada como supersedida.

### PRs e issues relevantes

- **#1551 OPEN — QUARANTINE / NOT MERGEABLE:** branch 142 commits ahead e 5 behind/diverged em relação à main. CI/microbenchmark históricos PASS no HEAD antigo, mas capturas PCM/output-latch são de SHA anterior; PCM SUN × Ares continua BLOCKED sem renderer/mixer/resampler. Exigir reconciliação de branch, rerun de capturas no HEAD atual, revisão independente e preservação de hashes antes de qualquer merge. Não tratar Ares como prova física.
- **#1554 OPEN — STALE:** atualização operacional anterior de WORK_STATE baseada em main antiga; será substituída por este closeout de rotina. Não mesclar branch antiga.
- **#1524/#1553 CLOSED:** contrato de mixer republicado e integrado por #1560.
- **#1540 CLOSED:** supersedida pela #1541 merged.
- **#1546 CLOSED:** proposta antiga de build MAME obsoleta; estratégia atual mantém MAME source-only e Ares build.
- **#1557/#1558/#1561 CLOSED:** branches documentais supersedidas pelas PRs finais #1559/#1562.
- **#1270 OPEN:** issue de trabalho R1 reaberta.
- **#1409 OPEN:** emenda de deadline publication portada para R1 v0.3.19; ainda exige revisão/aprovação R1.
- **#1451 OPEN:** decisão do responsável pendente sobre semântica de `accept_batch()`.
- **#1435/#1439/#1456/#1460/#1463 OPEN:** lacunas de modelo R2 snapshot/replay/WAIT/IRQ a revalidar após R1.

### Estado dos subsistemas — sem promoção de escopo

| Subsistema | Estado delimitado |
|---|---|
| CHRONOS | Núcleo temporal e fundação do coordenador existentes; integração completa de participantes, agenda/dispatcher operacional e snapshot composto da máquina ainda incompletos. |
| Z80 | Fatias mínimas M1/NOP e Z80-IO-001; não é CPU completa, faltam instruções/prefixos amplos e integração completa de IRQ/NMI. |
| Bus/memória | SMS-MEM-001 e Sega Mapper validados no escopo publicado; decoder completo, SRAM/BIOS/I/O e snapshot composto pendentes. |
| VDP | SMS1 device-state core PASS delimitado; renderer, integração temporal e decoder Z80 I/O não concluídos. |
| PSG | Núcleo digital SMS1 PASS com limitações; ainda não integrado à máquina/CHRONOS/I/O/PCM. `Tone2NoiseClockPolicy::BlockUnresolved` preservado. |
| Áudio/YM2413 | Contrato de mixer documental publicado; sem mixer V2, PCM/DSP/resampler, CPAL ou YM2413 integrado. |
| Máquina SMS | F2-SMS-001 BLOCKED; não existe frame completo determinístico integrado. |
| Performance | PSG microbenchmark device-local existe; benchmark integrado `step_frame()` e frame pacing NOT RUN/BLOCKED. Teto de 8,00 ms não foi demonstrado. |

### Próximas ações

1. **Decisão do responsável:** `accept_batch()` deve ser lote atômico (recomendação) ou prefixo durável? R1-EXIT-02 permanece não satisfeito até decisão explícita.
2. Continuar revisão adversarial R1 v0.3.19, incluindo semântica exata de `input_cursor`, escopo de `restore_operation_id`/`causal_line_id`, participantes de deadlines e rastreabilidade C01–C16.
3. Após aprovação atual de R1, reconstruir/revalidar o modelo independente R2 contra o contrato atual; não portar automaticamente testes/código de branches antigas.
4. Somente após R5 vigente, retomar fatia vertical SMS. Não iniciar SG-1000, YM2413 ou novas otimizações de produção antes da máquina SMS integrada.

**Limites:** CI PASS não equivale a compatibilidade de jogos; microbenchmark PSG local não equivale a frame benchmark; SKIPPED não é PASS; capturas de emuladores de referência não são prova de hardware; nenhum código de produção CHRONOS/V2 foi alterado nesta sequência documental.


---

## Continuidade após auditoria de rotina — atualização de SHA (2026-12-04)

- PR #1563 MERGED: refresh de auditoria operacional e estado dos subsistemas; merge SHA `33529268671c85d6b4eb66831db8fbd10ba6010b`.
- CI da PR #1563: SUCCESS no HEAD `6c6c338b34a73426070d59ade732bb5e32dcd349`; CI pós-merge para o merge SHA não observado.
- R1 v0.3.19 permanece draft/não aprovado; issue #1451 continua aguardando decisão explícita sobre atomicidade de `accept_batch()`.


---

## Índice canônico R1 v0.3.19 — atualização final (2026-12-04)

- PR #1564 MERGED: README, PROJECT_INSTRUCTIONS e ROADMAP agora identificam R1 v0.3.19 como rascunho atual em `main`; v0.3.18/PR #1281 permanece histórico. Merge SHA `f0a9994aaa58334777b53ec52b2a6007d1a6b1a1`.
- CI da PR #1564: SUCCESS no HEAD exato `860e7f264516bb8b5eec7cfc5714e43cf4bb7dc8`; jobs aplicáveis de Rust fmt/Clippy/tests/Release, PowerShell, V1 isolation, docs hygiene e quality/unit regression PASS. R2/R3/ROM-generator/workflow-validation SKIPPED.
- CI pós-merge da main #47423764282 estava IN_PROGRESS no momento deste registro; não classificar como PASS até conclusão.
- Decisão do responsável sobre `accept_batch()` continua pendente na issue #1451; recomendação documentada: lote atômico. R1 permanece EM ELABORAÇÃO — NÃO APROVADO.


## Continuidade — auditoria adversarial do cursor e linhagem de replay (2026-12-04)

- R1-AUD-012: `input_cursor` não possui semântica formal de unidade/base e não está ligado ao accepted/applied log no R2 histórico. O snapshot R2 valida apenas inteiro não negativo; replay R2 mantém sequência e `applied_ids`, sem cursor. A recomendação é cursor como quantidade de entradas aplicadas, mas depende de decisão normativa em R1.
- R1-AUD-013: `SnapshotArtifact` e `ReplayState` não compõem identidade do replay, digest, ROM/estado inicial, `causal_line_id` ou `restore_operation_id`; R2 não prova retry/fork nem fencing entre linhas.
- R1-AUD-014: cabeçalho e resumo executivo inicial deste WORK_STATE foram marcados como históricos/supersedidos para eliminar contradição com o reset de 04/12/2026.
- Nenhum código de produção ou implementação R2 foi alterado. R1 continua draft/não aprovado; R2–R5 continuam não aprovados.


## Continuidade — falha parcial de accept_batch (2026-12-05)

- R1-AUD-015: `accept_batch()` executa `accept_input()` em sequência e pode devolver estado com prefixo se item posterior falhar; `test_replay.py` não contém teste discriminante de falha após admissão parcial.
- A semântica de lote atômico versus prefixo durável continua pendente na issue #1451. “Prossiga” não foi interpretado como escolha normativa.
- Não houve alteração de código Rust/Python, oracle R2 ou comportamento de produção. R1 segue draft/não aprovado; R2–R5 seguem não aprovados.


## Continuidade — deadline publication e participantes (2026-12-05)

- Refinamento de R1-AUD-006: o oracle R2 histórico valida presença do conjunto de participantes, mas compara D somente com P_owner e W; não verifica P_d dos não proprietários.
- O helper `machine()` em `test_deadlines.py` atribui progresso igual a todos os participantes, portanto os testes não discriminam D=P_owner com P_d não proprietário >=D.
- Após R1 vigente aprovado, R2-T06 deve testar essa fronteira e rejeitar sem mutação. Nenhuma implementação/oracle foi alterada.


## Continuidade — composição de WAIT/TW e IRQ/NMI no snapshot (2026-12-05)

- R1-AUD-016: R2-T09 modela WAIT/TW isoladamente, mas `TransactionRecord` do snapshot guarda apenas `wait_source` textual, amostras genéricas, progresso e marcador; não preserva orçamento/consumo TW, estado WAIT, próximo ponto T2/TW e token do ciclo.
- R1-AUD-017: R2-T10 modela parte do estado IRQ (IFF1/EI delay/transições/ledger), mas `InterruptRecord` do snapshot não contém IFF1/IFF2, EI delay, transições/identidades/ledger nem última fronteira de amostragem; o modelo auxiliar T10 não é composto no T11.
- T10 também não possui IFF2 no seu `IrqState`; revisar cobertura/escopo após R1 vigente aprovado, sem inferir efeitos físicos não evidenciados.
- R2-T11/T15 precisa provar snapshot/restore dos estados WAIT/TW e IRQ completos, sem repetir amostragem, TW ou commit.
- Nenhum código Rust/Python do oracle foi alterado. R1 continua não aprovado; R2–R5 não aprovados.


## Continuidade — gerações de deadline no snapshot (2026-12-05)

- R1-AUD-018: o modelo de deadlines R2 permite preservar geração terminal antiga e nova geração ativa para a mesma identidade; o modelo de snapshot rejeita qualquer repetição de identidade, mesmo com geração distinta.
- O teste de lifecycle cobre estados individualmente, mas não substituição/cancelamento + nova geração + snapshot/restore. É necessário decidir se tombstones/histórico devem ser preservados ou provar que a geração vigente basta para fencing de tokens antigos.
- Lacuna documental registrada em `R1_GAP_AUDIT_002.md`. Nenhum código Rust/Python ou oracle foi alterado. R1 permanece draft/não aprovado; R2–R5 permanecem não aprovados.


## Continuidade — metadados causais de deadline no snapshot (2026-12-05)

- R1-AUD-019: `Deadline` no modelo T06 contém proprietário, efeito, comutatividade, fase/evidência e microstep; `DeadlineRecord` no snapshot T11 não preserva esses metadados. O round-trip atual não prova que propriedade e arbitragem causal sobrevivem ao restore.
- Após R1 aprovado, T11 precisa compor o registro T06 completo e testar restore/dispatch sem alterar proprietário, fase, microstep ou ledger; nenhuma alteração de oracle/produção foi feita.
- R1 segue draft/não aprovado; R2–R5 seguem não aprovados.
## Continuidade — candidata R1 v0.3.20 e fechamento de decisões normativas (2026-12-05)

- Auditoria de `R1_TEMPORAL_CONTRACTS.md` e `R1_GAP_AUDIT_002.md` no `main` SHA `d6cee0ceeb64b52a2cbb47c0eabbd4598f970379` identificou duas lacunas normativas a fechar antes da aprovação: atomicidade de `accept_batch()` e semântica de `input_cursor`.
- Decisão do responsável: `accept_batch()` é **lote atômico**, sem prefixo durável. Pré-validação integral; qualquer erro preserva o `ReplayState` pré-lote. Regra registrada em R1 §16.11.10.
- `input_cursor` definido em R1 §16.10.13 como contagem zero-based de entradas consumidas, representando exatamente o prefixo `1..cursor` do log aceito one-based; cursor, ledger, identidade e digest devem apontar para o mesmo corte.
- R1 v0.3.20 candidata atualiza C11/C13, R2-T11/T12/T15 e rastreabilidade. Auditoria R1-AUD-011/AUD-012 reclassificada como decisão normativa fechada; AUD-015 e demais lacunas de composição continuam como validação R2, não decisão normativa R1.
- PR #1567 aberta: https://github.com/leonardo201800478/SUN/pull/1567. Branch `docs/r1-accept-batch-atomic-closeout`, baseada em `main` `d6cee0ceeb64b52a2cbb47c0eabbd4598f970379`; consultar a PR para o HEAD vigente, pois a revisão documental continua recebendo commits.
- A PR é documental; nenhum código Rust/Python, oracle R2 ou produção foi alterado. CI documental e revisão independente ainda pendentes. R1 permanece EM ELABORAÇÃO — NÃO APROVADO; R2–R5 não aprovados; produção CHRONOS/V2 continua bloqueada até R5 vigente.
- Próxima ação: concluir CI e revisão independente do SHA exato da PR #1567; confirmar R1-EXIT-01/02/03. Após merge e aprovação formal de R1, reconstruir/revalidar o oracle R2 contra v0.3.20; não transplantar implementação/testes históricos automaticamente.

## Sprint S1 — auditoria R2 contra R1 v0.3.21 (2026-12-05)

- **Baseline main inspecionada:** `fbbf77b356b9ebd8a74ff5a2a47513c31b94e42c`; R1 v0.3.21 blob SHA `090f9b271f36e59933e645f7c16d1c30862bf64a`.
- **Relatório:** `docs/temporal-core/S1_R2_V0_3_21_REVALIDATION_AUDIT.md`.
- **Resultado:** R2 **BLOCKED / NÃO APROVADO**. A inspeção estática encontrou incompatibilidades no R2 histórico: publicação de deadline não valida progresso de não proprietários; `accept_batch()` não prova atomicidade; `input_cursor` não está composto com log/digest/ledger; restore não modela `restore_operation_id`/`causal_line_id`; snapshot não preserva WAIT/TW completo, IRQ/NMI completo (incluindo IFF2/EI delay/transições), nem metadados causais completos de deadline; payloads tipados/versionados dos componentes obrigatórios não estão demonstrados.
- **Findings:** R2-S1-001..007 = FAIL por inspeção estática contra R1 v0.3.21; R2-S1-008..009 = BLOCKED por composição/atomicidade não demonstradas.
- **Testes:** 302 é a contagem inventariada no README, não resultado atual. Runner, unittest, mutation suite e execução Linux/Windows no candidato revalidado = NOT RUN. CI #10798 permanece evidência histórica contra R1 v0.3.18.
- **R2-B:** preservado como candidato não normativo; não transplantar automaticamente.
- **Produção:** NO CODE CHANGE; nenhuma alteração funcional Rust/Python foi feita nesta auditoria. Nenhum gate R3–R5 promovido.
- **Próximo:** corrigir T06/T11/T12/T15 e executar regressão discriminante no SHA exato; somente após revisão adversarial e CI aplicável PASS preparar closeout/aprovação R2.


### Addendum — correções R2 T06/T12 na branch candidata (2026-12-05)

- `deadline_reference.py`: `publish_deadline()` agora valida D estritamente posterior ao progresso de cada participante não proprietário; testes cobrem P_d=D e P_d<D com D=P_owner/microstep.
- `replay_reference.py`: `accept_batch()` simula a admissão antes da publicação, rejeita duplicidade intra-lote e retry parcial, aceita somente retry que corresponda a uma fronteira de lote previamente registrada e retorna o estado pré-lote em falha.
- `ReplayState.accepted_batches` preserva a partição do log por chamadas atômicas; validação exige que o flatten dos grupos corresponda exatamente ao log aceito. Isso impede retry de subconjunto de uma chamada multi-item.
- Testes novos: +2 em `test_deadlines.py` e +6 em `test_replay.py`. O inventário passa a 310 casos declarados; mutation runner ampliado com quatro mutantes específicos de T06/T12.
- Estado: alterações apenas no oráculo Python de verificação e seus testes, sem produção Rust/V2. CI do SHA final ainda precisa confirmar os resultados.


### Addendum — composição causal replay-log/cursor no snapshot (2026-12-05)

- `snapshot_reference.py` agora define `ReplayLogEntry` e `ReplayLog` imutáveis; o digest SHA-256 é calculado sobre representação canônica contendo replay_id, ROM SHA-256, perfil, hash do estado inicial, versão do contrato/modelo e sequência ordenada de entradas aceitas.
- `MachineState` registra `replay_id`, `causal_line_id`, `input_cursor`, `consumed_input_ids` e referência ao log; `SnapshotArtifact` inclui a mesma referência de log. Captura/restore validam identidade, digest, sequência one-based, monotonicidade temporal, faixa do cursor e igualdade exata do ledger com o prefixo consumido. Log ausente produz `UnsupportedSnapshot`; divergência no artefato produz `IncompatibleSnapshot`.
- Testes T11 ampliados: round-trip com cursor 123 e log de 123 entradas; cursor acima de accepted_count; prefixo divergente; digest/identidade divergentes; log ausente; referência do artifact divergente.
- Inventário declarado atualizado de 310 para 314 testes, com `test_snapshot.py` 37 casos. Isso é inventário, não PASS.
- CI #47518363357 no SHA `f54b7562805ea44124bd54fb53822621f14854a2` confirmou o runner R2 e checks aplicáveis PASS antes desta composição. A composição replay-log/cursor foi adicionada depois e exige nova CI no SHA final.
- Findings: R2-S1-003 agora FIXED IN CANDIDATE; R2-S1-004..007 continuam abertos. R2 permanece BLOCKED; nenhum gate posterior promovido.


### Addendum — vínculo do cursor a efeitos consumidos (2026-12-05)

- `MachineState` recebeu `consumed_input_effects`, um registro por entrada no prefixo consumido. Cada registro identifica o input e o efeito; classifica-o como `committed` ou `pending_transaction`.
- Efeito comprometido associado a transação deve existir no ledger `committed_effects` dessa transação. Efeito pendente exige transação presente no mesmo snapshot e identidade de efeito em `pending_effects`. Cursor não pode avançar sem registro correspondente; isso modela a regra R1 de entrega causal e efeito incorporado ao corte.
- Teste T11 comprova restore de uma entrada cujo efeito iniciou transação ainda pendente, preservando tanto o registro de consumo quanto a transação. Casos de efeito ausente e prefixo divergente rejeitam sem artefato.
- Mutation runner ganhou três mutantes: bypass do digest, bypass do cursor/prefixo e aceitação de entrada consumida sem registro de efeito. Total de mutantes do inventário: 16 snapshot, 10 replay e 3 deadline.
- Inventário declarado: 315 testes; `test_snapshot.py` 38. A contagem não é resultado de execução.
- **R2-S1-003:** FIXED IN CANDIDATE (aguarda CI do SHA com a composição completa). R2 continua BLOCKED.


### Addendum — identidade de restore, fork causal e fencing (2026-12-05)

- `restore()` no oráculo T11 agora exige `restore_operation_id` e `parent_causal_line_id`. Cada operação é registrada em `RestoreRegistry` com fingerprint do snapshot e linha pai.
- Retry do mesmo ID + mesmo snapshot + mesma linha pai retorna a mesma `causal_line_id` e não cria novo registro. Reutilização com snapshot/pai divergente retorna `InvalidInput` sem alterar estado ativo ou registry.
- ID de operação distinto no mesmo snapshot/pai cria linha filha distinta e determinística. O snapshot original permanece imutável e reutilizável.
- `LineToken` carrega identidade da linha; `validate_line_token()` rejeita tokens do pai e de linhas irmãs na linha restaurada.
- Testes T11 adicionados para IDs obrigatórios, retry idempotente, divergência, forks irmãos e token fencing. Mutation runner ganhou dois mutantes de divergência de restore ID e aceitação de token cross-line.
- Inventário declarado: 320 testes; `test_snapshot.py` 43. Mutation inventory: 18 snapshot/restore, 10 replay, 3 deadline. Não é resultado de execução.
- **R2-S1-004:** FIXED IN CANDIDATE; CI do SHA final pendente. R2 permanece BLOCKED; R2-S1-005..009 ainda não fechados.


### Addendum — payload tipado de WAIT/TW no snapshot (2026-12-05)

- `TransactionRecord` agora compõe `WaitCycleRecord` tipado: `automatic_tw`, `external_wait`, `fixture_wait` ou `unknown`; TWs automáticos requeridos/consumidos; TWs externos consumidos; amostras identificadas com ponto/instante/nível; estado WAITING/RUNNING; próximo ponto de amostragem; token e progresso.
- A validação impede orçamento TW negativo/excedido, TW automático em fonte não automática, divergência do progresso da transação, WAITING sem próximo ponto e conversão de UNKNOWN em nível conhecido. `wait_source` textual sem payload tipado é rejeitado.
- Testes T11 cobrem round-trip de automatic TW, external WAIT, fixture WAIT, fonte UNKNOWN e rejeições de orçamento/progresso/nível. Mutation runner recebeu três mutantes para payload ausente, UNKNOWN e orçamento TW.
- Inventário declarado: 324 testes; `test_snapshot.py` 47. Mutation inventory: 21 snapshot/restore, 10 replay, 3 deadline. Não é resultado de execução.
- **R2-S1-005:** FIXED IN CANDIDATE; CI pendente no SHA que inclui WAIT/TW. R2 permanece BLOCKED; R2-S1-006..009 seguem abertos.


### Addendum — composição integral IRQ/NMI/INT acknowledge no snapshot (2026-12-05)

- `InterruptRecord` agora inclui `IFF1/IFF2`, `ei_delay`, transições identificadas INT/NMI futuras e aplicadas, instante comum de cada transição, última fronteira de amostragem, `nmi_edge_pending`, interrupção aceita, `acknowledge_started` separado de `acknowledge_active`, vetor e ledger de efeitos por dispositivo.
- `DeviceAckEffect` preserva identidade do dispositivo/efeito, presença, estado de commit e instante de commit por subefeito. Agregado PRESENT sem ledger por dispositivo é inválido. Commit/presença/fronteira UNKNOWN durante acknowledge ativo gera `UnsupportedSnapshot`.
- Validação exige transições APPLIED não posteriores à última fronteira e FUTURE estritamente posteriores; acknowledge/vector exige INT aceita e acknowledge iniciado. NMI permanece distinta de INT acknowledge.
- Testes T11 adicionados para IFF/EI, transições futuras/aplicadas, limites de amostragem, acknowledge iniciado/ativo, vetor, efeitos parciais por dispositivo e UNKNOWN. Mutation runner recebeu três mutantes para aceitação de vetor sem INT/ack, transição futura no corte e ausência de ledger por dispositivo.
- Inventário declarado: 330 testes; `test_snapshot.py` 53. Mutation inventory: 24 snapshot/restore, 10 replay, 3 deadline. Não é resultado de execução.
- **R2-S1-006:** FIXED IN CANDIDATE; CI pendente no SHA com composição IRQ/NMI. R2 permanece BLOCKED; R2-S1-007..009 ainda abertos.


### Addendum — descritores causais de deadline e cancelamentos no snapshot (2026-12-05)

- `DeadlineRecord` agora preserva owner, `effect_identity`, comutatividade, `phase_order` + `phase_evidence` e microstep, além de identidade/geração/instante/estado/ledger/erro.
- `MachineState.pending_cancellations` preserva cancelamentos ainda não arbitrados com owner, identidade/geração, instante, microstep e fase/evidência. A validação exige correspondência com deadline e owner; se C<=D ainda está pendente, W não pode ter fechado através de D.
- Histórico de deadline com a mesma identidade e gerações distintas é permitido quando gerações anteriores estão terminais (CANCELLED/SUPERSEDED/COMPLETED/FAILED); uma geração antiga ainda viva impede snapshot. Identidades de efeito permanecem únicas.
- Testes T11 cobrem round-trip dos metadados e cancelamentos, geração antiga superseded + geração nova scheduled, bloqueio de W com cancelamento supressor pendente e validação de owner/effect/phase/microstep. Mutation runner ganhou três mutantes de geração, cancelamento/W e consistência de fase.
- Inventário declarado: 334 testes; `test_snapshot.py` 57. Mutation inventory: 27 snapshot/restore, 10 replay, 3 deadline. Não é resultado de execução.
- **R2-S1-007:** FIXED IN CANDIDATE; CI pendente. R2 permanece BLOCKED; R2-S1-008..009 continuam abertos.


### Addendum — payloads opacos/versionados dos componentes obrigatórios (2026-12-05)

- `MachineState` agora declara `profile_revision`, `required_components` e `component_payloads`. Cada `ComponentStatePayload` preserva identidade/tipo, perfil/revisão, versão de schema, bytes opacos e SHA-256.
- O conjunto obrigatório é explícito por perfil; o fixture SMS de referência declara CPU/microsequência, transações de barramento, VDP, PSG e IRQ/NMI. O modelo não cria campos físicos nem importa estruturas de produção.
- Captura rejeita componente obrigatório ausente como `UnsupportedSnapshot`; validação rejeita payload malformado, versão desconhecida, digest divergente ou revisão incompatível. Restore compara a revisão do artifact com o estado ativo e falha sem substituir o estado.
- Testes T11 adicionados para round-trip dos payloads, componente ausente, digest/versão/revisão inválidos e incompatibilidade de revisão no restore. Mutation runner ganhou três mutantes de presença, digest e revisão.
- Inventário declarado: 338 testes; `test_snapshot.py` 61. Mutation inventory: 30 snapshot/restore, 10 replay, 3 deadline. Não é resultado de execução.
- **R2-S1-008:** FIXED IN CANDIDATE; CI pendente. R2 permanece BLOCKED somente com R2-S1-009/T15 ainda aberto, além de revisão adversarial e validação completa no SHA final.


### Addendum — T15 cross-subsystem rejection matrix (2026-12-05)

- `test_atomicity.py` recebeu matriz de captura/restore para log/digest inválido, payload obrigatório ausente, acknowledge UNKNOWN e cancelamento supressor com watermark já fechado.
- Para cada caso, a captura retorna INVALID_INPUT/UNSUPPORTED sem artefato; restore retorna INCOMPATIBLE sem substituir estado ativo e sem alterar o `RestoreRegistry` previamente estabelecido.
- Total atual declarado: 339 testes em 17 módulos (61 T11, 36 T12, 80 T06/deadline, 11 T15/atomicidade); mutation inventory 30 snapshot/restore, 10 replay e 3 deadline. Inventário não é PASS.
- **R2-S1-009:** FIXED IN CANDIDATE. Todos os nove findings estão com correção candidata; gate R2 segue BLOCKED até CI completa no SHA final, mutation suite integral, duas execuções determinísticas, evidência Linux/Windows e revisão adversarial.


### CI FAIL e correções imediatas — R2 candidato (2026-12-05)

- CI run **#47520290951**, SHA `ed884f51d0def9b6ab381cfc8d406ce1fbe36df0`: `CHRONOS R2 Python reference tests (Windows)` = FAIL. Resultado do runner: 339 testes, 61 errors, 1 failure; mutation_status FAIL. Os 61 errors foram causados pelo import ausente de `build_component_payload` e demais símbolos novos no `test_snapshot.py`; não são falhas semânticas independentes.
- A falha T15 foi real: caminhos de rejeição antecipada em `restore()` retornavam um `RestoreRegistry` vazio em vez de preservar o registry fornecido. Corrigido movendo a validação/normalização do registry para o início e retornando o mesmo registry em todas as rejeições.
- Correções registradas nos commits `0c958bcb89b07d4d551016ff1993f8f300811cfa` (imports completos) e `990faca7f7c9c844807cb944030d1c6122763df4` (preservação do registry).
- Resultado atual: CI do novo HEAD ainda precisa executar. Não promover os 339 casos a PASS; R2 permanece BLOCKED.


### CI FAIL 2 e ajuste de expectativa de linha causal (2026-12-05)

- CI run **#47520554599**, SHA `3e8973f3b0b94426eb1b2f2ec2ec2de9618fa2dc`: runner executou 339 testes, **0 errors / 1 failure**. O único caso era `test_every_bus_transaction_control_state_round_trips`, que ainda comparava o estado restaurado diretamente ao estado fonte e ignorava a nova `causal_line_id` filha exigida pelo restore.
- A implementação passou os demais 338 testes; mutation_status ficou FAIL porque a suíte-base tinha essa falha.
- Expectativa corrigida no commit `549ed3bdd616c0a6f1d6210333932b4ff2b10891`: o round-trip agora compara todos os campos e aceita apenas a alteração causal esperada da linha restaurada.
- Nova CI no HEAD posterior pendente; não declarar PASS antes do runner + mutation suite completos.


### Mutation-suite finding — alvo compartilhado T11/T15 (2026-12-05)

- No SHA `bfe980eb80eadafd8a2601c4a5d42a067f11541d`, os 339 testes-base passaram (0 errors, 0 failures), mas a mutation suite ficou FAIL: o mutante `B_snapshot_closes_watermark_through_pending_cancellation` matou o teste T11 esperado e também o caso duplicado de cancelamento em T15, que o runner classificou como unrelated.
- Ajuste em `7199f2728bcd4036e57574343fb24315ba158384`: removido o cenário duplicado de cancelamento da matriz T15; T11 mantém o teste dedicado e o mutation target exclusivo. T15 continua cobrindo três subsistemas independentes: log/digest, componente ausente e IRQ UNKNOWN.
- A suíte-base e mutation suite precisam ser repetidas no novo SHA; não declarar PASS antes do resultado.


### Mutation-suite FAIL detalhado e correção de 5 alvos (2026-12-05)

- CI run **#47521279530**, SHA `da1dd0edfc78b1d9f910c6b8b6aec6fec331190a`: **339/339 testes PASS**, 0 errors, 0 failures. Mutation suite: **38 KILLED, 2 SURVIVED, 3 BLOCKED** (43 mutantes).
- Os cinco alvos não KILLED eram desatualizados após a composição T11: um usava o antigo marcador de restore; dois mutavam o agregado de acknowledge enquanto a validação por dispositivo continuava protegendo a mesma propriedade; um usava a antiga condição acknowledge_active/vector em vez de acknowledge_active=>acknowledge_started; e um mutava a checagem TW fora do novo predicado composto.
- Atualizado `run_mutation_tests.py` no commit `d5fd9b436c68202c33f014030aa5c4f9ef4b8ab7` para apontar cada mutante à invariável tipada atual: restore de deadline FAILED, commit por dispositivo/W, acknowledge_started, e budget TW. A alteração não enfraquece a validação; alinha o mutation testing à autoridade dos campos tipados.
- Próximo gate de execução: repetir 339 testes + 43 mutantes no SHA que contém esses alvos corrigidos. Não declarar mutation PASS antes disso.


### Mutation-suite FAIL 3 — autoridade do ledger por dispositivo (2026-12-05)

- CI #47521561108, SHA `0624384f912c434b9f8cd3210b86a0cc16ebfaa0`: 339/339 testes PASS; mutation suite **41 KILLED, 2 SURVIVED, 0 BLOCKED**.
- Os dois sobreviventes mutavam as checagens agregadas de acknowledge (commit pendente exige acknowledge ativo; commit pendente não pode cruzar W), mas o ledger tipado por dispositivo já aplicava ambas as regras, tornando os mutantes redundantes.
- Correção em `566231468242bef93cdae7d97abdbd08d713c9e7`: os registros por dispositivo passam a ser autoridade para presença/commit/limite causal; os campos agregados são apenas resumo e não duplicam validação temporal. Isso torna os mutantes discriminantes sobre o ledger efetivamente normativo.
- Nova CI deve confirmar 43/43 mutantes KILLED no mesmo SHA; R2 permanece BLOCKED até então.


### Addendum — microsteps pendentes no corte causal (2026-12-05)

- A revisão adversarial da cláusula R1 §16.10.2 identificou que o snapshot preservava o nível de microstep de deadlines/cancelamentos, mas ainda não tinha coleção explícita dos **microsteps pendentes** no corte.
- `MachineState.pending_microsteps` agora preserva registros tipados com identidade, owner, identidade da obrigação, geração, instante comum, nível de microstep e `causal_line_id`.
- Validação rejeita identidade duplicada, owner/obrigação ausente, geração/nível inválido, microstep no watermark fechado e registro pertencente a outra linha causal. Restore renova o `causal_line_id` de cada microstep pendente para a linha filha; retries idempotentes preservam o mesmo conjunto e o snapshot fonte permanece imutável.
- Testes T11 adicionados: round-trip/forks, rejeições de watermark/linha/identidade e retry idempotente. Mutation runner recebeu três mutantes (watermark, linha pai e perda de microsteps no restore).
- Inventário atual declarado: **342 testes**; `test_snapshot.py` 64. Mutation inventory: **33 snapshot/restore, 10 replay, 3 deadline**. A CI #47521802638 (339/339 + 43/43) é evidência do SHA anterior e não valida esta adição.
- Próxima ação: repetir runner, mutation suite e jobs aplicáveis no SHA com pending microsteps; R2 permanece BLOCKED até esse resultado e revisão adversarial final.


### CI PASS — candidata R2 antes de pending_microsteps (2026-12-05)

- Run **#47521802638**, SHA 47fd6cc6668f589867c1c008d2ca676af4f8ebc8, job CHRONOS R2 Python reference tests (Windows) = SUCCESS.
- R2: **339/339 PASS**, 0 failures, 0 errors; mutation suite **43/43 KILLED**, 0 SURVIVED, 0 BLOCKED.
- Metadados: Python 3.14.4; runner Windows-2025Server 10.0.26100-SP0; seed 20261125; oracle SHA-256 3e27b3d387b0af3fa30fd78626e8fd3cc00e1ef289e7b68192c5b3d838a494fb; runner SHA-256 b023d9e0a916412c4ece649741f25cb10b1a4c7e81b654cf47b5bf92a968eb45.
- P_d/H_d isolated candidate tests = PASS. R2-B dispatch/restore candidate suite = PASS; first_divergence=None; mutation checks R2-B **23/23 KILLED**.
- Outros checks do run: Windows Rust workspace PASS, quality/unit regression PASS, PowerShell PASS, V1 isolation PASS, documentation hygiene PASS. R3 prototype tests e workflow validation = SKIPPED, não PASS.
- A CI ocorreu antes da adição de pending_microsteps. O HEAD atual contém 342 testes/46 mutantes e precisa de nova execução. Linux não executa suítes de teste executáveis pela política do workflow ci.yml; Linux é limitado a classificação de paths, higiene documental, lint de workflow e agregação de status.


### CI FAIL — pending microstep mutation anchors/target multiplicity (2026-12-05)

- CI #47522344517, SHA c9ff8d0b66ccf0cdeb93b4f9d92042734f821dc6: **342/342 testes PASS**, 0 errors, 0 failures; mutation suite **44 KILLED, 0 SURVIVED, 2 BLOCKED**.
- Um mutante ainda apontava ao antigo formato de restore de deadlines FAILED (restored = replace(artifact.state, causal_line_id=child_line)); atualizado para a linha causal no novo replace composto.
- O mutante de perda de pending_microsteps atingia corretamente dois testes (fork/round-trip e retry idempotente), mas o executor aceitava apenas um alvo e classificava o segundo como unrelated; o alvo agora aceita tupla de testes e exige AssertionError em todos, sem falhas alheias. O teste de fork também agora usa dois restore_operation_id distintos e verifica comprimento antes de indexar.
- Correções nos commits 7c3d043d87edb12fd992704e113eeb21a053201f e f948bf38a0acd78563df2b35236547db09a8fcb5. Nova CI integral pendente; R2 segue BLOCKED.


### CI FAIL — mutantes com múltiplos testes discriminantes (2026-12-05)

- CI #47522591325, SHA 6356da92a753b38b47b02bbdda37a5d070334984: **342/342 testes PASS**, 0 errors, 0 failures; mutation suite **41 KILLED, 0 SURVIVED, 5 BLOCKED**.
- Os cinco BLOCKED tinham AssertionError no alvo principal, mas a mesma mutação também afetava testes de fronteira que exercitam a mesma invariável: C=D causal order; restore de deadline FAILED/lifecycle; append same-time/logical order; prefixo aplicado; digest replay log/T15.
- O executor já suporta múltiplos alvos. Atualizados os cinco target_test para declarar todos os testes discriminantes afetados, exigindo AssertionError em cada um e zero falhas alheias.
- Correção no commit 99caa27f4171dda5d3c4928627059294c674c1c7. Nova CI integral pendente; R2 segue BLOCKED.


### CI PASS — pending_microsteps e mutation suite completa (2026-12-05)

- Run **#47522859339**, SHA a23fd2670e446f07a9e02f6f0518d84f8d2e7737, job CHRONOS R2 Python reference tests (Windows) = SUCCESS.
- R2: **342/342 PASS**, 0 failures, 0 errors; mutation suite **46/46 KILLED**, 0 SURVIVED, 0 BLOCKED.
- P_d/H_d isolated candidate tests = PASS. R2-B dispatch/restore = PASS; first_divergence=None; R2-B mutation suite **23/23 KILLED**.
- Outros checks: Windows Rust workspace PASS; Windows x64 quality/unit regression PASS; PowerShell PASS; V1 isolation PASS; documentation hygiene PASS. R3 prototype tests e workflow validation = SKIPPED, não PASS.
- O HEAD validado contém explicitamente pending_microsteps, sua validação de watermark/linha causal e renovação de causal_line_id no restore. Evidência vinculada ao SHA acima.
- Linux executable suites = NOT RUN conforme política de .github/workflows/ci.yml: runners Linux ficam limitados a path classification, documentação, workflow lint e status aggregation. Os testes executáveis são executados em Windows x64.
- **R2 permanece aguardando revisão adversarial final e closeout formal.** Nenhum código de produção CHRONOS/V2 foi alterado.


## Atualização operacional — 2026-12-05 — CI integral da revalidação R2

- PR #1575 permanece aberta, não mesclada; branch `audit/r2-r1-v0-3-21-revalidation`.
- SHA validado: `5fa3ee235b646b36cc5fab47a59c88de0f3e5b30`; CI #47527021757 / run 13107: SUCCESS — https://github.com/leonardo201800478/SUN/actions/runs/47527021757.
- R2 runner determinístico: duas execuções completas PASS (345/345 cada); `python -m unittest -v`: 345/345 PASS; mutation suite: 49/49 KILLED, zero SURVIVED/BLOCKED; `first_divergence=null`; worktree CLEAN. Ambiente: Windows Server 2025 x64, Python 3.14.4, `PYTHONHASHSEED=0`.
- P_d/H_d isolado: 62/62 PASS. R2-B isolado: 384/384 PASS, mutation suite 23/23 KILLED, `first_divergence=null`, worktree CLEAN.
- Rust workspace Windows x64: fmt, Clippy, testes e build Release PASS. PowerShell, isolamento V1 e higiene documental PASS.
- R3 disposable prototypes, SMS1 PSG diagnostic generator e workflow validation: SKIPPED. Linux executable suites: NOT RUN; workflow reserva Linux para classificação de paths, higiene documental, lint de workflow e agregação de status.
- Revisão dirigida dos caminhos alterados em T06/T11/T12/T15 e comparação com R1 v0.3.21 não identificou finding adicional confirmado nesta passagem. Revisão adversarial independente/closeout e aprovação explícita de R2 continuam pendentes.
- Nenhum código de produção CHRONOS/V2 foi alterado. Não iniciar R3 nem produção antes do gate R2 formalmente aprovado e da sequência R3–R5 concluída.


## Continuidade — auditoria adversarial AUD-002/AUD-005/AUD-003 (2026-12-05)

- Branch: audit/r2-r1-v0-3-21-revalidation; PR #1575 OPEN, não mesclada.
- AUD-002: revisão estática adicional sem novo defeito confirmado; evidência anterior continua vinculada ao SHA 464450ea.
- AUD-005: corrigida candidata de integridade ResourceLedger; reservas precisam corresponder exatamente aos efeitos pendentes/comprometidos. Testes de efeito ausente, órfão, duplicado e rejeição atômica via accept_batch().
- AUD-003: 56/56 mutantes têm expected_failure_fragment; ausência retorna INVALID; AssertionError genérico sem fragmento não pode ser KILLED.
- Código/teste candidato: edc734fb3527908191499ce57947ad5d3ca326c1. CI NOT RUN; executar runner determinístico duas vezes, unittest completo, mutation suite 56/56, P_d/H_d, R2-B, Windows Rust quality, PowerShell, V1 isolation e docs hygiene no SHA exato.
- Não preparar closeout nem promover R2 antes da revisão adversarial independente e aprovação explícita. Nenhuma produção CHRONOS/V2 antes de R5.

## Continuidade R2 — AUD-008 (2026-12-06)

- Revisão adversarial estática encontrou que RestoreRegistry aceitava uma linha filha causal forjada no retry idempotente.
- Correção candidata autentica `restored_causal_line_id` pela derivação determinística da operação, parent line e snapshot fingerprint.
- Teste e mutante discriminante adicionados; commits `b4aae79d`, `e0bc60d5`, `5189bfbe`.
- CI #47672973587 (HEAD predecessor) não valida esta correção. Nova execução pendente no HEAD atualizado.
- R2 permanece BLOCKED / NÃO APROVADO. Não iniciar R3–R5 ou código de produção antes das aprovações mandatórias.


## R2 — revalidação do executor de mutação R2-B (2026-12-07)

- PR #1578 merged somente na branch `audit/r2-r1-v0-3-21-revalidation`; merge SHA `d9eb58fc7fc8b74ab955e8043e795828aee12294`. Nenhum merge na main.
- Correção: subprocesso executa somente IDs fully-qualified do mutante; suíte integral continua separada; classificador estrito preservado (AssertionError no alvo + marcador exato).
- CI #47830273489, SHA validado `09fd9d1554e6b01cb2fe80ceab02da37bd0783f8`: R2 378/378 + 57/57 KILLED; R2-B 401/401 + 23/23 KILLED; P_d/H_d PASS; zero failures/errors; `first_divergence=null`; worktree CLEAN. Rust fmt/Clippy/test/Release, PowerShell, V1 isolation, change-impact e aggregate PASS. PSG/R3/workflow validation/docs hygiene SKIPPED.
- A primeira execução #47828521107 falhou por newline escapado incorretamente na fixture do novo teste de isolamento (400/401); corrigida em `09fd9d1`. A execução #47830273489 passou integralmente.
- **Estado:** finding do executor R2-B FIXED / AUTOMATED PASS. PR #1575 ainda requer CI no HEAD final após sincronização documental e revisão adversarial independente. R2 continua BLOCKED / NÃO APROVADO; R3–R5 e código de produção CHRONOS/V2 permanecem bloqueados.

## Publicação R2 para auditoria independente — 2026-12-07

- **Publicação:** PR #1580 merged na `main`, merge SHA `ff187dd4b59b93593282bd7698078c4faf8df3ea`.
- **Brief:** `SUN-V2/verification/r2_reference/ANTIGRAVITY_AUDIT_BRIEF.md`; executar auditoria independente pelo Antigravity no VS Code, sem alterações automáticas no repositório.
- **CI pós-merge #47833816043:** SUCCESS no SHA exato da main. R2 378/378 PASS, 57/57 mutantes KILLED; R2-B 401/401 PASS, 23/23 mutantes KILLED; P_d/H_d PASS; zero failures/errors; `first_divergence=null`; worktree CLEAN. Windows Rust fmt/Clippy/test/Release, PowerShell, V1 isolation, change-impact, docs hygiene e agregador PASS. PSG, R3 e workflow validation SKIPPED.
- **Auditoria independente:** NOT RUN / PENDING. Não confundir automação verde com revisão adversarial independente.
- **Gate:** R2 permanece BLOCKED / NÃO APROVADO até relatório independente, correções em PRs separadas, closeout e aprovação explícita. R3–R5 e produção CHRONOS/V2 continuam bloqueados.


## R2 audit correction cycle — 2026-12-07 (superseded status, retained as history)

The initial status below was superseded by the completed correction sequence recorded in the following addenda. Do not use the pending-PR status from this historical snapshot as current. The authoritative current state is the latest section in this file and `docs/temporal-core/R2_AUDIT_2026-12-07_CORRECTIONS.md`.


## Correções da auditoria R2 — atualização final 07/12/2026

- **Integradas:** #1587 (AUD-007), merge `e6d1c6b548b929bfc9a158206c4f99548d9ebc5f`; #1582 (AUD-001), merge `ddf9406033b5531ecd6d38a4cb593d0b17b4ed3f`; #1584 (AUD-003), merge `6346e7b526db32d104ed200c9137edd968974829`; #1585 (AUD-004), merge `0bda97409892564a73a5f18f5f1bb35a4d51847b`; #1586 (AUD-005/006), merge `aa45c205759f95bd82cbde64b37bd673e8fe8ecb`; #1583 (AUD-002), merge `27137db560cb8c933a6db2034f7b464d195daf0a`.
- AUD-002 CI #47868687909 SUCCESS no head `7981c780e87a224631f641387eb1196cb30b87bc`: 397/397 testes PASS e 58/58 mutantes KILLED.
- **AUD-008:** PR #1588, branch `docs/r2-aud-008-reconciliation`, única PR aberta; CI final deve ser verificada no head atual. Reconciliará R1 blob/commit, histórico R2, correções e estado do gate.
- Matriz completa: `docs/temporal-core/R2_AUDIT_2026-12-07_CORRECTIONS.md`.
- **Gate:** R2 permanece BLOCKED / NOT APPROVED até auditoria independente, closeout e aprovação explícita. Não iniciar R3 nem produção CHRONOS/V2.


## AUD-002 integrada — 07/12/2026

PR #1583 foi integrada na main, merge SHA `27137db560cb8c933a6db2034f7b464d195daf0a`. CI #47868687909 SUCCESS no head `7981c780e87a224631f641387eb1196cb30b87bc`: 397/397 testes PASS e 58/58 mutantes KILLED. A matriz de mutation testing preserva os mutantes anteriores e inclui os novos casos de batch preflight e proprietário não declarado. AUD-008 (#1588) foi integrada, merge SHA `516d5c8737d3d03a1ff2aebd08647698d3785183`, CI #47870554968 SUCCESS. Resta a auditoria independente/closeout do gate R2. R2 permanece BLOCKED / NOT APPROVED.


## AUD-008 integrada — 07/12/2026

PR #1588 foi integrada na main, merge SHA `516d5c8737d3d03a1ff2aebd08647698d3785183`. CI #47870554968 SUCCESS no head `09f939bfe39fb139bebdea22260a2b99f88ec59d`: Windows Rust workspace regression, PowerShell, V1 isolation, change-impact, CHRONOS R2 Python suite, documentation patch hygiene e quality/unit regression PASS. As PRs #1582–#1588 estão integradas. R2 permanece BLOCKED / NOT APPROVED até auditoria independente, closeout formal e aprovação explícita. Próxima ação: gerar brief Antigravity novo no SHA final e executar a revisão adversarial independente; não iniciar R3 nem produção CHRONOS/V2 antes dos gates.


## Auditoria independente Manus — 07/12/2026

- **Alvo auditado:** `main` SHA `1518fea3c79a88bea6762c90ce60cb87bdf36b3e`; método declarado pela Manus: checkout somente leitura, inspeção estática e testes focalizados; worktree limpo ao final.
- **Parecer:** B — BLOCKED. O resultado não valida CI integral, suíte integral ou campanha completa de mutação no SHA auditado.
- **AUD-001:** FAIL também em `verification/r2_reference/deadline_reference.py::publish_deadline`; PR #1593 integrou a correção inicial e regressões discriminantes (CI #47893017695 PASS); o follow-up #1598 move a guarda também antes da validação de conversões.
- **AUD-002:** FAIL apenas em R2-B; PR #1596 torna falha tardia de lote atômica e valida a correspondência exata entre efeitos reservados e ledger pendente/comprometido (CI #47893990469 PASS). Não transferir esse resultado ao oracle R2 principal.
- **AUD-003:** PASS focalizado (60 testes); não é cobertura integral.
- **AUD-004:** NEEDS CONTRACT INTERPRETATION para conjunto vazio/owner omitido; não alterar R1 para acomodar comportamento observado.
- **AUD-005:** BLOCKED para equivalência diferencial T11/T12 de R2-B; snapshot reduzido é candidate-local, não segundo oracle equivalente.
- **AUD-006:** NEEDS CONTRACT INTERPRETATION para prova/proveniência de `phase_order`; não inferir fase física.
- **AUD-007:** PASS focalizado (19 testes por árvore); campanha integral de mutação NOT RUN.
- **AUD-008:** FAIL documental; esta reconciliação marca R1 v0.3.19 como supersedida, atualiza a matriz R2-B e identifica a decisão de 04/12 como histórica.
- **Próximas ações:** concluir CI/revisão das PRs #1600/#1601 e executar reauditoria independente no HEAD pós-correções; manter R2 bloqueado até reauditoria, closeout e aprovação explícita. Nenhuma produção CHRONOS/V2 antes de R5.

## Continuação pós-auditoria Manus — 07/12/2026

- **Ratificação do responsável:** AUD-004 e AUD-006 aprovadas como interpretações do modelo R2, sem alterar R1 v0.3.21.
- **AUD-004:** PR #1600 adiciona conjuntos profile-owned separados para `deadline_publish`, `deadline_cancel` e `deadline_replace`; ausência/vazio/incompleto/owner omitido resulta em `Blocked`; substituição é atômica e usa somente o conjunto próprio.
- **AUD-006:** implementação em PR #1601 adiciona relation/evidence registry profile-owned, exige escopo/revisão compatíveis, remove microstep numérico/string equality como prova de ordem e preserva provenance em snapshots.
- **CI/revisão:** ainda não há resultado de CI verificável para as novas PRs nesta atualização. Não declarar PASS, não fazer merge e não promover finding a fechado até CI e revisão aplicáveis.
- **Refs exatas no GitHub:** base `main` SHA `379161b2d5745e468786090dd3a58a1a11fd5e5a`; PR #1600 head `487b7f6e5e1c8af75ba48bc9ec6b44ba050f9184` (base `main`, mergeable=true); PR #1601 está stacked sobre PR #1600 (mergeable=true); seu head SHA vigente deve ser lido diretamente no GitHub para evitar referência autorreferencial neste arquivo. A consulta de workflow runs/status para ambos os SHAs não retornou execuções/statuses; CI permanece NOT OBSERVED, não PASS.
- **Gate:** R2 continua BLOCKED / NÃO APROVADO. AUD-005 mantém R2-B fora da equivalência diferencial integral; reauditoria independente pós-correção, closeout e aprovação explícita continuam obrigatórios. R3–R5 e produção CHRONOS/V2 permanecem bloqueados.

## Sincronização documental final — 07/12/2026

PR #1589 foi integrada na main no SHA `3b5b639ea2dc71f3529f789df9da5bb4e10f5eb1`, CI #47871410288 SUCCESS. A PR corrigiu os resumos que ainda descreviam #1588 como aberta depois de sua própria integração. Todas as correções AUD-001–008 e a reconciliação documental estão na main. O gate R2 continua BLOCKED / NOT APPROVED exclusivamente até a auditoria independente Antigravity, closeout formal e aprovação explícita. O novo brief deve ser gerado a partir do HEAD atual da branch `main`, resolvido imediatamente antes da auditoria.

## R2 follow-up implementation and validation — 08/12/2026

- PR #1605 merged into `main`: merge SHA `c995684afcbfce9baa021398cff3941f5b98eab0`; candidate head `75909450313bc01afca4f7b9077e37d3b42a9415`; exact-head CI #47995225770 SUCCESS.
- R2 primary: 416/416 tests PASS; 70/70 mutants KILLED. R2-B derived candidate: 411/411 tests PASS; 26/26 mutants KILLED.
- Windows Rust workspace regression, Windows x64 quality/unit regression, V1 isolation, PowerShell, change-impact and documentation patch hygiene PASS. R3 prototype, PSG diagnostic and workflow validation SKIPPED.
- AUD-004/AUD-006 implementation follow-up, temporal admission precedence, phase provenance/snapshot validation and deadline effect identity invariants are integrated.
- PRs #1600–#1602 were closed as superseded by #1605; #1603 was closed because its draft contained a stale R1 approval claim.
- **Registro histórico do precheck anterior à ratificação:** R1 v0.3.21 remains a working baseline; Gate R1 NOT APPROVED. R2 remained BLOCKED pending owner decision and independent re-audit. A ratificação de AUD-005 foi concluída depois, conforme seção de ratificação e publicação abaixo.

## Reauditoria R2 — precheck adversarial e reconciliação documental (08/12/2026)

- **Base consultada:** `main` SHA `56f16df03eb7a197e313a3d860bf1116137840b2`; PR #1605/#1606 e CI exatas foram reconsultadas. Nenhuma alteração de código de produção foi realizada.
- **Governança vigente após a decisão do responsável:** R0 APROVADO; R1 v0.3.21 baseline de trabalho, Gate R1 NÃO APROVADO; R2 BLOCKED / NÃO APROVADO. AUD-005 OWNER-RATIFIED: R2 é o único oracle independente; R2-B permanece derivado e sem paridade integral de snapshot/replay.
- **Finding preliminar R2-RA-001 (HIGH / OBSERVATION):** T11/T12 usam estruturas distintas (`MachineState`/ReplayLog no `snapshot_reference.py`; `ReplayState` no `replay_reference.py`). Os testes de snapshot constroem ReplayLog diretamente; o teste `test_replay_preserves_accepted_order_after_snapshot_restore` apenas executa `replay()` e compara accepted/applied IDs, sem chamar capture/restore. Não foi localizado, na inspeção inicial, um teste de integração que conecte o estado real do replay ao cursor/ledger do snapshot e retome o mesmo replay após restore. Confirmar em revisão independente; não declarar defeito fechado.
- **Limite R2-B:** `r2b_candidate/snapshot_reference.py` tem modelo reduzido (MachineState com perfil/versão/domínios/watermark/deadlines/transactions/interrupts/input_cursor; SnapshotArtifact com perfil/versão/state). Não representa ReplayLog completo, identidade/digest, linha causal, RestoreRegistry, payloads versionados ou estado completo de WAIT/IRQ. O README identifica corretamente a não comparabilidade integral, mas ainda continha metadados de R1 aprovado.
- **Inconsistências documentais identificadas:** cabeçalho de `R1_TEMPORAL_CONTRACTS.md`, seção de status de `verification/r2_reference/README.md`, `verification/r2b_candidate/README.md`, brief Antigravity antigo e item de índice no `SUN-V2/README.md) continham status de R1/PRs supersedidos. Correção documental proposta em branch separada; nenhuma cláusula normativa R1 será alterada.
- **Revisão Codex:** ferramenta de revisão Codex não está disponível no conjunto de ações conectado desta sessão. Não contabilizar revisão substituta como Codex.
- **Próximos passos vigentes:** executar a tarefa de resolução Manus em branch isolada; confirmar ou refutar R2-RA-001 com teste discriminador de composição ReplayState → ReplayLog/snapshot → restore → continuação; resolver a disposição de R2-RA-006 sem reescrever versões históricas; obter revisão independente distinta do implementador; manter R2 BLOCKED até closeout e aprovação explícita.

- **Correção adicional de rastreabilidade:** PR #1607 também explicita em `R2_TRACEABILITY.md` que a continuação end-to-end T12 após capture/restore não está demonstrada pelos testes nomeados; o finding R2-RA-001 permanece sujeito à revisão independente.

- **Finding adicional R2-RA-006:** os fixtures de snapshot do R2 primário usam `model_version=R1-0.3.21`; os fixtures R2-B usam `R1-0.3.18`. A matriz AUD-005 só permite comparar versão quando os identificadores coincidem; a evidência atual não demonstra fixtures pareadas com a mesma versão. Classificado MEDIUM / FACT+OBSERVATION; não inferir equivalência.


## Ratificação do escopo AUD-005 — 08/12/2026

- **Decisão explícita do responsável:** R2 primário é o único oracle independente. R2-B permanece candidato derivado e não é segundo oracle independente.
- **AUD-005:** ratificado excluir R2-B da equivalência diferencial integral de snapshot/replay T11/T12. Não alegar paridade de snapshot/replay nem inferi-la por igualdade de cursor ou round-trip candidate-local.
- **Projeção comum:** somente comparações campo a campo com semântica correspondente e fixtures pareadas demonstrando mesmo perfil, versão de modelo e corte causal. Os fixtures default analisados continuam desalinhados (R2 `R1-0.3.21`; R2-B `R1-0.3.18`).
- **Não resolvido:** R2-RA-001 (composição end-to-end ReplayState → snapshot/capture/restore → retomada) permanece sujeito a revisão independente. A ratificação não aprova R2.
- **CI PR #1607:** run #48058085256 SUCCESS no HEAD `468c9ae0be8f43fa2079a7bb5c36456e2ad62e2a`; Rust workspace, R2 Python reference, V1 isolation, PowerShell, change-impact, quality/unit e documentação PASS. R3, PSG e workflow validation SKIPPED.
- **Próximos passos:** atualizar os documentos de decisão, obter auditoria independente read-only no HEAD live e tratar os findings; manter R2 BLOCKED / NÃO APROVADO até closeout e aprovação formal. R1 e R3–R5 permanecem NÃO APROVADOS; nenhuma produção CHRONOS/V2 antes de R5.


## Publicação da reauditoria R2 — PR #1607 (08/12/2026)

- **PR:** [#1607](https://github.com/leonardo201800478/SUN/pull/1607), merged por squash.
- **Merge SHA na main:** `ffd6af37454b978cfc16376dc48e37985699ee14`.
- **HEAD exato validado:** `a6ea15bded08d5a7732a655bce405402c6cf1ff7`.
- **CI:** [#48058902866](https://github.com/leonardo201800478/SUN/actions/runs/48058902866) SUCCESS. Rust workspace fmt/clippy/test/release, R2 reference tests, R2-B candidate-local suite, V1 isolation, PowerShell, change impact, quality/unit e doc hygiene PASS. Workflow validation, R3 prototype e PSG diagnostic SKIPPED.
- **AUD-005:** owner ratificou R2 como único oracle independente. R2-B segue derivado e fora da equivalência integral de snapshot/replay; nenhuma alegação de paridade.
- **R2-RA-001:** finding HIGH preliminar: a composição end-to-end do estado real de ReplayState com o ReplayLog/cursor do snapshot e a retomada pós-restore não está demonstrada pelo teste nomeado. A revisão/experimento independente deve confirmar se existe bridge em outros módulos e se o contrato exige essa composição.
- **R2-RA-006:** fixtures default R2/R2-B usam model_version R1-0.3.21/R1-0.3.18. Não alterar versão histórica para fabricar comparabilidade; classificar a dimensão como não comparável ou demonstrar fixtures pareadas semanticamente válidas.
- **Estado:** documentação publicada; R2 continua BLOCKED / NÃO APROVADO. O CI desta PR não é auditoria independente e não aprova gate.

- **Prompt Manus:** `SUN-V2/verification/r2_reference/MANUS_R2_GAP_RESOLUTION_PROMPT.md` — handoff para resolver R2-RA-001/R2-RA-006 em branch/PR isolada, sem alterar gates ou código de produção.


## Execução de resolução R2-RA-001 / R2-RA-006 — 08/12/2026

- Branch: `fix/r2-t11-t12-replay-snapshot-resume-final-20261208`.
- Criado `verification/r2_reference/replay_resume_reference.py` para validar o ReplayLog/cursor/ledger do snapshot restaurado contra o estado de admissão e reconstruir `applied_ids`/`virtual_effects` a partir do artefato.
- Criado `test_replay_snapshot_integration.py`: admissão real via `replay()`, corte após prefixo, T11 capture/restore, ponte de volta ao `ReplayState` e retomada do mesmo `replay()` sobre o sufixo; compara o `ReplayState` integral com execução contínua e rejeita cursor/log forjados.
- A fronteira é explícita: `MachineState` persiste ReplayLog, cursor, efeitos consumidos, identidade e progresso/W; a ponte recebe o `ReplayState` de admissão no mesmo corte para preservar horizontes e metadados de lote que não existem no schema do snapshot. O fixture exige obrigações/recalculation resolvidas.
- R2-RA-006: fixtures R2 v0.3.21 e R2-B v0.3.18 não são pareadas; sob AUD-005 ratificado, ficam NOT COMPARABLE / OUT OF DIFFERENTIAL SCOPE. Nenhum fixture histórico será adulterado e nenhum resultado R2-B será transferido ao R2.
- CI exata: #48079001769 SUCCESS no SHA `b85ef71dc86555ee54011957c3b5f54a95c65960`; R2 419/419 PASS, 72/72 mutantes KILLED; Rust workspace, PowerShell, V1 isolation e documentação PASS. R2-RA-001 tecnicamente RESOLVED; R2-RA-006 NOT COMPARABLE / OUT OF DIFFERENTIAL SCOPE. Revisão independente separada ainda pendente; R1 v0.3.21 baseline de trabalho, Gate R1 NÃO APROVADO. R2 permanece BLOCKED somente para promoção formal pelos gates dependentes. Nenhum código de produção CHRONOS/V2 foi alterado.


## Merge closeout — PR #1610 — 08/12/2026

- PR #1610 merged por squash: https://github.com/leonardo201800478/SUN/pull/1610.
- Merge SHA na `main`: `31e2a4fab4685bd345fc5b41add8d72b4476f1aa`.
- Candidate head validado: `d374a89ab3519ef98f5a68a7ac13aff5765bc999`; CI #48079712447 SUCCESS.
- R2 reference: 419/419 PASS; mutation campaign: 72/72 KILLED; failures/errors: 0.
- Rust workspace, PowerShell, V1 isolation, change-impact e documentation hygiene: PASS. R3/PSG/workflow validation: SKIPPED.
- R2-RA-001 e R2-RA-006 tecnicamente encerrados. R2 gate continua BLOCKED por R1 não aprovado e revisão adversarial independente pendente; o merge não promove gate.


## Reconciliação documental final antes do closeout R2 — 09/12/2026

- O registro acima é histórico e não define a autoridade atual. A autoridade vigente é R1 v0.3.22 APROVADO, conforme `R1_V0_3_22_CLOSEOUT.md`; R1 v0.3.21 e R1 v0.3.18 permanecem apenas como linhagens históricas/derivadas.
- PR #1629 permanece na branch `audit/r2-v0-3-22-closeout-20261209`. Último SHA documental validado antes deste delta: `60acb9ba39af1af3c51d0a0a5cfb3ec6b0266b25`.
- CI exato desse SHA: run `48208325250` SUCCESS — 5 checks PASS, 6 SKIPPED, 0 falhas/cancelamentos/pendências. O job Windows R2 e o Windows quality gate PASS; SKIPPED não entra na contagem de PASS. O commit documental corrente será validado por um novo run e registrado no closeout.
- Evidência local preservada do oracle rebaseado: 419/419 testes PASS, 72/72 mutantes KILLED, 0 falhas/erros e worktree limpo. A campanha de mutação é evidência local separada; o CI não é descrito como executor dessa campanha.
- O README R2-B foi reconciliado: R1 v0.3.22 é a autoridade vigente; R2-B continua derivado, experimental e fora da equivalência integral de snapshot/replay. Nenhum resultado R2-B é transferido para R2.
- A revisão independente final anterior encontrou esses blockers documentais e foi `BLOCKED`; eles foram corrigidos neste delta. A revisão independente deve ser repetida no SHA final deste delta antes da decisão formal. R2 continua BLOCKED / NÃO APROVADO; nenhum código de produção CHRONOS/V2 foi alterado.


## Closeout formal do Gate R2 — 09/12/2026

- Closeout: `SUN-V2/docs/temporal-core/R2_CLOSEOUT_V0_3_22_20261209.md`.
- Decisão: **R2 APROVADO / PASS** no escopo do modelo independente SMS-NTSC.
- Base auditada: `ddfb19b7688f45e47aaed84d0968a998b202c231`; CI de publicação: [#48209502800](https://github.com/leonardo201800478/SUN/actions/runs/48209502800) SUCCESS, 5 checks PASS, 6 SKIPPED, sem falhas, cancelamentos ou pendências.
- Revisão independente final: PASS; blockers de proveniência e classificação histórica resolvidos. T01–T15, replay/snapshot/restore/retomada, R2-B derivado e barreira de produção foram confirmados no escopo declarado.
- R3 é o próximo gate. R3–R5 continuam NÃO APROVADOS. Nenhum código de produção CHRONOS/V2 foi autorizado antes de R5. PR #1629 foi integrada por squash na `main`; merge SHA: `fae7501cb2b56149211ad9f525e7b98f1ff09e41`.


---

## Atualização de governança — 09/12/2026

Foi publicada a política normativa `docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md`, aprovada pelo responsável. A partir desta atualização:

- validação é dimensionada pelo risco da mudança (A crítico, B material, C baixo);
- testes discriminantes e integração relevante substituem exigências genéricas de exaustividade;
- campanhas e benchmarks não são repetidos sem hipótese, contraexemplo, regressão ou decisão material nova;
- UNKNOWN é classificado como bloqueador, isolável ou adiado, com gatilho de reabertura;
- R0/R1 v0.3.22/R2 v0.3.22 permanecem APROVADOS; R3 permanece HOLD/NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO;
- nenhum candidato foi selecionado e nenhuma produção CHRONOS/V2 foi liberada antes de R5.

Esta política não reabre nem altera retroativamente R1/R2, não aprova R3, não inicia R4 e não dispensa R5. O estado dos gates permanece definido pelos respectivos closeouts e evidências vinculadas a SHA.


## Disposição do responsável — R2-RA-009 / RestoreRegistry (2026-12-10)

- O responsável aceitou explicitamente `RestoreRegistry` como estado imutável de continuidade sob responsabilidade do proprietário/chamador. O chamador deve preservar e transportar a registry retornada por cada `restore()` bem-sucedido e fornecer a versão atualizada às operações seguintes e à ponte T11/T12.
- A garantia de detectar reutilização de `restore_operation_id` depende da continuidade correta da registry. Perda, truncamento, rollback, substituição por registry antiga/vazia ou fabricação deliberada pelo próprio chamador estão fora do modelo de confiança aceito.
- Não se exige MAC, assinatura, chave, serviço externo, armazenamento autenticado ou proteção anti-rollback. SHA-256 fornece derivação determinística, não autenticação criptográfica.
- Disposição: R2-RA-009 ACEITO COM LIMITE DE CONFIANÇA EXPLÍCITO. A implementação candidata deve exigir registry, validar sua integridade, preservar retry idempotente e exigir membership na ponte T11/T12.
- Registro detalhado: `docs/temporal-core/R2_RA_009_RESTORE_REGISTRY_OWNER_DISPOSITION_20261210.md`.
- A decisão é follow-up de governança/hardening pós-closeout; não reabre nem altera R0/R1 v0.3.22/R2 v0.3.22 APROVADOS. R3 continua HOLD; R4 não iniciado; R5 não aprovado. Nenhum código de produção CHRONOS/V2 antes de R5.
- PR #1626 precisa ser reconciliada com a main atual, validada por CI no HEAD exato e revisada independentemente antes de integração. A evidência #48188765179 é válida somente para o SHA de código/testes `6b143368ade5d9cbd94b73497b5ca0d51693fe04`, não para o HEAD documental posterior `bdba7c5f60dea3635579dd26f01ed6dee142d148`.

## Estado dos follow-ups pós-closeout R2 — 10/12/2026

A decisão de owner sobre R2-RA-009 foi publicada na main pela PR #1640, merge SHA `2adba2dc491f24c07488fbc3f707fbf344150659`. R2 SMS-NTSC permanece APROVADO; os itens abaixo são follow-ups de reauditoria/hardening e não reabrem o gate.

- **R2-RA-007 / PR #1617:** HEAD `c4c4c39405cdcbe1f8ade153013774d405bdacbf`; 67 commits à frente e 7 atrás da main no compare realizado após o merge #1640. A branch ainda requer reconciliação segura com main. O CI histórico #48125613048 e outros resultados de SHAs anteriores não validam automaticamente este HEAD. Revisão adversarial independente e CI pertinente no SHA reconciliado continuam pendentes.
- **R2-RA-009 / PR #1626:** HEAD `6b62032b50007b6bf4191b62c854c55829c9dd91`, baseada na branch #1617. O compare direto com main indicou 85 commits à frente e 7 atrás, com 20 arquivos no delta agregado. O único status publicado nesse HEAD é `Rust quality and unit regression: success`; isso não equivale à campanha/CI completo de R2. A PR permanece draft; exige reconciliação da cadeia #1617 -> #1626, CI pertinente no SHA exato e revisão independente.
- **R2-RA-009 trust boundary:** ACEITO COM LIMITE DE CONFIANÇA EXPLÍCITO, conforme o registro publicado em `R2_RA_009_RESTORE_REGISTRY_OWNER_DISPOSITION_20261210.md`. Não requer autenticação criptográfica; depende da continuidade correta da registry pelo chamador confiável.
- Issues #1624 e #1625 foram atualizadas para refletir o estado pós-closeout. Comentários de acompanhamento foram adicionados às PRs #1617 e #1626.

**Decisão operacional:** não integrar #1617/#1626 enquanto as branches estiverem divergentes, sem CI no HEAD reconciliado e sem revisão independente. Não usar force-push/retarget como substituto de rebase/reconstrução verificada. Nenhuma alteração normativa R1, promoção de gate ou produção CHRONOS/V2 antes de R5.

### Atualização de evidência CI dos follow-ups — 10/12/2026

Consulta posterior confirmou que ambos os HEADs candidatos possuem execução R2 aplicável concluída com sucesso:
- **PR #1617**, HEAD `c4c4c39405cdcbe1f8ade153013774d405bdacbf`: run [#48177150417](https://github.com/leonardo201800478/SUN/actions/runs/48177150417) SUCCESS. R2 425/425 testes e 83/83 mutantes KILLED; R2-B derivado 411/411 e 26/26 KILLED; falhas/erros 0; worktree CLEAN. Change-impact, doc hygiene, R2 e quality/unit PASS; Rust, PowerShell, V1 isolation, PSG, R3 e workflow validation SKIPPED.
- **PR #1626**, HEAD `6b62032b50007b6bf4191b62c854c55829c9dd91`: run [#48546725351](https://github.com/leonardo201800478/SUN/actions/runs/48546725351) SUCCESS. R2 427/427 testes e 85/85 mutantes KILLED; R2-B derivado 411/411 e 26/26 KILLED; falhas/erros 0; worktree CLEAN. Change-impact, doc hygiene, R2 e quality/unit PASS; Rust, PowerShell, V1 isolation, PSG, R3 e workflow validation SKIPPED.

Esta evidência corrige a observação anterior de que a CI completa aplicável ao HEAD #1626 ainda não estava visível. Ela é vinculada estritamente aos SHAs indicados e não se transfere à main nem a um SHA futuro. A reconciliação das branches com a main e a revisão adversarial independente permanecem pendentes; portanto, nenhuma das PRs está liberada para merge.


## Etapa A pós-auditoria — primeira inspeção documental (11/12/2026; snapshot histórico pré-ratificação)

> Registro histórico do estado anterior à ratificação F-08 e à sincronização da PR #1650. O addendum posterior de ratificação prevalece em caso de divergência.

- **Branch/PR:** `docs/r3-post-audit-action-plan`, PR [#1646](https://github.com/leonardo201800478/SUN/pull/1646); alterações ainda não integradas à main.
- **Relatório:** [R3_POST_AUDIT_STAGE_A_EVIDENCE_20261211.md](docs/temporal-core/R3_POST_AUDIT_STAGE_A_EVIDENCE_20261211.md).
- **F-01/V6:** inventário documental dos 10 crates Rust e do pacote benchmark concluído. Todos ficam preservados como artefatos históricos, sujeitos a revalidação antes de eventual reutilização; nenhum foi selecionado, substituído ou descartado.
- **F-02/V3:** comparação `schedule_microstep` é direta R2→P-A e P-A→P-D apenas nos testes/casos declarados; P-D→R2 é transitiva. FUP-01 permanece PARTIAL.
- **F-03/V4:** mutante deliberado que alterava `watermark_common` antes de `ResourceExhausted` foi morto pelo teste P-A/R2 em CI #48864924040 (2 falhas/0 erros na suíte mutante). Fonte restaurada coincide com main; controle #48865472824 passou 538/538 testes, 0 erros. F-03 disposto para esta classe específica de mutação; sem generalização.
- **F-06:** `perf_counter_ns()` wall-time e `thread_time_ns()` CPU-time, em ns; limiar CPU 10.000 ns; observado 15.625.000 ns em Windows Server 2025 x64/Python 3.14.10. CPU-time permanece SKIPPED_COARSE_RESOLUTION.
- **F-07:** riscos de overflow/horizonte/checked arithmetic/fase-resto registrados para R4/R5; nenhuma escolha u64/u128.
- **Gate:** R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED. F-04 passou no SHA documental da PR #1646 (`4d286187646d5e9f7d1d789eac844c696c7157d1`, CI #48865925928 SUCCESS); F-05 passou no branch com docs sincronizados. Publicação na main e F-08 (ratificação de escopo) permanecem pendentes.


## Addendum — proveniência da PR #1649 (11/12/2026; estado anterior à ratificação F-08)

A PR [#1649](https://github.com/leonardo201800478/SUN/pull/1649) foi integrada por squash merge; merge SHA `27175847b288d95e3f7fd73879acf263b2fb5173`. HEAD validado `5a8d85f7a34c4c56e1e7e9d958f55340652ab722`; CI #48892227068 SUCCESS. Change-impact, documentation patch hygiene e Windows x64 quality/unit regression PASS. GitHub Actions workflow validation, R3 disposable prototypes, V1 isolation, R2 reference, PSG, Rust workspace e PowerShell ficaram SKIPPED; não são PASS. A PR publicou a proposta F-08 e os gatilhos objetivos de reabertura em `R3_CLOSEOUT.md`; F-08 continua aguardando ratificação explícita no SHA de fechamento. Etapa A permanece PARCIAL; R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED. Nenhuma produção CHRONOS/V2 autorizada.


## Addendum — ratificação F-08 e referência congelada (11/12/2026; preflight inicial anterior ao pacote)

O responsável respondeu **“Aprovado, prossiga ao terminar os gates”** à solicitação de ratificação explícita da matriz F-08. Registro essa resposta como ratificação dos limites e gatilhos de reabertura publicados em `R3_CLOSEOUT.md`, com referência congelada na `main` SHA `992581ced068d0f243355013aba553c20d12d46d` (merge da PR #1650). A ratificação abrange FUP-01/V3 PARTIAL, NOT COMPARABLE, W09 CANDIDATE-LOCAL, W06 UNKNOWN, W07 UNKNOWN/BLOCKED, C16 sintético/CPU-time SKIPPED, ausência de benchmark pareado `schedule_microstep` e NO CANDIDATE SELECTED. Os gatilhos de reabertura permanecem os definidos na matriz F-08. **Esta ratificação é de limites/escopo, não aprovação formal de R3, não autorização de R4/R5 e não autorização de código de produção CHRONOS/V2.**

**Preflight de conteúdo/acessibilidade no SHA congelado `992581ced068d0f243355013aba553c20d12d46d`:** a árvore Git foi obtida integralmente (1.311 entradas; `truncated=false`). A inspeção de links Markdown nos sete documentos operacionais encontrou três destinos locais inexistentes: dois em `WORK_STATE.md` e um em `ROADMAP.md`; os destinos corretos estão em `docs/architecture/` e `docs/temporal-core/`. Na revisão da branch, todos os destinos Markdown locais dos sete documentos resolveram; o anchor do cabeçalho JIT em `PROJECT_INSTRUCTIONS.md` foi conferido contra o título existente. O pacote fonte exato foi gerado e verificado após o merge da PR #1652; os resultados completos constam no addendum de fechamento da Etapa A abaixo.


## Addendum — Etapa A concluída e pacote pronto para auditoria externa (11/12/2026)

A PR #1652 integrou o gerador de pacote-fonte por SHA exato. No push da `main`, o CI [#48893665651](https://github.com/leonardo201800478/SUN/actions/runs/48893665651) concluiu SUCCESS no SHA `1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4`. Jobs aplicáveis: change-impact, isolamento V1, validação de workflows, source package e quality gate PASS. R2/R3/Rust/PowerShell/PSG/docs-format SKIPPED por não aplicabilidade; não são PASS.

CI #48893665651 SUCCESS no SHA `1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4`; artifact `sun-v2-r3-source-1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4` (ID `16577857915`, retenção até 10/01/2027), outer SHA-256 `1f623a394b0005a695b98611d32da234503b8e407a980e26be4bf29cd6f8ef8b`, ZIP interno SHA-256 `9f78ba9a5e739e994e0f7a51014ecff57f153bf7dcbb1d705756a8b8cefff607`, 6.274.483 bytes e 1.101 arquivos. A proveniência interna confirma `event=push` e `ref=refs/heads/main`. `unzip -t` passou no ZIP externo e no ZIP fonte interno; o checksum calculado coincide com `SHA256SUMS`. A árvore Git tinha 1.311 entradas, 1.101 blobs e `truncated=false`; o ZIP contém exatamente 1.101 arquivos. Foram confirmados 87 arquivos `SUN-V2/benchmarks/r3/`, 10 workflows e 16 documentos R3/temporais relevantes. Os documentos/fixtures/corpora/runners/workflows essenciais foram localizados e abertos; todos os links Markdown locais dos sete documentos operacionais auditados resolvem, incluindo o anchor JIT.

**Resultado:** Etapa A pós-auditoria CONCLUÍDA; **READY FOR EXTERNAL AUDIT** no SHA `1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4`. Esta prontidão é de pacote/acessibilidade/evidência, não aprovação do gate R3. R3 permanece HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED. Nenhuma produção CHRONOS/V2 autorizada.


## Atualização operacional — auditoria externa R3 rodada 3 (12/12/2026)

- **Snapshot auditado solicitado:** `b6acdeb1f4cd0e1649b59bc714a57073e2c82266` (main). O commit sincroniza o pacote-fonte exato e o estado operacional.
- **Parecer recebido:** `INCONCLUSIVE — INSUFFICIENT ACCESS / DELIVERY BLOCKED`. O auditor recebeu o índice e parte truncada do bundle histórico; seis bundles técnicos não foram recebidos. Nenhum arquivo Rust/Python foi inspecionado; execução `NOT RUN`; validação criptográfica independente `NOT VERIFIED`.
- **Artifact correto disponível no GitHub:** workflow #48894568219, job `R3 audit source package (exact commit)` SUCCESS; artifact ID `16578743908`, nome `sun-v2-r3-source-b6acdeb1f4cd0e1649b59bc714a57073e2c82266`, tamanho externo 6.007.694 bytes, digest da API `sha256:1245b6de1524df389f048103423fbcb0efa24039dfb6858c45d321b119492615`, download https://api.github.com/repos/leonardo201800478/SUN/actions/artifacts/16578743908/zip. O job passou no SHA exato; isso não prova download/leitura pelo auditor.
- **CI #48894568219:** change-impact, documentation patch hygiene, source package exact commit e quality/unit regression SUCCESS. R2, R3, Rust workspace, PowerShell, PSG, workflow validation e V1 isolation SKIPPED por não aplicabilidade; nenhum SKIPPED conta como PASS.
- **Disposição:** F-AUD2-01 OPEN/NOT VERIFIED; F-AUD2-02 PARTIAL/NOT FULLY REASSESSED; F-AUD2-03 CONFIRMED como limitação de acesso desta rodada, sem defeito técnico confirmado.
- **Próxima ação:** usar o artifact e a árvore GitHub no SHA congelado, confirmar recebimento/leitura arquivo a arquivo e obter parecer independente completo. Ver `R3_EXTERNAL_AUDIT_ROUND3_DISPOSITION_20261212.md` e `R3_EXTERNAL_AUDIT_ROUND3_REQUEST.md`.
- **Gates:** R0/R1 v0.3.22/R2 v0.3.22 APROVADOS; R3 HOLD/NÃO APROVADO; R4 NÃO INICIADO, com autorização já concedida para início imediato após R3 aprovado; R5 NÃO APROVADO; NO CANDIDATE SELECTED. Nenhuma produção CHRONOS/V2 antes de R5 vigente.


---

## Closeout R3 e início R4 — 12/12/2026

- **R3:** APROVADO COM LIMITAÇÕES ACEITAS sob a delegação de autoridade total do responsável. Closeout vinculado ao snapshot main `96facb4635fd0b4a7f014df153633d1a9df88de1`; CI #48930902013 no HEAD validado `1dce14e...` (árvore igual ao merge), suíte R3 540/540 PASS, zero falhas/erros.
- **C16:** 96 pontos P-A/P-D em publicação contextual, cancelamento, arbitragem, dispatch, completion e microstep admission; 30 amostras por ponto; equivalência de saída em 96/96. P-D tem p50 maior na maioria das categorias, mas não há candidato selecionado. CPU-time SKIPPED_COARSE_RESOLUTION.
- **Limites aceitos:** FUP-01 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; C16 SYNTHETIC_EXPERIMENT; sem hardware SMS, runtime Rust, frame pacing ou gameplay validados.
- **Inspeção externa:** rodada 3 INCONCLUSIVE por acesso insuficiente preservada como histórico. Nenhuma nova inspeção será solicitada agora; a política atual permite inspeção externa somente no final de fase e se materialmente necessária.
- **R4:** IN PROGRESS — NOT APPROVED. Plano atual `docs/temporal-core/R4_RESTART_PLAN_20261212.md`; disposições iniciais em `R4_INITIAL_FINDINGS_20261212.md`. N01 disposto com limitação; N02 OPEN/HIGH; N03–N08 triados; N08 WAIT/TW/IRQ/NMI/ack PASS WITH SCOPE; R4-011/012 revalidados. Próximas verificações: transações de barramento retomáveis/exactly-once e restore/replay.
- **R5:** NÃO APROVADO/BLOCKED até R4 aprovado. Nenhuma produção CHRONOS/V2 antes de R5.


---

## Auditoria comparativa Mesen2 — 12/12/2026

- **PR:** [#1669](https://github.com/leonardo201800478/SUN/pull/1669), branch `research/r4-mesen2-sms-comparative-audit`, baseada na main `bb667e3826e5874aefa320203716c067e0a8d40d`.
- **Documento:** `docs/temporal-core/R4_MESEN2_COMPARATIVE_AUDIT.md`; crosswalk referenciado em `R4_N02_BOUNDARY_SEMANTICS_20261212.md`.
- **Referência fixada:** SourMesen/Mesen2 commit `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`, 2026-06-04; snapshot de arquivo Mesen2 v2.1.1, não MesenCE.
- **Escopo inspecionado:** CPU, memory manager, VDP, PSG, FM, control I/O, console e mappers. Source inspection only; build/runtime Mesen2, ROM differential e hardware measurement NOT RUN.
- **OBSERVATIONS:** status read VDP limpa flags; data read faz prefetch/incremento; data write usa slot VDP pendente; PSG atualiza estado após Run; $3E remapeia enable bits; $3F pode solicitar latch HCounter em TH rising; mappers têm janelas distintas; IRQ/NMI path inspecionado não expõe INT acknowledge independente por dispositivo.
- **Decisão:** ADAPT para fixtures de software; REJECT ordem de chamada C++ como prova de timing físico; INSUFFICIENT EVIDENCE para boundaries de hardware. Nenhuma observação Mesen2 foi promovida a FACT de hardware.
- **A(E):** permanece global e distinta; Mesen2 não demonstra admission frontier com participantes/conversões completos. R2 continua como oracle independente.
- **Gate:** N02 OPEN/HIGH; R4 BLOCKED/NOT APPROVED; R5 BLOCKED; NO CANDIDATE SELECTED. Nenhuma produção CHRONOS/V2 autorizada.
- **Integração:** PR #1669 aberta; CI e SHA final serão registrados após validação exata do HEAD.


### PSG evidence refinement — 12/12/2026

- TI SN76489AN data sheet is primary evidence for the **discrete SN76489AN only**: active-low CE/WE, READY, approximately 32-chip-clock transfer.
- Sega PAL VA1 service-manual board inventory identifies 315-5216 + 315-5124 and no separate SN76489AN package; this does not reveal the custom integrated PSG's internal write interface.
- SMS Power discussion of CPU waits explicitly leaves integrated SMS PSG timing unresolved. It is OBSERVATION/HYPOTHESIS, not physical proof.
- SMS1 integrated PSG READY/WAIT coupling and acceptance latency remain UNKNOWN. The standalone chip's 32-cycle transfer must not be imported into SMS1.
- References and exact limitations are in `R4_MESEN2_COMPARATIVE_AUDIT.md` §15. N02 OPEN/HIGH; R4 BLOCKED.


### I/O ASIC board-revision cross-check — 12/12/2026

- Sega PAL VA1 service-manual schematic identifies IC4=315-5216 (315-5204 alternate) and IC5=315-5124.
- SMS Power 315-5216 deep-dive reports later PAL units with 315-5237 and NTSC units retaining 315-5216; this remains an OBSERVATION, not a complete board population specification.
- Region-only profile identity is insufficient. Record PCB revision and gate-array/VDP part numbers where known; do not generalize 315-5216 or 315-5237 to all PAL systems.
- Exact population and any timing/control differences remain UNKNOWN. See `R4_MESEN2_COMPARATIVE_AUDIT.md` §16; N02 OPEN/HIGH.


### Rust bus-ledger audit — 12/12/2026

- Static review of `bus-core`, `z80-bus-adapter`, `z80-chronos-bridge` on the main baseline found no profile/device identity in `TransactionDescriptor`, opaque unregistered `DeviceSpecific(u16)`, four-marker fixed capacity, transaction-wide sample cancellability, and cancellation after any COMMIT without a separate irreversibility ledger.
- Generic `InterruptAcknowledge` requires SAMPLE but does not require an explicit per-profile device-effect disposition/COMMIT.
- Bridge only represents the DeviceSpecific edge at the current T3 grant; sub-T-state remains unsupported.
- No Rust code changed. These are candidate-structure facts, not hardware behavior. N02 OPEN/HIGH. See `R4_MESEN2_COMPARATIVE_AUDIT.md` §17.


### Mesen2 profile identity limitation — 12/12/2026

- Pinned Mesen2 source selects SMS model, region and SmsRevision; region is forwarded to VDP/PSG and selects its clock constants.
- The inspected profile path has no explicit PCB revision or 315-5216/315-5237 gate-array part selector. It cannot resolve the PAL board population discrepancy.
- SUN profile evidence must include PCB/gate-array/VDP part revisions when available. Exact mapping remains UNKNOWN; Mesen2 profile settings are not hardware identification.
- See `R4_MESEN2_COMPARATIVE_AUDIT.md` §18; N02 OPEN/HIGH.


---

## Publicação e validação da auditoria Mesen2 / N02 — 12/12/2026

- **PR #1669:** merged by squash; PR head validado `b082ba8a1c6de96d4388aec9f7113e0bdaae51df`; merge commit `10d24fa69c773079b6b892c2df28cdfb7ea91ccb`.
- **PR CI:** run [#48936216640](https://github.com/leonardo201800478/SUN/actions/runs/48936216640), conclusão **SUCCESS** no SHA exato `b082ba8a1c6de96d4388aec9f7113e0bdaae51df`.
- **Main push CI:** run [#48936289371](https://github.com/leonardo201800478/SUN/actions/runs/48936289371), conclusão **SUCCESS** no merge SHA exato `10d24fa69c773079b6b892c2df28cdfb7ea91ccb`.
- Nos dois runs: change impact classification, documentation patch hygiene, R3 audit source package e quality/unit aggregation **PASS**.
- Jobs de R2 Python reference, R3 disposable prototype, Rust workspace, PSG diagnostic ROM generator, workflow validation, V1 isolation e PowerShell foram **SKIPPED** por escopo documental. SKIPPED não foi contado como PASS; nenhum teste de produção ou hardware foi executado.
- Alterações exclusivamente documentais: nenhum arquivo R1/R2, protótipo executável ou código Rust de produção foi modificado.
- **Estado:** N02 OPEN/HIGH; R4 BLOCKED/NOT APPROVED; R5 BLOCKED; NO CANDIDATE SELECTED.
- **Próximo incremento técnico:** modelo independente descartável que componha A(E) global completo com a boundary local sem fundir seus significados, seguido por testes de cancelamento C<A(E), C=A(E), C>A(E), participantes incompletos/conversões inválidas e boundary coincidente/posterior. Em paralelo, completar o inventário de operação/dispositivo/PCB/perfil com UNKNOWN explícitos. Nenhuma produção CHRONOS/V2 antes de R5.
- **Main HEAD confirmado na base deste checkpoint:** `10d24fa69c773079b6b892c2df28cdfb7ea91ccb`. O branch desta atualização documental parte exatamente desse SHA.


---

## R4-N02 — independent A(E) / local-boundary composition model — 12/12/2026

- Branch: `research/r4-n02-frontier-boundary-composition`, based on main `5b0ac86029037d6cc8705b36a7e479d465ba19d5`.
- New disposable package: `verification/r4_n02/{model.py,test_model.py,README.md}`.
- Independent model keeps global A(E) and local operation boundary separate; exact Fraction conversion; complete participant requirement; explicit KNOWN_NONE / DECLARED / UNKNOWN; atomic coincident SAMPLE/COMMIT; C<A(E), C=A(E), C>A(E), C<B, C=B, C>B.
- Tests compare A(E) output with approved R2 `_cancellation_admission_frontier` only as a differential oracle. Model has no R2/R3 runtime dependency.
- CI path filter/job added: `windows-r4-n02-composition`; job is included in quality aggregation. Validation is pending exact PR HEAD.
- Synthetic model only: no physical SMS evidence, no machine integration, no production CHRONOS/V2, no R1/R2 changes.
- N02 OPEN/HIGH; R4 BLOCKED/NOT APPROVED; R5 BLOCKED.


### R4-N02 A(E) / local-boundary model — validation result

- PR branch `research/r4-n02-frontier-boundary-composition`; validated PR HEAD `1efcba8b9be9cacea281ecd5856fd9cbb3882ebb`.
- CI [#48937211867](https://github.com/leonardo201800478/SUN/actions/runs/48937211867) SUCCESS.
- New composition suite: **26/26 PASS on Windows x64 and 26/26 PASS on Ubuntu 24.04**, Python 3.14.4.
- Change impact, docs patch hygiene, workflow validation, V1 isolation, R3 source package and quality aggregation PASS.
- R2/R3 executable suites, Rust workspace, PSG generator and PowerShell SKIPPED by scope; not counted as PASS.
- Initial Linux attempt on Ubuntu 26.04 could not provision Python 3.14.4; runner pinned to Ubuntu 24.04 and both platform suites passed.
- Evidence remains synthetic. N02 OPEN/HIGH; R4 BLOCKED/NOT APPROVED; R5 BLOCKED.


### R4-N02 composition model — final adversarial review result

- Final validated PR HEAD: `a0446511e2b11d2fe3812631be0c04ba131aaa29`.
- CI [#48937584254](https://github.com/leonardo201800478/SUN/actions/runs/48937584254) SUCCESS; R4-N02 suite 27/27 Windows x64 + 27/27 Ubuntu 24.04 (Python 3.14.4).
- Review P1 resolved: R2 oracle fixture now supplies synthetic `horizon_local=100` through `make_state()`; it is not part of A(E).
- Review P2 resolved: pre-existing structural invariants are validated before temporal admission; A(E) remains before local boundary/lifecycle classification. Regression test added.
- Change impact, docs hygiene, workflow validation, V1 isolation, R3 source package and quality aggregation PASS. R2/R3 executable suites, Rust workspace, PSG generator and PowerShell SKIPPED by scope.
- Model remains synthetic and verification-only. N02 OPEN/HIGH; R4 BLOCKED/NOT APPROVED; R5 BLOCKED.


---

## R4-N02 — A(E) / local-boundary composition PR closeout — 12/12/2026

- **PR #1671:** [merged by squash](https://github.com/leonardo201800478/SUN/pull/1671).
- PR branch HEAD validado: `7abf5cf165d0796e5f4424ac49247ac9dcaaff69`.
- Merge SHA: `f0daef193785fe21f3d79f8728f01ea416283481`.
- PR CI [#48937761665](https://github.com/leonardo201800478/SUN/actions/runs/48937761665): SUCCESS no HEAD exato.
- Main push CI [#48937949248](https://github.com/leonardo201800478/SUN/actions/runs/48937949248): SUCCESS no merge SHA exato.
- Ambos os runs: R4-N02 27/27 PASS Windows x64 e 27/27 PASS Ubuntu 24.04 (Python 3.14.4); change impact, docs hygiene, workflow validation, V1 isolation, R3 source package e quality aggregation PASS.
- R2/R3 executáveis, Rust workspace, PSG generator e PowerShell SKIPPED por escopo; não contados como PASS.
- P1/P2 de revisão foram corrigidos e as duas threads resolvidas.
- **Classificação:** composição abstrata A(E)/boundary local = PASS WITH LIMITATION; mapeamento físico operation/device/profile = OPEN; N02 geral = OPEN/HIGH; R4 = BLOCKED/NOT APPROVED; R5 = BLOCKED.
- Main HEAD confirmado na base deste checkpoint: `f0daef193785fe21f3d79f8728f01ea416283481`.
- Próximo incremento: completar a matriz operation/device/profile para SMS1 com fontes primárias por revisão de placa/perfil, separando FACT/OBSERVATION/HYPOTHESIS/UNKNOWN e sem atribuir boundaries físicas por analogia com Mesen2.


---

## R4 crosswalk após o incremento N02 — 12/12/2026

Releitura documental do estado vigente em `R4_INITIAL_FINDINGS_20261212.md`, `R4_RESTART_PLAN_20261212.md`, `R4_N02_BOUNDARY_SEMANTICS_20261212.md`, `R3_FUP01_W05_TRACEABILITY.md` e `R3_FUP03_W08_BOUNDARY_AUDIT.md`. Esta é uma consolidação documental; não representa nova execução das suítes R2/R3.

### N01–N09 e R4-A..F

- **R4-A:** N01 PASS WITH LIMITATION, perfil-bound; N02 OPEN/HIGH pela ausência do mapa físico operation/device/profile e boundary por hardware.
- **R4-B:** N03 PASS WITH ACCEPTED LIMITATION; W06 permanece UNKNOWN e W07 UNKNOWN/BLOCKED. Metadados sintéticos de fase não são evidência física.
- **R4-C:** N08 e N09 PASS WITH SCOPE para modelos abstratos de WAIT/TW, IRQ/NMI/acknowledge e lifecycle; integração real Z80/barramento/dispositivos continua pré-condição de R5.
- **R4-D:** N04 permanece candidate-local. R4-011 e R4-012 estão CLOSED WITH ACCEPTED LIMITATIONS apenas para preflight P-D/P-E e snapshot/restore candidate-local; não representam snapshot integral SMS.
- **R4-E:** N05/C16 é resultado sintético/observacional; não escolhe arquitetura nem demonstra performance de produção.
- **R4-F:** N07 PASS por separação estrutural entre tempo virtual e host; runtime integrado/frame pacing permanece NOT RUN.
- **N06:** independência do oracle R2 preservada no escopo dos testes; comparação P-D/P-E com P-A não é comparação independente com R2.
- **R4-010:** alternativa C permanece candidate-local e subordinada à resolução N02; não é regra universal de hardware.

### W05–W09

- **W05:** PARTIAL; o crosswalk de deadlines cobre somente as operações/fixtures explicitamente mapeadas. Lacunas de lifecycle/structural validation permanecem.
- **W06:** UNKNOWN; não há base física para ordenar empates não comutativos por fase.
- **W07:** UNKNOWN/BLOCKED; não promover metadados sintéticos a fase física.
- **W08:** PARTIAL; TransactionBook/ResourceLedger têm composição abstrata validada, mas recovery permanece incomparável por desenho e o orçamento é abstrato, não capacidade de hardware.
- **W09:** candidate-local; snapshot/restore/replay não inclui estado integral da máquina SMS nem resolve a janela física de IRQ acknowledge.

### Observações de governança

- `R4_INITIAL_FINDINGS_20261212.md` é a disposição corrente; `R4_ADVERSARIAL_REVIEW.md` e os cabeçalhos OPEN de R4-011/012 preservam histórico. Addenda nos documentos individuais reconciliam os status sem apagar a narrativa anterior.
- A métrica agregada “540/540” citada em R4_INITIAL_FINDINGS não é reinterpretada como número de métodos unittest; o job CI #48930902013 expõe saídas de suítes separadas. Não comparar contagens sem identificar a unidade/artefato.
- O audit Mesen2 está fixado no SHA exato de `master` e é OBSERVATION de código. Não comprova boundary física.
- Main HEAD desta base: `4b147f429cffc8648cfb3f65f5e2bf96548f2a79`. PR #1671 e PR #1672 já integradas; main push CI #48937949248 validou o merge de #1671 e main push CI #48938175773 validou o merge documental de #1672.

**Estado final preservado:** N02 OPEN/HIGH; R4 IN PROGRESS / BLOCKED / NOT APPROVED; R5 BLOCKED. Próximo trabalho: matriz física SMS1 operation/device/profile com evidência primária.


## R4-N02 — matriz de evidências físicas SMS1 (12/12/2026)

- **Novo artefato documental na branch de continuidade:** [R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md](docs/temporal-core/R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md).
- Escopo: operação × dispositivo × perfil, incluindo SAMPLE, COMMIT, aceitação interna, cancelabilidade, efeitos aplicados, snapshot/replay, fonte/revisão e incertezas.
- Resultado: **PARTIAL INVENTORY**. Zilog define fronteiras do CPU/barramento, mas não as bordas internas de aceitação dos periféricos. A documentação Sega PAL VA1 confirma componentes de uma placa específica, não microtiming interno. VDP/PSG/gate-array/mapper/controller/INT-ack device boundaries permanecem UNKNOWN ou OBSERVATION conforme a linha.
- A matriz preserva separadamente PAL VA1, PAL VA3, Japanese SMS1 e export NTSC; região isolada não é chave suficiente de perfil.
- Próximo experimento proposto: executar o protocolo PSG differential já existente com ares v148 e MAME pinned master. Isso poderá estabelecer OBSERVATION de compatibilidade entre implementações, nunca um edge físico por si só.
- **Gate:** N02 OPEN/HIGH; R4 BLOCKED / NOT APPROVED; R5 BLOCKED. Nenhuma implementação de produção CHRONOS/V2 ou alteração de R1/R2.
- **Validação:** documentação apenas; testes Rust não aplicáveis. CI de higiene documental ainda pendente no HEAD resultante da branch.


---

## Estratégia de produto, compatibilidade e referências comparativas — 12/12/2026

**Publicação-base:** PR #1673 integrada por squash; main merge SHA `10ed37bbe6850da9afd36d82744cc6dad7bfdfb1`. O push CI desse merge concluiu SUCCESS no run #48977685827. A CI da PR #1673 no HEAD `171b11d52cf3d10ca9b0ab7c1e216a369c3daead` concluiu SUCCESS (#48974759777).

**Nova documentação na branch `docs/product-compatibility-reference-strategy`:**
- `docs/product/PRODUCT_AND_COMPATIBILITY_STRATEGY.md`: objetivos conjuntos de compatibilidade, fidelidade funcional, desempenho e determinismo; fidelidade proporcional ao gameplay; prioridade SMS-first preservada.
- `docs/research/REFERENCE_EMULATOR_RESEARCH_POLICY.md`: matriz de cobertura e papéis de MAME, ares, Mesen2, Genesis Plus GX e PicoDrive; pinagem de SHA, proveniência, independência e licenças.
- `docs/research/GENESIS_PLUS_GX_TECHNICAL_AUDIT.md`: auditoria estática do Genesis Plus GX em `2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0`, incluindo arquitetura, timing, Z80, VDP, PSG/FM, mappers, Sega CD, savestates e restrição de licença.
- `docs/testing/GAME_COMPATIBILITY_MATRIX.md`: esquema reproduzível e inventário inicial sem inventar títulos, hashes ou resultados.

README, PROJECT_INSTRUCTIONS e ROADMAP foram atualizados para apontar aos novos documentos e formalizar a filosofia do produto. Não houve alteração de código Rust, contratos R1/R2, closeouts ou estado de gates. R4 continua IN PROGRESS / NOT APPROVED; R5 continua BLOCKED; nenhuma produção CHRONOS/V2 é autorizada antes de R5.

**Limites de pesquisa:** Mesen2 upstream arquivado é referência SMS/GG, não Sega CD/32X. Genesis Plus GX cobre SG-1000/SMS/GG/MD/Sega CD, mas não 32X; sua licença principal impede uso comercial e o projeto SUN não deve copiar/portar seu código. ares é o comparador mais abrangente da matriz para a família Sega, enquanto PicoDrive é referência especializada adicional para 32X/CD. Cada uso futuro exige perfil, SHA, ROM SHA-256, cenário e classificação de evidência.


---

## Closeout documental — estratégia de produto e referências comparativas — 12/12/2026

PR [#1674](https://github.com/leonardo201800478/SUN/pull/1674) integrada por squash. Merge SHA: `29018765f33e5da80677ac454fefd3450df8d339`. CI da PR #48978019291 SUCCESS no HEAD exato `527df936b1624f8664b63788fca97d63d6c9ef50`; push CI #48978074306 SUCCESS no merge SHA. Main HEAD confirmado no merge SHA.

Documentos publicados:
- `docs/product/PRODUCT_AND_COMPATIBILITY_STRATEGY.md`
- `docs/research/REFERENCE_EMULATOR_RESEARCH_POLICY.md`
- `docs/research/GENESIS_PLUS_GX_TECHNICAL_AUDIT.md`
- `docs/testing/GAME_COMPATIBILITY_MATRIX.md`

Índices/instruções atualizados: `README.md`, `PROJECT_INSTRUCTIONS.md` e `ROADMAP.md`. A estratégia mantém compatibilidade, fidelidade funcional, desempenho e determinismo como objetivos conjuntos; não altera prioridade SMS-first, gates R0–R5 ou autorização de produção.

**Validação:** V2 change impact PASS; Documentation patch hygiene PASS; R3 audit source package exact commit PASS; Windows x64 quality/unit aggregation PASS. Jobs Rust, R2/R3 funcionais, PSG, PowerShell, V1 isolation, R4 N02 e workflow validation ficaram SKIPPED por escopo documental e não são contabilizados como PASS. Varredura estática local dos oito arquivos da PR sem trailing whitespace; links internos dos quatro novos documentos verificados. Nenhum teste diferencial de ROM foi executado por esta alteração.

**Estado de gates inalterado:** R4 READY FOR OWNER REVIEW / NOT APPROVED; N02 OPEN/HIGH; R5 BLOCKED. Nenhuma alteração Rust, R1/R2 ou produção CHRONOS/V2.

### R4 checkpoint — VDP operation-boundary source audit (13/12/2026)

- **Audit:** `docs/temporal-core/R4_VDP_OPERATION_BOUNDARY_AUDIT_20261213.md`, source-only comparison of Mesen2 `b9fa69ddc6d0a331fb103fdb5eef6904305703c2` and MAME `20d278a27f121c8ef0ca561622267775fa9cab9d`.
- **OBSERVATION:** Mesen2 queues SMS VRAM/CRAM data writes for modeled available VDP slots; MAME mutates VRAM/CRAM synchronously in `data_write()`. Mesen2 flags a TODO for a new data write arriving while one is pending. Buffered read and status-read side effects are present in both, with implementation differences.
- **UNKNOWN:** physical 315-5124 write acceptance/irreversibility edge; physical relation of status SAMPLE to flag clear and data-read SAMPLE to prefetch/address increment.
- **NOT RUN:** Mesen2/MAME runtime differential, SMS VDP Test v1.31 re-execution, physical hardware capture.
- **Next:** disposable VDP-W01..W05 / VDP-R01 / VDP-C01 / VDP-S01 / VDP-SNAP01 diagnostic fixtures; then R4 bus transaction resumability/exactly-once and pending-transaction restore/replay review.
- **Gate:** R4 IN PROGRESS — NOT APPROVED; R4-N02 OPEN/HIGH; R5 BLOCKED; NO CANDIDATE SELECTED. No production CHRONOS/V2, R1 or R2 changes.


---

## R4-N02 — continuidade com escopo de referências de software — 14/12/2026

**Estado:** R4 READY FOR OWNER REVIEW / NOT APPROVED; N02 OPEN/HIGH; R5 BLOCKED; NO CANDIDATE SELECTED. Nenhum código de produção CHRONOS/V2 antes de R5.

### Evidência integrada

- PR #1685 integrada em main: source audit VDP, merge SHA `d3af8509b0ec1ae3124523c8315b710f3d5fcfe4`; runtime differential permanece NOT RUN.
- PR #1686 integrada em main: fixtures VDP determinísticos, merge SHA `33c3e28006ce4171731f0f7d48e873c846bf4194`; geração passou, execução nos emuladores de referência permanece NOT RUN.
- PR #1687 integrada em main: auditoria source-only do bus adapter, merge SHA `b0c1a28e24db4bf71a3e798b6fb8a9823676b291`.
- PR #1688 incluída na integração de #1686; correção do quality gate.
- PR #1690 integrada em main no SHA `914067f546a9071a2c6fbe319462542683b93fe6`; probes reproduziram BUS-A01 e BUS-A04. PASS significa reprodução da lacuna, não conformidade.
- PR #1691 permanece validação stacked, não integrada: Gearsystem 3.9.27 12/12; ares v148 6/12 no mesmo estímulo 12T. É divergência de implementação de software.

### Escopo correto de N02

A validação de R4-N02 usa documentação técnica, auditoria de fonte e diferenciais reproduzíveis entre emuladores de referência com versão/commit fixados. Não inclui comparação com console físico, captura de sinais ou aquisição de instrumentação. Um edge interno não exposto pelos modelos/software permanece UNKNOWN e não é transformado em critério de gate.

**Snapshot histórico anterior aos diferenciais Mesen2/VDP (13/12):** N02 aparecia OPEN/HIGH porque os resultados equivalentes ainda estavam pendentes naquele momento. **Supersedido pela disposição R4/N02 de 14/12:** a sequência PSG 12T e os cinco fixtures VDP foram executados nas referências pinadas e aceitos com limitações explícitas. Não extrapolar para operações/flags/aliases fora do escopo.

### Próximos passos dentro do R4 existente

1. Executar o mesmo ROM SHA do PSG fast-burst no Mesen2 pinned, com perfil SMS1 NTSC-U, reset, sequência e assertions idênticos aos artefatos Gearsystem/ares.
2. Executar os fixtures VDP já gerados nos emuladores pinned, priorizando escrita consecutiva e escrita seguida de leitura/status; comparar VRAM/CRAM, buffer/endereço/status e frame.
3. Manter o escopo de operações/perfis vinculado ao gameplay SMS suportado; não ampliar a matriz sem impacto demonstrado.
4. Preservar UNKNOWN onde o software não expõe o comportamento; usar `BlockUnresolved` somente para a operação/perfil cuja semântica de compatibilidade determinística não esteja caracterizada.

Nenhuma alteração Rust, R1/R2 ou produção CHRONOS/V2 nesta atualização documental.

## Atualização vigente de gates — 14/12/2026

Base main desta atualização, após PR #1698 e antes da PR #1697: `4eb1c6ffa0a1e99ca3aeb0975477550bd3009436`. PR #1697 atualiza o closeout documental. R4 está CLOSED — APPROVED WITH ACCEPTED LIMITATIONS; R5 está IN PROGRESS — NOT APPROVED. N02 é aceita apenas no escopo dos casos PSG/VDP testados. BUS-A01/A04 permanecem gaps reproduzidos e não corrigidos; os critérios R5 e restrições `BlockUnresolved` estão na matriz de precondições. Nenhuma produção CHRONOS/V2 antes da aprovação formal de R5. Os estados mais antigos neste registro são snapshots históricos e ficam supersedidos por este bloco e pelo cabeçalho operacional.
## Estado operacional vigente — 15/12/2026

**Base main:** `5bacb6014aa3cbe103f96335b3c4486c9caab44e`. R5 está aprovado; Modelo F e execução serial inicial permanecem vigentes. A produção Rust foi iniciada em branch/PR, sem alteração direta em main.

### G2 — estado de implementação

- **BUS-A01 / BUS-A04:** corrigidos e integrados pela PR #1724.
- **BUS-A02 / BUS-A03 / BUS-A05:** implementação candidata na PR #1725, branch `production/bus-effects-recovery-20261215-r1`.
  - BUS-A02: APIs staged para SAMPLE/COMMIT publicam estado e marcador somente após sucesso; caminho infallible é explícito para efeito único; erro/panic em caminho caller-owned é tratado como ambíguo e bloqueia replay automático.
  - BUS-A03: política tipada por marcador Reversible/Irreversible/Unknown. UNKNOWN bloqueia cancelamento. A autorização temporal global A(E) continua necessária e não está implementada por este contrato local.
  - BUS-A05: fail/recover explícitos e autorizados pelo owner; recovery reabre somente o controle para o próximo marcador pendente; efeito ambíguo não admite recovery automático.
- **BUS-A06 / BUS-A07 / BUS-A08:** permanecem abertos. G2 não está fechado; snapshot composto, identidade/proveniência tipada e coordenação global A(E) continuam pendentes. Não liberar operações dependentes.

### Regra de validação com ROM

Testes com ROM só começam depois de existir runtime SMS funcional e executável, capaz de iniciar e executar jogos. Até lá, usar exclusivamente testes unitários, integração de subsistemas e fixtures sintéticas. Não executar campanhas de gameplay/capturas externas nem preparar manifests de ROM como pré-requisito. Nunca versionar ROM/BIOS.

Os registros anteriores neste arquivo que afirmam que produção ainda não pode começar ou que ROM/G1 bloqueia a codificação são históricos e estão supersedidos por este estado e pela diretiva do responsável.


## Estado operacional vigente — 15/12/2026, após PR #1746

**main:** `b7e220039855b63f3a92efe05e3f63d7c25ba962`. CI pós-merge #49648244039 SUCCESS; Rust quality/unit status SUCCESS.

### Integrações recentes
- **PR #1745 — MERGED:** `LD (nn),HL` (0x22), merge SHA `fcfd0dff3c4d5dd96c64f28ebb7a3abc855a56ca`. CI aplicável PASS no HEAD validado; integração sintética com SMS RAM, espelhamento e snapshot/restore.
- **PR #1746 — MERGED:** primitivo puro de cálculo A(E) no `sun-chronos-coordinator`, merge SHA `b7e220039855b63f3a92efe05e3f63d7c25ba962`. Exige conjunto completo por classe, progresso já convertido ao tempo comum e watermark; conjunto incompleto -> `Blocked`; conversão inválida -> `IndeterminateCausalOrder`; nenhum máximo parcial. CI e CI pós-merge PASS.
- **Relação causal no mesmo instante:** `C=D` continua `IndeterminateCausalOrder`; microstep numérico isolado não é evidência profile-owned e não autoriza cancelamento/substituição. A `DeadlineBook` mantém o estado sem mutação até existir binding tipado válido.
- **PR #1747 — OPEN:** emissão de `AdmittedCancellation` para `deadline_cancel` e `deadline_replace` após A(E) estrito. O HEAD e o estado dos checks aplicáveis devem ser conferidos diretamente na PR antes do merge.

### G2 / G3 — limites atuais
- G2 permanece **PARTIAL/OPEN**. BUS-A06 snapshot composto, BUS-A07 provenance tipada e BUS-A08 integração completa da admissão global continuam pendentes.
- PR #1746 só fornece o cálculo puro da fronteira; não valida profile registry/provenance nem faz mutações.
- PR #1747 integra A(E) ao proof token de cancelamento/substituição; publicação de deadlines, fechamento do watermark e bindings de evidência permanecem pendentes.
- Não habilitar operações `BlockUnresolved` nem declarar G2 fechado.
- G3 continua em componentes: CHRONOS, Z80, bus/memory, VDP e PSG ainda não formam uma máquina SMS executável integrada. Não existe validação de gameplay/ROM; isso permanece adiado até runtime SMS executável.
- G0 local-clone permanece UNKNOWN até confirmação local pelo responsável. SG-1000 somente após SMS estabilizado.

### Próxima unidade após PR #1747
Concluir admissão de publicação de deadlines com as regras de igualdade `D=P_owner`, microstep e evidência profile-owned; em paralelo, avançar identidade/proveniência tipada sem transformar UNKNOWN em precedência. Depois, avaliar composição temporal serial da primeira máquina SMS; nenhuma agenda física ou microtiming deve ser inventado.


## Estado operacional vigente — 15/12/2026, após PR #1747

**main:** `b2e0fe950f5edc5a14207e8c7417d96bf7d8b895`. CI pós-merge #49650321471 SUCCESS.

- **PR #1747 — MERGED:** admissão A(E) para cancelamento/substituição; merge SHA `b2e0fe950f5edc5a14207e8c7417d96bf7d8b895`. `C <= A(E)` rejeitado; `C=D` permanece `IndeterminateCausalOrder` sem binding causal profile-owned.
- **PR #1748 — OPEN:** hardening da fronteira de API: emissão de proof tokens passa a ser crate-private e publicação bruta de deadlines deixa de ser pública; o caminho fixture-only fica disponível apenas em testes.
- G2 permanece PARTIAL/OPEN. BUS-A06 snapshot composto, BUS-A07 provenance tipada e BUS-A08 integração completa da admissão/watermark continuam pendentes.
- Nenhum consumidor externo pode fabricar tokens de cancelamento/substituição; a camada interna ainda não deve ser conectada a runtime até existir profile registry e verificação de watermark/progressos confiáveis.
- G3 continua em componentes; não existe máquina SMS integrada/executável. G0 local-clone UNKNOWN; ROM/gameplay adiado até runtime SMS executável; SG-1000 posterior à estabilização SMS.

### Próxima unidade
Implementar identidade/proveniência tipada e fonte confiável do conjunto de participantes por classe/perfil/revisão; incluir validação de consistência entre watermark do estado e do DeadlineBook. Só então integrar publication/cancel/replace admission a mutações de runtime. Preservar `BlockUnresolved` e não inferir causalidade por microstep numérico.


## Estado operacional vigente — 15/12/2026, após PR #1748

**main:** `430c47373b9fe986f278d88336e00bf948ee59b3`. CI pós-merge #49651669053 SUCCESS.

### Integrações recentes
- **PR #1745 — MERGED:** Z80 `LD (nn),HL` (0x22), merge SHA `fcfd0dff3c4d5dd96c64f28ebb7a3abc855a56ca`.
- **PR #1746 — MERGED:** cálculo puro de A(E) com conjunto completo de participantes, progresso convertido e watermark, merge SHA `b7e220039855b63f3a92efe05e3f63d7c25ba962`.
- **PR #1747 — MERGED:** admission A(E) para cancelamento/substituição; `C <= A(E)` -> `LateInput`; `C=D` permanece `IndeterminateCausalOrder` sem relação causal profile-owned, merge SHA `b2e0fe950f5edc5a14207e8c7417d96bf7d8b895`.
- **PR #1748 — MERGED:** proof token issuance crate-private; publicação bruta disponível apenas como fixture de teste; merge SHA `430c47373b9fe986f278d88336e00bf948ee59b3`.

### Gates — autoridade vigente
- **G0 — IN PROGRESS:** o responsável ainda precisa confirmar o clone Windows sincronizado ao main atual, árvore limpa, Rust 1.100.1 efetivo e rollback/disable path reproduzível. Até a saída explícita de G0, não iniciar novo código de produção.
- **G1 — BLOCKED para gameplay/compatibilidade:** manifesto Kenseiden #1722 continua Draft; captura de referência, inputs/checkpoints e mapa de operações ainda precisam ser fixados.
- **G2 — PARTIAL/OPEN:** BUS-A06 snapshot composto, BUS-A07 provenance tipada e BUS-A08 integração global completa continuam pendentes; operações dependentes permanecem `BlockUnresolved`.
- **G3 — em componentes:** CHRONOS, Z80, bus/memória, VDP e PSG ainda não formam máquina SMS executável integrada. G4–G7 NOT RUN.
- SG-1000 somente após SMS estabilizado. ROM/BIOS nunca versionadas.

### Próxima ação autorizada
Fechar G0 com confirmação local do responsável; depois concluir G1 (Kenseiden, referência, inputs/checkpoints e mapa de operações). Somente após G0/G1 e os contratos G2 aplicáveis poderá iniciar a próxima fatia de produção SMS. Até lá, limitar trabalho a revisão, documentação, testes de componentes já autorizados e preparação não produtiva.


## Estado operacional vigente — 15/12/2026, após PR #1749

**main:** `e3af9d79e885d62379f2edf36a3608ba20e5fc47`. CI pós-merge #49652338187 SUCCESS (classificação, higiene documental, proveniência R3 e quality/unit gate; checks de Rust/ROM/R2/R4/V1 SKIPPED por escopo documental).

- **PR #1749 — MERGED:** reconciliação de README, ROADMAP, PROJECT_INSTRUCTIONS e WORK_STATE; explicitou G0 como bloqueio para novo código de produção até confirmação local do responsável.
- PRs #1745–#1748 permanecem integradas; seus limites e pendências estão descritos acima.
- **G0 continua IN PROGRESS:** falta confirmação do clone Windows sincronizado ao main atual, working tree limpa, toolchain Rust 1.100.1 efetiva e rollback/disable path reproduzível.
- **G1 continua BLOCKED para gameplay/compatibilidade:** manifesto Kenseiden #1722 Draft, captura de referência, inputs/checkpoints e mapa de operações pendentes.
- **G2 PARTIAL:** BUS-A06/A07/A08 permanecem abertos; nenhuma operação dependente pode sair de `BlockUnresolved`.
- **G3 em componentes:** ainda não existe máquina SMS executável integrada. G4–G7 NOT RUN.

### Condição de retomada
O responsável deve confirmar G0 localmente no clone Windows, sem reset/stash forçado e sem alterar branches de trabalho não limpas. Até essa confirmação, trabalho limitado a revisão, documentação e preparação não produtiva. Depois, fechar G1 e validar G2 antes da próxima implementação SMS.


## 14. Reavaliação A08-5/A08-6 e preparação G3 — 16/12/2026

- PR #1768 (reconciliação documental) MERGED; HEAD atual de main após essa PR: `993235c35cc42e04f2183c48b12a47d9e8fd5753`; CI pós-merge #14584 SUCCESS. PR #1767 A08-4 permanece identificada pelo merge SHA `4cf940b6e6abb6ecdf78fb6c32ebb3aa8a0fbe6a` e CI #14582 SUCCESS.
- A08-5/A08-6 não são pré-requisitos globais para preparação de componentes que não publicam W. A08-5 depende de especificação canônica versionada e de resolver se o digest cobre somente blockers ou a projeção completa de deadlines relevantes. A08-6 depende de A08-5, closures reais de owners e revalidação serial atômica; registry de produção permanece vazio, W ausente/UNKNOWN. Issue #1445 OPEN; BUS-A06/G5 separado.
- R4/N02 já contém evidência limitada aceita: cinco fixtures VDP readback/control e a sequência PSG 12T volume-latch/DATA. Não repetir sem pergunta discriminante; edge física e operações fora do escopo permanecem UNKNOWN.
- A reauditoria do código encontrou a lacuna BUS-A07 no I/O COMMIT: `CommitPlan` usa `DeviceSpecific(u16)` e `EvidenceClass` sem binding a operação, dispositivo/revisão, profile/revisão e evidência. Ver proposta [BUS-A07 typed I/O commit authorization](docs/temporal-core/BUS_A07_DEVICE_IO_COMMIT_AUTHORIZATION_DESIGN_20261216.md). Nenhuma operação VDP/PSG foi habilitada.
- G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 sem `sms-machine` composta; G4–G7 NOT RUN. Z80/bridge/adapter/memória têm cobertura sintética com ratio 1:3, que não é profile SMS. CHRONOS coordinator ainda não é agenda/dispatcher global; VDP/PSG continuam cores device-local sem composição temporal.
- Próximo incremento: revisar/aceitar o contrato tipado; depois implementar em PR de código separada e integrar somente operações N02 delimitadas. Preservar `BlockUnresolved`, UNKNOWNs e não inferir clocks, ratios, fases, epochs ou edge física.


## PR #1775 — SMS active I/O context boundary (16/12/2026)

- **PR #1775 MERGED por squash.** PR HEAD final `59de43621f6b3bacbf944b3c6010d6fec4a64eb9`; merge SHA / novo baseline main `a6940d4e6f8f874f7eba630a2471071409bfca99`.
- **CI exata da PR:** run `49897313459` (#14629), SUCCESS no HEAD `59de43621f6b3bacbf944b3c6010d6fec4a64eb9`. V2 change impact, Documentation patch hygiene, R3 exact-source package e Windows x64 quality/unit aggregate = SUCCESS. Jobs condicionais = SKIPPED, não contados como PASS.
- Finding de higiene do run anterior `49894305153` foi corrigido: trailing whitespace nas linhas 3–5 do novo documento. A revisão técnica manual foi registrada no HEAD final; nenhum finding bloqueador documental.
- **CI pós-merge:** na verificação do merge SHA `a6940d4e6f8f874f7eba630a2471071409bfca99`, GitHub não retornou workflow run de evento push nem status associado. Portanto, CI pós-merge permanece **não observado**, não PASS. O documento foi confirmado presente em `main`.
- A revisão pós-merge identificou uma ambiguidade normativa no §8 do documento: a redação anterior tratava concluir G1 como pré-condição para criar `sun-sms-machine`, embora PROJECT_INSTRUCTIONS determine que G1 ROM/gameplay é adiado até o runtime executável e não bloqueia a implementação de produção. A correção está sendo proposta em PR documental separada; até sua integração, não interpretar G1 como gate para iniciar G3.
- **Gates preservados:** G0 PASS; G1 DEFERRED (sem ROM/gameplay); G2 PARTIAL/OPEN; G3 ainda sem máquina SMS composta; G4–G7 NOT RUN. Registry de produção vazio; nenhum write VDP/PSG liberado; UNKNOWN permanece `BlockUnresolved`.
- **Próxima fatia G3, após a reconciliação documental:** PR de código `sun-sms-machine` para contexto imutável/generation e composição serial dos crates existentes, com testes sintéticos e fail-closed. Não inventar decoder/mapeamentos não comprovados, clocks, fases, edges ou microtiming; não declarar G1 concluído por compilar a máquina.


## Estado operacional vigente — 17/12/2026 — BUS-A07 contextual

- ADR `ADR_BUS_A07_ACTIVE_CONTEXT_AUTHORITY.md` aceita e MERGED pela PR #1793; merge SHA `5489cec7abb0e5e76dda0e3a0d78ed734c2ff420`. Alternativa C é normativa: `sun-device-contracts` é a autoridade I/O; CHRONOS permanece autoridade temporal; a composição SMS medeia a resolução.
- PR #1792 foi encerrada como supersedida; nenhum código daquela branch foi integrado.
- PR #1794 foi MERGED em `008d05f97e0582dff84cb5329dc7371fbe156c17`: software-model identity exata; capability inclui owner/generation; `SmsMachineContextAuthority` aloca generations crescentes sem wrap por linhagem; `SmsMachineContext` é move-only e consumido por uma instância; bus-core compara owner e generation com `TransactionKey`; fixtures de sms-machine, z80-core, adapter e bridge foram migradas. Checks aplicáveis no HEAD da PR PASS; CI pós-merge #49942457339 PASS; R4 bus probes #49942249053 PASS. SKIPPED não foi contado como PASS.
- **Limite importante:** a unicidade do owner entre lifetimes/processos continua responsabilidade do composition root; não há persistência de generation entre processos. A PR não adiciona registros de produção nem liga a rota de I/O em runtime.
- **Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento — existe composition root `sun-sms-machine`, mas não runtime SMS executável; G4–G7 NOT RUN.
- Registry BUS-A07 de produção vazio; production `IoRead`/`IoWrite` permanecem `BlockUnresolved`; PSG N02 permanece test-only; VDP separado. Nenhuma ROM/gameplay/captura externa foi executada. SG-1000 permanece posterior à estabilização SMS.

> **ATUALIZAÇÃO OPERACIONAL — 19/12/2026, candidato ADC/SBC HL,ss:** a próxima fatia Z80 foi selecionada a partir da ordem serial de 16-bit arithmetic do roadmap. A branch `feat/z80-adc-sbc-hl-ss-20261219` implementa somente os oito encodings `ED 4A/5A/6A/7A` (ADC HL,BC/DE/HL/SP) e `ED 42/52/62/72` (SBC HL,BC/DE/HL/SP). O escopo inclui carry/borrow de entrada, flags documentadas S/Z/H/PV/N/C, preservação determinística de F3/F5 como UNKNOWN, wraparound, captura prévia dos operandos para `ss=HL`, 15 T-states, continuação T5–T11 e snapshot v12 sem migração.
>
> **Modelo temporal:** os dois fetches M1 reutilizam a fronteira e WAIT existentes. Os sete T-states restantes são representados como obrigações CPU-locais CHRONOS T5–T11. Essa decomposição é INFERENCE de software, não afirma pinos externos, edge elétrica ou latch sub-T-state. Nenhuma operação de barramento/dispositivo é criada durante essas obrigações.
>
> **Validação:** testes unitários cobrem os oito encodings, pares BC/DE/HL/SP, carry/borrow, half-carry/borrow, overflow, sign/zero, F3/F5, snapshots e restore; teste SMS machine verifica 15 ticks CHRONOS e ausência de transação no bus adapter durante T5–T11. A documentação da fatia está em `docs/z80/Z80_EXEC_ED_ADC_SBC_HL_SLICE.md`. **Este é um candidato em branch; CI, fmt, Clippy, testes workspace, Release, higiene documental, change-impact, probes R4 aplicáveis e revisão final ainda precisam PASS no HEAD exato da PR. SKIPPED != PASS. Não fazer merge antes disso.**
>
> **Limites preservados:** R5/Modelo F e execução serial; CHRONOS continua autoridade temporal única; `BlockUnresolved`, UNKNOWNs e autorização de I/O permanecem intactos. Nenhum decoder SMS, clock de VDP/PSG, mapper, gameplay, ROM ou BIOS foi adicionado. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 em andamento sem runtime SMS executável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS. Não iniciar outra PR funcional concorrente antes do fechamento desta fatia.
>
> ---
>
> **ATUALIZAÇÃO OPERACIONAL — 19/12/2026, após PR #1860:** PR #1860 (`DJNZ e`, opcode `0x10`) MERGED por squash no SHA `8debd398806d441474eba1053991b24af64159ca`. CI pós-merge #50442908147 = SUCCESS no SHA exato; status agregado `success`. Antes do merge, no HEAD final da PR, Rustfmt, Clippy `-D warnings`, testes workspace, Release, documentation patch hygiene, R3 exact-source, Linux A08-5, R4 bus probes e quality aggregate = PASS. Jobs condicionais SKIPPED não foram contados como PASS.
>
> **Z80 — cobertura integrada:** `JR e` (0x18), `JR cc` (0x20/0x28/0x30/0x38) e `DJNZ e` (0x10) implementados no `z80-core`. DJNZ decrementa B com wrapping, preserva F, usa M1=5T/M2=3T e M3=5T apenas quando tomado; snapshots v11. A implementação comita B e PC sequencial em M2 T1 conforme OBSERVATION do traço de netlist; não afirma edge elétrica universal. Isso não declara CPU completa nem compatibilidade de gameplay.
>
> **Limites e gates preservados:** R5/Modelo F; execução serial; CHRONOS como única autoridade temporal; `BlockUnresolved` e UNKNOWNs intactos; nenhuma autorização nova de I/O, decode SMS ou gameplay. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento sem runtime SMS integrado/executável; G4–G7 NOT RUN. SG-1000 permanece posterior à estabilização SMS. Não versionar ROM/BIOS. Este bloco supersede os snapshots operacionais anteriores; os registros abaixo permanecem como histórico.
>
---

> **ATUALIZAÇÃO OPERACIONAL — 19/12/2026, pós-PR #1858:** baseline de `main` = `e1de84635271dc811e20330915ef2abb22022f4a`. PR #1858 (`JR cc`: JR NZ/Z/NC/C, opcodes 20/28/30/38) MERGED por squash nesse SHA. CI pós-merge #50390339398 = SUCCESS no SHA exato; status agregado `success`. Windows x64 quality/workspace (fmt, Clippy `-D warnings`, testes e Release), Linux A08-5 canonical tests e change-impact classification PASS. Jobs condicionais SKIPPED não foram contados como PASS. Auto-revisão técnica SOLO registrada na PR.
>
> **Z80 — cobertura atualizada:** `JR e` (0x18) e `JR cc` (0x20/0x28/0x30/0x38) implementados no `z80-core`, com displacement assinado, PC com wrapping, flags preservadas, WAIT na leitura do operando e continuação/snapshot/restore. `JR cc` não tomado termina após M1 + leitura do displacement (7T nominais); tomado mantém cinco T-states internos adicionais (12T nominais). Isso não declara CPU completa nem compatibilidade de gameplay.
>
> **Próxima fatia em avaliação:** `DJNZ e` (0x10), ainda NÃO implementado. Referência [ZiLOG UM008001-1000, seção DJNZ,e](https://www.zilog.com/docs/z80/z80cpu_um.pdf): B decrementa em ambos os resultados, flags não são afetadas; 8T quando B=0 e 13T quando B!=0. A implementação deve modelar a microsequência específica documentada: M1 de 5T + M2 de leitura do displacement (3T) totalizam 8T; quando B!=0, M3 acrescenta 5T, totalizando 13T. O decremento de B e a decisão de branch devem ser posicionados no modelo sem inventar uma edge física de latch. Snapshot, WAIT, wraparound e restore exigem testes dedicados.
>
> **Limites e gates preservados:** R5/Modelo F; execução serial; CHRONOS como única autoridade temporal; `BlockUnresolved` e UNKNOWNs intactos; nenhuma autorização nova de I/O, decode SMS ou gameplay. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento sem runtime SMS integrado/executável; G4–G7 NOT RUN. SG-1000 permanece posterior à estabilização SMS. Não versionar ROM/BIOS. Esta atualização supersede os snapshots operacionais anteriores neste arquivo; os registros abaixo permanecem como histórico.
>
---

# SUN — Strife Uranus Neptune

**SUN V2 é a única linha ativa de desenvolvimento.** R5 foi aprovado e publicado pela PR #1711: Modelo F e execução serial para a primeira fatia. A produção segue os gates pós-R5 G0–G7; aprovação arquitetural não habilita operações ainda em BlockUnresolved.

## Estado atual do projeto

- **Sistema prioritário:** Sega Master System (SMS). SG-1000 somente após estabilização do SMS.
- **R0–R5:** aprovados nos respectivos escopos e limitações registrados; R5 publicado pela PR #1711.
- **Baseline de código revisado:** `49642c229a9d491113b249c4f0c95170ceb428e7` (merge da PR #1842, 18/12/2026). PR #1842 (`JR e`, 0x18) MERGED; HEAD validado `72b9edaa5cc97c054a1e917ba53c6a53a2543e6d`; SUN V2 CI #50320437420, R4 #50320437433 e CI pós-merge #50320822937 SUCCESS. PRs #1837 (JP cc,nn), #1840 (JP (HL)), #1812 (IoRead capability) e #1823 (bus-core/adapter/bridge fail-closed) também MERGED. `IoRead`/`IoWrite` de produção seguem `BlockUnresolved`; G2/G3 não estão fechados.
- **G0:** PASS; **G1:** DEFERRED até runtime SMS executável; **G2:** PARTIAL/OPEN; **G3:** em andamento, ainda sem runtime SMS executável; **G4–G7:** NOT RUN.
- **G3 / Z80:** fatias base incrementais implementam ALU-8, INC/DEC (HL), INC/DEC ss, ADD HL,ss, JP nn, JP cc,nn, JP (HL) e JR e (0x18). `OUT (C),B/C/D/E/H/L/A` também está implementado em seu escopo limitado; `ED 71` não suportado. A próxima fatia Z80 ainda não está selecionada; revisar residuais G2 e o workload documentado antes de ampliar o conjunto. Nenhuma dessas fatias declara CPU completa ou runtime SMS executável.
- **PSG N02:** teste `cfg(test)` reproduz a sequência de seis writes `9F,00,9F,05,9F,0A` nos aliases 7E/7F, com 12 T-states sintéticos entre OUTs. Não executa a ROM completa nem demonstra edge física.
- **Produção:** BUS-A07 authority/capability e enforcement fail-closed de IoRead estão implementados (#1793/#1794/#1812/#1823), mas o registry de produção permanece vazio e a SMS machine continua bloqueando antes do decode. `IoRead`/`IoWrite` continuam `BlockUnresolved`. BUS-A08 A08-1..A08-4 integrados (A08-4 somente diagnóstico read-only); A08-5 aceita e implementada na PR #1850 (canonical encoding v1 + SHA-256); [SUN V2 CI #50359795808](https://github.com/leonardo201800478/SUN/actions/runs/50359795808) PASS no HEAD `bcb65cfe8aac189b27960c73cc738dfe5e7a703d`, com Windows x64 e Linux x64; o quality-gate agora exige explicitamente o job Linux A08-5. PR aberta para auto-revisão/validação, não mergeada; sem reviewers de terceiros. A08-6 ledger/publication permanece DEFERRED. W de produção ausente/UNKNOWN; BUS-A06/G5 (snapshot composto) permanece separado. VDP/PSG não avançam clocks sob CHRONOS. Edge física PSG, `/WR`, clock ratio/fase e reversibilidade permanecem UNKNOWN.
- **V1:** congelada como legado e mantida isolada para consulta/evidência; não copiar implementação automaticamente para V2.

O estado técnico detalhado, os closeouts e as limitações estão no **[README da SUN V2](SUN-V2/README.md)**, [WORK_STATE.md](SUN-V2/WORK_STATE.md), [PROJECT_INSTRUCTIONS.md](SUN-V2/PROJECT_INSTRUCTIONS.md) e [ROADMAP.md](SUN-V2/ROADMAP.md).

## Arquitetura e princípios

- Backend 100% Rust: CPU, barramentos, memória, mappers, VDP, áudio, interrupções, snapshots/replay e autoridade temporal.
- GUI/hosts limitados a apresentação, configuração, biblioteca, logs, telemetria, input e integração com o sistema operacional.
- CHRONOS é a autoridade do tempo virtual. Áudio, vídeo, VSync e SO não avançam nem corrigem o tempo emulado.
- Determinismo e causalidade: mesma ROM, perfil, estado inicial e sequência de inputs devem produzir estados e saídas idênticos.
- Evidência classificada como `FACT`, `OBSERVATION`, `HYPOTHESIS/INFERENCE` ou `UNKNOWN`; divergências e limites não são ocultados.
- Compatibilidade de gameplay primeiro. Precisão temporal adicional somente quando sustentada por evidência e impacto observável.
- Compilar não significa concluir: testes, compatibilidade e desempenho são critérios separados.
- Toda mudança segue branch, PR, validação no SHA exato e auto-revisão técnica pelo único implementador. O projeto opera em modelo SOLO: não solicitar nem exigir revisão de terceiros. Não versionar ROMs comerciais ou BIOS proprietárias.

## Documentação oficial

- **[SUN V2 — estado técnico e governança](SUN-V2/README.md)**
- [Instruções permanentes de arquitetura e processo](SUN-V2/PROJECT_INSTRUCTIONS.md)
- [Roadmap e gates R0–R5](SUN-V2/ROADMAP.md)
- [Estado operacional, tarefas e SHAs](SUN-V2/WORK_STATE.md)
- [Closeout R4](SUN-V2/docs/temporal-core/R4_CLOSEOUT_CANDIDATE_20261213.md)
- [Disposição N02 de compatibilidade de software](SUN-V2/docs/temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md)
- [Precondições e critérios de R5](SUN-V2/docs/temporal-core/R4_R5_PRECONDITIONS_MATRIX_20261214.md)

## Workspace e comandos oficiais

O único workspace ativo é `SUN-V2/Cargo.toml`, com lockfile próprio em `SUN-V2/Cargo.lock`. **Não existe workspace Cargo na raiz.** A partir da raiz do repositório:

```powershell
cargo fmt --manifest-path SUN-V2/Cargo.toml --all -- --check
cargo clippy --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked
cargo build --manifest-path SUN-V2/Cargo.toml --release --workspace --locked
```

No Windows, também podem ser usados os wrappers mantidos em `scripts/compile-fast.ps1` e `scripts/project.ps1`. A execução desses comandos valida o workspace aplicável, mas não substitui os gates de compatibilidade, integração ou frame pacing.

## Código-fonte da produção SUN V2

**A implementação Rust do SUN V2 está em `SUN-V2/crates/`, dentro do workspace `SUN-V2/Cargo.toml`.** Esse é o local do código-fonte dos componentes V2; a raiz `native/` e `rust/` contém o legado V1 e não é o runtime de produção V2.

Navegação direta:
- [Todos os crates V2](SUN-V2/crates/)
- [CHRONOS — coordenador](SUN-V2/crates/chronos-coordinator/)
- [CHRONOS — tempo](SUN-V2/crates/chronos-time/)
- [CPU Z80](SUN-V2/crates/z80-core/)
- [Adaptador Z80/barramento](SUN-V2/crates/z80-bus-adapter/)
- [Ponte Z80/CHRONOS](SUN-V2/crates/z80-chronos-bridge/)
- [Barramento](SUN-V2/crates/bus-core/)
- [Memória SMS](SUN-V2/crates/sms-memory/)
- [VDP SMS](SUN-V2/crates/sms-vdp/)
- [PSG SMS](SUN-V2/crates/sms-psg/)
- [Observabilidade](SUN-V2/crates/observability/)

O código Rust de cada componente fica em seu respectivo `src/`. **Localizar o código de produção não significa que a máquina SMS esteja integrada ou liberada para gameplay:** a composição CHRONOS + Z80 + barramento/memória + VDP + PSG e os gates de execução continuam sendo acompanhados no [README técnico da SUN V2](SUN-V2/README.md), no [ROADMAP](SUN-V2/ROADMAP.md) e no [estado operacional](SUN-V2/WORK_STATE.md).

## Legado V1 — preservado e isolado

O código V1 permanece nos caminhos históricos `native/` e `rust/`; testes, ferramentas e documentos antigos continuam consultáveis. Consulte [legacy/v1/README.md](legacy/v1/README.md). Nenhum crate V2 pode depender de código V1 por `path`, import ou cópia automática. Qualquer comportamento reaproveitado deve ser criticado, rastreado e reimplementado de forma independente.


## Licensing status

SUN V2 is distributed prospectively under the source-available **SUN Community Non-Commercial Rights License (SUN-CNR) 1.0**, effective 2026-12-15. It permits study, execution, modification, forks and free redistribution only for Non-Commercial Use; all Commercial Use requires prior, express written authorization from the Licensor. See [`SUN-V2/LICENSE`](SUN-V2/LICENSE) and the [licensing transition record](SUN-V2/docs/legal/LICENSING_TRANSITION_AND_COMPATIBILITY.md).

The Licensor named in the operative text is Leonardo da Silva Paiva; the selected venue is Volta Redonda, Rio de Janeiro, Brazil. The owner confirms third-party review under Brazilian law. The root `LICENSE` remains MIT for legacy V1 and other materials outside the SUN V2 Covered Materials. Rights already granted under MIT for earlier releases and copies remain in force; this change is not retroactive. Third-party materials remain governed by their own licenses.

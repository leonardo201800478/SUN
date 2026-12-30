> **SNAPSHOT HISTÓRICO — 20261221.** Este arquivo registra o estado da main no corte indicado. Foi supersedido pelo [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md); preservar os registros e SHAs abaixo como evidência histórica, não como status atual.

---

# SUN V2 — estado operacional

**Data:** 21/12/2026
**Repositório:** `leonardo201800478/SUN`
**Main HEAD no snapshot histórico após PR #1954:** 1575bd16118a9fd7e814f677a8241f120de74c54

**Último main HEAD auditado em 21/12/2026 antes da correção CI:** f91e10c75a62fa88eb5c32029a9ff246b7b52cd1 (merge PR #1960; CI #50880705694 SUCCESS).

**Main após a correção CI:** 9717cca9470c67918bff9b4137fd0e806d0cfbb0 (merge PR #1963; CI #50911427761 SUCCESS; commit status Rust quality and unit regression SUCCESS).

**PR #1955 documental:** merge SHA `404971dbabf006d7c77c38125fb1add0cce68c12`; CI pré/pós-merge #50838612471 / #50839044773 SUCCESS.

**PR #1956 — Z80-ARCH-001 state carriers:** merge SHA `b58aa80187878ee3701298c4c5b16db92c80c515`; CI pré/pós-merge #50842253905 / #50842756756 SUCCESS.
**Runtime baseline (último merge funcional):** `ce683394acbb908a0e53d7742a6b01200a915e58`
**Firmware catalogue baseline (PR #1951):** `29a878d651d3764cfbcc77fef39bc822302f6219`

## Integrações recentes

| PR | Merge SHA | Resultado |
|---|---|---|
| #1936 | `9beba7437f1dec6b11962889fa2828359ddf3650` | CI direcionado por pacote, classificador fail-closed e cache Rust |
| #1934 | `ff1cca2e667b0940e242dfef298a4be4fc898ca3` | latch explícito de colisão/overflow de sprite a partir de observação de scanline |
| #1921 | `b7bb2e68aa664898d3ed232b93f1a66a0bc7c6c3` | perfil de software SMS1 Japan NTSC, parser read-only de cabeçalho TMR SEGA e dispatch externo VDP/CHRONOS |
| #1937 | `1d33029260009c9bc9d18d348edf5088fae55a5c` | restaura bloqueio de mapper writes em `SmsMachine` até SMS-MEM-002 ser autorizado |
| #1942 | `885b979483d407f331cda0be6f0f01b787a0dd7b` | contrato fail-closed de BOOT-PROFILE-001, identidade exata de firmware e compatibilidade por perfil |
| #1943 | `ce683394acbb908a0e53d7742a6b01200a915e58` | catálogo de identidades BIOS protótipo M404/v1.0, somente metadados e fingerprints |
| #1951 | `29a878d651d3764cfbcc77fef39bc822302f6219` | 12 hashes MesenCE + M404 adicional; Store Display isolado como hardware dedicado; scanner e testes sintéticos; correção de classificação CI para SMS firmware |
| #1952 | `7602c7d24a90184bb16c396116736a4aebea32ea` | documentação operacional da sessão de firmware SMS |
| #1953 | `a326026b915ee1bc6cd09b9f496b8a9cb8009584` | correção da referência ao baseline do catálogo |
| #1954 | `1575bd16118a9fd7e814f677a8241f120de74c54` | cobertura integrada de leitura ROM/cartucho via Z80/CHRONOS, com bancos iniciais sintéticos explícitos; somente testes |
| #1955 | `404971dbabf006d7c77c38125fb1add0cce68c12` | reconciliação documental do estado, limites e próxima sequência Z80-ARCH-001 |
| #1956 | `b58aa80187878ee3701298c4c5b16db92c80c515` | carriers opcionais WZ/MEMPTR, Q e previous-Q; snapshot v14; sem semântica por opcode |
| #1960 | `f91e10c75a62fa88eb5c32029a9ff246b7b52cd1` | reconciliação da matriz de workload Z80 com snapshot v14; documentação apenas; CI #50880705694 SUCCESS (change-impact, R3 exact-source, docs hygiene e quality aggregate PASS; jobs de runtime SKIPPED) |
| #1963 | `9717cca9470c67918bff9b4137fd0e806d0cfbb0` | publica commit status obrigatório Rust quality and unit regression no quality-gate; workflow lint, V1 isolation, targeted SMS component regression, R3 source e status context PASS; sem runtime change |

CI pós-merge #15497 / run `50730168527`: **SUCCESS** no SHA `1d33029260009c9bc9d18d348edf5088fae55a5c`. PR #1951 HEAD `e6cac995b60630198dc7b1d96575f1cc01a056da`, CI pré-merge #50825654477: **SUCCESS**, 7 PASS e 10 SKIPPED; merge SHA `29a878d651d3764cfbcc77fef39bc822302f6219`, CI pós-merge #50826073594: **SUCCESS**, 7 PASS e 10 SKIPPED. Ambos sem falhas. SKIPPED não é PASS. PR #1942 HEAD `230eae9d9ab73f16ef5edc9908061ce561ba575b`, CI #50792217447: 6 PASS, 11 SKIPPED; merge SHA `885b979483d407f331cda0be6f0f01b787a0dd7b`, CI pós-merge #50798937387: 7 PASS, 10 SKIPPED. PR #1943 HEAD `2e401b3f9530a7779b5d153cb760d5fbb66e1959`, CI #50817712480: 7 PASS, 10 SKIPPED; merge SHA `ce683394acbb908a0e53d7742a6b01200a915e58`, CI pós-merge #50819053634: 7 PASS, 10 SKIPPED, zero failures/pending. SKIPPED não é PASS.

PR #1952 HEAD `9f5453df6a82526c51d950333e2ef64416193953`, CI pré-merge #50826540671 **SUCCESS**; merge SHA `7602c7d24a90184bb16c396116736a4aebea32ea`, CI pós-merge #50826801179 **SUCCESS**. PR #1953 HEAD `49129cdc0e156e666e55f50e9f44712a4f4d63c3`, CI pré-merge #50827053811 **SUCCESS**; merge SHA `a326026b915ee1bc6cd09b9f496b8a9cb8009584`, CI pós-merge #50827289835 **SUCCESS**. PR #1954 HEAD `8dcecdca8148718679464f170a354f5d9a197488`, CI pré-merge #50836936642 **SUCCESS**; merge SHA `1575bd16118a9fd7e814f677a8241f120de74c54`, CI pós-merge #50837447345 **SUCCESS**. Na #1954, fmt/Clippy/testes direcionados e quality aggregate passaram; workspace completo, Release e jobs não relacionados ficaram SKIPPED. SKIPPED não é PASS. PR #1955 HEAD `ca796433d11297f56664b5ecdf4ee468632d86d2`, CI pré-merge #50838612471 **SUCCESS**; merge SHA `404971dbabf006d7c77c38125fb1add0cce68c12`, CI pós-merge #50839044773 **SUCCESS**. Documentação patch hygiene, R3 source package e quality aggregate PASS; jobs de código SKIPPED por escopo documental. PR #1956 HEAD `411d95b9598da795d2e39011bccb1d0d79f87f8c`, CI pré-merge #50842253905 **SUCCESS**; merge SHA `b58aa80187878ee3701298c4c5b16db92c80c515`, CI pós-merge #50842756756 **SUCCESS**. fmt/Clippy e 314 testes direcionados PASS; Release/workspace completo SKIPPED, não PASS.

## Firmware-first boot — estado integrado

- PR #1942 integrou BOOT-PROFILE-001: contrato puro e fail-closed para perfil físico, presença de firmware, allowlist e identidade exata por tamanho/SHA-256. Não cria mapa BIOS/cartucho, não altera reset e não executa firmware.
- PR #1943 integrou somente identidades externas dos protótipos M404 e v1.0 (1986), ambas 8 KiB, `IdentityOnly` e `Mapping::Unresolved`. Fingerprints constam no ROADMAP; SHA-256 ainda não foi recomputado a partir dos bytes locais.
- Nenhuma ROM/BIOS foi versionada. Nenhum protótipo foi executado pelo SUN. BIOS visibility, slot precedence, reset e firmware handoff continuam condicionados ao SMS-MEM-002.
- Nenhum perfil físico/allowlist foi admitido; não promover gates.

## Catálogo de firmware SMS — PR #1951

- **FACT:** o catálogo host-side contém 13 registros: os 12 SHA-256 da allowlist de firmware SMS do MesenCE 2.2.1 e o M404 como identidade adicional de protótipo. Os 12 hashes de referência são testados individualmente por tabela; fingerprints CRC-32/SHA-1/MD5 são mantidos para os registros em que as fontes os publicam.
- **FACT:** Store Display Unit USA tem 16 KiB, CRC-32 `EE2C29BA`, SHA-1 `fc465122134d95363112eb51b9ab71db3576cefd`, MD5 `b264bef9bda264ffe83afcebac21b81f` e SHA-256 `6f4e6de10f1d07bda695c629c67457bb0248eeb8ffa0c61a2742b8529274de30`. É firmware de hardware dedicado de exibição de loja, não BIOS de console SMS padrão. Recebe `SmsFirmwareModel::StoreDisplayUnit`; `BootProfile` de console Master System rejeita esse modelo mesmo com allowlist sintética explícita.
- **FACT:** a identidade 128 KiB SHA-256 `aaf39841be10f9cd6908a95a7451c3a0c8ac77125eb412b7a41cad260c888ab5` consta na allowlist MesenCE. **UNKNOWN:** nome, revisão, mercado, jogo interno, CRC-32, SHA-1, MD5 e mapeamento não são fornecidos pela fonte consultada; permanecem desconhecidos.
- **OBSERVATION:** scanner recursivo faz matching por tamanho + SHA-256, não por nome/extensão. Testes sintéticos cobrem os tamanhos 8/16/128 KiB, arquivos desconhecidos, nomes/extensões arbitrários, duplicatas e os doze hashes de referência.
- **Limite deliberado:** nenhuma BIOS/firmware real foi carregada ou executada. O runtime SMS ainda não executa ROMs completas; portanto não houve teste real de boot, jogo interno, handoff de cartucho ou saída de frame. Não alegar compatibilidade de boot. Nenhum binário BIOS/ROM foi versionado.
- **Gates:** G1 continua DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. PR #1951 não promoveu gate nem alterou reset, timing ou o mapa de memória de produção.

## Estado da fatia SMS

### FACT

- `SmsMachine` compõe CHRONOS/Z80, memória SMS, VDP e PSG.
- PR #1954 comprova, por teste sintético integrado, leituras de ROM via `LD A,(nn)` no stepping Z80/CHRONOS: região fixa `0000–03FF` e slots `0400–3FFF`, `4000–7FFF`, `8000–BFFF`, com mapper inicial explícito `[5, 7, 9]`. A fixture usa ROM sintética de 256 KiB e clock 1:1 declarado como sintético; não é evidência de reset físico nem de compatibilidade de jogo.
- PR #1956 adiciona `wz: Option<u16>`, `q: Option<u8>` e `q_previous: Option<u8>`; `None` permanece UNKNOWN e `Some` é preservado em snapshot/restore e composição SMS. Snapshot v14 rejeita versões 1–13; nenhuma semântica de atualização por opcode, reset físico ou equivalência de silício foi implementada.
- `SmsSoftwareProfile::SMS1_NTSC_JAPAN` é identidade de software/mercado/região de vídeo; não identifica placa, ASIC, revisão física ou BIOS.
- `SmsRomHeader` inspeciona cabeçalhos TMR SEGA em modo read-only. Não infere mapper, clock, reset ou hardware físico.
- `SmsVdpRasterCursor` e `SmsVdpLineBoundary` aceitam identidade owner/id/generation e timestamp fornecidos externamente. O dispatch exige que CHRONOS selecione a fronteira exata.
- `SmsVdp::latch_sprite_scanline_status` acumula flags sticky de colisão/overflow a partir de uma observação de scanline fornecida pelo caller; não escolhe a fronteira de visibilidade.
- `SmsMachine` aceita writes na system RAM habilitada. Mapper/cartridge writes em FFFC–FFFF retornam `BlockUnresolved` antes de grant/avanço temporal.
- O crate `sun-sms-memory` mantém seu modelo de mapper unit-level conforme SMS-MEM-001; isso não autoriza a integração desse efeito pelo composition root.

### OBSERVATION

- A fronteira VDP é um evento externo serializado por CHRONOS. O código não gera eventos raster nem avança um clock VDP autônomo.
- A integração não calcula razão/fase VDP/Z80, HPos, fetch arbitration ou writes mid-scanline.
- O caminho PSG permanece parcial: input-clock advancement é uma relação de software explícita usada pelo modelo atual, não uma caracterização física universal.
- O CI direcionado usa `cargo -p`, executando fmt, Clippy e testes de Z80, VDP, PSG e, em alterações de integração, SMS memory e SMS machine. Cargo compila os pacotes selecionados e suas dependências transitivas, não o workspace inteiro.
- O cache Rust teve hit completo observado em execuções Windows subsequentes. Toolchain permanece fixado em Rust 1.100.1; runners Windows efêmeros ainda instalam os componentes da toolchain.

### HYPOTHESIS

- O catálogo MAME lista Kenseiden Japan como ROM de 256 KiB, PCB 171-5564 e ROM IC MPR-11488, mas não identifica diretamente o mapper IC nessa entrada.
- SMS Power descreve o Sega mapper padrão em FFFC–FFFF e informa que há revisões com capacidades e estados de reset distintos. A hipótese de que um título específico use uma revisão particular não pode ser promovida a FACT sem evidência específica.

### UNKNOWN / BLOCKED

- Mapper/revisão efetiva do cartucho Kenseiden, estado de reset dos registradores, efeito completo e reversibilidade no contrato SMS-MEM-002.
- Phase/epoch/reset do VDP, clock de pixel e ordenação causal com outras fronteiras.
- FM/YM2413: não existe crate `sun-sms-fm` no workspace; os passos de FM no CI são preparados, mas SKIPPED enquanto o pacote não existir.
- IRQ VDP→Z80 em runtime, produção I/O, frame output, PCM e gameplay comercial.

## Gates e restrições

- A08-6 ledger/publication foi integrada pela PR #1907; A08-7 permanece DEFERRED, dependente do contrato BUS-A06/G5.
- G0: PASS conforme baseline vigente.
- G1: DEFERRED até runtime SMS executável.
- G2: PARTIAL/OPEN.
- G3: IN PROGRESS; ainda não existe runtime SMS completo.
- G4–G7: NOT RUN.
- A cobertura de leitura ROM/cartucho de SMS-MEM-002 foi integrada pela PR #1954. Mapper/cartridge writes, memory-control, SRAM e BIOS mapping permanecem OPEN/BLOCKED até identidade/profile, mapper/revisão, endereço, boundary, efeito e reversibilidade serem aceitos.
- SMS-TIME-001 permanece BLOCKED para clock/phase VDP até evidência de phase/epoch/reset e causal ordering.
- SMS-IRQ-001 e SMS-IO-001 permanecem pendentes; production I/O segue `BlockUnresolved`.
- Não iniciar E8 (ZEXDOC/ZEXALL/differential formal) antes de fechar E7.
- Não selecionar nova família Z80 por conveniência: exige workload/trace e contrato aceitos.
- SMS antes de SG-1000. Não versionar ROM/BIOS. Determinismo, `BlockUnresolved` e UNKNOWNs são preservados. 60 FPS é meta, não justificativa para inventar timing.

## Próximas ações permitidas

1. A cobertura do caminho de leitura ROM/cartucho via Z80/CHRONOS foi integrada na PR #1954. Manter mapper/cartridge writes, memory-control, SRAM e BIOS mapping em `BlockUnresolved` até identidade/profile, mapper/revisão, endereço, boundary, efeito e reversibilidade serem aceitos.
2. **Z80-ARCH-001:** a camada de preservação agora inclui WZ/Q/previous-Q opcionais na PR #1956; semântica por opcode continua UNKNOWN. Não declarar CPU completa: HALT/EI/DI e aceitação/acknowledge INT/NMI ainda são contratos/execução separados. A matriz sintética atual não seleciona próxima família de instruções; não escolher uma sem evidência discriminante.
3. Continuar a investigação documental de phase/epoch/reset VDP; não introduzir clock raster presumido. O dispatch VDP permanece baseado em fronteiras externas.
4. Definir o contrato de FM antes de criar o crate e seus testes; não presumir estágio analógico a partir do modelo digital PSG.
5. Priorizar a composição jogável somente quando memória, IRQ, I/O e vídeo tiverem contratos aceitos.

## Referências normativas e técnicas

- [SMS-MEM-002 e sequência operacional](ROADMAP.md)
- [Auditoria N02 de MemoryWrite](docs/sms/SMS_N02_MEMORYWRITE_CLOCK_AUDIT_20261219.md)
- [SMS Power — Sega mappers](https://www.smspower.org/Development/Mappers)
- [MAME — SMS software list](https://github.com/mamedev/mame/blob/master/hash/sms.xml)


## Sprint S01 — execução auditada em 21/12/2026

**Baseline de auditoria:** main f91e10c75a62fa88eb5c32029a9ff246b7b52cd1, após PR #1960. O SHA é snapshot temporal, não uma referência dinâmica.

### S01-0 — fila de PRs
- **#1958 HOLD:** HEAD validado de53495b6fd40c7215b8a455ea8c47a61332ba77; A/B artifact #17465610350 com digests idênticos e ganho mediano ~17–21% nos modos indexed/RGB8. A PR é baseada em bench/sms-vdp-800fps, divergente de main (24 commits ahead / 65 behind), e depende do tile-row cache integrado somente nessa branch. Não retarget/merge direto.
- **#1959 HOLD de merge:** documentação revisada; PR #1959 consolida VDP status, source crosswalk H/V/TH/IRQ, README/ROADMAP/OPERATIONAL_STATE e Rustdoc de fronteira caller-owned, sem alteração de runtime. Após o merge da #1963, revalidar o novo HEAD e confirmar o commit status Rust quality and unit regression antes do merge.
- A branch documental foi sincronizada com main após #1963 (main SHA 9717cca9470c67918bff9b4137fd0e806d0cfbb0; compare ahead_by=25, behind_by=0). O novo HEAD deve receber CI e commit status no SHA exato antes do merge.
- **#1961 HOLD:** DI/EI segue Draft até workload/trace e contrato autorizarem a família.
- Nenhuma PR de produção foi integrada nesta execução; a PR de infraestrutura #1963 foi integrada para corrigir a publicação do required status.

### S01-1 — G1
G1 permanece DEFERRED até runtime SMS executável, conforme a sequência normativa deste ROADMAP. Nenhum manifesto Kenseiden, ROM ou campanha comercial foi criado; sem runtime, identidade/proveniência local e operation map não podem ser validados.

### S01-2 — SMS-TIME-001
Source pinning e source crosswalk estão em [SMS_TIME_001_COUNTER_SOURCE_CROSSWALK_20261221.md](docs/temporal-core/SMS_TIME_001_COUNTER_SOURCE_CROSSWALK_20261221.md). ares v148 foi pinado por source commit e executable SHA-256 verificado. Gearsystem 3.9.28 foi pinado por source tag. A tabela HCounter coincide 228/228 sob transformação de coordenadas; PAL-224 VCounter e TH-direction latch apresentam divergências explícitas. Test ROM sintética não gerada; runtime H/V/TH/HINT/VINT NOT RUN. Nenhuma fase física ou IRQ temporal foi inferida.

### S01-3 — PSG
PARTIAL / BLOCKED WITH LIMITATIONS. O core device-local possui 19 testes; Tone-2 noise default continua BlockUnresolved. Cross-emulator differences de fase e avanço LFSR sob mute não selecionam comportamento físico. N02 12T é limitado ao volume-latch/DATA fixture; production I/O segue bloqueado.

### S01-4 — BUS/I/O e memória
PARTIAL / BLOCKED. Decode/mirror matrix é documental/observacional; drive masks e bus ownership permanecem UNKNOWN. BUS-A07 production registry está vazio e a identidade física M4J tem 0/9 dimensões aceitas. SMS-MEM-002 mantém mapper writes, memory-control, SRAM e BIOS mapping em BlockUnresolved; apenas o caminho ROM sintético e system-RAM write restrito estão cobertos.

### S01-5 — próxima unidade
NOT SELECTED. G1 está DEFERRED e não existe workload executável aprovado que selecione uma unidade de produção; SMS-IO-001, SMS-MEM-002, SMS-IRQ-001 e SMS-TIME-001 ainda não autorizam os efeitos necessários. Não abrir PR de runtime até uma dependência ser aceita.

**Gates preservados:** G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. SKIPPED != PASS. Nenhum gate foi promovido.

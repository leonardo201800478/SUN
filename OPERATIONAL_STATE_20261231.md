# SUN V2 — estado operacional consolidado

**Data:** 31/12/2026
**Branch de referência:** `main`
**SHA de referência:** `8e50c392ed78e49b7ceae006bdf6014259a6f0aa`
**Release:** SUN 0.4.0
**Escopo:** baseline `8e50c392ed78e49b7ceae006bdf6014259a6f0aa`, após PR #2263; inclui #2257 SG-1000, #2259 Game Gear, #2260 Observabilidade e #2263 Light Phaser/DualSense. Este documento substitui o checkpoint de 30/12 como resumo operacional corrente; não altera nem apaga evidências históricas.

## 1. Resumo executivo

**Atualização de baseline — PR #2263 (FACT):** integrada em `8e50c392ed78e49b7ceae006bdf6014259a6f0aa`. A PR corrige a temporização do pulso TH da Light Phaser por scanline, melhora calibração X/Y e alcance do giroscópio, ajusta dimensionamento/condições da mira e o acionamento do gatilho. Acrescenta configuração dos efeitos adaptativos do DualSense R2: Weapon, Continuous, Vibration e Bow, com resistência ajustável de 1 a 8. A versão do pacote `sun-desktop` passa a `0.4.0`.

**Limite:** integração de configuração e caminhos de entrada não substitui calibração manual em cada dispositivo nem validação por jogo. A detecção de títulos Light Phaser inclui heurística por nome e observação de leituras do H-Counter; não deve ser tratada como identificação infalível de ROM.

| Plataforma/frente | Estado | Evidência e limite |
|---|---|---|
| SMS1/SMS2 | RUNTIME E CAMINHOS DE PERFIL INTEGRADOS | PRs #2243 e #2257. Perfis, regiões, firmware e caminhos VDP estão no desktop/runtime. Não implica certificação física de todas as revisões nem compatibilidade integral de catálogo. |
| SMS coreano / Samsung Gam*Boy | VARIANTES DE SOFTWARE E MAPPERS INTEGRADOS | Mapper Korean, famílias MSX/Zemina, Nemesis/Janggun e 11 variantes de Korean multi-cartridge. Gam*Boy é variante regional SMS, não Nintendo Game Boy. A identificação por CRC32 classifica comportamento de software; não prova identidade física da placa. |
| SG-1000 | MÁQUINA DEDICADA INTEGRADA | PR #2257 adicionou `sg1000-machine`, worker/runtime desktop, VDP TMS9918A, PSG SN76489, padrões NTSC/PAL, ROM ZIP e controles de sessão. Testes unitários/integrados cobrem boot sintético, frame, VBlank IRQ, áudio e snapshot determinístico. |
| Game Gear | MÁQUINA DEDICADA INTEGRADA | PR #2259 (`8972a61d504755e42c0a9917b80fa5a2abe42cc7`) adicionou `crates/gg-machine` (portas `$00..$06`, CRAM 12-bit 64B, LCD 160×144, BIOS opcional 1 KiB, PSG estéreo `$06`), proporções PAR por sistema/região e WASAPI adaptativo (`crates/host-wasapi/src/adaptive.rs`). |
| Observabilidade e Diagnósticos | SISTEMA CONFIGURÁVEL EM RAM + WORKER ASSÍNCRONO | PR #2260 (`718d667caeae5aea2a844ab3332e7a98f4b12f5f`): `crates/observability/src/logging.rs` + guia Diagnósticos (3 níveis `full`/`basic`/`zero`, RAM-first, panic hook emergencial, pasta configurável, limpeza segura). |
| Periféricos Especiais e Controles por Sistema | SEGASCOPE 3-D, LIGHT PHASER E GUI CONTEXTUAL | SMS SegaScope 3-D (`$FFF8-$FFFB` no backend + política de apresentação Automático/Esquerdo/Direito), SMS Light Phaser (detecção óptica sincronizada ao raster, `$DC` TL, `$DD` TH, H-Counter `$7F`, entrada por Mouse/Teclado/Analógico/Giroscópio SDL3), Rapid Fire e GUI/persistência independente por sistema (SMS, SG-1000, Game Gear). |
| Z80 | EXECUTOR DIRETO EM EVOLUÇÃO | F1 é fatia limitada concluída; F2/E7 e cobertura externa permanecem condicionados aos gates existentes. |
| YM2413 | INTEGRADO NO FLUXO DE PRODUTO SMS | O caminho de áudio/FM foi integrado nas PRs anteriores; manter a admissão por perfil e não generalizar FM para sistemas que não o possuem. |
| Gameplay | COBERTURA POR JOGO | Não converter suporte de runtime, detecção de mapper ou testes sintéticos em alegação de que todo o catálogo funciona. |

## 2. Integração SG-1000 — PR #2257

**FACT:** PR #2257 foi merged em `4d4b8d6dd92c8f1a57b990bc081f2092822b887c`.

Escopo integrado:
- crate `crates/sg1000-machine` e membro do workspace;
- máquina e sessão SG-1000 dedicadas, compartilhando Z80/CHRONOS e componentes compatíveis sem confundir os mapas de hardware;
- memória SG-1000, RAM interna e variantes de RAM/cartucho reconhecidas;
- VDP TMS9918A, frame scanline e PSG SN76489;
- NTSC 60 Hz e PAL 50 Hz;
- worker de runtime e controles desktop;
- carregamento ZIP de ROM;
- snapshot/restore, rewind, save state e run-ahead no worker SG-1000;
- pipeline PSG e política global de áudio.

**Evidência automatizada:** os check-runs da PR #2257 no merge SHA foram consultados e os jobs principais de change-impact, qualidade/testes Rust, regressão workspace Windows, build Release Windows, regressão A08-5 e isolamento V1 reportaram `success`. Esta evidência atesta os gates executados no SHA; não é uma campanha de compatibilidade de jogos comerciais.

## 3. SMS coreano e Samsung Gam*Boy

O SUN representa o Samsung Gam*Boy como variante coreana da família SMS. O esforço de mapper é uma parte importante da compatibilidade regional e inclui 11 regras de Korean multi-cartridge:

1. Hi-Com 3-in-1/8-in-1;
2. 128 Hap / 188 Hap;
3. 11 Hap Gam-Boy;
4. 2 Hap in 1;
5. Zemina 4-in-1;
6. Game Chongjiphap/Super Game World/Super Multi Game;
7. Zemina Best;
8. Super Game 45;
9. Super Game 180/200/52 Hap;
10. Super Game 150/270;
11. Pigu-Wang 7/42/65/138.

Também existem caminhos distintos para Korean mapper convencional, MSX/Zemina, Nemesis e Janggun. Não fundir variantes apenas por serem comercializadas na Coreia. A classificação de software e a regra de paginação não constituem identificação de placa física.

## 4. Game Gear — PR #2259 integrada

**FACT:** a PR #2259 foi integrada em `8972a61d504755e42c0a9917b80fa5a2abe42cc7`.

- `crates/gg-machine` fornece máquina dedicada, com perfil/estado próprios.
- VDP/LCD de 160×144, CRAM de 12 bits/64 bytes e portas de I/O `$00..$06`.
- PSG estéreo com submissão PCM estéreo real; BIOS opcional de 1 KiB.
- Proporções PAR por sistema/região, worker/runtime desktop, snapshots e entrada.
- A integração automatizada não comprova compatibilidade universal de jogos; manter validação por ROM/perfil e evidência de gameplay separada.

## 5. Observabilidade e Diagnósticos — PR #2260 integrada

**FACT:** a PR #2260 foi integrada no SHA de referência `718d667caeae5aea2a844ab3332e7a98f4b12f5f`.

- Crate `crates/observability` e dependência `sun-observability` no desktop.
- Níveis: `full` (diagnóstico detalhado), `basic` (padrão, eventos e métricas resumidos) e `zero` (sem coleta operacional rotineira; preserva panic/relatório fatal).
- Logs mantidos em RAM durante a sessão e persistidos pelo worker assíncrono, com encerramento ordenado e retenção limitada.
- Interface Diagnósticos: nível de monitoramento, diretório, abrir pasta, contagem e limpeza segura de logs do SUN.
- A telemetria não deve introduzir I/O síncrono, bloqueio de CHRONOS/Z80 ou log por instrução. Overhead e comportamento sob encerramento abrupto continuam sujeitos a validação operacional.

## 6. Recursos desktop e RetroAchievements — estado informado em 31/12/2026

**FACT — estado de produto informado pelo responsável:**
- Os menus e as opções de configuração são separados/adaptados por máquina; cada sistema apresenta controles pertinentes às suas capacidades.
- A camada gráfica oferece shaders e backends OpenGL, Vulkan e Direct3D 12. Antes da inicialização, o SUN consulta se o ambiente suporta a API selecionada/disponível.
- As opções de áudio e DSP variam por sistema, respeitando os recursos de cada máquina.
- O HUD em jogo apresenta FPS e informações/notificações de conquistas RetroAchievements.
- A integração RetroAchievements já está presente no produto. O SUN desabilita Save State, avanço rápido e rewind no modo Hardcore. Nota normativa: RetroAchievements permite criar (mas não carregar) Save States e permite fast-forward; bloquear fast-forward é uma restrição adicional local do SUN. Rewind, slowdown e frame advance são proibidos pelas regras oficiais.

**PENDENTE — RetroAchievements:** o SUN ainda precisa ser registrado/reconhecido pelo serviço como emulador. No estado relatado, ao ativar Hardcore, o serviço pode classificar o SUN como **emulador desconhecido**. Não declarar a elegibilidade Hardcore plenamente reconhecida até concluir esse cadastro e validar a identificação com o serviço. Isso é distinto da existência do runtime de conquistas e do HUD.

**Limite de evidência:** este registro documenta o estado informado do produto; não substitui testes por backend/API, por sistema, nem validação oficial de Hardcore.

## 6.1 Estado de publicação da versão 0.4.0

- **FACT:** `apps/desktop/Cargo.toml` declara `version = "0.4.0"`; o commit de baseline atualiza também o pacote no `Cargo.lock`.
- **FACT:** a listagem de Releases consultada nesta atualização ainda não contém `v0.4.0`; não há tag/release GitHub 0.4.0 confirmada nesta evidência.
- **NOT RUN:** geração e publicação do pacote binário Windows x64 da versão 0.4.0.
- A criação da release/tag e o upload do artefato devem ocorrer somente após a validação do SHA final e a geração do pacote correspondente. Não reutilizar artefatos de versões anteriores.

## 6.2 Periféricos — atualização PR #2263

- **FACT:** Light Phaser SMS possui caminho de entrada por mouse, teclado, analógico e giroscópio SDL3; o processamento óptico é sincronizado ao raster e usa leitura de H-Counter/TH.
- **FACT:** PR #2263 aprimorou pulso TH por scanline, calibração X/Y, alcance do giroscópio, tamanho/visibilidade da mira e retenção do trigger.
- **FACT:** o frontend oferece configuração de sensibilidade (10–500), deadzone/calibração, mira (12–48) e trigger adaptativo DualSense R2.
- **FACT:** modos R2 suportados pelo código são `weapon`, `continuous`, `vibration` e `bow`; resistência configurável de 1 a 8. O efeito é desligado quando a Light Phaser não está ativa ou a opção está desabilitada.
- **OBSERVATION/VALIDATION REQUIRED:** calibração final, latência e compatibilidade do trigger dependem do modelo de controle, firmware, conexão e perfil de jogo; não há certificação universal de periféricos nesta baseline.

## 7. Invariantes arquiteturais

1. CHRONOS é a única autoridade temporal virtual; execução serial e determinística.
2. CPU, memória, barramento, mapper, VDP, PSG/FM, IRQ, snapshots, replay e tempo virtual pertencem ao backend Rust.
3. GUI Slint cuida de interface, entrada, apresentação e integração com SO; não emula nem avança ciclos.
4. Sem JIT, frame skipping ou timing hacks; sem floats no núcleo temporal.
5. Perfil de compatibilidade de software permanece separado da identidade física.
6. Implementar operações autorizadas nos perfis admitidos; preservar fail-closed fora dos contratos.
7. `legacy/v1/` é referência histórica, não dependência de produção.
8. Não versionar ROMs, BIOS ou dumps protegidos.

## 8. Gates e linguagem de estado

- Validar cada PR no SHA exato; distinguir PASS, FAIL, BLOCKED, NOT RUN e SKIPPED. SKIPPED nunca é PASS.
- Não transferir sucesso de um SHA anterior para um HEAD novo.
- Distinguir IMPLEMENTED, VALIDATED, MERGED e GAMEPLAY-VALIDATED.
- Um teste sintético de máquina não substitui teste de jogo; um boot não prova gameplay completo.
- E8/ZEXDOC/ZEXALL permanecem sujeitos aos pré-requisitos de E7 e ao uso de ROMs locais autorizadas. PR #2050 permanece HOLD conforme a governança vigente.
- UNKNOWN permanece UNKNOWN até evidência aceita.

## 9. Fontes canônicas

- `README.md`: apresentação do produto.
- `PROJECT_INSTRUCTIONS.md`: regras permanentes.
- `ROADMAP.md`: prioridades, incluindo Game Gear.
- Este arquivo: estado operacional corrente.
- `docs/PROJECT_DOCUMENTATION_INDEX.md`: hierarquia documental.
- ADRs, contratos de subsistema e matriz de compatibilidade: fontes técnicas específicas.
- `OPERATIONAL_STATE_20261230.md` e anteriores: histórico, não estado atual.


## Atualização arquitetural — 02/01/2027 (ADR-0015)

**FACT — auditoria e primeira migração na PR #2271:** SG-1000 e Game Gear ainda dependem de crates SMS para contratos/componentes reutilizados. Os dois sistemas ainda importam SmsControllerInput e SmsPsgCaptureSample; sun-sms-vdp continua sendo uma fronteira de dispositivo compartilhada e SG instancia SmsVdp apesar da identidade TMS9918A documentada. O presenter sun-sms-presenter contém caminhos de dimensões Game Gear.

**FACT — extração concluída nesta PR:** sun-frame-pipeline agora define CompletedFrame<TScanline>, um envelope universal de frame com identidade e ownership do payload. SmsRuntimeFrame foi preservado como alias de compatibilidade no SMS runtime. SG-1000 e Game Gear usam CompletedFrame diretamente e removeram a dependência Cargo de sun-sms-runtime.

**DECISION:** a hierarquia Universal Core → Reusable Hardware Components → System Implementations → System Models/Profiles → Host/Presentation está definida no ADR-0015. A migração é obrigatória antes do Mega Drive.

**Migração pendente:** contratos neutros de input e captura de áudio; separar núcleo SN76489 de políticas de modelo; separar VDP SMS/TMS9918A/Game Gear; generalizar presenter e sessão de áudio; remover dependências restantes de tipos SMS em SG/GG; enforcement automático do grafo.

**Limite:** a extração de envelope de frame e remoção de dependência de sms-runtime em SG/GG estão concluídas nesta PR; o payload ainda usa VdpRgbScanline e os contratos de input/áudio continuam acoplados ao sms-machine. A infraestrutura de frame universal não significa migração universal completa.

# SUN V2 — estado operacional consolidado

**Data:** 30/12/2026
**Branch de referência:** `main`
**SHA de referência:** `08183570a31a9e1313272566b73561b952dc3096`
**Escopo:** estado de código observado até o commit acima. A PR documental #2245 foi integrada por squash em `7dbaad7584cf7f7b3f2c8df62e5d44e37abc04f0` sem alterar código de produção. Este documento substitui os resumos operacionais anteriores como ponto de entrada; não reescreve nem invalida evidências históricas.

## 1. Resumo executivo

| Frente | Estado | Evidência / limite |
|---|---|---|
| SMS1/SMS2 e regiões | SELEÇÃO/PATHS INTEGRADOS; ISOLAMENTO DE CONTEXTO NÃO VALIDADO | PR #2243 integrou opções de vídeo, boot por firmware/BIOS, seleção SMS1/SMS2 e caminhos VDP 192/224/240. Porém `SmsSoftwareProfile::profile_identity()` e `SmsRuntimeSession` hardcodeiam o contexto/modelo `sms1-ntsc-japan` para todos os perfis; não declarar isolamento de I/O SMS2/Export/Brazil/PAL até corrigir e testar. |
| Mappers | INTEGRADO COM LIMITES | PR #2243 inclui Sega Standard, Codemasters, Sega Extended e mappers coreanos; a admissão efetiva depende do contrato de cada mapper/perfil. Não inferir suporte universal. |
| VDP | INTEGRADO COM LIMITES | VDP 315-5246 e renderização scanline 224/240 integrados; zoom horizontal permanece BlockUnresolved (SMS1 UNKNOWN; SMS2 documentado, mas ainda não implementado no renderer). H/V live, raster IRQ e timing físico seguem fora do contrato. |
| PSG | CORE/SESSION INTEGRADOS; ADMISSÃO POR PERFIL COM GAP | Avanço/captura timestamped sob CHRONOS e writes low-byte `$40-$7F` têm contrato de software-compatibility SMS1. Como o contexto de runtime hardcodeia a identidade SMS1 para todos os perfis, o isolamento efetivo desse registry ainda precisa de correção/teste. O registry de hardware físico permanece vazio. PR #2244 integrou sessão DSP/WASAPI. |
| I/O SMS | PARCIALMENTE INTEGRADO; ISOLAMENTO DE PERFIL COM RISCO | Os registries se declaram SMS1-specific, mas `SmsSoftwareProfile::profile_identity()` e `SmsRuntimeSession` constroem contexto/modelo SMS1 para todos os perfis. Não afirmar que SMS2/Export/Brazil/PAL ficam bloqueados no registry SMS1 até correção. Registry físico permanece vazio. |\n| Áudio host/DSP | INTEGRADO | PR #2222 estabeleceu a política global; PR #2244 integrou sessão PSG-only, DSP/resampling, worker WASAPI e controles de curva, canais, filtros e soft clip na GUI/host. Isso não altera autoridade temporal nem prova saída física em todos os ambientes. |
| Z80 F1 | FATIA LIMITADA CONCLUÍDA | PR #2223 fechou a primeira fatia de execução direta integrada. Não significa cobertura integral das sete spaces, E7 completo ou compatibilidade geral. |
| Z80 F2 / cobertura ampliada | EM ANDAMENTO / NÃO FECHADA | Não declarar cobertura integral nem executar suites bloqueadas sem fechamento dos pré-requisitos correspondentes. |
| YM2413/FM | NÃO INTEGRADO | PR #2134 permanece Draft; o crate isolado não está integrado ao runtime/CHRONOS/I/O/mixer. |
| Gameplay | EVIDÊNCIA LIMITADA | PR #2240 integrou probe permissivo 2048-SMS. Um probe não estabelece compatibilidade geral de jogos. |

## 1.1 Achado de alto risco — identidade e clock dos perfis

**FACT:** `SmsSoftwareProfile::profile_identity()` retorna `sms1-ntsc-japan` para qualquer perfil. `SmsRuntimeSession::new` também constrói `DeviceModelIdentity("sms1-ntsc-japan", ...)` incondicionalmente e usa `SMS1_NTSC_TICKS_PER_TSTATE` para todos os perfis.

**FACT:** `compute_is_sms1_software_compatibility_context` valida os identificadores SMS1 armazenados no contexto. Assim, os perfis SMS2/Export/Brazil/PAL podem satisfazer a mesma identidade de contexto que o registry SMS1 verifica.

**INFERENCE:** existe risco de autorização cruzada: perfis apresentados como SMS2 ou outras regiões podem herdar operações do registry SMS1. Não afirmar isolamento de I/O por perfil até corrigir a identidade do contexto e adicionar testes negativos para cada perfil não admitido.

**UNKNOWN:** a razão de clock comum pode ou não ser válida entre NTSC/PAL/PAL-M; não há campo de clock por perfil. Exigir evidência/contrato para afirmar equivalência, sem inventar frequência ou ratio.

Auditoria detalhada: [SMS software-profile context and clock audit](docs/architecture/SMS_SOFTWARE_PROFILE_CONTEXT_AND_CLOCK_AUDIT_20261230.md).

## 2. Integrações recentes confirmadas

### PR #2240 — compatibilidade SMS1 / probe 2048
- MERGED em 30/12/2026.
- Integra correções de compatibilidade SMS1 e probe permissivo de gameplay 2048-SMS.
- O resultado vale para o probe e sequência testados; não generalizar para outros títulos, mappers ou revisões físicas.

### PR #2243 — vídeo, BIOS, regiões e SMS2
- MERGED; merge SHA `61c81a19ce7cb9c4182ed22756c20667a15d7773`.
- Integra trabalho das PRs #2241 e #2242.
- Inclui opções de apresentação de vídeo, persistência de scan de BIOS e boot BIOS-only, seleção de perfis SMS1/SMS2, NTSC/PAL/PAL-M, mappers e caminhos VDP de 224/240 linhas. A seleção de UI/perfil não fecha o achado de identidade de contexto descrito na seção 1.1.
- A validação local de gameplay declarada na descrição da PR é OBSERVATION do responsável; não substitui os gates automatizados nem prova compatibilidade ampla.

### PR #2244 — PSG/DSP e GUI
- MERGED; HEAD/main SHA `08183570a31a9e1313272566b73561b952dc3096`.
- Adiciona/expõe configurações host-side de curva de transferência, máscara de canais, HPF, LPF, soft clip e volume/mute.
- Otimiza caminhos do PSG e do DSP/resampler.
- Os controles DSP operam depois dos snapshots digitais PSG; não podem alterar clocks, registradores ou CHRONOS.
- Não registrar ganho numérico de desempenho sem relatório A/B reproduzível e ligado ao SHA exato.

## 3. Arquitetura e invariantes

1. CHRONOS é a única autoridade do tempo virtual; execução serial e determinística.
2. CPU, memória, barramento, mapper, VDP, PSG/FM, IRQ, snapshots, replay e tempo virtual pertencem ao backend Rust.
3. GUI Slint trata interface, entrada, apresentação e integração com o SO; nunca emula hardware nem avança ciclos.
4. Sem JIT, frame skipping, timing hacks ou floats no núcleo temporal.
5. Perfil de compatibilidade de software é distinto da identidade física do dispositivo.
6. Implementar operações autorizadas no perfil admitido; preservar fail-closed para operações, perfis, bits e revisões sem contrato.
7. No-Intro DAT é metadado/identificação, nunca whitelist ou bloqueio de execução.
8. `legacy/v1/` é arquivo histórico e referência comportamental; não importar, compilar ou depender de sua arquitetura.
9. Não versionar ROMs, BIOS ou dumps protegidos.

## 4. YM2413 — situação documental e técnica

A PR #2134 (`feat/sms-ym2413-v2-port-20261226`) permanece Draft e não faz parte da main. Seu conteúdo descreve um core serial isolado; não demonstra ligação a CHRONOS/MachineTime, autorização BUS-A07, portas SMS F0–F2 de produção, composição com SmsMachine, roteamento FM/PSG, DAC/PCM ou saída audível. O crate não deve ser descrito como FM funcional no emulador. A ADR `docs/architecture/ADR_SMS_VDP_PRESERVATION_YM2413_V2_REWRITE_20261219.md` continua a referência de decisão e exige implementação V2 independente e evidência de aceitação; não autoriza port integral da arquitetura V1.

## 5. Gates, validação e linguagem de status

- Para cada PR, validar o SHA exato: fmt, Clippy workspace, testes workspace, build Release quando aplicável, diff check e workflows aplicáveis.
- Registrar cada gate como PASS, FAIL, BLOCKED ou NOT RUN. SKIPPED é estado separado e nunca equivale a PASS.
- Não transferir sucesso de um SHA anterior para um HEAD novo.
- Distinguir IMPLEMENTED, VALIDATED, MERGED e GAMEPLAY-VALIDATED.
- Não transformar um probe, benchmark sintético ou observação local em alegação de compatibilidade/performance geral.
- E8/ZEXDOC/ZEXALL permanecem sujeitos aos pré-requisitos de E7 e às ROMs locais autorizadas; PR #2050 permanece HOLD conforme a governança vigente.

## 6. Fontes canônicas

- `README.md`: visão geral e ponto de entrada do produto.
- `PROJECT_INSTRUCTIONS.md`: regras permanentes de arquitetura, segurança e produção.
- `ROADMAP.md`: prioridades e sequência de trabalho.
- Este arquivo: checkpoint operacional atual.
- `docs/PROJECT_DOCUMENTATION_INDEX.md`: hierarquia, escopo e política de manutenção documental.
- ADRs e contratos por subsistema: fonte normativa para decisões técnicas; este checkpoint não os substitui.
- Checkpoints datados anteriores: histórico imutável; não usar como status atual quando divergirem deste documento.

## 7. Limites conhecidos

Este checkpoint não afirma que o produto está completo, que todos os jogos funcionam, que todas as revisões físicas estão caracterizadas, que FM está integrado, nem que os ganhos de desempenho foram quantificados em gameplay. UNKNOWNs permanecem UNKNOWN até evidência aceita.

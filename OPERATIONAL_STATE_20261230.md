# SUN V2 — estado operacional consolidado

**Data:** 30/12/2026
**Branch de referência:** `main`
**SHA de referência:** `08183570a31a9e1313272566b73561b952dc3096`
**Escopo:** estado de código observado até o commit acima. A PR documental #2245 foi integrada por squash em `7dbaad7584cf7f7b3f2c8df62e5d44e37abc04f0` sem alterar código de produção. Este documento substitui os resumos operacionais anteriores como ponto de entrada; não reescreve nem invalida evidências históricas.

## 1. Resumo executivo

| Frente | Estado | Evidência / limite |
|---|---|---|
| SMS1/SMS2 e regiões | INTEGRADO | PR #2243 integrou opções de vídeo, boot por firmware/BIOS, perfis SMS1/SMS2, NTSC/PAL/PAL-M e caminhos de 192/224/240 linhas. |
| Mappers | INTEGRADO COM LIMITES | PR #2243 inclui Sega Standard, Codemasters, Sega Extended e mappers coreanos; a admissão efetiva depende do contrato de cada mapper/perfil. Não inferir suporte universal. |
| VDP | INTEGRADO COM LIMITES | VDP 315-5246 e renderização scanline 224/240 integrados; zoom horizontal permanece BlockUnresolved (SMS1 UNKNOWN; SMS2 documentado, mas ainda não implementado no renderer). H/V live, raster IRQ e timing físico seguem fora do contrato. |
| PSG | INTEGRADO NO PERFIL DE SOFTWARE ADMITIDO | Avanço/captura timestamped sob CHRONOS e writes low-byte `$40-$7F` admitidos pelo registry separado de software-compatibility `SMS1_NTSC_JAPAN`; o registry de hardware físico permanece vazio. PR #2244 otimizou avanço/captura e integrou a sessão DSP/WASAPI. |
| I/O SMS | PARCIALMENTE INTEGRADO POR SOFTWARE-COMPATIBILITY | No perfil `SMS1_NTSC_JAPAN`, VDP data/control writes, PSG `$40-$7F`, memory/controller control e leituras delimitadas de VDP/VCounter/controllers têm contratos separados; HCounter read e operações não admitidas continuam bloqueados. Registries de hardware físico permanecem vazios. |\n| Áudio host/DSP | INTEGRADO | PR #2222 estabeleceu a política global; PR #2244 integrou sessão PSG-only, DSP/resampling, worker WASAPI e controles de curva, canais, filtros e soft clip na GUI/host. Isso não altera autoridade temporal nem prova saída física em todos os ambientes. |
| Z80 F1 | FATIA LIMITADA CONCLUÍDA | PR #2223 fechou a primeira fatia de execução direta integrada. Não significa cobertura integral das sete spaces, E7 completo ou compatibilidade geral. |
| Z80 F2 / cobertura ampliada | EM ANDAMENTO / NÃO FECHADA | Não declarar cobertura integral nem executar suites bloqueadas sem fechamento dos pré-requisitos correspondentes. |
| YM2413/FM | NÃO INTEGRADO | PR #2134 permanece Draft; o crate isolado não está integrado ao runtime/CHRONOS/I/O/mixer. |
| Gameplay | EVIDÊNCIA LIMITADA | PR #2240 integrou probe permissivo 2048-SMS. Um probe não estabelece compatibilidade geral de jogos. |

## 2. Integrações recentes confirmadas

### PR #2240 — compatibilidade SMS1 / probe 2048
- MERGED em 30/12/2026.
- Integra correções de compatibilidade SMS1 e probe permissivo de gameplay 2048-SMS.
- O resultado vale para o probe e sequência testados; não generalizar para outros títulos, mappers ou revisões físicas.

### PR #2243 — vídeo, BIOS, regiões e SMS2
- MERGED; merge SHA `61c81a19ce7cb9c4182ed22756c20667a15d7773`.
- Integra trabalho das PRs #2241 e #2242.
- Inclui opções de apresentação de vídeo, persistência de scan de BIOS e boot BIOS-only, seleção de perfis SMS1/SMS2, NTSC/PAL/PAL-M, mappers e caminhos VDP de 224/240 linhas.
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

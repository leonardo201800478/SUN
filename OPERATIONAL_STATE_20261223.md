> **SNAPSHOT HISTÓRICO — 20261223.** Este arquivo registra o estado da main no corte indicado. Foi supersedido pelo [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md); preservar os registros e SHAs abaixo como evidência histórica, não como status atual.

---

# SUN V2 — Estado operacional (23/12/2026)

**Main HEAD:** `0ad92f71d75a326ddfdf1b676d04e8bb62f30b47`
**Estado de PRs:** nenhuma PR aberta; produção integrada sequencialmente, sem PRs empilhadas.
**Governança:** execução serial; CHRONOS é a única autoridade temporal; GUI não emula nem avança ciclos; preservar `BlockUnresolved` e UNKNOWNs; não inferir microtiming; ROM/BIOS não são versionadas.

## 1. Integrações recentes

| PR | Escopo | Merge SHA | Validação |
|---|---|---|---|
| #2045 | Matriz de hardware/part number VDP | `adcd18b3f37beca84dcf63fb74ec73b58d2d0246` | integrada |
| #2046 | Snapshot de saída digital PSG | `3c1429029284fb8132fe2c187fb67a5d9cfd3846` | CI aplicável PASS antes do merge |
| #2047 | Mapeamento físico Mode 4 e bloqueio fail-closed SMS1 | `a1fd16dcf710a2bab84e819115e6555c7f5a9276` | CI direcionada e throughput VDP PASS |
| #2048 | Crop de apresentação e política de limite de sprites | `0ad92f71d75a326ddfdf1b676d04e8bb62f30b47` | CI, WGPU e throughput PASS; CI pós-merge SUCCESS |

Para #2048, a PR foi validada no HEAD `8c1d24ee6cae9a876cd7052d7428cdf543057b06`. CI pré-merge run `51460211686`, WGPU run `51460211796` e benchmark de throughput VDP run `51460211787` concluíram SUCCESS. CI pós-merge run `51461701832` concluiu SUCCESS no merge SHA. O benchmark A/B ficou SKIPPED e não é contado como PASS. Jobs condicionais SKIPPED também não são PASS.

## 2. VDP SMS1 — estado implementado

### Seleção Mode 4

- Mapeamento físico: R0.2=M4, R0.1=M3, R1.4=M1 e R1.3=M2.
- O decoder separa a seleção lógica por part number. Para 315-5124, M1=1 é combinação inválida de texto; M1=0 seleciona logicamente Mode 4/192.
- O renderer 315-5124 permanece fail-closed com `BlockUnresolved(Mode4M3ClearUnresolved)` quando M3=0, preservando a divergência documental.
- 315-5246 permanece sem construção/renderização habilitada. Os modos estendidos 224/240 são documentação/decodificação lógica, não capacidade de renderização aprovada.

### Coluna esquerda e crop

- R0.5 é a máscara de hardware: aplicada depois da composição de background e sprites, substituindo os pixels x=0..7 pelo backdrop da paleta de sprites `16 + (R7 & 0x0F)`.
- A avaliação SAT, prioridade, colisão e overflow acontece antes dessa máscara; R0.5 não altera essas observações.
- A preferência host `Crop Left Column` corta x=0..7 de cada scanline concluída e publica 248×192 em vez de 256×192. É uma slice de apresentação no presenter WGPU; a linha/frame interno do VDP permanece 256 pixels. Não altera VDP, colisão, overflow ou tempo virtual.
- Testes verificam a largura, a identidade do ponteiro da slice e a preservação dos pixels de origem.

### Política de sprites

- `SpriteLimitMode::HardwareLimit` é o padrão e limita a composição a 8 sprites intersectando a scanline.
- `SpriteLimitMode::UnlockedCompatibility` permite compor até 64 entradas SAT.
- O status de overflow continua observável a partir do nono sprite nos dois modos. A opção desbloqueada é política de compatibilidade visual, não uma alteração do hardware.
- O runtime expõe a política. A preferência da GUI é persistida, mas ainda não é aplicada a uma sessão de gameplay porque o desktop ainda não possui uma sessão SMS executável conectada.

### Limites VDP mantidos

- Renderização estática SMS1 Mode 4/192, composição por scanline e fine scroll funcional; sem alegação de fetch dot-accurate.
- Não há VDP raster clock próprio, writes mid-scanline, H/V counter temporal, line buffer temporal de sprites ou arbitragem/fetch por dot.
- Timing de overflow/colisão permanece UNKNOWN.
- Zoom horizontal SMS1 permanece bloqueado: Issue #898 continua OPEN/UNKNOWN; nenhuma regra first-four/first-(N-4) foi escolhida.
- A V1 é referência de comportamento observável, não arquitetura a copiar.

## 3. PSG, Z80 e runtime

- PR #2046 consolidou `PsgDigitalFrame` como alias da saída digital do crate PSG. Isso não equivale a saída PCM nem a integração de áudio final.
- O Z80 compartilhado mantém as integrações recentes de NMI/RETN/RETI/DI/EI conforme os escopos documentados; E7 permanece aberto. E8/ZEXDOC/ZEXALL não começou e continua bloqueado até o fechamento de E7.
- `SmsRuntime` avança CPU/PSG sob CHRONOS até fronteiras fornecidas pelo chamador. `SmsRuntimeFrameAssembler` foi exercitado com fixtures sintéticas, não com ROM de jogo.
- `SmsRuntimeMedia` mantém mídia/identidade em buffers imutáveis. O desktop ainda não cria uma sessão SMS que conecte mídia, `SmsMachine`, runtime, VDP e apresentação.
- Boot completo, mapper, production I/O, IRQ delivery, PCM, frame/gameplay e execução de ROM comercial continuam não implementados/não validados. Não declarar gameplay.

## 4. Gates e evidências

| Gate/contrato | Estado |
|---|---|
| G0 | PASS |
| G1 — ROM/gameplay | DEFERRED até SMS executável |
| G2 — memória/I/O | PARTIAL/OPEN |
| G3 — runtime SMS | IN PROGRESS |
| G4–G7 | NOT RUN |
| SMS-MEM-002 mapper writes | OPEN/BLOCKED |
| SMS-IO-001 | UNKNOWN/BLOCKED |
| SMS-TIME-001 | OPEN; phase/epoch/reset e ordenação causal UNKNOWN |
| SMS-IRQ-001 | OPEN |

Nenhuma dessas entregas promoveu gates. `BlockUnresolved` permanece nas operações sem contrato/evidência aceitos. O próximo trabalho deve avançar a composição de sessão SMS usando fixtures sintéticas e contratos já autorizados, sem liberar mapper, production I/O, clocks raster, IRQ ou microtiming por inferência. Testes com ROM só começam quando existir uma implementação SMS funcional e executável; ROM/BIOS permanecem locais.

## 5. Próximas ações

1. Reconciliar README, ROADMAP, WORK_STATE e PROJECT_INSTRUCTIONS com este estado e o SHA atual.
2. Auditar a fronteira de composição entre host/media, `SmsMachine`, `SmsRuntime` e presenter para selecionar uma fatia vertical de sessão SMS que não dependa de operações ainda bloqueadas.
3. Manter o crop como transformação de apresentação e a política de sprites como opção runtime explícita; conectar a preferência de sprites somente quando existir sessão SMS.
4. Fechar E7 do Z80 antes de considerar E8; estabilizar SMS antes de SG-1000.

**Classificação:** FACT = comportamento coberto por código/testes; OBSERVATION = comportamento observado em software/referência; HYPOTHESIS = explicação ainda não demonstrada; UNKNOWN = não resolvido. Não promover UNKNOWN a FACT.

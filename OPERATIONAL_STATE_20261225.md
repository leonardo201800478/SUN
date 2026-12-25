# SUN V2 — estado operacional (25/12/2026)

## Baseline confirmado

- Repositório: `leonardo201800478/SUN`.
- `main`: `0e7e8bd2d57d9dcc9de9ca6060096b143dd6b8f9`.
- PRs Z80 #2113–#2117 estão MERGED e seus commits fazem parte do baseline atual.
- PR #2117 integrou as oito instruções Block I/O; snapshot CPU-local atual: schema v31.
- CI pós-merge da PR #2117: SUCCESS no merge SHA `0e7e8bd2d57d9dcc9de9ca6060096b143dd6b8f9`.

## Registro de produção — sequência Z80

### PR #2113 — ED RRD/RLD

- MERGED; PR HEAD `5b05aad6f735269528f749a7eb97c213639817c4`; merge SHA `69f19f7d512eac39feed47886d39026ab0e3b13c4`.
- ED 67 RRD e ED 6F RLD; 18T nominais, leitura de (HL), quatro T-states internos e escrita.
- ZiLOG: transformação, timing nominal e flags documentadas. F3/F5 e WZ=HL+1: OBSERVATION da V1.
- Snapshot CPU-local v27. CI pré-merge e R4 probes SUCCESS; jobs condicionais SKIPPED não contados como PASS.

### PR #2114 — Q/previous-Q para RRD/RLD

- MERGED; PR HEAD `dd0fa12c78331f74a26de071eb0b2b7fc52443fd`; merge SHA `4078fa1ae639967ec1f060c1497770f775a587df`.
- Para RRD/RLD somente: previous-Q captura Q de entrada; Q é limpo na admissão e recebe F resultante ao final dos quatro T-states internos.
- F3/F5, WZ e transições Q são OBSERVATIONS delimitadas à família. Não generalizar para outras instruções.
- Snapshot CPU-local v28. CI e R4 probes SUCCESS no HEAD exato.

### PR #2115 — ED block transfer

- MERGED; PR HEAD `4244fe3a4947a3a614e4a3ba23c54e97b5137261`; merge SHA `7113cdb2cf70dd51ee6e0be53ba97d988a30218a`.
- Implementadas LDI/LDD/LDIR/LDDR (A0/A8/B0/B8), com leitura HL e escrita DE em transações independentes.
- Cauda interna e repetição são estados retomáveis; WAIT, snapshot/restore e partição determinística cobertos.
- ZiLOG é autoridade para semântica/timing documentados; F3/F5, Q e WZ são OBSERVATIONS V1.

### PR #2116 — ED block compare

- MERGED; PR HEAD `17d322acd292038dbc13e28af08a82f5c1cd3e48`; merge SHA `a8acd02a0679f6cdc7982e5d8379b70314a6b22e`.
- Implementadas CPI/CPD/CPIR/CPDR (A1/A9/B1/B9), leitura de memória, cinco T-states internos e cinco adicionais para repetição.
- Repetição ocorre quando BC decrementado não é zero e a comparação não é igual; PC é recuado apenas nesse caminho.
- WAIT, snapshots, restore, validação e partição determinística cobertos. WZ/F3/F5 e Q seguem classificação de evidência registrada na PR.

### PR #2117 — ED block I/O

- MERGED; PR HEAD `43ded2d1f93db05854467dc8eb113ba996b37a79`; merge SHA / `main` `0e7e8bd2d57d9dcc9de9ca6060096b143dd6b8f9`.
- Implementadas INI/IND/INIR/INDR (A2/AA/B2/BA) e OUTI/OUTD/OTIR/OTDR (A3/AB/B3/BB).
- Sequência retomável inclui estado interno inicial T9, transações independentes de I/O e memória e cinco T-states adicionais nas formas repetitivas.
- IN usa BC original para leitura e HL original para escrita. OUT lê HL original e escreve no porto formado pelo B decrementado e C. B é decrementado antes do acesso; HL atualiza após a transferência; repetição depende do B decrementado.
- WAIT, identidade de transação, snapshots, restore e partição determinística foram validados.
- F-021 (Block I/O) permanece separado de F-022 (Block transfer/compare). E7.7 permanece IN_PROGRESS; a PR não fecha E7.

## Z80 — baseline de cobertura

A matriz executável `docs/z80/Z80_OPCODE_MATRIX_20261225.tsv` registra no baseline atual:

| Espaço | Implementados | Outros estados |
|---|---:|---|
| BASE | 252 | 2 prefixos parciais; 2 prefixos ausentes |
| CB | 256 | nenhum |
| ED | 76 | 2 codificações marcadas missing; 178 undefined |
| DD / FD / DDCB / FDCB | 0 | 256 missing em cada espaço |

Esses números são inventário do harness e não demonstram fechamento semântico, timing físico ou compatibilidade com jogos. A matriz detalhada é a fonte de verdade para o status por opcode. ED 70 (`IN (C)`) e ED 71 (`OUT (C),0`) continuam explicitamente missing; a existência de comportamento no oráculo V1 não os transforma em instruções documentadas pelo ZiLOG nem em comportamento de silício comprovado.

## Próxima execução

- Próxima unidade candidata: análise/port das codificações ED 70 (`IN (C)`) e ED 71 (`OUT (C),0`) em um único lote, somente após registrar os limites de evidência e os contratos de I/O V2. Não misturar com F-021/F-022.
- Depois, retomar famílias DD/FD e DDCB/FDCB em lotes coerentes, mantendo E7 como gate anterior à validação E8.
- E7 permanece OPEN; E8, ZEXDOC e ZEXALL permanecem BLOCKED até o fechamento de E7.
- Não declarar gameplay ou compatibilidade com ROM a partir de testes sintéticos.

## Restrições preservadas

- CHRONOS é a autoridade temporal única; execução serial, sem JIT, frame skipping ou timing hacks.
- CPU/hardware/memória/bus/mapper/VDP/PSG/IRQ/snapshot/replay pertencem ao backend Rust; GUI não emula nem avança ciclos.
- Uma PR de produção por vez; branch derivada de main; validar no SHA exato; squash merge somente após checks aplicáveis PASS; confirmar CI pós-merge.
- `SKIPPED` nunca é `PASS`.
- Não versionar ROMs ou BIOS.
- Preservar `BlockUnresolved` e UNKNOWNs fora do escopo explicitamente admitido.
- SG-1000 somente após estabilização do SMS.

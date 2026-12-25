# SUN V2 — estado operacional (25/12/2026)

## Baseline confirmado

- Repositório: leonardo201800478/SUN.
- main: f1404236d3e5b8ddd042b0ad568d7c3cf984c4cb.
- PR #2111 MERGED: Z80 ED LD A,I/R e aliases RETN/RETI; merge SHA 5fb3b39d55afae739ca156ff4309bbad71939cb6.
- PR #2112 MERGED: controle limitado de system RAM por porta $3E, bit 4; merge SHA f1404236d3e5b8ddd042b0ad568d7c3cf984c4cb.
- CI pós-merge #16717 / run 51796732344: SUCCESS no SHA exato f1404236d3e5b8ddd042b0ad568d7c3cf984c4cb.

## Z80 — autorização e estado atual

O responsável autorizou em 25/12/2026 a retomada do port comportamental V1 → V2. ZiLOG permanece autoridade para arquitetura, instruções documentadas, flags e timing; V1 é oráculo comportamental. Não importar, compilar ou copiar arquitetura V1.

### PR #2113 — ED RRD/RLD

- Estado: OPEN / DRAFT; não mergeada.
- Branch: feat/z80-04-ed-rrd-rld-20261225.
- HEAD inicial validado pelo GitHub: 832db6f9c97a721a96f9a2453f92ae7456f56a08.
- Base: main em f1404236d3e5b8ddd042b0ad568d7c3cf984c4cb.
- Implementa ED 67 RRD e ED 6F RLD em sequência nominal de 18T: dois M1, memória read, quatro T-states internos T12–T15, memória write.
- Flags documentadas: S/Z/PV de A resultante, H/N limpos, C preservado.
- F3/F5 de A, WZ=HL+1 e a transição Q=F / previous-Q=incoming-Q permanecem OBSERVATIONS específicas da V1; outras transições Q continuam UNKNOWN.
- Snapshot CPU-local atualizado para schema v28; validação de continuations de read, internal tail e write, incluindo Q/previous-Q.
- Testes adicionados: matriz exaustiva A × memória × Carry; WAIT em read e write; snapshot/restore a cada T-state; execução contínua versus snapshot/restore por T-state; endereços com wrap; rejeição de snapshots adulterados. Isso não substitui o teste de particionamento CHRONOS no nível da máquina.
- Evidência e limites: docs/z80/Z80_ARCH_002_RRD_RLD_WZ_EVIDENCE.md.

### CI da PR #2113

- SUN V2 CI #16718 / run 51798591600: QUEUED/RUNNING no último check.
- R4 bus adversarial probes #501 / run 51798591580: IN PROGRESS no último check.
- V2 change impact classification: PASS.
- Jobs condicionais SKIPPED permanecem SKIPPED, nunca PASS.
- Não publicar/mergear até todos os gates aplicáveis passarem no HEAD exato.

## Próximas fatias Z80

Após concluir RRD/RLD, continuar o port ED em unidades seriais: block transfer (LDI/LDD/LDIR/LDDR), block compare (CPI/CPD/CPIR/CPDR), block I/O (INI/IND/INIR/INDR/OUTI/OUTD/OTIR/OTDR) e aliases/edge cases ainda pendentes. O caminho CPU pode modelar ciclos I/O abstratos; integração de production I/O da SMS permanece separadamente fail-closed sem autorização/evidência específica.

E7 permanece OPEN. E8, ZEXDOC e ZEXALL permanecem BLOCKED até fechamento de E7. Não declarar gameplay/ROM compatibility a partir de testes sintéticos.

## Restrições preservadas

- CHRONOS é autoridade temporal única; execução serial.
- CPU/hardware/memória/bus/mapper/VDP/PSG/IRQ/snapshot/replay pertencem ao backend Rust; GUI não emula nem avança ciclos.
- Uma PR de produção por vez; branch derivada de main; gates no SHA exato; squash merge após PASS; confirmar CI pós-merge.
- Não versionar ROMs ou BIOS.
- Preservar BlockUnresolved e UNKNOWNs fora do escopo explicitamente admitido.
- SG-1000 somente após estabilização do SMS.

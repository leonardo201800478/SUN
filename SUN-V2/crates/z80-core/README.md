# SUN V2 — Z80 Core

Primeira fatia executável: M1 explícito e NOP, como participante temporal conduzido externamente.

## Ownership temporal

O crate não possui relógio, scheduler, agenda, domínio de clock nem API para avançar o tempo comum. O coordenador CHRONOS concede um T-state local por chamada a `complete_m1_tstate`. A CPU expõe a fase M1 atual por `next_action` e só progride após a concessão externa.

O adaptador de barramento deve manter a identidade `transaction_id` durante o ciclo. WAIT é fornecido somente nos pontos indicados por `wait_sample`; o byte de opcode é fornecido somente no ponto `opcode_sample`. O crate não interpreta WAIT de fixture como sinal físico.

## Escopo deliberadamente limitado

- Implementado: fetch M1 T1/T2/Tw/T3/T4, refresh I:R, incremento de R, amostragem única do opcode e NOP.
- Não implementado: demais opcodes, bus transactions gerais, IRQ/NMI, HALT, snapshots de máquina compostos, perfil físico SMS e coordenação/agenda CHRONOS.
- Não declara compatibilidade geral Z80/SMS.

Este é um corte de integração, não uma CPU completa. A próxima expansão depende de validação diferencial e da interface de barramento/coordenação.

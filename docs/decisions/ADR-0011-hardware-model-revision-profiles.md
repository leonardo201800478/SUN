# ADR-0011 — Identidade de hardware, modelos comerciais e revisões

- **Status:** adotada pelo responsável do projeto em 2026-12-23; publicação/validação por PR pendente.
- **Decisão:** separar família de sistema, modelo comercial, revisão de placa/silício, região, perfil de clock, firmware e alvo de compatibilidade.
- **Escopo inicial:** SMS Model 1/2 e preparação da matriz Mega Drive Model 1/2.
- **Não autoriza:** suporte SMS2, PAL-M ou Mega Drive não implementado; alteração de timing; promoção de gates.

## Contexto

A evolução do SUN exige representar tanto diferenças entre sistemas quanto diferenças entre modelos e revisões de uma mesma família. Uma etiqueta comercial como “Master System 2” ou “Mega Drive 2” não identifica por si só a placa, ASIC, CPU, VDP, PSG/FM, encoder, clock ou firmware efetivamente presentes.

O SMS V2 já possui `SmsSoftwareProfile`, que representa um alvo de software, e `SmsHardwareProfileIdentity`, que representa nove dimensões físicas SMS com evidência independente. A documentação de boundaries define SMS1/315-5124 como primeira fatia e mantém SMS2/315-5246 comparativo/incompleto. O contrato atual não é uma identidade genérica de Mega Drive.

## Decisão

1. A identidade do alvo será multidimensional: família, modelo comercial, placa/revisão, componentes/silício, região/padrão de vídeo, clocks, firmware e perfil de compatibilidade.
2. Modelo comercial, perfil de software e identidade física serão tipos/conceitos separados.
3. UNKNOWN nunca será wildcard, nunca será convertido em valor provável e nunca autorizará operação.
4. Evidência será registrada por campo, com FACT, OBSERVATION, HYPOTHESIS ou UNKNOWN e proveniência verificável.
5. O Z80 permanecerá um único core compartilhado. Diferenças de papel (SMS CPU principal; Mega Drive CPU auxiliar) serão resolvidas na composição/adapter/barramento, não em forks do core.
6. Especializações de componentes só serão introduzidas quando uma diferença comportamental sustentada por evidência exigir.
7. O contrato SMS de nove dimensões permanece SMS-específico. Uma futura abstração comum não poderá reduzir requisitos de admissão nem mudar o significado de seus campos.
8. A baseline atual do VDP visa o part number 315-5124 (comumente chamado SMS1 VDP). O 315-5246 (comumente SMS2 VDP) exige inventário e testes discriminantes próprios; não herda automaticamente comportamento do 315-5124. Esses rótulos identificam famílias de VDP, não modelos comerciais infalíveis: há exceções documentadas à associação usual entre part number e console Model 1/2. A identificação física deve usar o part number observado/documentado, nunca a carcaça.
9. Variantes TecToy e PAL-M não serão inferidas pelo nome comercial; placa, componentes, clocks e encoder precisam de evidência específica. UNKNOWN permanece explícito.
10. Mega Drive Model 1/2 e revisões VA entram primeiro como pesquisa documental. Não fixar mapeamento simplista de modelo para YM2612/YM3438 ou ASIC sem identificar placa e part numbers.
11. Mega Drive só avança para implementação após estabilização da fatia SMS.
12. CHRONOS permanece autoridade temporal única; execução serial, determinismo, `BlockUnresolved`, gates e proibição de versionar ROM/BIOS permanecem inalterados.

## Consequências

- A matriz normativa e o plano incremental ficam em `docs/architecture/HARDWARE_PROFILE_AND_REVISION_MATRIX.md`.
- A primeira produção será inventário/evidência SMS, não expansão prematura de suporte.
- A estrutura de tipos existente será auditada antes de qualquer refatoração ou criação de crate.
- O VDP 315-5246, PAL-M e Mega Drive permanecem explicitamente não validados até evidência e testes aplicáveis.
- As diferenças documentais conhecidas entre 315-5124 e 315-5246, e os casos ainda UNKNOWN, estão em docs/architecture/SMS2_VDP_DIFFERENTIAL_PLAN.md.
- Nenhum gate é promovido por esta ADR.

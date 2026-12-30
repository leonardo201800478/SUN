> **Atualização de estado — 30/12/2026:** este documento descreve a decisão de portar a classificação V1 observada e o estado de execução existente em 28/12. Integrações posteriores, especialmente PR #2243, ampliaram os caminhos de mapper no runtime. As frases “Codemasters/Sega Extended detectados e rejeitados” e “execução ainda ausente” não devem ser usadas como status atual sem confrontar os contratos/código correntes. A matriz de admissão por perfil e os testes atuais prevalecem; esta nota não autoriza inferir mapper físico a partir de ROM.

---

# SMS1 — Classificação de mapper V1 → V2

**Data:** 28/12/2026
**Baseline V1:** `207ccc4cebbc4f8c0aed45c68262eae963491689`
**Contrato V2:** ADR-0012, classificação de mapper software separada da identidade física
**Classificação:** OBSERVATION — comportamento de software observado na V1

## Objetivo

Portar para V2 a decisão de classificação de mapper da V1 sem copiar sua arquitetura, runtime ou scheduler. A classificação consome somente os bytes imutáveis da ROM. Ela não afirma qual chip, placa, ASIC ou revisão física está presente.

## Algoritmo portado

A ordem deve permanecer igual à função `detect_mapper` da V1:

1. **Codemasters:** `has_codemasters_header` exige imagem de pelo menos 32 KiB, tamanho múltiplo de 16 KiB, marcador `TMR SEGA` em `$7FF0`, byte de contagem de bancos igual ao tamanho da imagem, timestamp BCD, dia/mês/hora/minuto válidos, bytes reservados zero e checksum/complemento somando zero em aritmética de 16 bits.
2. **Sega Extended:** imagem maior que 1 MiB, múltipla de 16 KiB e marcador `TMR SEGA` em `$7FF0`.
3. **Sega Standard:** fallback V1 quando as duas condições anteriores não correspondem. A falta de cabeçalho não rejeita uma imagem.

A precedência Codemasters antes de Sega Extended é preservada.

## Política de execução V2

| Classificação | Detecção | Execução V2 nesta etapa |
|---|---|---|
| Sega Standard | V1 fallback | Admitida, usando mapper Sega Standard |
| Sega Extended | V1 header + capacidade | `UnsupportedMapper`, fail-closed |
| Codemasters | Assinatura estrita V1 | `UnsupportedMapper`, fail-closed |

O classificador não é um caminho de autorização de I/O ou memória. A detecção de um mapper não implementado nunca permite que a sessão o execute como outro mapper.

## Proveniência e limites

- **FACT:** os bytes da ROM e seus hashes são imutáveis depois de carregados em `SmsRuntimeMedia`.
- **OBSERVATION:** a V1 classifica primeiro Codemasters, depois Sega Extended e usa Sega como fallback.
- **OBSERVATION:** V2 mantém o resultado em `SmsRuntimeMedia`; a sessão de produto admite somente Sega Standard.
- **UNKNOWN:** identidade física do mapper/chip/ASIC, revisão de placa e fiação de linhas não são inferidas pelo cabeçalho.
- **NOT IMPLEMENTED:** execução Codemasters, execução Sega Extended, SRAM de cartucho e qualquer operação fora do contrato atual.

## Testes discriminantes exigidos

- fallback Sega com ROM sem cabeçalho e com TMR SEGA sem assinatura Codemasters válida;
- assinatura Codemasters válida e precedência sobre detecção Extended;
- Sega Extended acima de 1 MiB, com bancos alinhados e TMR SEGA;
- rejeição de assinatura Codemasters com BCD inválido, data inválida, checksum/complemento inválido, byte reservado não zero, marcador ausente ou contagem de bancos incorreta;
- sessão aceita Sega Standard e rejeita Codemasters/Sega Extended antes de criar máquina ou avançar CHRONOS.

Nenhum teste usa ROM comercial versionada; todas as imagens são fixtures sintéticas.

## Auditoria refinada do caminho Sega Standard — 28/12/2026

### Achado corrigido

**FACT — defeito de endereçamento em imagens power-of-two menores que 16 KiB:** o caminho de leitura aplicava o alias de banco, mas não aplicava o alias das linhas de endereço físicas dentro da ROM. Para uma imagem de 8 KiB, endereços nas janelas de 16 KiB podiam ultrapassar o buffer e retornar `None`/`Unmapped`, em vez de espelhar os 8 KiB físicos.

**Correção V2:** após selecionar o banco e calcular o offset lógico, imagens cujo tamanho é potência de dois aplicam `offset & (rom_len - 1)`. Isso modela o espelhamento por linhas de endereço não conectadas sem alterar o comportamento de imagens não potência de dois. A janela fixa inicial de 1 KiB permanece fixa.

**Regressão adicionada:** ROM sintética de 8 KiB com marcadores distintos nas duas metades; verifica endereços nas janelas fixa, slot 0, slot 1 e slot 2.

### Limites mantidos

- Não se converte ausência de No-Intro/header em bloqueio.
- O fallback Sega Standard continua sendo a classificação de software V1 quando nenhuma assinatura especial é reconhecida.
- ROMs maiores que a capacidade admitida pelo mapper Standard não são silenciosamente truncadas nem reinterpretadas.
- Codemasters e Sega Extended permanecem identificados, mas sem implementação de runtime; a recusa é por capacidade técnica ausente, não por identidade/hash da ROM.
- Korean, Janggun, MSX/Nemesis, multicarts e outros mappers não reconhecidos continuam fora do contrato; não inferir suporte a partir do nome ou do DAT.

### Validação

- Código/teste incluídos na PR #2191, commit `08ae4f6a56830860e31baa91198d7175bae94717`.
- Correção de higiene documental da mesma PR em `3ca0d8c71d973181f50f827ccc2140829df50e93`.
- CI para o HEAD documental/código mais recente: pendente no momento desta atualização. Nenhum PASS de Cargo é declarado antes da conclusão dos jobs aplicáveis.

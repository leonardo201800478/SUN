> **Atualização de pré-condições — 30/12/2026:** a fatia vertical executável SMS e os caminhos VDP SMS1/SMS2 já existem; portanto, a antiga condição “BLOCKED porque não há runtime executável após R5” está supersedida. O protocolo continua válido, mas a execução do corpus SMS VDP Test v1.31 permanece **NOT RUN** e depende de uma ROM local autorizada, identificação do perfil/part number e captura reprodutível. Não afirmar resultados de teste externo até registrar SHA da ROM, SHA do emulador, configuração e artefatos. R5 não é mais o bloqueio; a evidência específica do teste continua ausente.

---

# SUN V2 — protocolo de reprodução dos testes SMS VDP

**Status:** protocolo documental; execução SUN-V2 **NOT RUN / BLOCKED** até existir uma fatia vertical SMS executável após R5.
**Escopo:** Sega Master System, VDP SMS1/315-5124 como baseline inicial.
**Objetivo:** transformar o relatório histórico de SMS VDP Test v1.31 em evidência reproduzível, sem tratar ares ou qualquer outro emulador como verdade física.

## 1. Proveniência e limites atuais

### Gate de execução SUN-V2

Este documento é um protocolo futuro de validação, não uma solicitação de execução no estado atual do projeto. O SUN-V2 ainda não possui uma fatia vertical SMS executável; além disso, a governança proíbe código de produção CHRONOS/V2 antes da aprovação R5. Portanto:

- **Agora:** execução da suíte contra SUN-V2 = `NOT RUN` e `BLOCKED`; não solicitar ao usuário que rode a ROM para validar um core que ainda não existe.
- **Pré-condição:** R5 aprovado e uma build SUN-V2 capaz de carregar a ROM e executar frames, com commit SHA e perfil SMS1/315-5124 identificáveis.
- **Depois da pré-condição:** aplicar o procedimento abaixo e registrar os artefatos. Uma execução em SUN V1 ou em ares pode servir apenas como evidência separada daquele software; nunca conta como validação do SUN-V2.
- A preparação deste protocolo não promove R3/R4/R5 e não cria dependência de teste de ROM para concluir os protótipos temporais R3.

O relatório do projeto `comparativo_de_testes_vdp_sega_emulator_vs_ares.md` identifica a ROM como **SMS VDP Test (v1.31) (World) (Program) (Aftermarket) (Unl)** e registra, no modo SMS:

- **VDP data:** SUN 17/19, ares 19/19; SUN falhou em `1byte wr sets rd adr` e `1byte wr sets wr adr`.
- **VDP misc:** ambos 11/16, mas com diferenças nos itens `HCounter correct`, `Frame IRQ VCount` e `Line IRQ VCount`.
- **VDP sprite:** SUN 17/19, ares 16/19; divergências em colisão/overflow.
- **X-Scroll latchtime:** relatório marca SUN como bem-sucedido e ares como malsucedido.
- **HCounter Values:** sequências iniciais diferentes (`2A 2B 2C...` contra `32 33 33...`), ambas com salto reportado `$93 → $E9`.

**Limitação:** o relatório não registra SHA-256 da ROM, SHA dos emuladores, perfil/ASIC, BIOS, configuração, sistema operacional ou artefatos brutos. Esses resultados são **OBSERVATION histórica**, não baseline reproduzível nem prova elétrica.

Os resultados do modo Mega Drive presentes no relatório estão fora deste protocolo SMS.

## 2. Identidade obrigatória da execução

Cada execução deve registrar, antes de interpretar qualquer resultado:

| Campo | Valor obrigatório |
|---|---|
| ROM | Nome completo, versão/revisão e origem |
| ROM SHA-256 | Hash do arquivo efetivamente executado |
| Emulador | Repositório, branch e commit SHA completo |
| Perfil | SMS1/315-5124; região e modo de vídeo |
| BIOS | Presente/ausente; se presente, nome e SHA-256 |
| Configuração | Opções completas, resolução e estado de reset |
| Ambiente | SO/build, arquitetura, CPU e GPU quando relevantes |
| Referência comparativa | Nome, versão/commit e configuração do ares, se executado |
| Execução | Data/hora, operador, número da repetição e resultado bruto |

No Windows, calcular o hash da ROM com:

```powershell
Get-FileHash -LiteralPath "D:\ROMS\Sega Master System\SMS VDP Test (v1.31).sms" -Algorithm SHA256
```

O caminho acima é apenas um exemplo operacional; usar o caminho real do arquivo. Não renomear, corrigir cabeçalho ou modificar a ROM antes do hash. Não incluir ROM/BIOS no Git.

## 3. Procedimento de execução

**Executar somente após cumprir o Gate de execução SUN-V2 da seção 1.** Antes disso, todos os itens desta seção permanecem `NOT RUN` para SUN-V2.

1. Fixar o commit exato do emulador e a configuração SMS1/315-5124.
2. Calcular e registrar SHA-256 da ROM e da BIOS, se aplicável.
3. Fazer reset a frio com o mesmo procedimento em cada emulador; registrar explicitamente se a BIOS executou.
4. Executar a suíte SMS VDP completa, sem alterar opções entre telas.
5. Capturar cada tela/resultado e preservar o texto bruto, logs e screenshots originais.
6. Repetir a execução ao menos três vezes, sempre a partir do mesmo estado inicial, para identificar instabilidade operacional. Repetições não substituem evidência física.
7. Repetir em ares apenas como comparação diferencial; registrar commit/configuração e nunca promover seu resultado isolado a FACT de hardware.
8. Quando houver divergência, localizar o primeiro item divergente e produzir um caso discriminante mínimo antes de alterar implementação.
9. Registrar separadamente o instante interno do VDP, o ponto de amostragem do barramento Z80 e o valor que o software observou. Não inferir um do outro sem contrato/evidência.

## 4. Matriz SMS prioritária

| Grupo | Itens a preservar | Pergunta discriminante |
|---|---|---|
| VDP data | `1byte wr sets rd adr`; `1byte wr sets wr adr` | Escrita parcial da porta de controle altera corretamente os endereços de leitura/escrita? |
| VDP misc — counters | `HCounter correct`; `VCounter chg time`; `HCounter Values` | O valor observado pela CPU corresponde ao perfil, origem de contagem e ponto de amostragem? |
| VDP misc — frame IRQ | `Frame IRQ VCount`; `Frame IRQ HCount`; `VINT flag HCount` | Separar condição vertical, publicação de status/IRQ e instante em que Z80 observa a linha/flag |
| VDP misc — line IRQ | `Line IRQ VCount`; `Line IRQ HCount` | Separar contador R10, recarga, condição de IRQ e observação pela CPU |
| VDP sprite | `Offscreen Y, col`; `Spr col correct HC`; `Spr ovr correct HC` | Determinar primeiro boundary observável de colisão/overflow, sem supor fetch por dot |
| X-Scroll latchtime | `Column should be straight` e artefatos reportados | Reproduzir o padrão com a mesma ROM, perfil e configuração; preservar imagem integral |

Os nomes acima são transcritos do relatório anexado. Não significam que todos os itens tenham já uma definição física fechada.

## 5. Fixture separada: TH / Light Phaser / HCounter

A documentação de VDP SMS citada no projeto descreve captura do HCounter associada à mudança do pino TH de uma porta de joystick. A fixture de máquina completa deve observar:

1. Nível inicial de TH e estado inicial do VDP.
2. Evento externo de mudança de TH, com timestamp no domínio de entrada.
3. Valor do HCounter capturado pelo VDP.
4. Leitura subsequente da porta `$7F`, incluindo o ciclo de I/O e o instante de amostragem do Z80.
5. Segunda mudança de TH e segunda leitura, para verificar nova captura.

**Não fixar antecipadamente:** polaridade da borda relevante, offset elétrico exato, fase intralinha ou atraso de amostragem não estabelecidos pela evidência disponível. Registrar esses campos como UNKNOWN até fixture discriminante e fonte adequada. Não converter automaticamente uma regra de outro emulador em contrato físico.

## 6. Artefatos por execução

Guardar fora do repositório (ROMs e BIOS são assets locais) e referenciar no relatório:

- manifesto textual/JSON com todos os campos da seção 2;
- SHA-256 da ROM/BIOS e commit do emulador;
- capturas de todas as telas da suíte;
- log bruto de cada repetição;
- tabela de resultados por item (PASS/FAIL/NOT RUN);
- comparação diferencial entre execuções e emuladores;
- primeiro boundary divergente, com unidade/domínio e ponto de observação;
- limitações e itens UNKNOWN.

Um item sem artefato suficiente deve ser `NOT RUN` ou `INCONCLUSIVE`, nunca PASS presumido.

## 7. Critérios para promover evidência

- **OBSERVATION:** resultado reproduzido em software, com manifesto e artefatos.
- **FACT documental:** afirmação diretamente sustentada por manual/especificação identificada.
- **FACT de implementação:** comportamento comprovado no SHA auditado por código e teste, sem generalizar para o ASIC.
- **FACT de hardware:** exige medição/trace físico ou fonte primária inequívoca para o perfil/ASIC relevante.
- **HYPOTHESIS/INFERENCE:** explicação causal ainda não discriminada.
- **UNKNOWN:** fase, polaridade, offset ou comportamento sem evidência suficiente.

Passar nesta suíte não aprova R3, R4 ou R5 automaticamente. A execução é evidência de compatibilidade do VDP SMS; não autoriza código de produção CHRONOS/V2 antes de R5.

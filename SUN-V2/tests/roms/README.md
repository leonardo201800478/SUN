# ROMs diagnósticas locais

Este diretório é reservado exclusivamente para ROMs de diagnóstico do SUN V2.

**Não versionar binários.** As ROMs `.sms` e `.SMS` são ignoradas pelo Git porque a licença/proveniência de cada arquivo ainda não autoriza redistribuição inequívoca. O conteúdo recebido do usuário permanece local e temporário.

Copie manualmente as ROMs autorizadas para este diretório:

- `zexdoc.sms`
- `zexall.sms`
- `SMSVDPTest.sms`
- `SMS Test Suite V038.sms`

Consulte [EXTERNAL_SMS_DIAGNOSTICS.md](../../docs/testing/EXTERNAL_SMS_DIAGNOSTICS.md) para hashes, proveniência, classificação de direitos, pré-requisitos e plano de execução.

Não baixar automaticamente, não incluir em release/CI e remover os binários locais após a campanha. Um arquivo disponível publicamente ou com fonte pública não é automaticamente livre para redistribuição.


## Fixtures PSG originais geradas pelo SUN

A fonte e o gerador original das fixtures ficam em SUN-V2/verification/psg_reference/. Eles produzem ROMs determinísticas para a campanha diferencial ares/MAME, sem copiar diagnósticos de terceiros.

Os arquivos .sms e .manifest.json gerados permanecem locais e são ignorados pelo Git. Não os incluir em commits, releases ou artefatos públicos. O manifesto registra SHA-256, sequência de escritas e posições T-state.

A geração e os testes unitários do gerador não significam que os emuladores foram executados. O status inicial de cada manifesto é GENERATED_NOT_EXECUTED. A execução diferencial e a comparação dos traces continuam pendentes.


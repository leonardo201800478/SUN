# Ferramentas do SUN V2

Este diretório contém ferramentas de pesquisa, diagnóstico e validação específicas do SUN V2. Nenhuma ferramenta daqui é runtime de produção nem deve ser adicionada como dependência de crate sem decisão arquitetural explícita.

## Ferramentas ativas

- `psg-reference/`: geradores de ROMs de diagnóstico e fixtures para caracterização do PSG SMS1.
- `vdp-reference/`: geradores de ROMs de diagnóstico e fixtures para caracterização do VDP SMS1.
- `ym2413-nuked-oracle/`: adaptador de pesquisa para comparação com o oráculo externo Nuked-OPLL. Não é runtime, não é dependência Cargo e não prova isoladamente o comportamento do hardware SMS.

Os outputs de ROMs e traces são locais/temporários. Não versionar ROMs comerciais, BIOS, firmware proprietário ou arquivos cuja redistribuição não esteja autorizada.

## Legado

Ferramentas históricas V1 estão preservadas em `legacy/v1/source/tools/`. Elas não são executadas pela CI V2 e não constituem oráculo normativo. Não mover código V1 para este diretório sem revisão de proveniência, finalidade e contrato.

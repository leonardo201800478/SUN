# Ferramentas auxiliares e oráculos

Este diretório não contém runtime de produto. Os utilitários são ferramentas de pesquisa/validação e não podem ser adicionados como dependências de produção da V2.

`ym2413-nuked-oracle/` é um adaptador C/Python para um oráculo externo Nuked-OPLL fixado por SHA, usado para caracterização comparativa e validação de formato de traces. Ele não compila código V1, não é dependência Cargo e não representa prova isolada do hardware SMS. Seu workflow permanece ativo apenas para validar o próprio adaptador/oráculo.

Os demais utilitários e scripts históricos devem ser tratados como acervo V1 até revisão explícita. A V2 deve manter testes, fixtures e ferramentas específicas dentro de `SUN-V2/` quando fizerem parte de seu ciclo de desenvolvimento.

Consulte [SUN V2](../SUN-V2/README.md) e [legado V1](../legacy/v1/README.md).

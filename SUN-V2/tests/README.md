# Testes do SUN V2

Este diretório pertence exclusivamente ao SUN V2.

Os testes serão organizados conforme os contratos e a integração dos subsistemas. Modelos de referência e testes de propriedades devem permanecer independentes da implementação de produção.

Nenhum teste legado será copiado sem revisão de finalidade, premissas, cobertura e validade para a arquitetura V2.

## Diagnósticos SMS externos

O catálogo de diagnósticos orientados a hardware e o plano de execução estão em [docs/testing/EXTERNAL_SMS_DIAGNOSTICS.md](../docs/testing/EXTERNAL_SMS_DIAGNOSTICS.md).

As ROMs fornecidas para a campanha ficam localmente em [roms/](roms/), separadas do código e ignoradas pelo Git enquanto os direitos de redistribuição não estiverem comprovados. Não entram em CI nem em releases. A ordem de execução respeita os pré-requisitos de Z80, CHRONOS, barramento, VDP e PSG.

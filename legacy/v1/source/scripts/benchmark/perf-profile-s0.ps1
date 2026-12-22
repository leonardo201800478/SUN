[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

Write-Error @"
Este wrapper S0 está DESATIVADO e foi mantido somente como marcador histórico.
O benchmark S0/OutRun está encerrado como NOT RUN e fora dos gates do SUN V2.
Não forneça ROM, não tente localizar o harness e não execute campanhas substitutas.
Consulte SUN-V2/PROJECT_INSTRUCTIONS.md.
"@

exit 1

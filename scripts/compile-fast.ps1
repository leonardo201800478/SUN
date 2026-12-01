[CmdletBinding()]
param(
    [switch]$Release
)

# O atalho de compilacao valida exclusivamente o workspace SUN V2.
$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
. (Join-Path $PSScriptRoot "common.ps1")

$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if ($null -eq $cargo) {
    throw "Cargo nao encontrado. Instale a toolchain definida em rust-toolchain.toml."
}

$manifest = Join-Path $repoRoot "SUN-V2\Cargo.toml"
if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
    throw "Workspace ativo SUN V2 nao encontrado: $manifest"
}
if (Test-Path -LiteralPath (Join-Path $repoRoot "Cargo.toml")) {
    throw "Isolamento violado: Cargo.toml na raiz reativaria descoberta de crates V1."
}

$env:CARGO_TARGET_DIR = Join-Path $repoRoot "SUN-V2\target"
Initialize-SegaMsvcEnvironment

$mode = if ($Release) { "release" } else { "dev" }
$arguments = @("check", "--workspace", "--locked", "--manifest-path", $manifest)
if ($Release) { $arguments += "--release" }

Invoke-SegaChecked -File $cargo.Source -Arguments $arguments -Step "Cargo check SUN V2 ($mode)"
Write-Host "CHECK SUN V2 CONCLUIDO - perfil $mode." -ForegroundColor Green

param([switch]$SkipBuild, [switch]$BuildOnly)

$ErrorActionPreference = "Stop"

$workspaceRoot = (Resolve-Path (Join-Path $PSScriptRoot "../../../../")).Path
$manifest = Join-Path $workspaceRoot "SUN-V2/apps/desktop/Cargo.toml"
$targetRelease = Join-Path $workspaceRoot "SUN-V2/target/release"
$executable = Join-Path $targetRelease "sun-desktop.exe"

if (-not $SkipBuild) {
    cargo build --release --locked --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

$dll = Get-ChildItem -Path (Join-Path $workspaceRoot "SUN-V2/target/release/build") -Filter "SDL3.dll" -File -Recurse |
    Select-Object -First 1

if (-not $dll) {
    throw "SDL3.dll não foi encontrada na saída do build. Verifique o build-from-source do SDL3."
}

New-Item -ItemType Directory -Path $targetRelease -Force | Out-Null
Copy-Item -LiteralPath $dll.FullName -Destination (Join-Path $targetRelease "SDL3.dll") -Force

if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) {
    throw "Executável não encontrado: $executable"
}

if ($BuildOnly) {
    Write-Host "Desktop package is ready at $targetRelease"
    exit 0
}

& $executable
exit $LASTEXITCODE

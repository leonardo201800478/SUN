[CmdletBinding()]
param(
    [string]$OutputDirectory = (Join-Path $env:TEMP "sun-vdp-benchmark"),
    [switch]$NativeCpu,
    [switch]$ValidateOnly
)

$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
if (-not (Test-Path -LiteralPath (Join-Path $repoRoot "Cargo.toml") -PathType Leaf)) { throw "Repository root does not contain Cargo.toml: $repoRoot" }
if (-not (Test-Path -LiteralPath (Join-Path $repoRoot "benchmarks/vdp/Cargo.toml") -PathType Leaf)) { throw "VDP benchmark manifest is missing under repository root: $repoRoot" }
if ($ValidateOnly) { Write-Host "Validated SUN repository root: $repoRoot"; exit 0 }
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null

Push-Location $repoRoot
try {
    $commit = (& git rev-parse HEAD).Trim()
    $rustVersion = (& rustc -V).Trim()
    $cargoVersion = (& cargo -V).Trim()
    $cpu = Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name
    $windows = (Get-CimInstance Win32_OperatingSystem).Caption

    @(
        "commit=$commit"
        "cpu=$cpu"
        "windows=$windows"
        "rust=$rustVersion"
        "cargo=$cargoVersion"
        "configuration=release"
        "power_plan=$((powercfg /getactivescheme) -join ' ')"
    ) | Set-Content -Encoding utf8 (Join-Path $OutputDirectory "environment.txt")

    $env:SUN_BENCH_COMMIT = $commit
    $env:RUSTC_VERSION = $rustVersion
    if ($NativeCpu) {
        $env:RUSTFLAGS = "-C target-cpu=native"
        "rustflags=$env:RUSTFLAGS" | Add-Content -Encoding utf8 (Join-Path $OutputDirectory "environment.txt")
        Write-Host "Native CPU optimization enabled (host-specific benchmark build)."
    }

    for ($run = 1; $run -le 3; $run++) {
        $output = Join-Path $OutputDirectory ("vdp-benchmark-run-{0:D2}.txt" -f $run)
        Write-Host "VDP benchmark process $run/3 -> $output"
        & cargo run --manifest-path Cargo.toml --release --locked -p sun-vdp-bench --bin vdp-bench 2>&1 |
            Tee-Object -FilePath $output
        if ($LASTEXITCODE -ne 0) {
            throw "VDP benchmark process $run failed with exit code $LASTEXITCODE"
        }
    }

    Write-Host "Results saved to: $OutputDirectory"
}
finally {
    Pop-Location
}

[CmdletBinding()]
param(
    [string]$OutputDirectory
)

$ErrorActionPreference = "Stop"

$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$repoRoot = (Resolve-Path (Join-Path $scriptRoot "..\..\..")).Path
$workspaceRoot = Join-Path $repoRoot "SUN-V2"
$manifestPath = Join-Path $scriptRoot "Cargo.toml"

if (-not (Test-Path $workspaceRoot -PathType Container)) {
    throw "SUN-V2 workspace directory was not found: $workspaceRoot"
}
if (-not (Test-Path $manifestPath -PathType Leaf)) {
    throw "Temporal benchmark manifest was not found: $manifestPath"
}

if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $OutputDirectory = Join-Path $env:TEMP "sun-v2-temporal-bench-$stamp"
}

New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$OutputDirectory = (Resolve-Path $OutputDirectory).Path

$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
$computer = Get-CimInstance Win32_ComputerSystem
$os = Get-CimInstance Win32_OperatingSystem
$rustVersion = (& rustc --version 2>&1 | Out-String).Trim()
if ($LASTEXITCODE -ne 0) {
    throw "rustc --version failed with exit code $LASTEXITCODE"
}
$cargoVersion = (& cargo --version 2>&1 | Out-String).Trim()
if ($LASTEXITCODE -ne 0) {
    throw "cargo --version failed with exit code $LASTEXITCODE"
}
$commit = (& git -C $repoRoot rev-parse HEAD 2>&1 | Out-String).Trim()
if ($LASTEXITCODE -ne 0) {
    $commit = "UNKNOWN"
}
$powerPlan = (& powercfg /getactivescheme 2>&1 | Out-String).Trim()

$metadata = @(
    "timestamp_local=$((Get-Date).ToString('o'))"
    "computer_name=$env:COMPUTERNAME"
    "cpu=$($cpu.Name)"
    "physical_cores=$($cpu.NumberOfCores)"
    "logical_processors=$($cpu.NumberOfLogicalProcessors)"
    "ram_bytes=$($computer.TotalPhysicalMemory)"
    "os=$($os.Caption)"
    "os_version=$($os.Version)"
    "os_build=$($os.BuildNumber)"
    "powershell=$($PSVersionTable.PSVersion)"
    "rust=$rustVersion"
    "cargo=$cargoVersion"
    "git_commit=$commit"
    "rustflags=$env:RUSTFLAGS"
    "active_power_plan=$powerPlan"
    "runs=3"
    "samples_per_run=101"
    "warmup_runs_per_run=3"
)
$metadata | Set-Content -Path (Join-Path $OutputDirectory "environment.txt") -Encoding UTF8

Push-Location $workspaceRoot
try {
    for ($run = 1; $run -le 3; $run++) {
        $resultPath = Join-Path $OutputDirectory "bench-results-$run.csv"
        Write-Host "Running temporal benchmark $run/3..."
        & cargo run --quiet --manifest-path $manifestPath --release --bin temporal-bench 1> $resultPath
        $exitCode = $LASTEXITCODE
        if ($exitCode -ne 0) {
            throw "Temporal benchmark run $run failed with exit code $exitCode"
        }
        if (-not (Test-Path $resultPath -PathType Leaf) -or (Get-Item $resultPath).Length -eq 0) {
            throw "Temporal benchmark run $run produced an empty result file"
        }
    }
}
finally {
    Pop-Location
}

$archivePath = "$OutputDirectory.zip"
Compress-Archive -Path (Join-Path $OutputDirectory "*") -DestinationPath $archivePath -Force

Write-Host "Benchmark results: $OutputDirectory"
Write-Host "Archive: $archivePath"

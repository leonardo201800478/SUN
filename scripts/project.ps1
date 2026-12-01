[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [ValidateSet("audit", "locks", "validate")]
    [string]$Command = "audit",
    [string]$Json
)

$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$manifest = Join-Path $repoRoot "SUN-V2\Cargo.toml"
$lockfile = Join-Path $repoRoot "SUN-V2\Cargo.lock"
$targetRoot = Join-Path $repoRoot "SUN-V2\target"
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
$results = [System.Collections.Generic.List[object]]::new()
$env:CARGO_TARGET_DIR = $targetRoot

function Add-Result {
    param([string]$Name, [string]$Status, [string]$Output = "")
    $results.Add([pscustomobject]@{ Name = $Name; Status = $Status; Output = $Output })
}

function Invoke-Cargo {
    param([string]$Name, [string[]]$Arguments)
    if ($null -eq $cargo) {
        Add-Result -Name $Name -Status "BLOCKED" -Output "Cargo nao encontrado no PATH."
        return $null
    }
    Write-Host "==> $Name" -ForegroundColor Cyan
    $stderrFile = [System.IO.Path]::GetTempFileName()
    try {
        Push-Location $repoRoot
        try {
            $output = & $cargo.Source @Arguments 2> $stderrFile
            $code = $LASTEXITCODE
        }
        finally { Pop-Location }
        $stderr = Get-Content -LiteralPath $stderrFile -Raw -ErrorAction SilentlyContinue
    }
    finally {
        Remove-Item -LiteralPath $stderrFile -Force -ErrorAction SilentlyContinue
    }
    $text = ($output | Out-String).Trim()
    $status = if ($code -eq 0) { "PASS" } else { "FAIL" }
    Add-Result -Name $Name -Status $status -Output $text
    if ($status -ne "PASS") {
        if ($stderr) { Write-Host $stderr }
        if ($text) { Write-Host $text }
    }
    if ($code -eq 0) { return $text }
    return $null
}

# Fail-closed checks: only SUN-V2 may contain active Cargo manifests.
if (Test-Path -LiteralPath (Join-Path $repoRoot "Cargo.toml")) {
    Add-Result "root Cargo.toml absent" "FAIL" "A raiz nao pode declarar workspace Cargo."
}
else { Add-Result "root Cargo.toml absent" "PASS" "Nenhum workspace Cargo na raiz." }

if (Test-Path -LiteralPath (Join-Path $repoRoot "Cargo.lock")) {
    Add-Result "root Cargo.lock absent" "FAIL" "O lockfile ativo deve pertencer somente a SUN-V2."
}
else { Add-Result "root Cargo.lock absent" "PASS" "Nenhum lockfile Cargo ativo na raiz." }

$outsideLockfiles = @(Get-ChildItem -Path $repoRoot -Filter "Cargo.lock" -File -Recurse |
    Where-Object { $_.FullName -notmatch '[\\/](SUN-V2|target|\.git)[\\/]' })
if ($outsideLockfiles.Count -eq 0) {
    Add-Result "no active Cargo lockfiles outside SUN-V2" "PASS" "Nenhum lockfile V1 permanece ativo."
}
else {
    Add-Result "no active Cargo lockfiles outside SUN-V2" "FAIL" (($outsideLockfiles | ForEach-Object FullName) -join "; ")
}

if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
    Add-Result "SUN-V2/Cargo.toml" "FAIL" "Manifest ativo nao encontrado."
}
else { Add-Result "SUN-V2/Cargo.toml" "PASS" "Workspace ativo presente." }

if (-not (Test-Path -LiteralPath $lockfile -PathType Leaf)) {
    Add-Result "SUN-V2/Cargo.lock" "FAIL" "Lockfile ativo nao encontrado."
}
else { Add-Result "SUN-V2/Cargo.lock" "PASS" "Lockfile V2 presente." }

$outsideManifests = @(Get-ChildItem -Path $repoRoot -Filter "Cargo.toml" -File -Recurse |
    Where-Object { $_.FullName -notmatch '[\\/](SUN-V2|target|\.git)[\\/]' })
if ($outsideManifests.Count -eq 0) {
    Add-Result "no active Cargo manifests outside SUN-V2" "PASS" "Nenhum manifest V1 permanece compilavel."
}
else {
    Add-Result "no active Cargo manifests outside SUN-V2" "FAIL" (($outsideManifests | ForEach-Object FullName) -join "; ")
}

$archivedManifests = @(Get-ChildItem -Path (Join-Path $repoRoot "legacy\v1") -Filter "Cargo.toml.legacy" -File -Recurse -ErrorAction SilentlyContinue)
Add-Result "archived V1 manifests" "NOT RUN" ("Manifests preservados fora do sistema de build: " + $archivedManifests.Count)

if ($Command -eq "audit" -or $Command -eq "locks" -or $Command -eq "validate") {
    $metadataText = Invoke-Cargo -Name "Cargo metadata SUN V2 (locked)" -Arguments @(
        "metadata", "--locked", "--format-version", "1", "--manifest-path", $manifest
    )
    if ($null -ne $metadataText) {
        try {
            $metadata = $metadataText | ConvertFrom-Json
            $v2Root = [System.IO.Path]::GetFullPath((Join-Path $repoRoot "SUN-V2")) + [System.IO.Path]::DirectorySeparatorChar
            $outside = @($metadata.packages | Where-Object {
                $null -eq $_.source -and -not ([System.IO.Path]::GetFullPath($_.manifest_path).StartsWith($v2Root, [System.StringComparison]::OrdinalIgnoreCase))
            })
            if ($outside.Count -eq 0) {
                Add-Result "local dependency boundary" "PASS" "Todos os pacotes locais resolvidos pertencem a SUN-V2."
            }
            else {
                Add-Result "local dependency boundary" "FAIL" (($outside | ForEach-Object { $_.manifest_path }) -join "; ")
            }
        }
        catch {
            Add-Result "local dependency boundary" "FAIL" "Falha ao validar metadata: $($_.Exception.Message)"
        }
    }
}

if ($Command -eq "validate") {
    Invoke-Cargo -Name "format SUN V2" -Arguments @("fmt", "--all", "--manifest-path", $manifest, "--", "--check") | Out-Null
    Invoke-Cargo -Name "Clippy SUN V2" -Arguments @("clippy", "--workspace", "--all-targets", "--locked", "--manifest-path", $manifest, "--", "-D", "warnings") | Out-Null
    Invoke-Cargo -Name "tests SUN V2" -Arguments @("test", "--workspace", "--all-targets", "--locked", "--manifest-path", $manifest) | Out-Null
    Invoke-Cargo -Name "release build SUN V2" -Arguments @("build", "--release", "--workspace", "--locked", "--manifest-path", $manifest) | Out-Null
}

foreach ($result in $results) {
    Write-Host ("[{0,-7}] {1}" -f $result.Status, $result.Name)
}
$counts = @{}
foreach ($status in @("PASS", "FAIL", "BLOCKED", "NOT RUN")) {
    $counts[$status] = @($results | Where-Object Status -eq $status).Count
}
Write-Host ("Summary: PASS={0} | FAIL={1} | BLOCKED={2} | NOT RUN={3}" -f $counts["PASS"], $counts["FAIL"], $counts["BLOCKED"], $counts["NOT RUN"])

if ($Json) {
    $jsonPath = Join-Path $repoRoot $Json
    $parent = Split-Path -Parent $jsonPath
    if ($parent -and -not (Test-Path $parent)) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
    [pscustomobject]@{ Command = $Command; Results = $results; Summary = $counts } |
        ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $jsonPath -Encoding utf8
}

if ($counts["FAIL"] -gt 0 -or $counts["BLOCKED"] -gt 0) { exit 1 }

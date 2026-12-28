param(
    [Parameter(Mandatory = $true)]
    [string]$OutputDirectory
)

$ErrorActionPreference = "Stop"
$catalogPath = Join-Path $PSScriptRoot "external_sms_roms.json"
$catalog = Get-Content $catalogPath -Raw | ConvertFrom-Json
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null

$results = @()
foreach ($rom in $catalog.roms) {
    $work = Join-Path $OutputDirectory ("work-" + $rom.id)
    New-Item -ItemType Directory -Force -Path $work | Out-Null
    $candidate = $null
    $archiveHash = $null

    if ($rom.download_kind -eq "zip") {
        $archive = Join-Path $work "source.zip"
        Invoke-WebRequest -Uri $rom.download_url -OutFile $archive
        $archiveInfo = Get-Item $archive
        $archiveHash = (Get-FileHash -Algorithm SHA256 $archive).Hash.ToLowerInvariant()
        if ($rom.archive_size_bytes -and $archiveInfo.Length -ne $rom.archive_size_bytes) {
            throw "$($rom.id): archive size mismatch; expected $($rom.archive_size_bytes), got $($archiveInfo.Length)"
        }
        if ($rom.archive_sha256 -and $archiveHash -ne $rom.archive_sha256) {
            throw "$($rom.id): archive SHA-256 mismatch; expected $($rom.archive_sha256), got $archiveHash"
        }
        if (-not $rom.archive_sha256) {
            Write-Warning "$($rom.id): archive SHA-256 is not pinned yet; bootstrap hash=$archiveHash"
        }
        $extract = Join-Path $work "extract"
        Expand-Archive -LiteralPath $archive -DestinationPath $extract -Force
        $matches = @(Get-ChildItem -LiteralPath $extract -Filter "*.sms" -File -Recurse |
            Where-Object { $_.Name -like $rom.rom_match })
        if ($matches.Count -ne 1) {
            throw "$($rom.id): expected exactly one ROM matching '$($rom.rom_match)', found $($matches.Count)"
        }
        $candidate = $matches[0].FullName
    }
    elseif ($rom.download_kind -eq "raw") {
        $candidate = Join-Path $work "source.sms"
        Invoke-WebRequest -Uri $rom.download_url -OutFile $candidate
    }
    else {
        throw "$($rom.id): unsupported download_kind '$($rom.download_kind)'"
    }

    $romInfo = Get-Item $candidate
    if ($rom.expected_rom_size_bytes -and $romInfo.Length -ne $rom.expected_rom_size_bytes) {
        throw "$($rom.id): ROM size mismatch; expected $($rom.expected_rom_size_bytes), got $($romInfo.Length)"
    }
    $romHash = (Get-FileHash -Algorithm SHA256 $candidate).Hash.ToLowerInvariant()
    if ($rom.expected_rom_sha256 -and $romHash -ne $rom.expected_rom_sha256) {
        throw "$($rom.id): ROM SHA-256 mismatch; expected $($rom.expected_rom_sha256), got $romHash"
    }
    if ($rom.git_blob_sha1) {
        $gitBlobHash = (& git hash-object $candidate).Trim().ToLowerInvariant()
        if ($LASTEXITCODE -ne 0 -or $gitBlobHash -ne $rom.git_blob_sha1) {
            throw "$($rom.id): Git blob SHA-1 mismatch; expected $($rom.git_blob_sha1), got $gitBlobHash"
        }
    }

    $destination = Join-Path $OutputDirectory $rom.output_filename
    Copy-Item -LiteralPath $candidate -Destination $destination -Force
    Write-Host "EXTERNAL_ROM id=$($rom.id) title='$($rom.title)' license=$($rom.license) bytes=$($romInfo.Length) sha256=$romHash archive_sha256=$archiveHash source=$($rom.download_url)"

    $results += [ordered]@{
        id = $rom.id
        title = $rom.title
        license = $rom.license
        license_url = $rom.license_url
        source_repository = $rom.source_repository
        release = $rom.release
        download_url = $rom.download_url
        output_filename = $rom.output_filename
        size_bytes = $romInfo.Length
        sha256 = $romHash
        archive_sha256 = $archiveHash
        archive_sha256_pinned = [bool]$rom.archive_sha256
        require_psg = [bool]$rom.require_psg
        runtime_acceptance = [bool]$rom.runtime_acceptance
        runtime_acceptance_reason = $rom.runtime_acceptance_reason
        focus = @($rom.focus)
    }
    Remove-Item -LiteralPath $work -Recurse -Force
}

$manifest = [ordered]@{
    schema_version = 1
    policy = $catalog.policy
    roms = $results
}
$manifest | ConvertTo-Json -Depth 8 | Set-Content -Encoding utf8 (Join-Path $OutputDirectory "roms.manifest.json")
Write-Host "EXTERNAL_ROM_CATALOG_READY count=$($results.Count) output=$OutputDirectory"

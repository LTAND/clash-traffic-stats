<#
.SYNOPSIS
    Build, verify, and package Clash Traffic Stats Windows release artifacts (Portable ZIP + optional NSIS installer + SHA256SUMS.txt).
.EXAMPLE
    .\desktop\scripts\package_windows.ps1
    .\desktop\scripts\package_windows.ps1 -SkipInstaller
#>
param(
    [switch]$SkipTests,
    [switch]$SkipInstaller,
    [switch]$RequireInstaller,
    [string]$OutDir = "dist-artifacts"
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$desktopDir = Split-Path $PSScriptRoot -Parent
$repoRoot = Split-Path $desktopDir -Parent
$cargoToml = Join-Path $desktopDir "Cargo.toml"
$manifestText = [System.IO.File]::ReadAllText($cargoToml)
$verMatch = [regex]::Match($manifestText, '(?ms)^\[package\]\s*$.*?^\s*version\s*=\s*"([^"]+)"')
if (-not $verMatch.Success) {
    throw "Failed to parse version from $cargoToml"
}
$version = $verMatch.Groups[1].Value
$artifactDir = if ([System.IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path $repoRoot $OutDir }
$releaseExe = Join-Path $desktopDir "target\release\clash-traffic-stats-desktop.exe"

Write-Host "=== Packaging Clash Traffic Stats v$version ===" -ForegroundColor Cyan

# 1. Gracefully stop any running desktop client locking the release binary
$running = Get-Process -Name "clash-traffic-stats-desktop" -ErrorAction SilentlyContinue
if ($running) {
    foreach ($proc in $running) {
        if ($proc.Path -and (Test-Path $proc.Path)) {
            Write-Host "Requesting graceful quit for PID $($proc.Id)..."
            try {
                Start-Process -FilePath $proc.Path -ArgumentList "--quit" -Wait -NoNewWindow | Out-Null
            } catch {
                Write-Warning "Failed to invoke --quit on $($proc.Path): $_"
            }
        }
    }
    $deadline = (Get-Date).AddSeconds(6)
    while ((Get-Date) -lt $deadline) {
        if (-not (Get-Process -Name "clash-traffic-stats-desktop" -ErrorAction SilentlyContinue)) { break }
        Start-Sleep -Milliseconds 200
    }
    $still = Get-Process -Name "clash-traffic-stats-desktop" -ErrorAction SilentlyContinue
    if ($still) {
        throw "clash-traffic-stats-desktop.exe is still running (PID $($still.Id)); close it before packaging."
    }
}

# 2. Ensure precompiled GPUI DXBC shaders exist without triggering crates.io index updates unnecessarily
$shaderDir = Join-Path $desktopDir "target\gpui-shaders"
$csoCount = 0
if (Test-Path $shaderDir) {
    $csoCount = @(Get-ChildItem $shaderDir -Filter "*.cso" -ErrorAction SilentlyContinue).Count
}
if ($csoCount -lt 16) {
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" }
    $hlslPattern = Join-Path $cargoHome "registry\src\index.crates.io-*\gpui_renderer_d3d11-*\src\shaders.hlsl"
    $hasHlsl = @(Get-Item $hlslPattern -ErrorAction SilentlyContinue).Count -gt 0
    if (-not $hasHlsl) {
        Write-Host "Fetching locked crate sources before shader compilation..."
        cargo fetch --locked --manifest-path $cargoToml
        if ($LASTEXITCODE -ne 0) { throw "cargo fetch --locked failed with exit code $LASTEXITCODE" }
    }
    Write-Host "Compiling GPUI DXBC shaders..."
    python (Join-Path $desktopDir "scripts\compile_shaders.py")
    if ($LASTEXITCODE -ne 0) { throw "compile_shaders.py failed with exit code $LASTEXITCODE" }
}
if (Test-Path $shaderDir) {
    $fixedUtc = [datetime]::SpecifyKind([datetime]"2025-01-01T00:00:00", [System.DateTimeKind]::Utc)
    Get-ChildItem $shaderDir -File -ErrorAction SilentlyContinue | ForEach-Object {
        $_.LastWriteTimeUtc = $fixedUtc
    }
    (Get-Item $shaderDir).LastWriteTimeUtc = $fixedUtc
}

# 3. Build Release binary (inside desktop/ so .cargo/config.toml relative GPUI_SHADERS_DIR applies without busting cache)
Push-Location $desktopDir
try {
    Write-Host "Building release binary..."
    cargo build --release --locked --color never
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }

    # 4. Run tests unless skipped
    if (-not $SkipTests) {
        Write-Host "Running release unit tests..."
        cargo test --release --locked --bins --color never
        if ($LASTEXITCODE -ne 0) { throw "cargo test --release failed" }
    }
} finally {
    Pop-Location
}

# 5. Smoke test (--self-test)
Write-Host "Running --self-test smoke check..."
$smoke = Start-Process -FilePath $releaseExe -ArgumentList "--self-test" -Wait -PassThru -NoNewWindow
if ($smoke.ExitCode -ne 0) {
    throw "Smoke test (--self-test) exited with code $($smoke.ExitCode)"
}

# 6. Prepare output directory
if (Test-Path $artifactDir) {
    Remove-Item $artifactDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $artifactDir | Out-Null

# 7. Stage Portable ZIP
$portableStage = Join-Path ([System.IO.Path]::GetTempPath()) ("clash-stats-portable-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $portableStage | Out-Null
try {
    Copy-Item $releaseExe (Join-Path $portableStage "ClashTrafficStats.exe")
    New-Item -ItemType File -Force -Path (Join-Path $portableStage ".portable") | Out-Null
    foreach ($doc in @("README.md", "README_EN.md", "CHANGELOG.md")) {
        $docPath = Join-Path $repoRoot $doc
        if (Test-Path $docPath) {
            Copy-Item $docPath (Join-Path $portableStage $doc)
        }
    }

    $zipPath = Join-Path $artifactDir "ClashTrafficStats-v$version-windows-x64-portable.zip"
    Compress-Archive -Path (Join-Path $portableStage "*") -DestinationPath $zipPath -Force
} finally {
    Remove-Item $portableStage -Recurse -Force -ErrorAction SilentlyContinue
}

# Verify portable ZIP contents & size budget
$zipInfo = Get-Item $zipPath
if ($zipInfo.Length -lt 3MB -or $zipInfo.Length -gt 30MB) {
    throw "Portable ZIP size $($zipInfo.Length) bytes outside expected [3MB, 30MB]"
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::OpenRead($zipPath)
try {
    $entries = $zip.Entries | ForEach-Object { $_.FullName }
    foreach ($req in @("ClashTrafficStats.exe", ".portable")) {
        if ($entries -notcontains $req) {
            throw "Portable ZIP missing required entry: $req"
        }
    }
} finally {
    $zip.Dispose()
}

# 8. Optional NSIS Installer
$makensisPath = $null
$makensisCmd = Get-Command makensis.exe -ErrorAction SilentlyContinue
if ($makensisCmd) {
    $makensisPath = $makensisCmd.Source
} else {
    foreach ($candidate in @(
        "C:\Program Files (x86)\NSIS\makensis.exe",
        "C:\Program Files\NSIS\makensis.exe"
    )) {
        if (Test-Path $candidate) {
            $makensisPath = $candidate
            break
        }
    }
}
if (-not $SkipInstaller) {
    if ($makensisPath) {
        Write-Host "Building bilingual NSIS installer ($makensisPath)..."
        $setupPath = Join-Path $artifactDir "ClashTrafficStats-v$version-windows-x64-setup.exe"
        $nsiPath = Join-Path $desktopDir "packaging\installer.nsi"
        & $makensisPath "/DSOURCE_EXE=$releaseExe" "/DOUTPUT_FILE=$setupPath" $nsiPath
        if ($LASTEXITCODE -ne 0) { throw "makensis failed with exit code $LASTEXITCODE" }
        $setupInfo = Get-Item $setupPath
        if ($setupInfo.Length -lt 2MB -or $setupInfo.Length -gt 25MB) {
            throw "NSIS installer size $($setupInfo.Length) bytes outside expected [2MB, 25MB]"
        }
    } elseif ($RequireInstaller) {
        throw "makensis.exe not found but -RequireInstaller was specified."
    } else {
        Write-Warning "makensis.exe not found; skipping NSIS installer. Install NSIS or pass -SkipInstaller."
    }
}

# 9. Generate SHA256SUMS.txt
$files = Get-ChildItem $artifactDir -File | Sort-Object Name
$sumLines = foreach ($f in $files) {
    $hash = (Get-FileHash -Path $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $($f.Name)"
}
$sumsPath = Join-Path $artifactDir "SHA256SUMS.txt"
[System.IO.File]::WriteAllLines($sumsPath, $sumLines, (New-Object System.Text.UTF8Encoding($false)))

Write-Host "`nPackaging complete:" -ForegroundColor Green
Get-ChildItem $artifactDir | Select-Object Name, @{N="SizeMB";E={[math]::Round($_.Length/1MB,2)}} | Format-Table -AutoSize
Write-Host "SHA256SUMS.txt:" -ForegroundColor Cyan
$sumLines | ForEach-Object { Write-Host "  $_" }

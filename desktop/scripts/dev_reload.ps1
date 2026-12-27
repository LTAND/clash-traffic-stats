param(
    [switch]$DebugBuild,
    [switch]$Watch,
    [string]$DbPath = ""
)

$desktopDir = Split-Path -Parent $PSScriptRoot
Set-Location $desktopDir

$exeName = "clash-traffic-stats-desktop.exe"
$debugExe = Join-Path $desktopDir "target\debug\$exeName"
$releaseExe = Join-Path $desktopDir "target\release\$exeName"

if ($DebugBuild -or $Watch) {
    $exePath = $debugExe
    $cargoArgs = @("build")
    if (-not $DbPath) {
        $sharedDb = Join-Path $desktopDir "target\release\traffic.db"
        if (Test-Path $sharedDb) {
            $DbPath = $sharedDb
        }
    }
} else {
    $exePath = $releaseExe
    $cargoArgs = @("build", "--release")
}

function Invoke-ReloadOnce {
    $running = Get-Process "clash-traffic-stats-desktop" -ErrorAction SilentlyContinue
    if ($running) {
        Write-Output "Stopping running instance gracefully..."
        $runningPath = $running | Select-Object -First 1 -ExpandProperty Path
        $signaler = if ($runningPath -and (Test-Path $runningPath)) { $runningPath } elseif (Test-Path $releaseExe) { $releaseExe } elseif (Test-Path $debugExe) { $debugExe } else { "" }
        if ($signaler) {
            & $signaler --quit | Out-Null
        }
        $deadline = (Get-Date).AddSeconds(5)
        while ((Get-Date) -lt $deadline) {
            if (-not (Get-Process "clash-traffic-stats-desktop" -ErrorAction SilentlyContinue)) {
                break
            }
            Start-Sleep -Milliseconds 100
        }
        if (Get-Process "clash-traffic-stats-desktop" -ErrorAction SilentlyContinue) {
            Write-Warning "Running instance did not exit within 5s. Please exit via system tray."
            return $false
        }
    }

    Write-Output "Building: cargo $($cargoArgs -join ' ')"
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) {
        return $false
    }

    $launchArgs = @()
    if ($DbPath) {
        $launchArgs += @("--db", $DbPath)
        Write-Output "Launching: $exePath --db $DbPath"
    } else {
        Write-Output "Launching: $exePath"
    }

    if ($launchArgs.Count -gt 0) {
        Start-Process -FilePath $exePath -ArgumentList $launchArgs -WorkingDirectory (Split-Path $exePath)
    } else {
        Start-Process -FilePath $exePath -WorkingDirectory (Split-Path $exePath)
    }
    return $true
}

function Get-SourceStamp {
    Get-ChildItem -Path (Join-Path $desktopDir "src") -Recurse -Filter "*.rs" |
        Sort-Object FullName |
        ForEach-Object { "$($_.FullName):$($_.LastWriteTimeUtc.Ticks)" } |
        Out-String
}

if (-not (Invoke-ReloadOnce)) {
    exit 1
}

if ($Watch) {
    Write-Output "Watching src\*.rs for changes (Ctrl+C to stop)..."
    $lastStamp = Get-SourceStamp
    while ($true) {
        Start-Sleep -Seconds 1
        $curStamp = Get-SourceStamp
        if ($curStamp -ne $lastStamp) {
            $lastStamp = $curStamp
            Write-Output "Change detected, reloading..."
            Invoke-ReloadOnce | Out-Null
        }
    }
}

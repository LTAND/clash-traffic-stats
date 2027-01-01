<#
.SYNOPSIS
    Validate or bump Clash Traffic Stats Semantic Version across all manifests and CHANGELOG.md.
.EXAMPLE
    .\scripts\release.ps1 -Check
    .\scripts\release.ps1 -Version 0.2.0
#>
param(
    [switch]$Check,
    [string]$Version
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

$cargoPath = Join-Path $root "desktop/Cargo.toml"
$nsisPath = Join-Path $root "desktop/packaging/installer.nsi"
$rcPath = Join-Path $root "desktop/assets/app.rc"
$plistPath = Join-Path $root "desktop/packaging/macos/Info.plist"
$changelogPath = Join-Path $root "CHANGELOG.md"

function Read-Utf8([string]$Path) {
    return [System.IO.File]::ReadAllText($Path, $utf8NoBom)
}

function Write-Utf8([string]$Path, [string]$Content) {
    [System.IO.File]::WriteAllText($Path, $Content, $utf8NoBom)
}

function Get-TomlSectionVersion([string]$Text, [string]$SectionHeader) {
    $escaped = [regex]::Escape($SectionHeader)
    $m = [regex]::Match($Text, "(?ms)^$escaped\s*$.*?^\s*version\s*=\s*""([^""]+)""")
    if (-not $m.Success) { return $null }
    return $m.Groups[1].Value
}

function Replace-TomlSectionVersion([string]$Text, [string]$SectionHeader, [string]$NewVer) {
    $escaped = [regex]::Escape($SectionHeader)
    $pattern = "(?ms)(^$escaped\s*$.*?^\s*version\s*=\s*"")[^""]+("")"
    $rx = New-Object regex($pattern)
    if (-not $rx.IsMatch($Text)) {
        throw "Could not find version key under $SectionHeader"
    }
    return $rx.Replace($Text, { param($m) $m.Groups[1].Value + $NewVer + $m.Groups[2].Value }, 1)
}

function Test-ReleaseState {
    $cargoText = Read-Utf8 $cargoPath
    $expected = Get-TomlSectionVersion $cargoText "[package]"
    if (-not $expected -or $expected -notmatch '^\d+\.\d+\.\d+$') {
        throw "Invalid or missing [package].version in desktop/Cargo.toml: '$expected'"
    }
    $verComma = ($expected -replace '\.', ',') + ",0"
    $verQuad = "$expected.0"

    $nsisText = Read-Utf8 $nsisPath
    $nsisVer = if ($nsisText -match '!define\s+APP_VERSION\s+"([^"]+)"') { $Matches[1] } else { $null }

    $rcText = Read-Utf8 $rcPath
    $rcFileVer = if ($rcText -match 'FILEVERSION\s+(\d+,\d+,\d+,\d+)') { $Matches[1] } else { $null }
    $rcProdVer = if ($rcText -match 'PRODUCTVERSION\s+(\d+,\d+,\d+,\d+)') { $Matches[1] } else { $null }
    $rcFileStr = if ($rcText -match 'VALUE\s+"FileVersion",\s*"([^"]+)"') { $Matches[1] } else { $null }
    $rcProdStr = if ($rcText -match 'VALUE\s+"ProductVersion",\s*"([^"]+)"') { $Matches[1] } else { $null }

    $plistText = if (Test-Path $plistPath) { Read-Utf8 $plistPath } else { "" }
    $plistShortVer = if ($plistText -match '(?s)<key>CFBundleShortVersionString</key>\s*<string>([^<]+)</string>') { $Matches[1].Trim() } else { $null }
    $plistBundleVer = if ($plistText -match '(?s)<key>CFBundleVersion</key>\s*<string>([^<]+)</string>') { $Matches[1].Trim() } else { $null }

    $errors = @()
    if ($nsisVer -ne $expected) { $errors += "desktop/packaging/installer.nsi APP_VERSION '$nsisVer' != '$expected'" }
    if ($rcFileVer -ne $verComma) { $errors += "desktop/assets/app.rc FILEVERSION '$rcFileVer' != '$verComma'" }
    if ($rcProdVer -ne $verComma) { $errors += "desktop/assets/app.rc PRODUCTVERSION '$rcProdVer' != '$verComma'" }
    if ($rcFileStr -ne $verQuad) { $errors += "desktop/assets/app.rc FileVersion '$rcFileStr' != '$verQuad'" }
    if ($rcProdStr -ne $expected) { $errors += "desktop/assets/app.rc ProductVersion '$rcProdStr' != '$expected'" }
    if ($plistShortVer -ne $expected) { $errors += "desktop/packaging/macos/Info.plist CFBundleShortVersionString '$plistShortVer' != '$expected'" }
    if ($plistBundleVer -ne $expected) { $errors += "desktop/packaging/macos/Info.plist CFBundleVersion '$plistBundleVer' != '$expected'" }

    if (-not (Test-Path $changelogPath)) {
        $errors += "CHANGELOG.md is missing"
    } else {
        $changelog = Read-Utf8 $changelogPath
        $escVer = [regex]::Escape($expected)
        $m = [regex]::Match($changelog, "(?ms)^## \[$escVer\](?:\s*-\s*\d{4}-\d{2}-\d{2})?\s*\r?\n(.*?)(?=^## \[|\z)")
        if (-not $m.Success) {
            $errors += "CHANGELOG.md missing section header '## [$expected]'"
        } elseif ([string]::IsNullOrWhiteSpace($m.Groups[1].Value)) {
            $errors += "CHANGELOG.md section '## [$expected]' is empty"
        }
    }

    if ($errors.Count -gt 0) {
        Write-Host "Release check FAILED for v${expected}:" -ForegroundColor Red
        foreach ($e in $errors) { Write-Host "  - $e" -ForegroundColor Red }
        exit 1
    }

    Write-Host "Release check OK: v$expected" -ForegroundColor Green
    Write-Host "  desktop/Cargo.toml:             $expected"
    Write-Host "  desktop/packaging/installer.nsi: $nsisVer"
    Write-Host "  desktop/assets/app.rc:              $rcProdStr ($rcFileVer)"
    Write-Host "  desktop/packaging/macos/Info.plist: $plistShortVer ($plistBundleVer)"
    Write-Host "  CHANGELOG.md:                       ## [$expected] verified"
}

if ($Version) {
    if ($Version -notmatch '^\d+\.\d+\.\d+$') {
        throw "Version must follow SemVer MAJOR.MINOR.PATCH (e.g. 0.2.0), got '$Version'"
    }
    $verComma = ($Version -replace '\.', ',') + ",0"
    $verQuad = "$Version.0"
    $today = (Get-Date).ToString("yyyy-MM-dd")

    # 1. desktop/Cargo.toml
    Write-Utf8 $cargoPath (Replace-TomlSectionVersion (Read-Utf8 $cargoPath) "[package]" $Version)

    # 2. desktop/packaging/installer.nsi
    $nsisText = Read-Utf8 $nsisPath
    $nsisText = [regex]::Replace($nsisText, '(!define\s+APP_VERSION\s+")[^"]+(")', "`${1}$Version`${2}")
    Write-Utf8 $nsisPath $nsisText

    # 3. desktop/assets/app.rc
    $rcText = Read-Utf8 $rcPath
    $rcText = [regex]::Replace($rcText, '(FILEVERSION\s+)\d+,\d+,\d+,\d+', "`${1}$verComma")
    $rcText = [regex]::Replace($rcText, '(PRODUCTVERSION\s+)\d+,\d+,\d+,\d+', "`${1}$verComma")
    $rcText = [regex]::Replace($rcText, '(VALUE\s+"FileVersion",\s*")[^"]+(")', "`${1}$verQuad`${2}")
    $rcText = [regex]::Replace($rcText, '(VALUE\s+"ProductVersion",\s*")[^"]+(")', "`${1}$Version`${2}")
    Write-Utf8 $rcPath $rcText

    # 3b. desktop/packaging/macos/Info.plist
    if (Test-Path $plistPath) {
        $plistText = Read-Utf8 $plistPath
        $plistText = [regex]::Replace($plistText, '(<key>CFBundleShortVersionString</key>\s*<string>)[^<]+(</string>)', "`${1}$Version`${2}")
        $plistText = [regex]::Replace($plistText, '(<key>CFBundleVersion</key>\s*<string>)[^<]+(</string>)', "`${1}$Version`${2}")
        Write-Utf8 $plistPath $plistText
    }

    # 4. CHANGELOG.md template
    if (Test-Path $changelogPath) {
        $cl = Read-Utf8 $changelogPath
        $escVer = [regex]::Escape($Version)
        if ($cl -notmatch "(?m)^## \[$escVer\]") {
            $tmpl = @"
## [$Version] - $today

### 中文

#### 新增
- TBD

#### 修复
- TBD

### English

#### Added
- TBD

#### Fixed
- TBD

"@
            if ($cl -match "(?m)^## \[Unreleased\]\s*\r?\n") {
                $cl = [regex]::Replace($cl, "(?m)(^## \[Unreleased\]\s*\r?\n)", "`$1`r`n$tmpl", 1)
            } else {
                $cl = "$tmpl`r`n$cl"
            }
            Write-Utf8 $changelogPath $cl
        }
    }

    Write-Host "Updated manifests to v$Version. Fill in CHANGELOG.md then run .\scripts\release.ps1 -Check" -ForegroundColor Cyan
    exit 0
}

if ($Check -or (-not $Version)) {
    Test-ReleaseState
}

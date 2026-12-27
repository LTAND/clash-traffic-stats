@echo off
chcp 65001 >nul
setlocal

set "ROOT=%~dp0"
set "RELEASE_DIR=%ROOT%target\release"
set "RELEASE_EXE=%RELEASE_DIR%\clash-traffic-stats-desktop.exe"
set "DEBUG_DIR=%ROOT%target\debug"
set "DEBUG_EXE=%DEBUG_DIR%\clash-traffic-stats-desktop.exe"

if exist "%RELEASE_EXE%" (
    start "" /D "%RELEASE_DIR%" "%RELEASE_EXE%"
    exit /b 0
)

if exist "%DEBUG_EXE%" (
    if exist "%RELEASE_DIR%\traffic.db" (
        start "" /D "%DEBUG_DIR%" "%DEBUG_EXE%" --db "%RELEASE_DIR%\traffic.db"
    ) else (
        start "" /D "%DEBUG_DIR%" "%DEBUG_EXE%"
    )
    exit /b 0
)

echo Executable not found. Run: cargo build --release
pause
exit /b 1

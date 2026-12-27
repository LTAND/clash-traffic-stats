@echo off
chcp 65001 >nul
setlocal

powershell -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\dev_reload.ps1" -Watch
if errorlevel 1 pause

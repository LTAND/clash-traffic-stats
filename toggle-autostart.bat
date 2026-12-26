@echo off
chcp 65001 >nul
python "%~dp0collector.pyw" --toggle-startup
pause

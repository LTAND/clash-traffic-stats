@echo off
chcp 65001 >nul
start "" pythonw "%~dp0collector.pyw"
start "" "%~dp0dashboard.html"

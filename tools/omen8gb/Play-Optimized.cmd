@echo off
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0bin\launch-optimized.ps1" %*
if errorlevel 1 pause

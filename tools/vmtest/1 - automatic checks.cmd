@echo off
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0vmtest.ps1" auto
echo.
pause

@echo off
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0vmtest.ps1" finish
echo.
pause

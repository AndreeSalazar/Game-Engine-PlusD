@echo off
setlocal
where pwsh.exe >nul 2>&1 || (echo PowerShell 7 ^(pwsh^) es necesario. & exit /b 1)
pwsh -NoProfile -ExecutionPolicy Bypass -File "%~dp0plusd.ps1" %*
exit /b %errorlevel%

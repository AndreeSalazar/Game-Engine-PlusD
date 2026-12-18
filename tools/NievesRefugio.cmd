@echo off
setlocal
call "%~dp0NievesVentisca.cmd" --refuge-interior-start %*
exit /b %errorlevel%

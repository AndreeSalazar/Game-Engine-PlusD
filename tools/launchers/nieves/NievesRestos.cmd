@echo off
setlocal
call "%~dp0NievesProximidad.cmd" --rubble-roles %*
exit /b %errorlevel%

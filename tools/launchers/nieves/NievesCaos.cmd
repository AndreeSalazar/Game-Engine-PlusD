@echo off
setlocal
call "%~dp0NievesRestos.cmd" --collapse-chaos %*
exit /b %errorlevel%

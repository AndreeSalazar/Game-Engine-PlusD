@echo off
setlocal
call "%~dp0NievesRefugio.cmd" --fab-local %*
exit /b %errorlevel%

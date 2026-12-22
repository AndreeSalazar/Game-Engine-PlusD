@echo off
setlocal
call "%~dp0NievesDerrumbe.cmd" --fracture-cells %*
exit /b %errorlevel%

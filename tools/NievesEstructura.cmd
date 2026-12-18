@echo off
setlocal
call "%~dp0NievesFisica3D.cmd" --structural-load %*
exit /b %errorlevel%

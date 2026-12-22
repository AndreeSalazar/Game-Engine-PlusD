@echo off
setlocal
call "%~dp0NievesRefugioFab.cmd" --night-cycle --solar-hour 17.55 --day-length 360 %*
exit /b %errorlevel%

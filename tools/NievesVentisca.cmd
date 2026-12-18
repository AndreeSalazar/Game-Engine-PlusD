@echo off
setlocal
call "%~dp0NievesNieveProfunda.cmd" --weather-demo --snow-load 3 --wind-scale 2 %*
exit /b %errorlevel%

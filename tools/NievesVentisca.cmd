@echo off
setlocal
call "%~dp0NievesNieveProfunda.cmd" --weather-dynamic --ground-snow --snow-drifts --snow-banks --refuge-interior --snow-load 3 --wind-scale 2.4 %*
exit /b %errorlevel%

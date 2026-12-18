@echo off
setlocal
call "%~dp0NievesVulkan.cmd" --deep-snow %*
exit /b %errorlevel%

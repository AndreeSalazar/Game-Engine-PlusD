@echo off
setlocal
call "%~dp0NievesVulkanFractura.cmd" --collapse-demo %*
exit /b %errorlevel%

@echo off
setlocal
call "%~dp0NievesVulkanFractura.cmd" --fracture-proximity %*
exit /b %errorlevel%

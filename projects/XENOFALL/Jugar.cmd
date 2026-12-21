@echo off
setlocal
pushd "%~dp0..\.." || exit /b 1
if exist "target\debug\plusd-vulkan.exe" (
    "target\debug\plusd-vulkan.exe" --xenofall "%~dp0."
) else (
    pwsh -NoProfile -File "tools\plusd.ps1" -Run -Backend ash -Xenofall
)
set "result=%errorlevel%"
popd
if not "%result%"=="0" pause
exit /b %result%

@echo off
setlocal
pushd "%~dp0..\.." || exit /b 1
call tools\plusd.cmd -Offline -Run -Backend ash -Sector "projects\Zona Cero\Assets\Muelle.scene.json"
set "result=%errorlevel%"
popd
if not "%result%"=="0" pause
exit /b %result%

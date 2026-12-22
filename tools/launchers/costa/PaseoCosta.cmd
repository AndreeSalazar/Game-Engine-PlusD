@echo off
setlocal
set "PLUSD_VK_FRAMES="
set "PLUSD_CICLO_LUZ=1"
set "PLUSD_GPU_TIMINGS=1"
pushd "%~dp0..\..\.." || exit /b 1
cargo run --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan -- --costa "projects\Costa PlusD\Assets\Paseo.scene.json"
set "result=%errorlevel%"
popd
if not "%result%"=="0" pause
exit /b %result%

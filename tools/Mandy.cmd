@echo off
setlocal
pushd "%~dp0.." || exit /b 1
cargo run --offline --locked --no-default-features --features vulkan-preview --example vulkan_demo -- --costa "projects\Costa PlusD\Assets\Mandy.scene.json"
set "result=%errorlevel%"
popd
if not "%result%"=="0" pause
exit /b %result%

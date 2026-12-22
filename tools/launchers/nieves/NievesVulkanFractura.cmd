@echo off
setlocal
pushd "%~dp0..\..\.." || exit /b 1
cargo run --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan -- --nieves "projects\Test 3D World\Labs\Nieves" --fracture-lab --weather-demo %*
set "result=%errorlevel%"
popd
if not "%result%"=="0" pause
exit /b %result%

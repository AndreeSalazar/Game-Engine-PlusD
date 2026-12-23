@echo off
setlocal
pushd "%~dp0..\..\.." || exit /b 1
cargo run --release --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- --visor-glb "tests\fixtures\static-rt-occluded.glb" --software-rt
set "result=%errorlevel%"
popd
exit /b %result%

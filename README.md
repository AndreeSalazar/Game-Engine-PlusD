# Game PlusD

Motor gráfico propio en Rust para portar *Family Time* desde Unity. El primer ejecutable comprueba el ciclo de vida de una ventana nativa de Windows. Las [reglas del proyecto](AGENTS.md) definen los carriles y su semáforo de verificación.

## Ejecutar en Windows

Con Rust para `x86_64-pc-windows-msvc`, las herramientas C++ de Visual Studio y Windows SDK instalados, ejecutar desde la raíz.

```powershell
cargo run --locked --bin sandbox
```

La ventana se llama **Game PlusD**. Su área cliente inicial es de 1280 × 720 unidades lógicas. Para la prueba de ventana, abrirla, cambiar su tamaño, minimizarla, restaurarla y cerrarla. Confirmar que el proceso termina correctamente. El primer cuadro de wgpu corresponde al siguiente carril.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

# CPU-PACK-01 — Rust vs NASM AVX2 (2026-12-30)
Dueño: crates/plusd-cpu-kernels/src/pack.rs, ffi.rs y pack_win64.asm (aislamiento posterior, contrato identico). Consume 10 f32 por vertice, UV opcional 3 f32; entrega 17 f32 con 4 ceros reservados y UV por defecto -1,-1,0. Existe para medir y reducir preparacion de geometria CPU sin cambiar shader ni driver.

Kernel NASM Win64 utiliza solo registros volatiles y cargas/almacenamientos exactos no alineados; no lee fuera. Build optativo: cargo build --release --locked --offline --no-default-features --features vulkan-nasm --bin plusd-vulkan. Si no es Windows x64 MSVC, NASM/lib faltan o CPU no tiene AVX2, conserva Rust. PLUSD_CPU_PACK=rust (default), nasm, reuse-rust, reuse-nasm. Reutilizacion temporal por hilo hasta 8 MiB CPU de payload (no VRAM); meshes no retienen scratch. Auditoria PLUSD_CPU_PACK_AUDIT=1. No activar default hasta mas escenas/CPUs.

## Evidencia
NASM 3.02, Rust 1.99.1, Ryzen 5600X. 18 casos frontera con canarios y pruebas bit a bit por UV, cinco tamaños, 8 rondas alternadas, target-cpu native/x86-64; incluye comparacion con Rust optimizado y spare capacity. Kernel con buffer preasignado Rust ya es competitivo: no generalizar ventaja a copias/mallas grandes. La diferencia mas fuerte surge de evitar asignacion repetida. En Vulkan real (24 paneles de 32400 vertices ASH2 por recorrido, 8 recorridos de 360 cuadros, dos por modo) medianas repetidas por malla:
- Rust original 535.725 us.
- NASM con nuevo vector 302.150 us.
- Rust reutilizando 124.925 us.
- NASM reutilizando 110.150 us.
Reduccion 79.44% frente al original, 11.83% frente a Rust reutilizado; no equivale a FPS. Preparacion p95 global del banco: Rust 3.180/3.272 ms, NASM reuse 2.700/2.719; pacing cap60 ~58–59 FPS, no se afirma mejora global. IDs y posiciones de 24 activaciones coincidentes, maximo RGB8 1 en Rust/NASM y Rust/reuse-NASM, tambien 1 en control Rust/Rust clima claro. Bytes del kernel iguales bit a bit.

Standalone: tools/validation/cpu-pack/run.ps1. Evidencia No incluye/CPU-Pack-02/native.csv SHA256 15718788050DA35C9F5B2CFD6163C49FD85A0ABA98886127484C326754071A68; x86-64.csv DD3E21A87DD85AA015BC74816EB2C73AA78E9FA56370DFEA648BDD492C5E8A3E.
Runtime: tools/validation/cpu-pack/runtime.py; No incluye/CPU-Pack-03/Runtime/results.json SHA256 1AC4AEE700037024C8D566B5D4F4153AE1D168060D3DF2D0B09E24F1169F378F, summary.json DA670D3350E0BF9B4A1E1311C5BA773928C63A99CC03131B8023C18F9F85C225.
Backend feature CPU-NASM 81 tests +179 app, Clippy estricto default/feature. Ruta default Rust preservada; variante NASM validada como candidato optativo de CPU, no un beneficio general de ASM.
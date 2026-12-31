# MASTER CPU P01 - perfil y control de admisión

31/12/2026. Implementación piloto CPU, sin activación en el runtime.
Autor del motor: Eddi Andreé Salazar Matos. Laboratorio MASTER-CPU-01.

**Consume:** topología visible al proceso, objetivo de presentación, RAM
disponible/privada, presupuesto y uso por heap, ventanas de tiempos y causa.
**Entrega:** perfil CPU, máximo e inicio de trabajadores, cuota de tiempo
opcional, margen de memoria y decisión de admisión.
**Dueño:** composición del host (src/master_cpu), diagnóstico
src/bin/plusd-master-profile.rs. No crate/dependencia/unsafe adicional.
**Por qué:** no saturar render/audio/entrada ni confundir RAM con VRAM.
**Salida:** pruebas puras y diagnóstico. La conexión del pool y la captura
real p95/p99 siguen abiertos; no modifica el tick crítico, GPU ni GameLogic.

- CPU: reserva dos lógicos fuera del pool, limita al número físico conocido.
  La afinidad limitada, topología desconocida o híbrida impide escalar a
  Entusiasta o Laboratorio automáticamente. 1–2 lógicos: cero workers.
- RAM: techo privado 2/4/8/12 GiB según capacidad; tolera memoria reservada
  (umbrales visibles 7/15/31/63 GiB), reserva 1 GiB libre al sistema,
  nunca amplía sin disponibilidad y memoria privada medidas.
- GPU: margen incremental por heap, 70/75/80% del presupuesto dinámico
  menos uso declarado. No usa VRAM nominal como presupuesto. Sin datos
  completos no amplía. UMA debe debitar el mismo margen de RAM; los
  márgenes no son reservas y el futuro consumidor debe contabilizarlos juntos.
- Adaptación: dos ventanas CPU >90% del plazo reducen un worker; tres
  ventanas verificadas <70% recuperan uno, sin superar perfil. GPU limitada
  no penaliza CPU. Presión de memoria detiene admisión opcional inmediata;
  tres ventanas con margen comprobado restablecen la cuota. Datos faltantes
  conservan estado. La cuota se escala por objetivo de Hz, no FPS instantáneo.

## Prueba reproducible CPU (sin ventana ni carga de juego)

Desde la raíz, compilar el binario de diagnóstico directamente:
```powershell
rustc --edition 2024 --test src/bin/plusd-master-profile.rs -D warnings -o "$env:TEMP/plusd-master-profile-tests.exe"
& "$env:TEMP/plusd-master-profile-tests.exe"
clippy-driver --edition 2024 --test src/bin/plusd-master-profile.rs -D warnings -o "$env:TEMP/plusd-master-profile-clippy.exe"
rustc --edition 2024 src/bin/plusd-master-profile.rs -D warnings -o "$env:TEMP/plusd-master-profile.exe"
& "$env:TEMP/plusd-master-profile.exe" 6 16309 6161 481 discrete 12288 - - standard 60 --exercise
```
Resultado: 26 pruebas OK (incluye 49.923 combinaciones de topología/solicitud),
Clippy OK. En Ryzen 5600X, 12 lógicos disponibles detectados; topología
física explícita de 6, datos RAM redondeados del examen P02.1 (no actuales):
Standard, 4 iniciales/6 máximo, 2 ms opcionales a 60 Hz; RAM techo 4096 MiB y
margen calculado 3615 MiB; sin presupuesto Vulkan vigente, expansión GPU 0.
Ejercicio sintético CPU alta 2 ventanas: 4→3 workers / 2→1,5 ms;
presión: 0; recuperación tras tres ventanas: 3. No es benchmark de FPS.
P02 debe aportar fuentes nativas de topología, heaps y temporización
frescas; E02 debe consumir admisión sin crear pools redundantes.

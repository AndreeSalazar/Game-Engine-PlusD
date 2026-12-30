# L06 — pre-residencia Vulkan selectiva (2026-12-30)

Hipotesis: separar el coste de preparar/subir una malla de su activacion visual. El renderer sigue siendo el propietario de recursos Vulkan. No se elimina la transferencia necesaria, se adelanta cuando hay holgura.

Opt-in: PLUSD_STREAM_ASYNC=1 y PLUSD_LOADING_GPU_STAGE=1. Solo mallas estaticas AUTHORED/EMISSIVE de cruce previsto; excluye clips ambientales, superficies voxel y grupos CINE. Un upload oculto por invocacion de streaming si no hay upload obligatorio. Maximo 2 entradas ocultas, 16 MiB de payload estimado y 8 MiB por malla. La residencia activa usa el mismo umbral y activa visibilidad sin nueva malla. La expulsion sigue el carril de retiro/fence de Vulkan; presupuesto es payload, no VRAM fisica/heap ni memoria retirada. Si falla una pre-residencia, se desactiva esta especulacion y se conserva el camino normal. No cambia default.

## Evidencia
Banco de 10 ASH2 con ruta fija, RTX 3060, A/B/B/A. A = precarga CPU, B = precarga CPU+pre-residencia; 360 cuadros cada uno. Doce de doce cruces B se activaron en identica posicion a A, sin upload en ese cruce; activacion 0–1 us; coste anticipado 2.35–2.92 ms. Pico payload oculto 5,944,368 B (5.67 MiB), CPU staging estimado 18,983,816 B. P95 A 17.206/17.211, B 17.204/17.227 ms; no hay mejora FPS demostrada. Maximo A 33.488/17.491, B 17.475/18.156: variacion de sistema.

Primer par con lluvia no fue RGB identico (max hasta 183); no atribuir sin control. Segundo banco con cielo claro, agua fuera y A/A: cuadro 140 con dos ocultas y ninguna activa, cuadro 360 con seis activadas. Comparacion A/B y A/A maximo 1 nivel RGB8 en cada canal y cuadro; A/B media absoluta 0.000401 y 0.001178 niveles por canal. No se afirma identidad bit a bit. El control A/A tambien difiere hasta 1. No se detecto que una malla aparezca antes del umbral en esta escena.

- Rendimiento: No incluye/Loading-03/AB/results.json SHA256 A335BDD82CB9C87EFC156B8A118FC4688128FD7C4BA7B619695351DE4206CF4E.
- Imagen: No incluye/Loading-03/Visibility/gate.json SHA256 77F8076059DEA9FACDAF78F07E42522C02299E22C2C436019CF4A294B487D784.
- Ocho pruebas de politica y 178 de app; Clippy estricto.
- L06 piloto aprobado con tolerancia max1 en cielo claro. L07 pendiente: consultar presupuesto real por heap, degradar/expulsar y validar reversa, reingreso, fences reales, hardware de 2 GB. Rutas CINE/clima complejo y EXTREME LOAD pendientes. No promocionar por defecto.
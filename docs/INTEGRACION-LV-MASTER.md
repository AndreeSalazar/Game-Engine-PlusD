# Integración LV + Astra en master (29 diciembre 2026)
**Dirección:** Eddi Andreé Salazar Matos. Autorización de integrar los dos
worktrees; no equivale a autorizar los presets experimentales por defecto.

- Control GI-Control-d690fbf: d690fbf ya es ancestro de master; conserva su modificación local de Muro.baked.json y no se arrastra ese archivo.
- GI-Adaptativo-01: lab/gi-cine-01, 49926fe, 48 hitos. Se conserva toda su historia mediante merge, no copiar por encima de master.
- Master anterior cd382ad contiene la base Astra, su documentación y las leyes/consolidación. 28 conflictos de documentación resueltos conservando el contenido actualizado de master y aclarando que los modos experimentales ya tienen código disponible.
- No se modificaron los crates WGPU ni sus shaders ni Cargo.lock. Se corrigió formato de frame_pacing.rs y una línea final vacía GLSL.
- La copia limpia reveló dos fallos previos no detectados en los worktrees locales: Git convertía Muro.baked.json de LF a CRLF (única diferencia era un byte; blob original intacto). Regla .gitattributes específica conserva LF. La prueba de ruta Nieves exigía LocalModels.json/GLB Fab no distribuidos; ahora siempre prueba el contenido incluido y adicionalmente la variante Fab si el usuario la ha instalado. No se añaden ni copian assets Fab.
- El código de laboratorio se incluye como experimental; PLUSD_VECTOR_LANTERN sin opción da 0, PLUSD_HISTORY_ALIAS sin opción no activa alias, máscaras/VRAM local y rutas de GI siguen opt-in. Las estructuras comunes y filtros conservadores forman parte del código integrado. La presentación híbrida estándar y el fallback no se sustituyen por PT. Ninguna promoción global de C01-C10.

## Verificación del candidato aislado
- Estructura y cargo fmt --all --check aprobados.
- 68 pruebas del backend Vulkan y 163 del binario ASH aprobadas: 231; un microbenchmark ignorado preexistente. Dos fallos iniciales corregidos y repetidos desde la copia sin Fab.
- Clippy backend/probe y binario -D warnings, check sin preview, compilación Release aprobados.
- Validación RTX3060, S17 1280x720, 24 cuadros por toma, entrada fija y reloj de render del replay. Base: ejecutable Astra instalado anteriormente, hash conservado; integrado: Release del código fusionado, hash conservado. Comparaciones RGB base/normal y normal/LV12+alias2+máscara regional: ambas 100% exactas, máximo 0/255, ningún píxel >2; sin VUID/Validation Error registrados. No es un benchmark ni una garantía de otras escenas. El código previo del lab logró C03 local 72/72 comparaciones exactas.
- Evidencia privada en No incluye/GI-Adaptativo-01/INTEGRACION-MASTER-01. No se versionan ejecutables, capturas o logs.
- Pendiente: reproducir 1080p dinámico en escenas jugables, C03 global, C06-U y S, C07-L, portabilidad y demás puertas. No subir por defecto la calidad ni anunciar requisitos de hardware como verificados. No se ejecutó nuevamente la suite WGPU completa, cuya fuente quedó intacta.

Se mantienen los dos worktrees originales como control/historial. El commit de integración se valida antes de avanzar master por fast-forward. No se publica automáticamente.

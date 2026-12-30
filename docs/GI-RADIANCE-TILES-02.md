# GI-RADIANCE-TILES-02 — preparación compacta de puntos

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
Fecha 2026-12-29. Autor del proyecto Eddi André Salazar Matos.
Laboratorio GI-Adaptativo-01. MASTER intacto.

## Contrato
Con PLUSD_RADIANCE_HINT válido, PLUSD_RADIANCE_COMPACT=1 compacta la
máscara observada en una lista estable de IDs de tesela 4x4, uint
codificado en cuatro bytes del atlas. Un draw de seis vértices por
instancia visita solo las teselas candidatas, con bordes recortados a
la extensión. El fragment shader prepara RGB32F/alpha válido por
punto, limpias las teselas no visitadas. El receptor conserva fallback
original si el punto no está preparado. La lista solo es sugerencia;
no se usa radiancia de frames anteriores. El cache completo sigue
reservando RGBA32F (31.64 MiB payload a 1080p); es raster disperso,
NO almacenamiento físico compacto ni reducción de VRAM demostrada.
Por defecto apagado; modo1 anterior disponible para control.
No se altera el número de muestras ni la visibilidad del receptor.
S17 18,967 teselas /303,472 pixeles, 113,802 invocaciones de vértice;
Encuentro hint mixto 55,062 teselas/880,992 pixeles, 330,372 invocaciones.
Reducción de cobertura raster nominal S17 85.36%, no FPS.

## C02
Capturas reales a 1080p 24 cuadros, RTX3060, LV12, validación sin VUID.
S17 default/full/compact 100% idénticos; Multi default vs full
99.858989 max1, default vs compact99.983796 max2, full vs compact
99.844907 max2; cero pixeles >2 en todos los pares. C02 local cumple.
Máscara S17 aplicada también a Multi como prueba de fallback.

## C06-U piloto, A/full/compact/compact/full/A
Warm120 y 240 intervalos. 1080p IMMEDIATE, no FPS certificados.
| escena | A FPS (2) | full FPS (2) | compact FPS (2) |
| --- | --- | --- | --- |
| S17 | 113.02 /106.71 |106.00 /105.58|102.55/101.34|
| Encuentro |62.64/61.24|61.09/70.84|60.66/64.53|
Medias S17 109.865/105.79/101.945, Encuentro 61.94/65.965/62.595.
Encuentro con dispersión, tardíos A253, full196, compact264.
Timestamps Compose (separados; preparación incluida):
| escena | A ms media | full ms media | compact ms media |
| --- | ---: | ---: | ---: |
| S17 | 4.7487875 | 4.8234875 | 4.7541500 |
| Encuentro | 7.7859875 | 7.8067000 | 8.5125500 |
S17 compact reduce 0.0693ms frente a full, no mejora contra A.
Encuentro compact aumenta ~9.3% frente a A. Descartar promoción.
SPIR-V vert/frag validado. 57 backend +163 bin=220 pruebas,
un microbench ignorado. Clippy limpio, check no preview.
Evidencia privada GI-RADIANCE-TILES-02.

## Decisión L10
Rasterizar menos no produjo ahorro global. No seguir optimizando
la misma prelectura sin otra fuente de ahorro. El próximo criterio
es AMORTIZACIÓN TEMPORAL DE RADIANCIA: un punto conserva valor
solo con generación válida y dependencias verificadas (posición,
proyección, fuente, profundidad/material, luz, visibilidad y
mapa de sombras). Cambio invalida región o fuente y fuerza cálculo
original. Si el coste de validar supera el del cálculo, fallback.
Evaluar primero certificación de regiones o frames estáticos y
puntos de alta repetición; no asumir equivalencia por cámara quieta.
Evitar ghosting de luz tras cambio oclusión, teleport o luces.

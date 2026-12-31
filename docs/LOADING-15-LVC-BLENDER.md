# LVC V5.2 — autoría Blender, prioridad regulada y escala de 16 cadenas
31/12/2026. Autor Eddi Andreé Salazar Matos.

## Nuevas reglas
- importance opcional 0,5..2 (default 1): escala ganancia visual, no
  distancia, visibilidad, clase ni límite. El artista puede favorecer
  siluetas narrativas; no puede saltarse las reservas.
- Edad de espera: máximo +50% en 2 s, únicamente dentro de clase visible
  o predicha de promoción. No equivale a garantía absoluta de justicia
  ante un flujo infinito o presupuesto agotado.
- Democión opcional requiere demanda estable 350 ms. Promociones no se
  retrasan por esta ley. Se conserva la histéresis de error 2/1 px.
- retain_offscreen_medium opcional: conservar como máximo media calidad
  de una representación que ya está mejorada cuando deja de verse
  (p. ej. silueta relevante para sombra); nunca promueve low oculto.
- Si una promoción visible/predicha no encuentra presupuesto, relajar
  retención y espera opcional y elegir una democión admitida. No tocar
  geometría base, colisión, eventos o demás subsistemas. Es una preferencia
  de autor; no afirma comprobar la influencia física de una sombra.
- El director conserva un único carril de transición. 16 bases admitidas
  en banco, sin múltiples fades concurrentes. Prioridad obligatoria del
  Loader y vallas V3/V4 intactas.

## Autoría
Script tools/validation/lvc_blender_assets.py: Blender 5.3.1 background,
un Sentinel industrial original y una torre, seis colecciones con
niveles low/medium/high, piezas y materiales PBR authored estáticos.
Las piezas principales y su paleta son idénticas; cambia número de lados
de secciones redondas (4/12/48). Error de superficie de cilindros/óvalos
acotado por sagita del radio mayor más tolerancia; no usar esa fórmula
para un modelo arbitrario. Convierte coordenadas Z-up a Y-up con rotación
de determinante positivo. Normales transformadas por inversa transpuesta.
Export ASH2 con vértices deduplicados por atributos exactos.
- Tower: 252/476/1484 triángulos.
- Sentinel: 372/756/2484 triángulos.
- 16 instancias, 48 archivos ASH2, 667.776 B payload low total,
  487.488 B fuente low. Todas leídas por --validate-lvc real con worker,
  atributos, bounds y tamaños verificados. Taller LVC-Workshop.blend
  conservado local, no arte final del juego.

## Banco físico
RTX 3060, Vulkan 1280x720, cap60, raster Standard, suelo con plano de
agua, sombra y cámara recorriendo 65 m y girando. 480 cuadros por cap.
16 identidades comprobadas en cada cuadro; 3 capturas por perfil.
No se alteró ningún asset oficial. Presupuesto reducido es cap de
payload propuesto, no presión física del driver.

| Perfil | Pico payload | Swaps | Triángulos residentes 159/319/479 |
|---|---:|---:|---|
| 8 MiB | 1.665.024 B | 26 | 6.624/8.192/12.544 |
| 823.296 B | 820.944 B | 19 | 5.344/5.344/5.344 |

50,7% menor payload observado a costa de menos geometría detallada.
Cap sin exceder; en reducido se relaja retención/espera de cuatro
objetos (dos titanes). 45 swaps/45 retiros por fence en el campo.
Control de tres objetos V5.1, otros 480 cuadros, 8 swaps/8 retiros.
Total final 1440 cuadros físicos y 53 retiros. Control anterior a
350 ms también completó 45 swaps, por lo que no se atribuye al nuevo
dwell una reducción demostrada en número de cambios.
Pacing observado (no benchmark A/B equivalente): p95 17,227 vs
17,247 ms; CPU preparación p95 .373 vs .288 ms. Cap de 60 y captura
afectan tiempos; no certifica 60 FPS sostenidos ni ganancia de FPS.
Sombras/agua presentes en banco, no comparación píxel a píxel ni
equivalencia artística. 343 pruebas entre LVC/Loader/app/backend,
una ignorada; Clippy y estructura aprobados.

Evidencia local reproducible (SHA256 archivos):
- Field-20261231-112103-317/authoring.json:
  DE597DE7C134E6A37DBAAF8D69FA1FBC9628825F8067F4EC30CE79EC3039C95A
- Field-20261231-112103-317/validated.json:
  E7ACB19FA009283BCE31F4E5A3FA798ADB1C2931668BAE81A0AF0D636B1358BC
- FieldStable-20261231-112458-647/result.json:
  162703720446E1254FF4B40F14C650A172BBDD60CA444265C74678153FEB37C2
- FieldMultiControl-20261231-112516-291/result.json:
  8C6F3714C3A18DBA325A678BF25BAA1C5CDA6BC06358D23F702B5DC71062A903

    blender --background --factory-startup --disable-autoexec --threads 4 --python-exit-code 1 --python tools/validation/lvc_blender_assets.py -- salida-nueva
    cargo build --release --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
    target/release/plusd-vulkan.exe --validate-lvc salida-nueva
    python -B tools/validation/lvc_field.py . target/release/plusd-vulkan.exe salida-nueva resultados-nuevos

Siguiente: tamaño extremo (180 km), precisión de coordenadas/proyección,
atmósfera de escala, varios niveles de mundo; no significa que un juego
de 180 km esté certificado. Posteriormente probar terreno, colisión,
TAA/reflejos complejos, GPU de otras gamas y memoria global de MASTER.

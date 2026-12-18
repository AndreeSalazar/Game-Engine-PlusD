# Nieves en Vulkan nativo

## Dos rutas, dos ejecutables

| Ruta | Ejecutable y código dueño | Qué sabemos |
| --- | --- | --- |
| Vulkan nativo | `plusd-vulkan`, aplicación en `src/vulkan/`, recursos y comandos ash en `GPU/VULKAN/plusd-vulkan/` | Es la ruta prioritaria del lanzador. El arranque de Costa usa su propio manifiesto de sector. |
| Referencia WGPU | `sandbox`, renderer en `GPU/WGPU/plusd-render/` | El benchmark de Nieves ya ejecuta 42 saltos por modo con Vulkan como backend de WGPU. No es el mismo ejecutable que usa ash. |
| Contenido | `projects/Test 3D World/Labs/Nieves/` | Mantener la escena y sus modelos, texturas y ajustes en un solo lugar. |
| Diagnóstico | `src/benchmarks/`, lanzador en `tools/` | Contiene lógica de medición. El terreno y el portal normal conservan su código de ejecución. |
| Resultados | `target/nieves-bench/` y `No incluye/Evidencia/` | Salida generada en el primero; muestras locales conservadas en el segundo. Ninguno es necesario para compilar. |

Desde PowerShell, prueba Costa en la ruta nativa (sin feature de WGPU):

```powershell
cargo run --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan -- --costa 'projects/Costa PlusD/Assets/Paseo.scene.json'
```

## Orden de la migración

1. **Cargar Nieves sin levantar la ventana.** Reutilizar lectura de escena, geometría de terreno y GLB en CPU. Separar los datos de sector de los objetos de WGPU sólo donde el binario nativo los consuma. Prueba: los dos ejecutables obtienen el mismo conjunto de modelos y el mismo terreno para una semilla.
2. **Presentar primero el refugio.** Añadir la composición de Nieves a la app nativa, sin enchufarla al formato privado de Costa. Reutilizar los recursos y comandos del crate Vulkan; no copiar el renderer entero. Prueba: refugio, nieve, luz y marcos visibles; abrir, redimensionar, minimizar y cerrar en RTX 3060.
3. **Medir el salto completo.** Reusar la ruta y el formato de medición de Nieves. Preparar malla y decodificar GLB en segundo plano; la ruta ash es dueña de los buffers de carga, la sincronización y la vida de los recursos. Activar el sector cuando el terreno y los modelos estén listos para el cuadro de llegada. Comparar con WGPU a 1600 × 900, cinco workers, 21 ciclos por modo, invirtiendo el orden. Verificar las dos primeras visitas, los 20 regresos por sector y los huecos entre cuadros; el envío a presentación no certifica cuándo se ilumina la pantalla.
4. **Cambiar el valor predeterminado del laboratorio sólo después de la comparación.** WGPU queda como referencia de regresiones hasta que las escenas y pruebas que aún lo usan tengan reemplazo. No hay que quitarlo para compilar o arrancar el ejecutable nativo.

En la prueba base de Nieves, la carga inicial de modelos entre cuadros dejó un hueco de hasta **59 ms**, frente a unos **15 ms** en el modo residente. Cambiar de API no elimina por sí solo los ~40 ms de lectura y decodificación de GLB. El objetivo del tercer paso es quitar esa espera del hilo que dibuja, no sólo cambiar el nombre del backend.


## Comprobación local

- Windows, RTX 3060, 2026-12-18: Costa presentó 12 cuadros a 1280 × 720 con ash (Vulkan 1.4.341). El grafo de dependencias con sólo vulkan-preview incluyó ash y no incluyó WGPU.
- Tras mover los benchmarks: 21 pruebas del sandbox y el control StructureOnly con PowerShell 7 pasaron. Esta evidencia no verifica Nieves en ash; todavía se mide con sandbox.

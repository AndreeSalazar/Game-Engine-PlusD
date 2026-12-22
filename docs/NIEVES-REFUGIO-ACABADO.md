# Acabado del refugio de Nieves

En PlusD, ejecuta:

```powershell
.\tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17
```

El acabado va activo por defecto en el paseo pulido con PBR. Para volver a la
versión inmediatamente anterior, añade `--refuge-finish baseline`. No cambia
la colisión, la simulación de fracturas ni el guardado del refugio.

## Comparación por etapas

```powershell
.\tools\validation\nieves-world\nieves-refuge-finish.ps1
```

La prueba encuadra el farol, los escalones, las rocas y el abeto de primer
plano a cámara fija. Usa Vulkan con validación y clima congelado. Las etapas
acumulan cambios; cada par consecutivo aísla su aportación:

| Etapa | Qué cambia |
|---|---|
| `baseline` | Atlas de 224 texeles útiles por material, luz, abeto y salida anteriores. |
| `detail` | Dos bloques de 480×480 útiles, solo para las rocas Fab del sendero y la entrada. |
| `light` | Farol menos agresivo, baño cálido más ancho y relieve mate en nieve con luz rasante. |
| `foliage` | Solo se sustituye el abeto de primer plano; el bosque reutiliza sus modelos. |
| `final` | Exposición moderada, hombro de altas luces en luminancia y halo reservado a prácticos. |

El atlas reserva cuatro celdas contiguas por roca de primer plano y comparte
celdas de materiales sin imágenes que tienen exactamente los mismos parámetros.
El tinte de cada material sólido sigue en sus vértices. Los dos mapas siguen
siendo de 2048×2048 y usan los mismos seis niveles mip: **44 728 320 bytes**
de texeles en total, sin contar alineaciones de Vulkan. No se amplía la
resolución de toda la escena. Si faltan celdas contiguas, se vuelve al
empaquetado de 224 texeles. No se modifica ni se distribuye ningún GLB de Fab.

El farol y el relieve cambian en el render de escena antes de componer la
imagen. El ajuste final no afila la pantalla ni introduce otro pase de bloom:
usa el existente, con un aporte reducido y limitado al farol y los cristales
cálidos. No hace exposición automática y no cambia Costa ni el benchmark automatizado.

El abeto original se conserva. El nuevo `AbetoRefugioFino.glb` tiene 30 246
triángulos (28 416 en el original); las ramas delgadas se hicieron con
separación real, sin máscaras ni texturas nuevas. Para volver a generarlo:

```powershell
blender --background --factory-startup --python-exit-code 2 --python 'Construcción para blender/Python/Entornos/make-winter-station.py' -- --abeto-refugio-fino
```

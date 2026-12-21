# XENOFALL · Andén nocturno

![Portada de la prueba](Assets/UI/title.png)

Cinco drones bloquean el andén. Tienes ocho balas. Pulsa el botón izquierdo para empezar y apunta a los ojos violetas. Una cruz turquesa confirma cada baja. Disparar otra vez al mismo ojo consume munición. Tras ganar o perder, haz clic para repetir. Esc vuelve a la portada y desde allí cierra el juego.

## Arranque en Windows

[Jugar.cmd](Jugar.cmd) abre el último ejecutable de depuración compilado en el workspace. Si falta, llama al lanzador. Para recompilar con los controles del motor desde la raíz, usa `./tools/plusd.ps1 -Offline -Run -Backend ash -Xenofall`. Con las dependencias aún sin descargar, omite `-Offline`.

## Alcance de XF01

La aplicación carga la [portada](Assets/UI/title.png) y el [andén](Assets/Scenes/platform.png) desde esta carpeta. Ambos fondos de 1672 × 941 son ilustraciones originales generadas con ImageGen para este prototipo. La posición de cada ojo se define en píxeles de la segunda ilustración. Al sustituirla, revisa las coordenadas de `EYES` y las zonas de impacto.

## Dónde trabajar

| Cambio | Carpeta o archivo | Por qué |
| --- | --- | --- |
| Portada y pantallas | `Assets/UI/` | Permite retocar el menú sin cambiar las zonas de disparo. |
| Fondo del nivel | `Assets/Scenes/` | La composición determina dónde se puede acertar. |
| Diseño de modelos | [Guía de arte](Design/ARTE.md) | Fija la referencia de estilo y las pruebas antes de sustituir las ilustraciones. |
| Reglas, entrada y audio | [mod.rs](../../src/vulkan/xenofall/mod.rs) | Mantiene la partida y sus pruebas junto a la aplicación que las consume. |
| Carga de imágenes e indicadores | [art.rs](../../src/vulkan/xenofall/art.rs) | Convierte el estado de la ronda en píxeles para el visor. |

Para entender cómo intervienen los sistemas comunes, consulta el [mapa de PlusD](../../docs/ORGANIZACION.md#del-dibujo-al-juego).

La escena es fija. Rust dibuja los indicadores en CPU al cambiar de estado y genera los tonos de inicio, acierto y fallo. El visor ash presenta el resultado con Vulkan. Los drones independientes, la animación y las oleadas quedan para otra etapa.

## Verificación

Desde la raíz ejecuta `cargo test --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan xenofall`. Para reproducir victoria y derrota en el binario ya compilado, usa una consola de prueba con las siguientes variables. La reproducción comprueba la presentación y la lógica sin simular el ratón físico.

```powershell
$env:PLUSD_VK_VALIDATION = '1'
$env:PLUSD_VK_FRAMES = '16'
$env:PLUSD_VK_ENTRADA_FIJA = '1'
./target/debug/plusd-vulkan.exe --xenofall
```

En una sesión normal comprueba los cinco centros de impacto al redimensionar, minimiza y restaura, escucha los tres tonos, vuelve al título y cierra.

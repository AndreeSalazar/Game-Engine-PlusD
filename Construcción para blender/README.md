# Construcción para blender

Todo el Python público de PlusD se reúne aquí. El punto de partida para personajes es el [estudio femenino de anime semirrealista](Python/Femenina/Anime/Semirrealista/README.md). Los proyectos de juego conservan los recursos que consumen.

| Carpeta | Uso y dependencia |
| --- | --- |
| [Femenina / Anime / Semirrealista](Python/Femenina/Anime/Semirrealista/) | Cabeza adulta editable, ajustes de rasgos y revisión con cámaras fijas en Blender. |
| [Personajes](Python/Personajes/) | Importación de bases CC0, corte de cuello compartido, estudios anteriores y [guía de medición](Python/Personajes/head/README.md). |
| [Entornos](Python/Entornos/) | Muelle, edificios, estación, carta PBR, nieve y preparación de GLB con Blender. |
| [Utilidades](Python/Utilidades/) | Inventario y herramientas externas de Costa, Family Time y Houdini. Ejecutar según el README del consumidor. Algunas necesitan Pillow o el entorno de Houdini. |
| `Salidas/` | Archivos de revisión locales, excluidos de Git. |

## Qué estudiar antes de añadir dependencias

- [MPFB2](https://github.com/makehumancommunity/mpfb2) ofrece un ejemplo de generador humano para Blender. Interesa estudiar cómo separar los controles de proporción de la geometría base.
- [RetopoFlow](https://github.com/CGCookie/retopoflow) permite estudiar el trabajo de retopología sobre una superficie existente. La próxima comprobación artística es el recorrido de los bucles de párpados y boca durante una expresión.
- [VRM Add-on for Blender](https://github.com/saturday06/VRM-Addon-for-Blender/tree/main/src/io_scene_vrm/editor/mtoon1) organiza el material MToon. Sirve para distinguir los parámetros de sombreado de la forma del rostro.

Se consultaron como referencias. La prueba funciona sin estos complementos. No se incorporó código de esos repositorios. La [biblioteca de Blender Studio](../docs/Guia%20de%20Modelos%203D%20Triple%20A/Referencias/FUENTES.md) sí es necesaria para los estudios de cabeza.

## Versiones de personajes

El [plan de Python 0.1 a 1.0](Python/PLAN.md) separa pruebas técnicas, revisión artística y posibles experimentos de aprendizaje automático. La [versión 0.3](Python/Femenina/Anime/Semirrealista/README.md) conserva los siete ajustes de proporciones de 0.2 y añade una actuación facial de cuatro segundos.

## Criterio de trabajo

Comparar la misma cámara con los controles en cero y con los valores propuestos. Revisar perfil y tres cuartos antes de invertir en cabello o ropa. Guardar en Git las recetas, rutas y pruebas reproducibles. Reservar los diseños privados y las salidas de cada juego para su espacio local.

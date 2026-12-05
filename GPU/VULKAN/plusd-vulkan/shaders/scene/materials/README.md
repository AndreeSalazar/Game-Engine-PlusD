# Materiales de personaje Vulkan

Estos GLSL implementan modelos de sombreado reutilizables. Reciben valores de
material y contexto de iluminación como argumentos; no dependen de los códigos
de material de una escena, de bindings Vulkan, de `Clock`, ni de un archivo de
Mandy. Un juego nuevo puede llamar `characterMaterial(...)` con sus mapas de
color, rugosidad y parámetros, y delegar cada modelo a `shadeCharacter(...)`.

| Módulo | Material | Parámetros principales |
| --- | --- | --- |
| `personaje_piel.glsl` | Piel | rugosidad, F0 dieléctrico, difusión y envolvente de luz |
| `personaje_tela.glsl` | Tela | rugosidad, color e intensidad de la capa de fibras |
| `personaje_ojos.glsl` | Ojo | color base, rugosidad corneal y reflejo estrecho |
| `personaje_cabello.glsl` | Cabello | color, rugosidad, anisotropía y orientación de las cintas |
| `personaje_base.glsl` | Contrato común | `CharacterMaterial`, `CharacterLighting`, `CharacterShade`, GGX y perfiles base |
| `personaje_dispatch.glsl` | Despachador | selecciona el modelo ya elegido por el juego |

`terrain.frag` es el adaptador actual de Costa: convierte los IDs de ASH1
(3 tela, 4 piel, 5 ojos, 6 cabello) a perfiles y entrega ambiente, sol, luces
locales y datos de cintas. El shader independiente mantiene los IDs fuera de la
biblioteca reutilizable.

La piel conserva el canal de máscara especular que consume el pase de difusión
espacial de pantalla. La tela incorpora un término de fibras en ángulos rasantes;
el ojo combina respuesta corneal y un brillo estrecho; el cabello usa dos lóbulos
anisotrópicos filtrados con derivadas de pantalla. El cabello aún requiere
geometría de mechones/strands y simulación de guías para aportar volumen y
movimiento a escala de producción.


## Contrato y límites del corte

Los presets son valores de partida del visor, no datos medidos de un escaneo de
Mandy. El importador del juego debe suministrar color lineal, rugosidad, normales
y máscaras desde los mapas del material. Ojos realistas también requieren UV,
iris/esclerótica, normales y una córnea geométrica; cabello de producción requiere
mechones o curvas, guías animadas y mapas de cobertura. El shader de cabello de
este corte sombrea cintas existentes y no crea pelo ni dinámica.

La piel conserva un SSS de pantalla de 16 muestras, separado de la biblioteca
BRDF. Usa radios prácticos de 4 y 12 mm, rechaza cruces de profundidad y normal,
y retira primero la especularidad reconstruida. Para una escena nueva, el adaptador
debe mapear sus materiales al contrato y configurar el perfil por personaje.


## Datos actuales de Mandy

El asset ASH1 solo almacena posición, normal y color por vértice. El HOST toma
el mapa normal del GLB y lo transforma al espacio del modelo al exportar; la GPU
interpola esas normales al sombrear cada fragmento. En la extracción actual hay
15 materiales con normal map de 16, y se generan tangentes en las primitivas que
no los incluyen. Este paso aporta relieve normal a la luz y al specular sin cambiar
la animación ni el layout Vulkan. Sigue siendo detalle horneado en vértices: no
conserva UV ni permite mipmapping o lectura de mapas por píxel.

# Piloto longitudinal de sombra direccional
## Semáforo
🟢 Contrato y prueba diagnóstica del piloto optativo superados. **No** declara una solución de sombras para titanes de 180 km ni aumenta resolución de mapas. El modo normal sigue en 800 m hasta validar otras escenas y precisión.

- Consume: luz direccional cuantizada, cámara, casters y sus mismas mallas residentes; opción de proceso PLUSD_SHADOW_DEPTH_SPAN.
- Entrega: proyección ortográfica de profundidad coherente CPU/GLSL. Default 800 m (semiextensión ±400m); piloto 4096 m (semiextensión ±2048m). XY/radii, mapas 2048/2048/1024, presupuesto, spot local y culling no cambian.
- Razón: en el intervalo antiguo un caster 900 m hacia el sol, aunque alinee con el receptor, queda delante de la cámara ortográfica de luz y no puede oscurecerlo.
- Dueños: present/shadow.rs, shadow_prepare.rs, upload.rs (contrato uniforme), shaders/shadow/cascades.glsl, scene/rebote.glsl/compose.frag/scene-probe-data.glsl.
- Selección congelada al primer uso del proceso; valores distintos de 800/4096 se rechazan con fallback 800. Se publica una única vez por escena en localShadow[1].w, antigua palabra reservada y última del bloque uniforme de 16 KiB (0 = legado, 4096 = piloto); no crece ABI, no escritura per-frame. Se hace después de empacar el spot y el clima. Se mantienen todos los campos del spot, las flags de cascada y la preparación anticipada.
- Bias de sombras directas, separación PCSS y profundidad de emisores del rebote usan el mismo span; bias de emisores piloto pasa a metros (0,08/0,028), conservando literales normalizados legacy.
- El caché de sombra ya compara cámaras completas, incluyendo far; el piloto no permite cambiar span en caliente.
- Limitación: más alcance de profundidad reduce precisión D32-SFLOAT, especialmente en distancias enormes; no prueba 180 km ni un clipmap de sombra mundial. No promover modo por defecto sin verificación visual y de coste. No añadimos nuevas luces locales, sombras de fuentes gigantes ni lógica de juego.

## Puerta CPU y shaders
- tools/plusd.ps1 -Offline -Backend ash (sin Run) verifica fronteras, formato, Clippy y pruebas.
- Tests nuevos: el caster situado a 900m queda excluido del 800 y admitido en 4096; receptor en 0,5 y los offsets/XY son idénticos; validar packing y modos permitidos con la misma ABI.
- Release: cargo build --offline --release --no-default-features --features vulkan-preview --bin plusd-vulkan.
- Shader GLSL compilado por build.rs con las herramientas Vulkan SDK; estas pruebas no abren una ventana/ejecutan Vulkan físico.

## Puerta GPU: diagnóstico superado en RTX 3060
tools/validation/shadow-macro-qa.py "." "target/release/plusd-vulkan.exe" "No incluye/MacroShadow/Exam-NEW" (python).
Fixture sintético de suelo plano y panel 3×3 m a 900 m sobre eje solar, fuera de cámara principal con far=300. En frame 0 instalar, 80 mover 4m en plano de luz, 160 retirar, 240 cambiar sol/reinstalar. 320 cuadros/ruta; la captura de material 13 aísla sombra direccional. Comparar default/800 explícito, 4096 fresh/cache; invalida caché en cada evento y ROI visible. Exigir legado sin sombra del caster de alcance, piloto con sombra que se mueve y desaparece, control limpio y fresh/cache equivalentes. Si no reproduce, detener promoción, diagnosticar proyección/precisión; no inflar alcance. Duración corta (4×320 cuadros), no es resistencia.

### Evidencia del 31/12/2026
Compilación de shaders y Clippy vía tools/plusd.ps1 -Offline -Backend ash; 363 pruebas CPU, 0 fallos, 1 ignorada. Para corrección física se usó debug Vulkan: primer intento abortó en carga por desbordamiento de pila del hilo principal con span=800 (no presentó frames). Se reenlazó únicamente el binario aislado:

cargo rustc --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- -C link-arg=/STACK:8388608

PE32+ comprobado, reserva 8 MiB; no modificación global ni inferencia de rendimiento. Segundo intento Exam-20261231-1401-stack8m completó las cuatro rutas de 320 cuadros, 1280×720, 1.280 cuadros y 16 capturas, sin errores de validación detectados.

- Default vs 800 explícito: cuatro capturas bit-exact en 921.600 píxeles.
- 4096 fresh vs caché: cuatro capturas bit-exact; 948 reutilizaciones de cascada; los eventos 0/80/160/240 invalidan [0,0,0].
- Caster a 900m: 800 no oscurece ningún píxel del ROI; 4096 sí oscurece 5.632. Tras mover 4m, 2.189 píxeles respecto al suelo limpio; 7.821 píxeles cambian entre ambas posiciones.
- Retirar el caster devuelve exactamente el ROI limpio de 800 (235.200 píxeles); cambiar la luz y reinstalar produce 5.801 píxeles de diferencia frente al suelo limpio.
- Evidencia local: No incluye/MacroShadow/Exam-20261231-1401-stack8m/result.json y 16 PNG. Son capturas del canal diagnóstico de visibilidad, no del color final ni de un escenario AAA completo. No se ejecutó examen largo; no se afirma equivalencia de color frente a compilaciones previas, cobertura de titán 180km, coste de hardware ni rendimiento Release.

El siguiente paso para escalar titanes sigue siendo sombra macro/coarse específica y comprobar precisión cercana en escenas con materiales, luces y actores.

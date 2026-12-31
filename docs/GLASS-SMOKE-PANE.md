# Glass / smoke slab: composición por profundidad 0.1

Carril: Vulkan nativo, vidrio de una sola lámina vertical + SmokeTrail.
Entrada: cámara, geometría opaca, lámina válida, las 48 instancias del
humo procedural y sus luces del cuadro actual. Salida: capa transparente
premultiplicada detrás de la lámina y composición normal del humo de
primer plano. No toca GameLogic, animaciones, assets ni el shader compose.

## Contrato

- Sólo se crea una capa RGBA16F cuando se habilita el pipeline de vidrio;
  el camino sin vidrio no reserva esta imagen. La calidad estándar crea
  el pipeline de partículas perezosamente al activar SmokeTrail, por
  eso no se exige calidad pulida para reservar la capa. El
  control `PLUSD_GLASS_SMOKE_CONTROL=1` mantiene la ruta anterior. Si falla la
  creación de esta capa opcional, registrar fallback y conservar la misma
  ruta anterior, con un alias de imagen actual válido para vidrio.
- Antes de componer la swapchain, si vidrio y humo están activos, grabar
  únicamente la parte posterior del humo en HDR transparente. Blend color
  `SRC_ALPHA / ONE_MINUS_SRC_ALPHA`, alfa `ONE / ONE_MINUS_SRC_ALPHA`;
  resultado `rgb_premult, alpha`. Transición COLOR_ATTACHMENT a
  SHADER_READ_ONLY. No copiar swapchain ni HDR, no publicar la capa a la
  historia temporal. Sin humo o sin pane, no se dibuja y el descriptor
  conserva layout válido; el flag actual está apagado.
- El cristal toma esa capa por el tap que ya refracta agua/objeto y mezcla
  `smoke.rgb + scene*(1-smoke.a)` antes de Beer-Lambert y Fresnel. El bit 1
  del packet exacto de productores (up.w) acredita la capa de este cuadro;
  bit 0 sigue acreditando el reflejo planar. No hay lectura de capa vieja.
- El pase frontal de humo conserva las partículas fuera/delante del pane.
  Dentro del rectángulo, usa intersección del mismo slab, Snell y guardas
  de profundidad opaca que el vidrio. El bake extiende el plano fuera del
  rectángulo para admitir taps refractados próximos a su borde. En cruce
  frontal/posterior, dividir transmisión: `a_f=1-(1-a)^(1-back)` y
  `a_b=1-(1-a)^back`; recompuesta equivale a `a` (sin salto de opacidad).
- ABI de partículas 128 bytes garantizados por Vulkan, vec4 final exclusivo
  del humo; nieve/escombros rellenan cero, mantienen las primeras 7 vec4.
  No se aumenta el UBO de escena de 16 KiB, ni se modifican descriptores de
  composición. Binding 12 anteriormente no usado por vidrio se reserva
  para esta capa; la ruta sin capa conserva un alias válido.

## Coste y fronteras

Una imagen RGBA16F de 8 B/píxel en escenas con vidrio habilitado: 7.03 MiB de payload a 1280x720 y 15.82
MiB a 1920x1080, más metadatos/alineación de driver; un clear + hasta 48
billboards adicionales cuando el pane y humo están activos. GPU timing y
VRAM física deben medirse, no inferirse FPS. El pase queda incluido en el
intervalo de composición actual.

No es OIT general: una lámina, SmokeTrail (no lluvia/nieve/escombros),
orden procedural dentro de cada grupo, profundidad del centro de cada
billboard, tap de refracción calculado para geometría opaca (no per-particle
ray tracing), color del humo artístico acotado. No resuelve humo detrás de
múltiples láminas ni SSR completo a través de vidrio. Un reflejo visible
fuera de cámara y el humo reflejado en agua son carriles separados.

## Validación

Entorno: worktree aislado `lab/glass-smoke-01` desde master df48c92.
`cargo test --offline --locked -j 2 -p plusd-vulkan --features preview`:
97 aprobadas, 0 fallos, 1 microbenchmark CPU ignorado; build.rs compiló y
validó SPIR-V de los shaders. Tests nuevos del packet exacto, bitflags y
conservación de transmisión. Test CPU de la QA espacial de aplicación aprobado.
`cargo fmt --all` y `git diff --check` limpios.

Examen físico corto, reproducible y sin solapar otra GPU:

```powershell
cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
python tools/validation/cine-glass-qa.py target/release/plusd-vulkan.exe 'No incluye/GlassSmokeExam-01' 1280 720 --water --smoke-pane
```

252 capturas observadas (7 x 36), sync validation, pane móvil, proxies 24/60,
agua visible y planar on/off, luz/humo, cámara. Humo al frente en 8..11,
detrás en 12..15 y 24..27, ausente el resto. Comparar warm vs legacy-smoke
con `evidence.json::smoke_pane_probe`, revisar ROI del pane, fuera del pane,
frente opaco y equivalencia warm-repeat/cold. No declarar éxito físico
hasta verificar resultados/capturas; preservar la referencia antigua.
Primer intento debug `GlassSmokeExam-20261231-1404`: 36/36 cuadros, sin
VUID/sync observado; la QA rechazó falta de capa (pipeline partículas se
crea perezosamente en calidad estándar). Corregido guard por vidrio,
no por calidad. Se conserva evidencia; repetir release.

### Evidencia Release RTX 3060, 31 dic. 2026

`No incluye/GlassSmokeExam-20261231-1409/evidence.json`: 7 procesos Release
terminaron 36/36, con validación Vulkan/sync y sin VUID/SYNC-HAZARD.

| Comparación | Resultado |
|---|---:|
| Humo detrás, diferencia >2 RGB8 dentro del pane (8 frames acumulados) | 70.138 píxeles |
| Humo delante (4 frames) / sin humo / fuera del pane, diferencia >2 | 0 / 0 / 0 |
| Warm vs warm-repeat (36 frames) | 33.177.600 / 33.177.600 exactos, máx. 0 |
| Warm vs cold | 31.296.584 / 33.177.600 exactos, máx. 6 |
| Foreground opaco durante pane | 28/28 exactos |
| Diferencia fuera del rectángulo pane vs no-pane | máx. 1 RGB8, 0 >1 |
| Agua planar dentro del vidrio, proxy elegible con contribución >2 | 849/849 |

Capturas comparativas reales: `warm-legacy-smoke/frame-024.png` y
`warm/frame-024.png`; el humo posterior se desplaza con la refracción,
no sobreimprime la lámina. La pluma frontal conserva su ruta. No se
certifica OIT múltiple, movimiento arbitrario, tiempo de cuadro ni
estabilidad larga. Los nuevos asserts de QA congelan las condiciones
observadas (>2 RGB8 en detrás, cero delante/fuera/ausente, repetición
exacta, foreground y planar) y pasan sobre este archivo de evidencia.

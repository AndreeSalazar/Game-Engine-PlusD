# H5-RVS03 - prueba con senal real y admision por pase

Autor de la idea LV/RVS: Eddi Andree Salazar Matos. 2026-12-30.
VERDE auditoria reproducible GPU/CPU. ROJO RVS espacial aplicado a radiancia
secundaria estocastica. No promover.

## Fuente y alcance
Paquete previo H3-PT04-native-02/cine.bin, 1280x720, RTX 3060, SHA256 en
evidencia-H5-RVS03.json. Son guias y radiancia secundaria recuperadas
de diagnosticos de Vulkan, no un G-buffer exacto ni color final.
La identidad es proxy de difuso exacto (4 clases); no es ID de objeto.
La referencia completa se usa solo para medir error offline, no para
predecir aceptacion. GPU/CPU y A/A exactas, sin mensajes de validacion
observados. Dos despachos 0.144960/0.144928 ms, sin I/O ni carga real.

## Resultado
- 640860 receptores, 160160 anclas en receptores.
- 437487 pixeles no ancla reconstruidos; 43213 nativos no ancla por guardas.
- Error vs referencia completa (canal maximo por pixel no ancla):
  media .02036855, p95 .07540473, p99 .12716702, max .27867001.
- El criterio de variacion de nueve anclas proximas sigue dejando
  errores grandes: umbral .01 retiene 37380 pixeles, 2022 con error > .01,
  max .25904205. No garantiza calidad ni permite afirmar ahorro de FPS.
- Conclusion: la geometria coherente no prueba que la iluminacion ruidosa
  sea espacialmente suave; un muestreo compacto puede omitir un pico.

## Ley de ingenieria
Solo DirectOpaque puede ser admitido por choose_for_signal.
StochasticRadiance, Specular, Transparent, Volumetric, Ui y Unknown
permanecen nativos o usan su reconstruccion especializada. CINE conserva
su filtro dedicado. La API es optativa, no integrada al render.
La siguiente prueba debe usar color opaco directo, identidad de receptor
real, profundidad, normal y mascara; no reconstruir toda la pantalla.

## Reproducir
```powershell
$env:PLUSD_VK_VALIDATION=1
$env:VK_LAYER_VALIDATE_SYNC=1
cargo run --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- --rvs-capture-exam 1280 720 "No incluye/H3-PT04-native-02/cine.bin"
```
172 pruebas app, 15 RVS, backend 75 del hito previo sin modificaciones;
Clippy app sin errores. Master y juego oficial intactos. Sin push.

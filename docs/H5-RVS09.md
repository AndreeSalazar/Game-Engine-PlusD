# H5-RVS09 - identidad por capa y clausura del experimento

Autor de la idea LV/RVS: Eddi Andree Salazar Matos, 2026-12-30.
VERDE identidad local determinista y diagnostico GPU.
ROJO promocion de reconstruccion Lambert RVS por costo neto demostrado
en RVS06-08. Mantener raster por defecto; no simular exito.

## Identidad
31 bits: namespace de capa (11 bits, id+1) y componente local (20 bits,
menor vertice+1). Sin hash truncado y sin colision entre capas distintas.
Union de triangulos por conectividad; solo admitir componente de material
438 con normal constante, plano coherente y parametros PBR identicos.
Albedo puede variar; lo protege el consumidor. Rechazar componente no
plano, mixto, limite excedido o canal invalido. ID cero -> fuera de RVS.
Dos canales float exactos de 16 bits ocupan strandFrame.xy no usados
por material estatico 438; sin aumentar stride ni subir buffer separado.
Identidad persiste en recarga de misma capa y topologia fija; no UUID
global entre escenas reordenadas ni prueba de continuidad cuando cambia
malla/material. La prueba es espacial, no permite reusar historia obsoleta.
RVS solo se calcula en el diagnostico explicito, no en runtime oficial.

## Prueba real
RTX 3060 Vulkan 1.4.341, 1280x720, 12 cuadros por caso, siete capturas:
- Room-PBR 56/56 vertices certificados.
- Dos placas, cada una 4/4 vertices con indices locales 0..3: namespace
  3/local 1 y namespace 4/local 1, 56051 pixeles cada una, distintos.
- Placa doblada, namespace 5: 0/4 certificados, cero pixeles admitidos.
- Identity A/A exacto; native/selective 920766 de 921600 RGB8 exactos,
  delta max 1 en diagnostico. Master/candidato raster normal 921600/921600
  exactos. Sin mensajes de validacion observados.
- Backend 79, app 173, RVS 16 del hito previo: 268 aprobadas y una
  ignorada previa. Clippy app -D warnings, Release y SPIR-V aprobados.

## Decisión final RVS
Cierra experimento local H5-RVS01..09. Se conserva demostracion
y formato compacto, pero no se activa en master: reduce evaluaciones
y trafico, no supera al nativo compacto en la pasada barata ensayada.
El productor extra no sustituye una pasada completa y por tanto no
produce ganancia global. Regla: no duplicar trabajo; elegir sustitucion
solo si el banco real demuestra ganancia mediana/p95 con calidad.
Futuras integraciones de paisaje, texture/temporal, luces caras y
C06-S/C07-L se evalúan por separado; no prometer madurez de juego
a partir de una sonda. README y evidencia quedan versionados.

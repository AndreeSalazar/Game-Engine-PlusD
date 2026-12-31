# LVC V2 — Cadena de autor y preparación Loader (31/12/2026)

## Contrato nuevo (opt-in, diagnóstico inicialmente)
La capa conserva su archivo de referencia de alta calidad (legacy).
Se añaden dos alternativas explícitas; ejemplo declarativo para un prisma
de radio 15 m, altura 30 m, material opaco authored 438:

    {
      "file": "high.ashmesh",
      "material": 438,
      "bounds": [-15, -15, 15, 15],
      "lvc": {
        "version": 1,
        "low": {"file":"low.ashmesh","error_m":1.14182},
        "medium": {"file":"medium.ashmesh","error_m":0.07224},
        "bounds3":[[-15,0,-15],[15,30,15]]
      }
    }

El archivo de referencia mantiene identidad y prioridad Near. Alternativas
Deferred registradas en el grafo existente, con tamaños y reserva por
candidato; el plan no presume que las tres deban estar residentes. El
runtime anterior ignora el campo nuevo y sigue mostrando la referencia alta;
no se promete cambio visual todavía. No se modifica VOID WORLD.

- Rutas relativas al sector, canónicas dentro de él; tres archivos distintos,
  solo ASH2 authored estático y opaco. Se excluyen capas con atlas, ambient,
  irradiancia desde malla o grupo cine. Esas rutas necesitan sus propias pruebas.
- Error geométrico de cada variante declarado por autor, no negativo y monótono;
  referencia alta error 0; costes monótonos; envolvente XZ coincide con
  la capa y la envolvente 3D debe ser finita y ordenada.
- El modo normal de planificación solo inspecciona cabeceras. El examen
  explícito --validate-lvc reutiliza la cola de Cache, dos workers existentes
  del tipo Loader, reserva ash_reservation, decode real y material authored.
  Un candidato por solicitud de examen; no hay pool adicional en juego.
  Una variante con tamaño de reserva mayor a 64 MiB no se admite.
- Comprueba todos los vértices/índices/atributos del lector de escena y que
  extremos de cada eje coincidan con referencia dentro de error de autor + 1 mm.
  No demuestra distancia Hausdorff completa, textura, pivote ni silueta a cada ángulo.
  Coordenadas y pivote comunes deben ser verificados por el exportador.
- En la prueba, al terminar cada preparación se retira su payload CPU del
  staging; no se simula una subida ni se certifica la residencia GPU.

## Evidencia reproducible
    cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
    python -B tools/validation/lvc_manifest.py target/debug/plusd-vulkan.exe "No incluye/LVC/nuevo-manifest"
    cargo clippy --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- -D warnings
    cargo test --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan

Tres mallas ASH2 originales, 34/130/514 vértices, 32/128/512 triángulos.
Tres solicitudes reales al Loader, tres decodes y cotas iguales. Pico
estimado de staging 158.020 bytes, dentro de 64 MiB; no es RAM total.
Nueve casos rechazados: duplicado, escape de directorio, orden de error,
material atlas incompatible, bounds discrepantes, NaN, vértice fuera,
índice fuera de rango, material inválido. Sin declaración LVC el grafo
legacy contiene solo los dos manifiestos y la malla alta. 205 pruebas
del binario, Clippy sin warnings. V1/LVC y Loader mantienen sus 49 tests.
Evidencia: No incluye/LVC/Manifest-20261231-105228-464/result.json,
SHA256 12DEDEE67ADEB0CAA06864BB03BBB10F6A32B3157BC9A2B53C7C2FB9B7615835.
V3 pendiente: integrar el selector Controller con la cola de runtime
por identificador de variante, admisión global y sustitución residente
por fence. V4 transición visual con Vulkan; comprobar sombra/reflejo
y cambios de cámara; V5 autoría real en Blender para titanes.

V3: [piloto de sustitución residente en Vulkan](LOADING-12-LVC-VULKAN.md), una cadena, fade V4 pendiente.

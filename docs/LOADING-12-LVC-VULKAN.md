# LVC V3 — primera sustitución residente física (31/12/2026)
Autor: Eddi Andreé Salazar Matos.

## Alcance y fronteras
Piloto opt-in PLUSD_LVC=1 + PLUSD_STREAM_ASYNC=1 para una cadena
estática authored 438 de V2. Sin flags, mantiene el comportamiento original;
no modifica los assets oficiales. No es todavía el fade visual V4.

1. Base de baja calidad admitida al empezar, con fuente <=1 MiB,
   geometría <=8 MiB y margen verificado de memoria. Si falta margen o la
   base no es válida, conserva ruta legacy de alta calidad.
2. Cámara anterior real de Vulkan, profundidad proyectada cercana de las
   ocho esquinas de envolvente, altura de ventana y focal. Si la caja está
   detrás, demanda baja; si corta plano de cámara, alta conservadora.
   Todavía no usa extrapolación de Linterna para seleccionar calidad.
3. El candidato entra en el mismo Cache mediante un identificador lógico
   de staging reservado, después de schedule ordinario, con sus límites
   de bytes, slots y workers. No crea otro pool. No se inserta dicho ID
   virtual en las capas físicas ni se pasa al prefetch GPU ordinario.
4. Un candidato por vez. Si la demanda cambia durante preparación, se
   consume/descarta al terminar; sin invalidar la representación activa.
   Valida geometría, material, envolvente y coste real contra manifiesto.
5. Antes de sustituir se verifica el margen real VK_EXT_memory_budget
   (habilitado por este flag) y la misma guardia conservadora de Loader.
   LVC tiene tope de payload simultáneo 8 MiB para la cadena. No equivale
   a VRAM global ni incluye alineamiento, staging del driver y extras.
6. Present::load_world_layer_with_uv reemplaza la malla en el mismo ID
   físico solo después de crear buffers nuevos. El backend retiene los
   buffers previos según su contrato de retiro. Si falla la subida,
   conserva la base. Se constata la identidad y la liberación física
   por ownership, sin añadir una espera independiente.
7. Controller::commit_atomic solo se llama después de sustitución exitosa;
   mantiene contada la antigua hasta comprobar que salió del registro activo
   y de los retirados tras la valla. Sombra y draw consumen la misma capa.
8. La base permanece al alejarse, incluso fuera del radio legacy de streaming;
   esta garantía queda limitada a una cadena y al presupuesto del piloto.
   No cambia colisiones, GameLogic ni audio. Presión prolongada, reset,
   varias cadenas, movimiento continuo visual y adaptación a otras GPUs
   necesitan una puerta propia. Una capa no debe monopolizar la RAM
   opcional del Loader mientras espera margen de GPU.

## Banco físico RTX 3060
tools/validation/lvc_vulkan.py genera un proyecto original independiente,
prismas ASH2 de radio 15 m. 240 cuadros, 1280x720, Standard, cap60,
cámara a 1.000 / 120 / 20 / 1.000 m, sin pausa, cuatro PNG.
QA inspecciona número de índices residente **en cada cuadro**.
Se cambiarían los buffers incluso con saltos instantáneos de cámara.

| Cuadro | Tier | Triángulos | Índices |
|---:|---|---:|---:|
| 59 | Low | 32 | 96 |
| 119 | Medium | 128 | 384 |
| 179 | High | 512 | 1536 |
| 239 | Low | 32 | 96 |

Tres sustituciones y tres retiros reales en epochs 62, 122, 182. En
cada caso defer registró epoch pendiente (completed n-1); release registró
completed n después de frame_wait. 737 filas de traza; ningún VUID/error
detectado en log. Payload simultáneo max 51.472 B, reserva staging peak
158.020 B. Capturas muestran que el objeto permanece representado en todas
las calidades; no son prueba de ausencia de popping ni de transición suave.
No se mide FPS. Debug reprodujo stack overflow anterior al primer cuadro;
Release inicialmente rechazó margen desconocido. Se habilitó extensión
de presupuesto en modo LVC y la repetición Release salió 0. No atribuir
el stack overflow al nuevo sistema sin diagnóstico diferencial.
Evidencia No incluye/LVC/VulkanRelease-20261231-105913-871/result.json,
SHA256 F701AE5A14CEEA7C35281030B3E5D122FBD9B66325EB871D789F0B41217122FA.

    cargo build --release --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
    python -B tools/validation/lvc_vulkan.py . target/release/plusd-vulkan.exe "No incluye/LVC/nuevo-vulkan"
    cargo test --locked --offline -p plusd-lvc -p plusd-loading
    cargo test --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
    cargo test --locked --offline -p plusd-vulkan --features preview

338 pruebas (12 LVC, 38 Loader, 205 app, 83 backend; una ignorada).
Clippy de LVC y binario sin warnings, estructura aprobada.
V4: sustituir el cambio atómico por composición gradual y complementaria
de 200 ms compatible con cobertura, profundidad, sombras, reflejos y TAA.
Certificar visualmente y no promover hasta cumplir el presupuesto. V5:
autoría de assets complejos reales, varios LVC con admisión global y estrés.

V4: [fundido físico verificado](LOADING-13-LVC-FADE.md) de una cadena opaca.

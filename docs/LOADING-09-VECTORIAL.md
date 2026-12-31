# Loader + Linterna Vectorial L08.V1 - prioridad de lo dominante

31/12/2026. Autor: Eddi Andreé Salazar Matos.
Dirección del usuario: primero lo visualmente dominante y relevante, después
calidades media/baja y detalles que menos se notan; detrás de cámara no
llenar recursos sin necesidad y anticipar el siguiente giro.
Piloto **real de admisión de geometría opcional**; no es integración completa
de LOD artístico ni cambia la física. Default previo intacto.

## Contrato
Consume pista de la cámara anterior registrada por Vulkan (basis/focal/aspect),
posición actual, predicción de corredor existente, radio y AABB XZ de capa;
entrega prioridad visual y LOD deseado/propuesto. Dueño:
plusd-loading/src/visual_priority.rs, coast/streaming.rs,
coast/stream_runtime.rs, Present::previous_scene_view (CPU-only, reutiliza
FrameHistory, no readback ni consulta GPU).
Se activa explícitamente PLUSD_STREAM_ASYNC=1 y PLUSD_LOADING_VECTORIAL=1.
No se toca session.rs ni el carril de animación.

1. Prioridad absoluta: cruces actuales y previstos mantienen Rank original,
   incluso detrás del jugador. Colisiones, audio, estado, lógica y geometría
   obligatoria siguen independientes del campo visual.
2. Frente: prioridad alta si radio cercano <=24m o extensión angular relativa
   >=0,30 (titán lejano y dominante); media <=64m o extensión >=0,08;
   baja para visual pequeña y lejana. No es área de pantalla exacta:
   círculo conservador XZ, frustum horizontal aproximado por focal/aspect.
3. Giro futuro: dirección anterior y reciente, extrapolación 0,25s acotada
   a 60°, discontinuidad >90° no extrapola. Preparación propuesta separada
   del nivel visible. Lateral/cercano detrás <=96m: proxy bajo propuesto.
4. Detrás lejano, fuera de rumbo previsto y **solamente especulativo**:
   diferir lectura hasta que cambie vista/ruta. No marcar failure ni borrar
   identidad; no evacuar residentes por giro. Si falta pista al arrancar,
   esperar una sola oportunidad opcional y volver a orden legacy; al salto
   >8m rechazar pista vieja. Carga obligatoria nunca espera esa oportunidad.
5. Orden de candidatos especulativos: VisibleHigh/Medium/Low,
   PredictedHigh/Medium/Low, Peripheral, Deferred. El orden de deadlines
   obligatorios prevalece. Dos workers existentes, reservas y fences
   intactos. No crear otro pool ni calcular orientación por objeto
   múltiples veces dentro de sort.
6. Las salidas now/prepare alto/medio/bajo son contratos de calidad.
   El runtime actual aún solo dispone de ASH de una calidad por capa;
   aplica prioridad/diferimiento, **no afirma construir variantes LOD**.
   El futuro motor debe admitir cadenas de LOD de autor (malla/textura/mips),
   mantener coarse residentes, promoción por deadline, histéresis de
   democión, relevancia de reflejos/sombras y fallback si no hay alta.

## Examen físico Vulkan Release A/B
RTX 3060, Ryzen 5600X, Raster Standard, 1280x720; mismas entradas y binario
por carrera. No se comparan FPS porque otro trabajo de escritorio puede
variar carga. Fixture privado aislado, sin modificar assets oficiales:
cuatro paneles ASH2, dos atrás y dos delante, con AABB y vértices reales
movidos en la copia de prueba, 120 cuadros fijos sin cruces obligatorios.

| Perfil | Solicitudes, en orden | pico reserva CPU (bytes) |
|---|---|---:|
| A sin Linterna | 0,1 detrás; 2,3 delante | 18.983.816 |
| B con Linterna | 2,3 delante; detrás diferido | 14.076.248 |

50% menos solicitudes de precarga en este banco, reserva estimada
18,10 -> 13,42 MiB (~25,85% menor). No es ahorro de RAM total o
reducción garantizada en campaña. 238 observaciones repetidas de defer,
no 238 assets; no hay activaciones obligatorias descartadas.

Control de regresión: corredor de 28 capas, 24 cruces y 19 coincidentes,
360 cuadros cap60. A empieza por las cuatro especulativas traseras;
B adelanta los sectores 4,10,11... al frente y deja 0..3 al final.
Ambos conservaron **19/19** activaciones simultáneas con cero us de
preparación/subida en el plazo, las 24 posiciones exactas iguales y
28 solicitudes totales. No se borró geometría ni se movió un deadline.
El control de giro/retroceso y cruce detrás también tiene tests CPU
con dos archivos reales de fixture; falta sesión interactiva de giro
y variantes LOD, sombras/reflejos integrados.

Evidencia: No incluye/LoaderVectorial/20261231-103908-341/results.json,
SHA DA240EC11180B1C8A42612430805702256AEF956F5CC1A3108591A14F2B55AC1.
4 carreras Release, exit0 y entrada inalterada por hashes.
38/38 Loader, 83/84 backend (1 ignorada), 47/47 host lib y 205/205 binario,
Clippy estricto y estructura correcta. Sin activar el runtime oficial.

Reproducir:
```powershell
cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan --release -j 2
python tools/validation/loading_vectorial.py . target/release/plusd-vulkan.exe <fixture-corredor-28> '<directorio-nuevo>'
```

Siguiente: encadenar calidad de assets por tipo/LOD, máximo payload
admitido y estado preparado/residente/fence, integrar frustum actual
del host cuando esté libre su carril, escena con giro de 180° y titanes
dominantes. No sustituir assets críticos ni cargar variantes de máxima
calidad por el simple hecho de tener VRAM libre.

Continuación: [LVC 0.1](LOADING-10-LVC.md), contrato y banco de representaciones con coste tipado. Integración visual pendiente.

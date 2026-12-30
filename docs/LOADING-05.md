# L10 piloto de rafaga: plazos agrupados (2026-12-30)

Ley: los sectores con plazos realmente coincidentes forman un grupo. Si al menos cinco cruces previstos ocurren dentro del 10% del corredor (aprox. 200 ms en la prediccion de 2 s de Costa), se admite una ventana mayor, solo con PLUSD_LOADING_GPU_BURST=1 y los flags de pre-residencia y streaming. Limite 24 mallas/64 MiB payload oculto, 8 MiB por malla; todas las admisiones mantienen el guardian de heap real. Sin grupo, 2 mallas/16 MiB como antes. Al activar no se repite upload, conserva el mismo umbral. No se modifica el milisegundo de la simulacion ni se elimina geometria. No es limite duro de VRAM.

Banco: 28 paneles ASH2, 24 cruces, 19 exactamente simultaneos. RTX 3060, cap60, 360 cuadros. Piloto inicial sync max165.428 ms, CPU max86.343, GPU simple max75.448. A/B/B/A final GPU simple max125.935/74.395 ms y 6/19 hits, adaptable 17.291/17.561 ms, 19/19 hits, 0 us de preparacion y upload en el plazo (se adelantan). Pico oculto adaptable 65,388,048 B = 62.36 MiB; simple 5,944,368 B. Todas las posiciones de activacion (24) iguales; no se cambiaron umbrales. Ruta regular de seis cruces con flag adaptable: 5,944,368 B, seis activaciones, no sube de dos mallas. P95 adaptativo 17.220/17.237 ms. No alcanza puerta estricta global de 16.667 ms ni certifica GT1030; no afirmar FPS global. Seccion C07-L extrema piloto; falta contenido real y pruebas multihardware. 11 pruebas de politica, 178 de app, Clippy estricto.

Evidencia:
- No incluye/Loading-04/Burst/results.json SHA256 20C5CF920C2BF009A0397C7958FCDAC89C878724C2923BC409FD9735AFFE07F9.
- No incluye/Loading-05/Cohort/results.json SHA256 22AE86091379D452A2A6B6C933A46DC5A76CDD9A3B9B7FCD002E372A3E95CD42.
- No incluye/Loading-05/Cohort/regular.json SHA256 637394F8BF2FA20404B20DA1FB197B984D774C6428F87A917B252DBA7C2D3081.
- Harness tools/validation/loading_burst.py --adaptive.
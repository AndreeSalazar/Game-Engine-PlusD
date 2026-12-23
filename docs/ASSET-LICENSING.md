# Procedencia y licencia de assets

La licencia Apache 2.0 del repositorio cubre el código y la documentación originales de PlusD, salvo que un archivo indique una licencia distinta. No concede derechos sobre marcas, juegos, binarios, modelos, texturas, audio, animaciones ni datos de terceros.

El SVG original del logotipo, assets/branding/plusd-logo.svg, también se distribuye bajo Apache-2.0. La licencia cubre el archivo como obra, pero no concede derechos de marca sobre el nombre PlusD.

Para cada recurso externo que se quiera incluir, registrar antes de integrarlo:

- nombre y tipo del recurso;
- autor o titular y URL de origen;
- licencia y condiciones de redistribución;
- modificaciones y fecha de importación;
- hash del archivo de origen y ruta del recurso convertido;
- avisos de atribución que deban acompañar a la distribución.

Mantener el recurso y su aviso en una ubicación con propietario claro; no asumir que una conversión a GLB, una captura de referencia o su almacenamiento local cambia los derechos del original. Si el permiso solo cubre uso privado o inspección, no distribuirlo con PlusD ni con un juego creado con PlusD.

La inspiración en técnicas públicas de RAGE, Unreal u otros motores no traslada sus implementaciones, assets ni marcas a este repositorio. Los assets de demostración deben ser originales, de dominio público confirmado o tener una licencia compatible y documentada.

Fixture original de PlusD: tests/fixtures/rigged-two-joint.glb.
Generado por tools/fixtures/make_glb_skin_fixture.py, sin datos de
terceros, dos placas de color, dos joints y clip Bend. Licencia Apache-2.0.
SHA-256: 6f4738eb83472be383410202df9aa8a4d687ca473219c214386e089337365827.
El fixture es una prueba tecnica de deformacion, no un personaje artistico.
Fixture SSR original generado con tools/fixtures/make_glb_ssr_fixture.py:
dos planos de metal pulido/dieléctrico mate y una placa roja. Sin datos de
terceros; Apache-2.0. El GLB temporal se genera en target, no se distribuye
en el runtime. SHA-256 de la salida determinista:
9d2b5a4aca165dd2491448eef597ddbaa817ed71d803f95d8488e1cd761177a8.

Fixture original de PlusD: tests/fixtures/rigged-mixed-two-clips.glb.
Generado por tools/fixtures/make_glb_mixed_rig_fixture.py, seis vértices,
dos joints, textura tricolor generada y clips Bend and shift/Lift; sin
assets externos. Apache-2.0; SHA-256:
61498f18f4ef2a959f1d90b9d45a1f9549bdda828d583a248dce071ab890f562.

Fixture original PlusD tests/fixtures/static-rt-occluded.glb, variante
--occluded de tools/fixtures/make_glb_ssr_fixture.py: dos receptores y
dos placas de colores, sin datos externos; Apache-2.0. SHA-256:
674cb32d2e16ed9800985fad098efe02d13eced1dd94d346af0a9f6da96c7e4a.

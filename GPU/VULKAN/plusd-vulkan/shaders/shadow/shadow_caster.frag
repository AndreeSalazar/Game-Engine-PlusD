#version 450
#extension GL_ARB_separate_shader_objects : enable

// Plantilla de fragment shader de caster de sombra.
// Escribe solo profundidad (depth-only). Soporta alpha test opcional para
// caster con recorte alfa (hojas, rejas, vidrio, personajes con cabello).
//
// Push constant (offset 64, 16 B, etapa FRAGMENT):
//   vec4 params  -- x = alpha threshold (descartar si color.a < umbral)
//
// Entrada:
//   location 0: vec4 vColor  -- color del vértice (para alpha test)
//
// Reglas:
//   - En el pase de shadow-only actual (depth attachment sin color),
//     este fragment no se ejecuta; solo se usa el vertex stage.
//   - Cuando se necesite alpha test en sombra, activa la etapa fragment
//     en el pipeline de Rust y usa este shader.
//   - No escribe gl_FragDepth: el depth viene de la rasterización estándar.

layout(push_constant) uniform ShadowPush {
    mat4 lightSpace;
    vec4 params;
} shadow;

layout(location = 0) in vec4 vColor;

void main() {
    // Alpha test opcional: umbral bajo para empezar (no descarta nada válido).
    // Conectar shadow.params.x desde Rust para activar recorte de hojas/vidrio.
    if (vColor.a < 0.05) discard;
}

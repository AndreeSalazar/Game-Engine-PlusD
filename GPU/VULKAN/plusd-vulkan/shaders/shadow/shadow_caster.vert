#version 450
#extension GL_ARB_separate_shader_objects : enable

// Plantilla de caster de sombra.
// Este shader proyecta la geometría al espacio de luz para el mapa de sombras
// en cascada (CSM). No necesita texturas ni sampler: solo recibe la matriz
// luz-space en push constant y escribe gl_Position.
//
// Push constant (offset 0, 64 B, etapa VERTEX):
//   mat4 lightSpace  -- matriz vista×proyección de la luz para esta cascada
//
// Entrada de vértice (coincide con el layout de Mesh del motor):
//   location 0: vec3 position
//
// Salida:
//   gl_Position en espacio de luz (clip space de la cascada actual)
//
// Reglas de la plantilla:
//   - Un modelo nuevo se añade como caster usando este MISMO pipeline.
//     No se crea un caster_*.vert por modelo.
//   - Lo que cambia entre modelos es la malla y el umbral de alfa, no el shader.
//   - La cascada (splits, rango, matriz luz) la decide el pase en Rust, no el shader.
//   - El fragment shader dedicado vive en caster.frag (solo profundidad, alpha test opcional).
//
// Para activar este shader en el pase de sombra de Rust, usa
// Pipeline::new_shadow() (o el flavor Shadow) en lugar de reusar terrain.vert.

layout(push_constant) uniform ShadowPush {
    mat4 lightSpace;   // offset 0, 64 B
    vec4 params;       // offset 64, 16 B: x = alpha threshold, y = bias, z = depth span, w = padding
} shadow;

layout(location = 0) in vec3 position;
layout(location = 0) out vec4 vColor;

void main() {
    gl_Position = shadow.lightSpace * vec4(position, 1.0);
    vColor = vec4(1.0); // Alpha test futuro: conectar color real de la malla aquí.
}

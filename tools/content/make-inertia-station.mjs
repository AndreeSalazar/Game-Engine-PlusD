import { writeGlb } from "./write-glb.mjs";

const materials = [
    { name: "Hormigon", color: [0.38, 0.39, 0.37], roughness: 0.91 },
    { name: "Cubierta", color: [0.08, 0.10, 0.12], roughness: 0.86 },
    { name: "Chapa lacada", color: [0.11, 0.25, 0.26], roughness: 0.52 },
    { name: "Pintura de seguridad", color: [0.87, 0.42, 0.049], roughness: 0.62 },
    { name: "Marco frio", color: [0.06, 0.52, 0.63], roughness: 0.41 },
    { name: "Marco calido", color: [0.68, 0.18, 0.07], roughness: 0.41 },
    { name: "Acero", color: [0.23, 0.28, 0.32], roughness: 0.30, metallic: 0.82 },
].map(({ name, color, roughness, metallic = 0 }) => ({
    name,
    pbrMetallicRoughness: {
        baseColorFactor: [...color, 1],
        roughnessFactor: roughness,
        metallicFactor: metallic,
    },
}));
const [concrete, dark, teal, safety, cool, warm, steel] = materials.keys();
const batches = materials.map(() => ({ positions: [], normals: [], indices: [] }));
const faces = [
    { normal: [1, 0, 0], tangent: [0, 1, 0], bitangent: [0, 0, 1] },
    { normal: [-1, 0, 0], tangent: [0, -1, 0], bitangent: [0, 0, 1] },
    { normal: [0, 1, 0], tangent: [0, 0, 1], bitangent: [1, 0, 0] },
    { normal: [0, -1, 0], tangent: [0, 0, -1], bitangent: [1, 0, 0] },
    { normal: [0, 0, 1], tangent: [1, 0, 0], bitangent: [0, 1, 0] },
    { normal: [0, 0, -1], tangent: [-1, 0, 0], bitangent: [0, 1, 0] },
];

function box(material, center, size) {
    const { positions, normals, indices } = batches[material];
    for (const { normal, tangent, bitangent } of faces) {
        const first = positions.length / 3;
        for (const [u, v] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
            const vertex = center.map((coordinate, axis) =>
                coordinate + size[axis] * 0.5 *
                (normal[axis] + u * tangent[axis] + v * bitangent[axis]));
            positions.push(...vertex);
            normals.push(...normal);
        }
        indices.push(first, first + 1, first + 2, first, first + 2, first + 3);
    }
}

function frame(x, z, material) {
    for (const side of [-1, 1]) {
        box(material, [x + side * 1.35, 1.53, z], [0.24, 2.8, 0.44]);
    }
    box(material, [x, 3.05, z], [2.94, 0.24, 0.44]);
    box(dark, [x, 0.15, z], [2.94, 0.16, 0.7]);
}

// Plataforma principal, vestíbulo cubierto y acceso abierto.
box(concrete, [3, 0.06, 0], [28, 0.12, 40]);
box(dark, [0, 3.4, 16], [8, 0.32, 8]);
for (const side of [-1, 1]) {
    box(teal, [side * 3.8, 1.7, 16], [0.32, 3.2, 8]);
    box(safety, [side * 2.8, 0.13, 9], [0.12, 0.02, 5]);
}

// Patio, pantallas que separan las vistas y escalones de la galería.
box(concrete, [3, 1.12, -3], [6, 2, 3]);
box(teal, [6.7, 1.42, -10], [5, 2.6, 0.38]);
box(concrete, [3, 1.62, -19.8], [28, 3, 0.4]);
box(teal, [15.5, 1.3, -4], [3, 0.32, 24]);
box(concrete, [16.85, 1.62, -6], [0.34, 3, 27]);
for (let step = 0; step < 8; step++) {
    const height = 0.17 * (step + 1);
    box(concrete, [15.5, 0.12 + height / 2, 11.75 - step * 0.5], [3, height, 0.5]);
}
for (const z of [-14, -10, -6, -2, 2, 6]) {
    box(steel, [14.13, 0.76, z], [0.25, 1.28, 0.3]);
    box(safety, [14.13, 1.93, z], [0.12, 1.0, 0.13]);
}
box(safety, [14.13, 2.46, -4], [0.12, 0.1, 20.2]);

// Canal elevado respecto a la terraza, con dos marcos y receptor al otro lado.
box(dark, [-15, 0.09, -5], [7.6, 0.18, 12]);
for (const z of [2.6, -12.6]) {
    box(concrete, [-15, 0.24, z], [7.6, 0.48, 3.2]);
    box(safety, [-15, 0.49, z + (z > 0 ? -1.4 : 1.4)], [7.6, 0.035, 0.26]);
}
frame(-15, 3.7, cool);
frame(-15, -13.7, warm);
box(teal, [-16.7, 0.84, -12.6], [0.75, 0.72, 0.75]);
box(safety, [-16.7, 1.22, -12.6], [0.52, 0.05, 0.52]);
box(steel, [-13.4, 0.75, 2.8], [0.6, 0.54, 0.6]);
box(safety, [-13.4, 1.03, 2.8], [0.48, 0.04, 0.48]);

const bufferViews = [];
const accessors = [];
const chunks = [];
let offset = 0;
function accessor(values, type, target, bounds = {}) {
    const isIndex = target === 34963;
    const bytes = Buffer.alloc(values.length * 4);
    values.forEach((value, index) => {
        if (isIndex) bytes.writeUInt32LE(value, index * 4);
        else bytes.writeFloatLE(value, index * 4);
    });
    const bufferView = bufferViews.push({
        buffer: 0, byteOffset: offset, byteLength: bytes.length, target,
    }) - 1;
    offset += bytes.length;
    chunks.push(bytes);
    return accessors.push({
        bufferView, type, componentType: isIndex ? 5125 : 5126,
        count: values.length / (isIndex ? 1 : 3), ...bounds,
    }) - 1;
}

const primitives = batches.map(({ positions, normals, indices }, material) => {
    const min = [Infinity, Infinity, Infinity];
    const max = [-Infinity, -Infinity, -Infinity];
    positions.forEach((value, index) => {
        const axis = index % 3;
        min[axis] = Math.min(min[axis], Math.fround(value));
        max[axis] = Math.max(max[axis], Math.fround(value));
    });
    return {
        attributes: {
            POSITION: accessor(positions, "VEC3", 34962, { min, max }),
            NORMAL: accessor(normals, "VEC3", 34962),
        },
        indices: accessor(indices, "SCALAR", 34963),
        material,
    };
});
const destination = new URL(
    "../../projects/Primer Juegos de Prueba Shooter/Estacion de Inercia/Assets/Environment/Station.glb",
    import.meta.url,
);
writeGlb(destination, {
    asset: { version: "2.0", generator: "Game PlusD" },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ mesh: 0 }],
    meshes: [{ name: "Estacion de Inercia", primitives }],
    materials, bufferViews, accessors,
}, Buffer.concat(chunks));

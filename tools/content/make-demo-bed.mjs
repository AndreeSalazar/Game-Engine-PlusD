import { writeGlb } from "./write-glb.mjs";

const chunks = [];
const bufferViews = [];
const accessors = [];
const materials = [];
let offset = 0;

function floats(values, bounds = {}) {
    const bytes = Buffer.alloc(values.length * 4);
    values.forEach((value, index) => bytes.writeFloatLE(value, index * 4));
    const bufferView = bufferViews.push({
        buffer: 0, byteOffset: offset, byteLength: bytes.length, target: 34962,
    }) - 1;
    chunks.push(bytes);
    offset += bytes.length;
    return accessors.push({
        bufferView, componentType: 5126, count: values.length / 3, type: "VEC3", ...bounds,
    }) - 1;
}

function box(min, max, color) {
    const positions = [];
    const normals = [];
    const axes = [[0, 1, 2], [1, 2, 0], [2, 0, 1]];
    for (const [axis, u, v] of axes) {
        for (const side of [0, 1]) {
            const normal = [0, 0, 0];
            normal[axis] = side ? 1 : -1;
            const corners = [[0, 0], [1, 0], [1, 1], [0, 1]].map(([i, j]) => {
                const point = [];
                point[axis] = side ? max[axis] : min[axis];
                point[u] = i ? max[u] : min[u];
                point[v] = j ? max[v] : min[v];
                return point;
            });
            for (const corner of side ? [0, 1, 2, 0, 2, 3] : [0, 2, 1, 0, 3, 2]) {
                positions.push(...corners[corner]);
                normals.push(...normal);
            }
        }
    }
    const material = materials.push({
        pbrMetallicRoughness: { baseColorFactor: [...color, 1], metallicFactor: 0 },
    }) - 1;
    return { attributes: {
        POSITION: floats(positions, { min: min.map(Math.fround), max: max.map(Math.fround) }),
        NORMAL: floats(normals),
    }, material };
}

const primitives = [
    box([-0.63, 0, -0.65], [0.63, 0.15, 0.65], [0.23, 0.10, 0.038]),
    box([-0.58, 0.15, -0.59], [0.58, 0.24, 0.59], [0.12, 0.33, 0.44]),
    box([-0.39, 0.24, -0.50], [0.39, 0.31, -0.26], [0.79, 0.67, 0.49]),
];

writeGlb(new URL("../../assets/demo/bed.glb", import.meta.url), {
    asset: { version: "2.0", generator: "Game PlusD demo bed" },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ name: "Bed", mesh: 0 }],
    meshes: [{ primitives }],
    materials,
    accessors,
    bufferViews,
}, Buffer.concat(chunks));

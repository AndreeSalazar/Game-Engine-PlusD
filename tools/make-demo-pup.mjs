import { mkdirSync, writeFileSync } from "node:fs";

const document = {
    asset: { version: "2.0", generator: "Game PlusD demo asset" },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ name: "Pup", children: [] }],
    meshes: [],
    materials: [],
    animations: [],
    buffers: [],
    bufferViews: [],
    accessors: [],
};
const chunks = [];
let byteLength = 0;

function floats(values, type, bounds = {}, target) {
    const width = { SCALAR: 1, VEC3: 3, VEC4: 4 }[type];
    const bytes = Buffer.alloc(values.length * 4);
    values.forEach((value, index) => bytes.writeFloatLE(value, index * 4));
    const bufferView = document.bufferViews.push({
        buffer: 0, byteOffset: byteLength, byteLength: bytes.length, ...(target && { target }),
    }) - 1;
    chunks.push(bytes);
    byteLength += bytes.length;
    return document.accessors.push({
        bufferView, componentType: 5126, count: values.length / width, type, ...bounds,
    }) - 1;
}

function material(name, color) {
    return document.materials.push({
        name, pbrMetallicRoughness: { baseColorFactor: [...color, 1], metallicFactor: 0, roughnessFactor: 0.9 },
    }) - 1;
}

const fur = material("Russet fur", [0.52, 0.18, 0.075]);
const cream = material("Cream fur", [0.96, 0.75, 0.48]);
const dark = material("Nose and eyes", [0.035, 0.018, 0.015]);
const inner = material("Inner ears", [0.61, 0.20, 0.19]);

function ellipsoid(center, radii, materialIndex) {
    const positions = [];
    const normals = [];
    const rows = 8;
    const columns = 12;
    const point = (row, column) => {
        const theta = Math.PI * row / rows;
        const phi = 2 * Math.PI * column / columns;
        const direction = [Math.sin(theta) * Math.cos(phi), Math.cos(theta), Math.sin(theta) * Math.sin(phi)];
        return direction.map((value, axis) => center[axis] + value * radii[axis]);
    };
    function triangle(a, b, c) {
        const u = b.map((value, axis) => value - a[axis]);
        const v = c.map((value, axis) => value - a[axis]);
        const normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        const length = Math.hypot(...normal);
        if (length < 1e-8) return;
        const unit = normal.map(value => value / length);
        positions.push(...a, ...b, ...c);
        normals.push(...unit, ...unit, ...unit);
    }
    for (let row = 0; row < rows; row++) {
        for (let column = 0; column < columns; column++) {
            const a = point(row, column);
            const b = point(row, column + 1);
            const c = point(row + 1, column);
            const d = point(row + 1, column + 1);
            triangle(a, b, c);
            triangle(b, d, c);
        }
    }
    const min = [Infinity, Infinity, Infinity];
    const max = [-Infinity, -Infinity, -Infinity];
    positions.forEach((value, index) => {
        min[index % 3] = Math.min(min[index % 3], Math.fround(value));
        max[index % 3] = Math.max(max[index % 3], Math.fround(value));
    });
    return { attributes: {
        POSITION: floats(positions, "VEC3", { min, max }, 34962),
        NORMAL: floats(normals, "VEC3", {}, 34962),
    }, material: materialIndex };
}

function part(name, parent, translation, shapes) {
    const mesh = document.meshes.push({ primitives: shapes.map(shape => ellipsoid(...shape)) }) - 1;
    const node = document.nodes.push({ name, mesh, translation, children: [] }) - 1;
    document.nodes[parent].children.push(node);
    return node;
}

part("Body", 0, [0, 0.57, 0], [
    [[0, 0, 0], [0.28, 0.32, 0.53], fur],
    [[0, -0.06, 0.34], [0.22, 0.24, 0.23], cream],
]);
const head = part("Head", 0, [0, 0.90, 0.39], [
    [[0, 0, 0], [0.34, 0.30, 0.33], fur],
    [[0, -0.10, 0.25], [0.22, 0.135, 0.18], cream],
    [[0, -0.055, 0.407], [0.085, 0.053, 0.055], dark],
    ...[-1, 1].flatMap(side => [
        [[side * 0.14, 0.04, 0.29], [0.037, 0.053, 0.031], dark],
        [[side * 0.23, 0.25, -0.015], [0.117, 0.238, 0.086], fur],
        [[side * 0.23, 0.29, 0.055], [0.071, 0.145, 0.032], inner],
    ]),
]);
const tail = part("Tail", 0, [0, 0.69, -0.43], [
    [[0, 0.07, -0.24], [0.115, 0.124, 0.30], fur],
    [[0, 0.10, -0.43], [0.104, 0.102, 0.13], cream],
]);
for (const x of [-0.17, 0.17]) {
    for (const z of [-0.30, 0.31]) {
        part("Leg", 0, [x, 0.29, z], [
            [[0, 0, 0], [0.093, 0.27, 0.101], fur],
            [[0, -0.225, 0.047], [0.102, 0.066, 0.128], cream],
        ]);
    }
}

const rotation = (axis, angle) => [...axis.map(value => value * Math.sin(angle / 2)), Math.cos(angle / 2)];
function clip(name, tracks) {
    const animation = { name, samplers: [], channels: [] };
    for (const { node, path, times, values } of tracks) {
        const input = floats(times, "SCALAR", { min: [times[0]], max: [times.at(-1)] });
        const output = floats(values.flat(), path === "rotation" ? "VEC4" : "VEC3");
        const sampler = animation.samplers.push({ input, output, interpolation: "LINEAR" }) - 1;
        animation.channels.push({ sampler, target: { node, path } });
    }
    document.animations.push(animation);
}
const turn = (node, axis, times, angles) => ({
    node, path: "rotation", times, values: angles.map(angle => rotation(axis, angle)),
});
clip("Idle", [
    turn(tail, [0, 1, 0], [0, 0.35, 0.70, 1.05, 1.4], [-0.6, 0.55, -0.6, 0.55, -0.6]),
    turn(head, [0, 0, 1], [0, 0.7, 1.4], [-0.14, 0.15, -0.14]),
]);
clip("Celebrate", [
    { node: 0, path: "translation", times: [0, 0.18, 0.40, 0.64, 0.84, 1.18],
        values: [0, 0.06, 0.64, 0, 0.24, 0].map(height => [0, height, 0]) },
    turn(head, [1, 0, 0], [0, 0.24, 0.53, 0.84, 1.18], [0, -0.36, 0.28, -0.15, 0]),
    turn(tail, [0, 1, 0], [0, 0.18, 0.36, 0.54, 0.72, 0.90, 1.18], [-0.75, 0.9, -0.9, 0.9, -0.9, 0.75, -0.6]),
]);

document.buffers.push({ byteLength });
const json = Buffer.from(JSON.stringify(document));
const paddedJson = Buffer.alloc(Math.ceil(json.length / 4) * 4, 0x20);
json.copy(paddedJson);
const binary = Buffer.concat(chunks);
const header = Buffer.alloc(12);
header.write("glTF", 0);
header.writeUInt32LE(2, 4);
header.writeUInt32LE(12 + 8 + paddedJson.length + 8 + binary.length, 8);
const chunkHeader = (length, type) => {
    const data = Buffer.alloc(8);
    data.writeUInt32LE(length, 0);
    data.writeUInt32LE(type, 4);
    return data;
};
const destination = new URL("../assets/demo/", import.meta.url);
mkdirSync(destination, { recursive: true });
writeFileSync(new URL("pup.glb", destination), Buffer.concat([
    header, chunkHeader(paddedJson.length, 0x4E4F534A), paddedJson,
    chunkHeader(binary.length, 0x004E4942), binary,
]));

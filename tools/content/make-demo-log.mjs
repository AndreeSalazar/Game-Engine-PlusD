import { deflateSync } from "node:zlib";
import { writeGlb } from "./write-glb.mjs";

function pngChunk(name, bytes) {
    const body = Buffer.concat([Buffer.from(name), bytes]);
    let crc = 0xffffffff;
    for (const byte of body) {
        crc ^= byte;
        for (let bit = 0; bit < 8; bit++) {
            crc = (crc >>> 1) ^ ((crc & 1) === 0 ? 0 : 0xedb88320);
        }
    }
    const length = Buffer.alloc(4);
    length.writeUInt32BE(bytes.length);
    const checksum = Buffer.alloc(4);
    checksum.writeUInt32BE((crc ^ 0xffffffff) >>> 0);
    return Buffer.concat([length, body, checksum]);
}

function barkTexture() {
    const size = 128;
    const stride = 1 + size * 3;
    const pixels = Buffer.alloc(stride * size);
    const byte = value => Math.min(255, Math.max(0, Math.round(value)));
    for (let y = 0; y < size; y++) {
        for (let x = 0; x < size; x++) {
            const wave = Math.sin(y * 0.65 + 0.5 * Math.sin(x * 0.15));
            const grain = 19 * wave + 11 * Math.sin(y * 0.24 + x * 0.025)
                + 5 * Math.sin(x * 2.13 + y * 1.47);
            const rings = Math.hypot(x - 64, (y - 96) * 1.9);
            const ringColor = 27 * Math.cos(rings * 0.53 + 0.3 * Math.sin(y * 0.31));
            const color = y < 64
                ? [102 + grain, 62 + grain * 0.7, 37 + grain * 0.45]
                : [220 + ringColor, 169 + ringColor, 107 + ringColor * 0.7];
            const offset = y * stride + 1 + x * 3;
            color.forEach((value, channel) => { pixels[offset + channel] = byte(value); });
        }
    }
    const header = Buffer.alloc(13);
    header.writeUInt32BE(size, 0);
    header.writeUInt32BE(size, 4);
    header[8] = 8;
    header[9] = 2;
    return Buffer.concat([
        Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
        pngChunk("IHDR", header), pngChunk("IDAT", deflateSync(pixels)), pngChunk("IEND", Buffer.alloc(0)),
    ]);
}

const positions = [];
const normals = [];
const coordinates = [];
function face(vertices, surfaceNormals, uv) {
    positions.push(...vertices.flat());
    normals.push(...surfaceNormals.flat());
    coordinates.push(...uv.flat());
}

const sides = 16;
const radius = 0.26;
const left = -0.95;
const right = 0.95;
const point = (x, angle) => [x, radius * (1 + Math.cos(angle)), radius * Math.sin(angle)];
for (let index = 0; index < sides; index++) {
    const a = 2 * Math.PI * index / sides;
    const b = 2 * Math.PI * (index + 1) / sides;
    const l0 = point(left, a);
    const l1 = point(left, b);
    const r0 = point(right, a);
    const r1 = point(right, b);
    const n0 = [0, Math.cos(a), Math.sin(a)];
    const n1 = [0, Math.cos(b), Math.sin(b)];
    const v0 = 0.015 + 0.47 * index / sides;
    const v1 = 0.015 + 0.47 * (index + 1) / sides;
    face([l0, r1, r0], [n0, n1, n0], [[0, v0], [1, v1], [1, v0]]);
    face([l0, l1, r1], [n0, n1, n1], [[0, v0], [0, v1], [1, v1]]);

    const capUv = angle => [0.5 + 0.43 * Math.cos(angle), 0.75 + 0.22 * Math.sin(angle)];
    const leftNormal = [-1, 0, 0];
    const rightNormal = [1, 0, 0];
    face([[left, radius, 0], l1, l0], [leftNormal, leftNormal, leftNormal], [[0.5, 0.75], capUv(b), capUv(a)]);
    face([[right, radius, 0], r0, r1], [rightNormal, rightNormal, rightNormal], [[0.5, 0.75], capUv(a), capUv(b)]);
}

const chunks = [];
const bufferViews = [];
const accessors = [];
let offset = 0;
function bufferView(bytes, target) {
    const view = bufferViews.push({
        buffer: 0, byteOffset: offset, byteLength: bytes.length, ...(target && { target }),
    }) - 1;
    chunks.push(bytes);
    offset += bytes.length;
    return view;
}
function floats(values, type, bounds = {}) {
    const bytes = Buffer.alloc(values.length * 4);
    values.forEach((value, index) => bytes.writeFloatLE(value, index * 4));
    return accessors.push({
        bufferView: bufferView(bytes, 34962), componentType: 5126,
        count: values.length / (type === "VEC3" ? 3 : 2), type, ...bounds,
    }) - 1;
}
const min = [left, 0, -radius].map(Math.fround);
const max = [right, radius * 2, radius].map(Math.fround);
const POSITION = floats(positions, "VEC3", { min, max });
const NORMAL = floats(normals, "VEC3");
const TEXCOORD_0 = floats(coordinates, "VEC2");
const image = bufferView(barkTexture());
const document = {
    asset: { version: "2.0", generator: "Game PlusD demo log" },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ name: "Log", mesh: 0 }],
    meshes: [{ primitives: [{ attributes: { POSITION, NORMAL, TEXCOORD_0 }, material: 0 }] }],
    materials: [{ pbrMetallicRoughness: { baseColorTexture: { index: 0 }, metallicFactor: 0 } }],
    textures: [{ sampler: 0, source: 0 }],
    samplers: [{ magFilter: 9729, minFilter: 9729, wrapS: 33071, wrapT: 33071 }],
    images: [{ bufferView: image, mimeType: "image/png" }],
    accessors,
    bufferViews,
};
writeGlb(new URL("../../assets/demo/log.glb", import.meta.url), document, Buffer.concat(chunks));

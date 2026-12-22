import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { writeGlb } from "./write-glb.mjs";
import { skeletalClip } from "./unity-clip.mjs";

const project = new URL("../../projects/Family time test/", import.meta.url);
const source = new URL("Assets/Source/UnityRecovered/", project);
const destination = new URL("Assets/Imported/Characters/", project);
const container = "sharedassets0.assets";
const json = path => JSON.parse(readFileSync(new URL(path, source), "utf8"));
const structure = name => json(`Structure/${container}/${name}.json`);
const manifest = json("manifest.json");

function media(type, id) {
    const entry = manifest.records.find(record =>
        record.container === container && record.type === type && record.path_id === id);
    if (entry?.files?.length !== 1) throw Error(`Expected one media file for ${type} ${id}`);
    return new URL(entry.files[0], source);
}

const meshId = 182;
const rendererId = 1204;
const renderer = structure("SkinnedMeshRenderer")[rendererId];
function localId(pointer) {
    if (pointer.m_FileID !== 0) throw Error("Expected a reference in sharedassets0.assets");
    return pointer.m_PathID;
}
if (localId(renderer.m_Mesh) !== meshId || renderer.m_Materials.length !== 1) {
    throw Error("The recovered renderer does not match the selected mesh and material");
}
const materialId = localId(renderer.m_Materials[0]);
const material = structure("Material")[materialId];
const tex = new Map(material.m_SavedProperties.m_TexEnvs);
const albedoId = localId(tex.get("_MainTex").m_Texture);
const skin = structure("Mesh")[meshId];
const transforms = structure("Transform");
const gameObjects = structure("GameObject");
const rendererObject = localId(renderer.m_GameObject);
const meshTransform = Object.values(transforms).find(value => localId(value.m_GameObject) === rendererObject);
const meshParent = localId(meshTransform.m_Father);
const boneIds = renderer.m_Bones.map(localId);
const boneNodes = new Map();
const boneParents = new Map();
const nodes = [{ name: "Placement", children: [] }];

function bone(id) {
    if (boneNodes.has(id)) return boneNodes.get(id);
    const value = transforms[id];
    if (!value || id === 0 || id === meshParent) throw Error("Bone path does not reach the mesh root");
    const parent = localId(value.m_Father);
    const parentNode = parent === meshParent ? 0 : bone(parent);
    const { x, y, z } = value.m_LocalPosition;
    const { x: qx, y: qy, z: qz, w: qw } = value.m_LocalRotation;
    const scales = Object.values(value.m_LocalScale);
    const scale = scales.reduce((sum, component) => sum + component, 0) / 3;
    if (scale <= 0 || scales.some(component => Math.abs(component - scale) > scale * 1e-5)) {
        throw Error(`Nonuniform scale on bone ${id}`);
    }
    const index = nodes.push({
        name: gameObjects[localId(value.m_GameObject)].m_Name,
        translation: [-x, y, z], rotation: [qx, -qy, -qz, qw],
        scale: [scale, scale, scale],
        children: [],
    }) - 1;
    nodes[parentNode].children.push(index);
    boneParents.set(index, parentNode);
    boneNodes.set(id, index);
    return index;
}

const jointNodes = boneIds.map(bone);
const meshNode = nodes.push({ name: "wolf_girl", mesh: 0, skin: 0 }) - 1;
const positions = [];
const normals = [];
const uvs = [];
const indices = [];
const lines = readFileSync(media("Mesh", meshId), "utf8").split(/\r?\n/);
for (const line of lines) {
    const [kind, ...fields] = line.trim().split(/\s+/);
    if (kind === "v") positions.push(fields.map(Math.fround));
    if (kind === "vn") {
        const values = fields.map(Number);
        const length = Math.hypot(...values);
        normals.push(values.map(value => value / length));
    }
    if (kind === "vt") uvs.push([Number(fields[0]), 1 - Number(fields[1])]);
    if (kind === "f") {
        if (fields.length !== 3) throw Error("Expected triangle faces");
        for (const corner of fields) {
            const [p, t, n] = corner.split("/").map(Number);
            if (!Number.isInteger(p) || p <= 0 || p !== t || p !== n) {
                throw Error("Expected OBJ with aligned position, UV and normal indices");
            }
            indices.push(p - 1);
        }
    }
}
if (positions.length === 0 || indices.length === 0 ||
    [normals, uvs, skin.joints_per_vertex, skin.weights_per_vertex].some(data => data.length !== positions.length) ||
    skin.m_BindPose.length !== jointNodes.length ||
    indices.some(index => index >= positions.length)) {
    throw Error("Mesh attributes and recovered skin have inconsistent counts");
}

const chunks = [];
const accessors = [];
const bufferViews = [];
let offset = 0;
function bufferView(bytes, target) {
    if (offset % 4 !== 0) {
        const padding = Buffer.alloc(4 - offset % 4);
        chunks.push(padding);
        offset += padding.length;
    }
    const index = bufferViews.push({
        buffer: 0, byteOffset: offset, byteLength: bytes.length, ...(target ? { target } : {}),
    }) - 1;
    chunks.push(bytes);
    offset += bytes.length;
    return index;
}
function accessor(rows, type, { unsigned = false, target, ...bounds } = {}) {
    const values = rows.flat();
    const bytes = Buffer.alloc(values.length * (unsigned ? 2 : 4));
    values.forEach((value, index) => {
        if (!Number.isFinite(value)) throw Error(`Nonfinite ${type} attribute`);
        if (unsigned) bytes.writeUInt16LE(value, index * 2);
        else bytes.writeFloatLE(value, index * 4);
    });
    return accessors.push({
        bufferView: bufferView(bytes, target), componentType: unsigned ? 5123 : 5126,
        type, count: rows.length, ...bounds,
    }) - 1;
}

const min = [0, 1, 2].map(axis => positions.reduce((bound, value) => Math.min(bound, value[axis]), Infinity));
const max = [0, 1, 2].map(axis => positions.reduce((bound, value) => Math.max(bound, value[axis]), -Infinity));
const attributes = {
    POSITION: accessor(positions, "VEC3", { target: 34962, min, max }),
    NORMAL: accessor(normals, "VEC3", { target: 34962 }),
    TEXCOORD_0: accessor(uvs, "VEC2", { target: 34962 }),
    JOINTS_0: accessor(skin.joints_per_vertex, "VEC4", { target: 34962, unsigned: true }),
    WEIGHTS_0: accessor(skin.weights_per_vertex.map(weights => {
        const total = weights.reduce((sum, weight) => sum + weight, 0);
        if (!Number.isFinite(total) || total <= 0) throw Error("Invalid vertex weights");
        return weights.map(weight => weight / total);
    }), "VEC4", { target: 34962 }),
};
const triangles = accessor(indices, "SCALAR", { target: 34963, unsigned: true });
// Conjugate by the X reflection used for the OBJ and store in glTF column order.
const inverseBindMatrices = accessor(skin.m_BindPose.map(matrix =>
    [0, 1, 2, 3].flatMap(column => [0, 1, 2, 3].map(row =>
        matrix[`e${row}${column}`] * ((row === 0) === (column === 0) ? 1 : -1)))), "MAT4");
const image = bufferView(readFileSync(media("Texture2D", albedoId)));

const axisRotation = ([x, y, z], angle) => {
    const s = Math.sin(angle / 2);
    return [x * s, y * s, z * s, Math.cos(angle / 2)];
};
function multiply([a, b, c, d], [x, y, z, w]) {
    return [
        d * x + a * w + b * z - c * y, d * y - a * z + b * w + c * x,
        d * z + a * y - b * x + c * w, d * w - a * x - b * y - c * z,
    ];
}
function motion(name, times, tracks) {
    const inputs = new Map();
    const samplers = tracks.map(({ path, values, times: keys = times }) => {
        if (!inputs.has(keys)) {
            inputs.set(keys, accessor(keys, "SCALAR", { min: [keys[0]], max: [keys.at(-1)] }));
        }
        return {
            input: inputs.get(keys),
            output: accessor(values, path === "rotation" ? "VEC4" : "VEC3"),
            interpolation: "LINEAR",
        };
    });
    const channels = tracks.map(({ node, path }, sampler) => ({ sampler, target: { node, path } }));
    return { name, samplers, channels };
}
function turn(id, axis, angles) {
    const node = boneNodes.get(id);
    return { node, path: "rotation", values: angles.map(angle =>
        multiply(nodes[node].rotation, axisRotation(axis, angle))) };
}

const headId = 1118;
const clipId = 289;
const originalClip = structure("AnimationClip")[clipId];
if (originalClip?.m_Name !== "wolf_girl_headpats_idle") throw Error("Expected Wolf Girl's headpat clip");
const headpats = skeletalClip(originalClip, nodes, boneParents);
const animations = [
    motion("Idle", [0, 0.85, 1.7], [
        turn(headId, [0, 0, 1], [-0.09, 0.09, -0.09]),
        turn(1155, [1, 0, 0], [-0.06, 0.13, -0.06]),
    ]),
    motion("Celebrate", [0, 0.23, 0.46, 0.70, 1.02], [
        { node: 0, path: "translation", values: [0, 0.25, 0, 0.10, 0].map(y => [0, y, 0]) },
        turn(headId, [1, 0, 0], [0, -0.2, 0.11, -0.1, 0]),
    ]),
    motion("Sleep", [0, 0.85, 1.7], [
        { node: 0, path: "translation", values: [0.17, 0.182, 0.17].map(y => [0, y, 0.38]) },
        { node: 0, path: "rotation", values: [0, 1, 2].map(() => axisRotation([1, 0, 0], -Math.PI / 2)) },
    ]),
    motion("Headpats", null, headpats.tracks),
];

const glb = new URL("wolf_girl.glb", destination);
writeGlb(glb, {
    asset: { version: "2.0", generator: "PlusD wolf_girl from recovered Family Time data" },
    scene: 0,
    scenes: [{ nodes: [0, meshNode] }],
    nodes,
    meshes: [{ primitives: [{ attributes, indices: triangles, material: 0 }] }],
    skins: [{ joints: jointNodes, inverseBindMatrices, skeleton: boneNodes.get(localId(renderer.m_RootBone)) }],
    materials: [{ name: material.m_Name, pbrMetallicRoughness: {
        baseColorTexture: { index: 0 }, metallicFactor: 0, roughnessFactor: 1,
    } }],
    textures: [{ source: 0 }],
    images: [{ bufferView: image, mimeType: "image/png" }],
    animations,
    accessors,
    bufferViews,
}, Buffer.concat(chunks));
const metadata = {
    container, meshId, rendererId, materialId, albedoId,
    vertices: positions.length, triangles: indices.length / 3, joints: jointNodes.length,
    bounds: { min, max },
    animation: { authoredForPlusD: ["Idle", "Celebrate", "Sleep"], Headpats: { clipId, ...headpats.report } },
    sha256: createHash("sha256").update(readFileSync(glb)).digest("hex"),
};
writeFileSync(new URL("procedencia-wolf_girl.json", destination), JSON.stringify(metadata, null, 2) + "\n");
process.stdout.write(JSON.stringify(metadata, null, 2) + "\n");

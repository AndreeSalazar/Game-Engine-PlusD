import { crc32 } from "node:zlib";

// Unity stores the streamed scalar curves as 32-bit words. Each key holds
// the cubic coefficients in descending order, relative to its frame time.
function readStream({ data, curveCount, discreteCurveCount }) {
    if (discreteCurveCount !== 0 || !Number.isInteger(curveCount) || curveCount < 1 ||
        curveCount > data.length || data.some(word => !Number.isInteger(word) || word < 0 || word > 0xffffffff)) {
        throw Error("Expected a continuous Unity curve stream");
    }
    const curves = Array.from({ length: curveCount }, () => []);
    const buffer = Buffer.alloc(4);
    const float = word => {
        buffer.writeUInt32LE(word);
        return buffer.readFloatLE();
    };
    let previousTime = -Infinity;
    for (let index = 0; index < data.length;) {
        if (index + 2 > data.length) throw Error("Truncated Unity animation frame");
        const time = float(data[index++]);
        const count = data[index++];
        if (count > curveCount || index + count * 5 > data.length || !(time > previousTime)) {
            throw Error("Invalid Unity animation frame");
        }
        if (time === Infinity && (count !== 0 || index !== data.length)) {
            throw Error("Invalid end of Unity animation stream");
        }
        previousTime = time;
        const seen = new Set();
        for (let end = index + count * 5; index < end; index += 5) {
            const channel = data[index];
            const coefficients = data.slice(index + 1, index + 5).map(float);
            if (channel >= curveCount || seen.has(channel) || !coefficients.every(Number.isFinite)) {
                throw Error("Invalid Unity animation key");
            }
            seen.add(channel);
            // Negative-time initialization precedes the real key at t = 0.
            if (time >= 0) curves[channel].push({ time, coefficients });
        }
    }
    if (curves.some(curve => curve[0]?.time !== 0)) throw Error("Missing first Unity animation key");
    return curves;
}

function sample(curve, time) {
    const last = curve.at(-1);
    if (time >= last.time) return last.coefficients[3];
    let lo = 0, hi = curve.length - 1;
    while (hi - lo > 1) {
        const middle = (lo + hi) >>> 1;
        if (curve[middle].time <= time) lo = middle;
        else hi = middle;
    }
    const key = curve[lo];
    const [a, b, c, d] = key.coefficients;
    const t = time - key.time;
    return ((a * t + b) * t + c) * t + d;
}

export function skeletalClip(clip, nodes, parents) {
    const { m_StartTime: start, m_StopTime: stop, m_Clip: clipPointer } = clip.m_MuscleClip;
    const { m_StreamedClip: stream, m_DenseClip: dense, m_ConstantClip: constant } =
        clipPointer.data ?? clipPointer;
    const rate = clip.m_SampleRate;
    const frames = Math.round(stop * rate);
    if (start !== 0 || !Number.isFinite(stop) || !Number.isFinite(rate) ||
        rate <= 0 || frames < 1 || frames > 10_000 || Math.abs(stop * rate - frames) > 0.001 ||
        dense.m_CurveCount !== 0 ||
        dense.m_SampleArray.length !== 0 || !constant.data.every(Number.isFinite)) {
        throw Error("Unsupported Unity clip timing or curve storage");
    }
    const paths = new Map([[0, ""]]);
    const byHash = new Map();
    for (const [node, parent] of parents) {
        if (!paths.has(parent)) throw Error("Expected parent-first rig");
        const prefix = paths.get(parent);
        const path = prefix ? `${prefix}/${nodes[node].name}` : nodes[node].name;
        const hash = crc32(Buffer.from(path, "utf8"));
        if (byHash.has(hash)) throw Error(`Duplicate Unity rig path hash for ${path}`);
        paths.set(node, path);
        byHash.set(hash, node);
    }
    const curves = readStream(stream);
    const times = Array.from({ length: frames + 1 }, (_, frame) =>
        Math.fround(frame === frames ? stop : frame / rate));
    const tracks = [];
    const used = new Set();
    let offset = 0, blendShapes = 0, staticScales = 0;
    for (const binding of clip.m_ClipBindingConstant.genericBindings) {
        const first = offset;
        if (binding.typeID === 137 && binding.customType === 20 &&
            !binding.isPPtrCurve && !binding.isIntCurve && !binding.isSerializeReferenceCurve) {
            // One scalar per blend shape. PlusD's current GLB importer consumes the skeleton.
            blendShapes++;
            offset++;
            continue;
        }
        const path = ["", "translation", "rotation", "scale"][binding.attribute];
        const node = byHash.get(binding.path);
        const target = `${node}/${path}`;
        if (binding.typeID !== 4 || binding.customType !== 0 || !path || node === undefined ||
            binding.isPPtrCurve || binding.isIntCurve || binding.isSerializeReferenceCurve ||
            used.has(target)) {
            throw Error(`Unsupported or unresolved Unity animation binding ${binding.path}/${binding.attribute}`);
        }
        used.add(target);
        offset += path === "rotation" ? 4 : 3;
        if (offset > curves.length + constant.data.length) throw Error("Missing Unity curve components");
        const components = Array.from({ length: offset - first }, (_, i) => first + i);
        const animated = components.some(i => i < curves.length);
        if (path === "scale") {
            if (animated || components.some((i, axis) =>
                Math.abs(constant.data[i - curves.length] / nodes[node].scale[axis] - 1) > 1e-5)) {
                throw Error(`Clip changes the scale of ${nodes[node].name}`);
            }
            staticScales++;
            continue;
        }
        const keys = animated ? times : [0];
        const values = keys.map(time => {
            const row = components.map(i => i < curves.length ?
                sample(curves[i], time) : constant.data[i - curves.length]);
            if (!row.every(Number.isFinite)) throw Error(`Invalid sample for ${nodes[node].name}`);
            if (path === "translation") return [-row[0], row[1], row[2]];
            const length = Math.hypot(...row);
            if (length < 0.9 || length > 1.1) throw Error(`Invalid rotation for ${nodes[node].name}`);
            const [x, y, z, w] = row.map(value => value / length);
            return [x, -y, -z, w];
        });
        tracks.push({ node, path, times: keys, values });
    }
    if (offset !== curves.length + constant.data.length ||
        !tracks.some(track => track.times.length > 1)) {
        throw Error("Unity animation bindings do not match the curve stream");
    }
    return {
        tracks,
        report: {
            source: clip.m_Name, duration: stop, sampleRate: rate, samples: times.length,
            tracks: tracks.length, animatedTracks: tracks.filter(track => track.times.length > 1).length,
            staticScales, omittedBlendShapes: blendShapes,
        },
    };
}

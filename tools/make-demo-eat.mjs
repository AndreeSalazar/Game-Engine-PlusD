import { writeFileSync } from "node:fs";

const rate = 24000;
const frames = 5760;
const wav = Buffer.alloc(44 + frames * 2);
wav.write("RIFF", 0);
wav.writeUInt32LE(wav.length - 8, 4);
wav.write("WAVEfmt ", 8);
wav.writeUInt32LE(16, 16);
wav.writeUInt16LE(1, 20);
wav.writeUInt16LE(1, 22);
wav.writeUInt32LE(rate, 24);
wav.writeUInt32LE(rate * 2, 28);
wav.writeUInt16LE(2, 32);
wav.writeUInt16LE(16, 34);
wav.write("data", 36);
wav.writeUInt32LE(frames * 2, 40);

let seed = 8021;
let low = 0;
for (let frame = 0; frame < frames; frame++) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    const noise = seed / 0x80000000 - 1;
    low += (noise - low) * 0.21;
    const time = frame / rate;
    const pulse = (t) => t > 0 ? Math.min(t / 0.006, 1) * Math.exp(-t * 42) : 0;
    const envelope = (pulse(time) + 0.55 * pulse(time - 0.093)) * Math.min((0.24 - time) / 0.02, 1);
    wav.writeInt16LE(Math.round((low * 0.75 + noise * 0.20) * envelope * 23000), 44 + frame * 2);
}
writeFileSync(new URL("../assets/demo/eat.wav", import.meta.url), wav);

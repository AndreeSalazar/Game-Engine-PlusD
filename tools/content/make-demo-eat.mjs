import { writeMonoWav } from "./write-pcm16-wav.mjs";

const rate = 24000;
const frames = 5760;
const samples = new Int16Array(frames);

let seed = 8021;
let low = 0;
for (let frame = 0; frame < frames; frame++) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    const noise = seed / 0x80000000 - 1;
    low += (noise - low) * 0.21;
    const time = frame / rate;
    const pulse = (t) => t > 0 ? Math.min(t / 0.006, 1) * Math.exp(-t * 42) : 0;
    const envelope = (pulse(time) + 0.55 * pulse(time - 0.093)) * Math.min((0.24 - time) / 0.02, 1);
    samples[frame] = Math.round((low * 0.75 + noise * 0.20) * envelope * 23000);
}
writeMonoWav(new URL("../../assets/demo/eat.wav", import.meta.url), rate, samples);

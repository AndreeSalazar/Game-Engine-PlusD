import { writeMonoWav } from "./write-pcm16-wav.mjs";

const rate = 24000;
const duration = 0.22;
const samples = new Int16Array(Math.round(rate * duration));
let seed = 8321;
let low = 0;
for (let index = 0; index < samples.length; index++) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    const noise = seed / 0x80000000 - 1;
    low += (noise - low) * 0.09;
    const time = index / rate;
    const attack = Math.min(time / 0.004, 1);
    const fade = Math.min((duration - time) / 0.035, 1);
    const impact = Math.sin(time * Math.PI * 2 * 83) * Math.exp(-time * 51) * 0.25;
    const grass = (noise - low) * Math.exp(-time * 18) * 0.20;
    samples[index] = Math.round((impact + grass) * attack * fade * 23000);
}
writeMonoWav(new URL("../../assets/demo/step.wav", import.meta.url), rate, samples);

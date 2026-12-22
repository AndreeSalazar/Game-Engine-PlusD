import { mkdirSync, writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";

const size = 512;
const directory = new URL("../../projects/Test 3D World/Labs/Nieves/Assets/Materials/", import.meta.url);
mkdirSync(directory, { recursive: true });

function chunk(name, data) {
    const tag = Buffer.from(name);
    const header = Buffer.alloc(8);
    header.writeUInt32BE(data.length);
    tag.copy(header, 4);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(Buffer.concat([tag, data])));
    return Buffer.concat([header, data, crc]);
}

function png(name, pixel) {
    const width = 1 + size * 3;
    const raster = Buffer.alloc(width * size);
    for (let z = 0; z < size; z++) {
        for (let x = 0; x < size; x++) {
            const offset = z * width + x * 3 + 1;
            pixel(x, z).forEach((channel, i) => {
                raster[offset + i] = Math.round(Math.max(0, Math.min(255, channel)));
            });
        }
    }
    const header = Buffer.alloc(13);
    header.writeUInt32BE(size, 0);
    header.writeUInt32BE(size, 4);
    header[8] = 8;
    header[9] = 2;
    writeFileSync(new URL(name + ".png", directory), Buffer.concat([
        Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
        chunk("IHDR", header), chunk("IDAT", deflateSync(raster)), chunk("IEND", Buffer.alloc(0)),
    ]));
}

function hash(x, z, seed) {
    const cell = Math.imul(x + seed, 0x85ebca6b) ^ Math.imul(z + 37, 0xc2b2ae35);
    return ((Math.imul(cell ^ (cell >>> 16), 0x27d4eb2d) >>> 0) / 0xffffffff);
}

function periodicNoise(x, z, cells, seed) {
    const px = x * cells / size;
    const pz = z * cells / size;
    const ix = Math.floor(px);
    const iz = Math.floor(pz);
    const smooth = (t) => t * t * (3 - 2 * t);
    const mix = (a, b, t) => a + (b - a) * t;
    const sample = (dx, dz) => hash((ix + dx) & (cells - 1), (iz + dz) & (cells - 1), seed);
    const u = smooth(px - ix);
    return mix(mix(sample(0, 0), sample(1, 0), u),
        mix(sample(0, 1), sample(1, 1), u), smooth(pz - iz));
}

function heightTile(sample) {
    const values = new Float32Array(size * size);
    for (let z = 0; z < size; z++) {
        for (let x = 0; x < size; x++) values[z * size + x] = sample(x, z);
    }
    return (x, z) => values[(z & (size - 1)) * size + (x & (size - 1))];
}

function normal(height, x, z, strength) {
    const dx = (height(x - 1, z) - height(x + 1, z)) * strength;
    const dz = (height(x, z - 1) - height(x, z + 1)) * strength;
    const scale = 127.5 / Math.hypot(dx, dz, 1);
    return [127.5 + dx * scale, 127.5 + dz * scale, 127.5 + scale];
}

const snowHeight = heightTile((x, z) =>
    0.52 * periodicNoise(x, z, 8, 11) + 0.30 * periodicNoise(x, z, 32, 9)
    + 0.14 * periodicNoise(x, z, 128, 13) + 0.04 * hash(x, z, 27));
const rockHeight = heightTile((x, z) => {
    const coarse = periodicNoise(x, z, 8, 41);
    const warp = Math.sin(2 * Math.PI * x / size + 2 * coarse);
    const strata = Math.abs(Math.sin(2 * Math.PI * 9 * z / size + warp + coarse));
    return 0.44 * coarse + 0.22 * strata + 0.25 * periodicNoise(x, z, 32, 56)
        + 0.09 * periodicNoise(x, z, 128, 79);
});

png("SnowColor", (x, z) => {
    const value = 204 + 48 * snowHeight(x, z);
    return [value, value + 4, value + 9];
});
png("SnowNormal", (x, z) => normal(snowHeight, x, z, 3.5));
png("SnowSurface", (x, z) => {
    const height = snowHeight(x, z);
    return [213 + height * 39, 186 + height * 60, 0];
});
png("RockColor", (x, z) => {
    const value = 53 + rockHeight(x, z) * 132;
    return [value + 5, value + 8, value + 14];
});
png("RockNormal", (x, z) => normal(rockHeight, x, z, 5.8));

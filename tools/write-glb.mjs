import { mkdirSync, writeFileSync } from "node:fs";

export function writeGlb(destination, document, binary) {
    document.buffers = [{ byteLength: binary.length }];
    const json = Buffer.from(JSON.stringify(document));
    const paddedJson = Buffer.alloc(Math.ceil(json.length / 4) * 4, 0x20);
    json.copy(paddedJson);
    const paddedBinary = Buffer.alloc(Math.ceil(binary.length / 4) * 4);
    binary.copy(paddedBinary);
    const header = Buffer.alloc(12);
    header.write("glTF", 0);
    header.writeUInt32LE(2, 4);
    header.writeUInt32LE(12 + 8 + paddedJson.length + 8 + paddedBinary.length, 8);
    const chunkHeader = (length, type) => {
        const data = Buffer.alloc(8);
        data.writeUInt32LE(length, 0);
        data.writeUInt32LE(type, 4);
        return data;
    };
    mkdirSync(new URL(".", destination), { recursive: true });
    writeFileSync(destination, Buffer.concat([
        header, chunkHeader(paddedJson.length, 0x4E4F534A), paddedJson,
        chunkHeader(paddedBinary.length, 0x004E4942), paddedBinary,
    ]));
}

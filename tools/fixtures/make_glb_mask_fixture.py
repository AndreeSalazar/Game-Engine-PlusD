"""Generate a synthetic glTF MASK/OPAQUE probe; no external assets or Blender needed."""
import argparse
import json
from pathlib import Path
import struct
import zlib

def chunk(tag, payload):
    return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", zlib.crc32(tag + payload) & 0xffffffff)

def alpha_png():
    # Three alpha bands, alternating with large transparent holes.
    w = h = 96
    rows = bytearray()
    for y in range(h):
        rows.append(0)
        for x in range(w):
            a = [0, 128, 255][(x // 32)] if (y // 24) % 2 == 0 else [255, 0, 128][(x // 32)]
            rows += bytes([255, 255, 255, a])
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">2I5B", w,h,8,6,0,0,0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))

def make(path):
    data = bytearray()
    views, accessors = [], []
    def view(blob, target=None):
        while len(data) % 4: data.append(0)
        result = {"buffer":0,"byteOffset":len(data),"byteLength":len(blob)}
        if target: result["target"] = target
        data.extend(blob)
        views.append(result)
        return len(views)-1
    def accessor(values, typ, component, target, limits=False):
        fmt = "f" if component == 5126 else "H"
        flat = [v for row in values for v in (row if isinstance(row, (tuple,list)) else [row])]
        idx = view(struct.pack("<"+fmt*len(flat),*flat), target)
        item = {"bufferView":idx,"componentType":component,"count":len(values),"type":typ}
        if limits:
            item["min"] = [min(v[i] for v in values) for i in range(3)]
            item["max"] = [max(v[i] for v in values) for i in range(3)]
        accessors.append(item)
        return len(accessors)-1
    primitives = []
    def plate(left,right,bottom,top,z,material):
        coords = [(left,bottom,z),(right,bottom,z),(right,top,z),(left,top,z)]
        pos = accessor(coords,"VEC3",5126,34962,True)
        norm = accessor([(0,0,1)]*4,"VEC3",5126,34962)
        uv = accessor([(0,1),(1,1),(1,0),(0,0)],"VEC2",5126,34962)
        ind = accessor([0,1,2,0,2,3],"SCALAR",5123,34963)
        primitives.append({"attributes":{"POSITION":pos,"NORMAL":norm,"TEXCOORD_0":uv},"indices":ind,"material":material})
    # Golden backing plate makes holes visible, not just transparent to sky.
    plate(-2.65,2.65,0.12,1.92,-0.12,3)
    plate(-2.4,-0.9,0.25,1.75,0.0,0)
    plate(-0.75,0.75,0.25,1.75,0.0,1)
    plate(0.9,2.4,0.25,1.75,0.0,2)
    # A horizontal receiver beneath all cards helps inspect their cast shadows.
    coords = [(-2.7,0.0,-1.8),(-2.7,0.0,1.8),(2.7,0.0,1.8),(2.7,0.0,-1.8)]
    pos=accessor(coords,"VEC3",5126,34962,True)
    norm=accessor([(0,1,0)]*4,"VEC3",5126,34962)
    uv=accessor([(0,0),(0,1),(1,1),(1,0)],"VEC2",5126,34962)
    ind=accessor([0,1,2,0,2,3],"SCALAR",5123,34963)
    primitives.append({"attributes":{"POSITION":pos,"NORMAL":norm,"TEXCOORD_0":uv},"indices":ind,"material":4})
    image=view(alpha_png())
    def mat(name, rgb, alpha=1, masked=False, cutoff=0.5, textured=True):
        pbr={"baseColorFactor":[*rgb,alpha],"metallicFactor":0,"roughnessFactor":0.85}
        if textured: pbr["baseColorTexture"]={"index":0}
        result={"name":name,"pbrMetallicRoughness":pbr,"doubleSided":True}
        if masked: result.update(alphaMode="MASK",alphaCutoff=cutoff)
        return result
    materials=[
        mat("OPAQUE red", [0.95,0.025,0.025]),
        mat("MASK green factor1", [0.035,0.85,0.07], masked=True),
        mat("MASK blue factor0.5", [0.025,0.10,0.95], alpha=0.5, masked=True),
        mat("Backing yellow", [0.95,0.55,0.035], textured=False),
        mat("Receiver gray", [0.42,0.42,0.42], textured=False),
    ]
    while len(data)%4: data.append(0)
    doc={"asset":{"version":"2.0","generator":"PlusD synthetic alpha fixture"},"scene":0,
         "scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":primitives}],
         "materials":materials,"textures":[{"sampler":0,"source":0}],
         "images":[{"bufferView":image,"mimeType":"image/png"}],
         "samplers":[{"magFilter":9729,"minFilter":9987,"wrapS":33071,"wrapT":33071}],
         "buffers":[{"byteLength":len(data)}],"bufferViews":views,"accessors":accessors}
    j=json.dumps(doc,separators=(",",":")).encode()
    j+=b" "*((-len(j))%4)
    glb=struct.pack("<4sII",b"glTF",2,12+8+len(j)+8+len(data))
    glb+=struct.pack("<I4s",len(j),b"JSON")+j+struct.pack("<I4s",len(data),b"BIN\0")+data
    with path.open("xb") as output: output.write(glb)

if __name__ == "__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("output",type=Path)
    make(parser.parse_args().output)

"""Original connected GLB strip with mixed weights, texture, and two named clips."""
import argparse
import json
import math
from pathlib import Path
import struct
import zlib


def texture_png(masked=False):
    def chunk(tag, payload):
        return (struct.pack(">I", len(payload)) + tag + payload
                + struct.pack(">I", zlib.crc32(tag + payload) & 0xffffffff))
    width, height = 32, 96
    rows = bytearray()
    for y in range(height):
        # Texture-space top to bottom: tip orange, mixed joint blue, root green.
        rgb = (250, 125, 20) if y < 32 else (40, 90, 240) if y < 64 else (35, 230, 70)
        rows.append(0)
        alpha = 0 if masked and (y // 12) % 2 == 1 else 255
        rows.extend(bytes((*rgb, alpha)) * width)
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">2I5B", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows))
            + chunk(b"IEND", b""))


def make(path, masked=False):
    data = bytearray()
    views, accessors = [], []

    def view(blob, target=None):
        data.extend(b"\0" * ((-len(data)) % 4))
        result = {"buffer": 0, "byteOffset": len(data), "byteLength": len(blob)}
        if target is not None:
            result["target"] = target
        views.append(result)
        data.extend(blob)
        return len(views)-1

    def accessor(values, kind, component=5126, target=None, limits=False):
        flat = [v for row in values for v in (row if isinstance(row, tuple) else (row,))]
        blob = struct.pack("<" + {5126: "f", 5123: "H"}[component]*len(flat), *flat)
        result = {"bufferView": view(blob, target), "componentType": component,
                  "count": len(values), "type": kind}
        if limits:
            if kind == "SCALAR":
                result.update(min=[min(values)], max=[max(values)])
            else:
                result.update(min=[min(v[i] for v in values) for i in range(len(values[0]))],
                              max=[max(v[i] for v in values) for i in range(len(values[0]))])
        accessors.append(result)
        return len(accessors)-1

    pos = accessor([(x, y, 0.) for y in (0.,1.,2.) for x in (-.25,.25)],
                   "VEC3", target=34962, limits=True)
    normal = accessor([(0.,0.,1.)]*6, "VEC3", target=34962)
    uv = accessor([(u, 1.-y/2.) for y in (0.,1.,2.) for u in (0.,1.)], "VEC2", target=34962)
    joints = accessor([(0,1,0,0)]*6, "VEC4", 5123, 34962)
    weights = accessor([(1.,0.,0.,0.)]*2 + [(.5,.5,0.,0.)]*2 + [(0.,1.,0.,0.)]*2,
                       "VEC4", target=34962)
    indices = accessor([0,1,3,0,3,2,2,3,5,2,5,4], "SCALAR", 5123, 34963)
    primitives = [{"attributes": {"POSITION":pos,"NORMAL":normal,"TEXCOORD_0":uv,
                                  "JOINTS_0":joints,"WEIGHTS_0":weights}, "indices":indices,"material":0}]
    identity = (1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.)
    inverse = accessor([identity, (*identity[:12],0.,-1.,0.,1.)], "MAT4")
    times = accessor([0.,.5,1.], "SCALAR", limits=True)
    q = (0.,0.,math.sin(math.pi/6.),math.cos(math.pi/6.))
    rotations = accessor([(0.,0.,0.,1.), q, (0.,0.,0.,1.)], "VEC4")
    shift = accessor([(0.,1.,0.),(.5,1.,0.),(0.,1.,0.)], "VEC3")
    lift = accessor([(0.,0.,0.),(0.,.6,0.),(0.,0.,0.)], "VEC3")
    def clip(name, channels):
        return {"name":name,
                "samplers":[{"input":times,"output":output,"interpolation":"LINEAR"} for _,_,output in channels],
                "channels":[{"sampler":i,"target":{"node":node,"path":prop}} for i,(node,prop,_) in enumerate(channels)]}
    image = view(texture_png(masked))
    data.extend(b"\0"*((-len(data))%4))
    doc = {"asset":{"version":"2.0","generator":"PlusD original mixed-weight fixture"},
           "scene":0,"scenes":[{"nodes":[0,1]}],
           "nodes":[{"name":"Strip","mesh":0,"skin":0},{"name":"Root","children":[2]},
                    {"name":"Tip","translation":[0.,1.,0.]}],
           "meshes":[{"primitives":primitives}],
           "skins":[{"joints":[1,2],"skeleton":1,"inverseBindMatrices":inverse}],
           "animations":[clip("Bend and shift",[(2,"rotation",rotations),(2,"translation",shift)]),
                         clip("Lift",[(1,"translation",lift)])],
           "materials":[{"name":"Original tricolor strip","doubleSided":True,
                         "pbrMetallicRoughness":{"baseColorFactor":[1.,1.,1.,1.],"metallicFactor":.15,
                                                "roughnessFactor":.6,"baseColorTexture":{"index":0}}}],
           "textures":[{"sampler":0,"source":0}],"images":[{"bufferView":image,"mimeType":"image/png"}],
           "samplers":[{"magFilter":9729,"minFilter":9987,"wrapS":33071,"wrapT":33071}],
           "buffers":[{"byteLength":len(data)}],"bufferViews":views,"accessors":accessors}
    if masked:
        doc["materials"][0].update(alphaMode="MASK", alphaCutoff=.5)
    j=json.dumps(doc,separators=(",",":")).encode()
    j+=b" "*((-len(j))%4)
    with path.open("xb") as out:
        out.write(struct.pack("<4sII",b"glTF",2,12+8+len(j)+8+len(data)))
        out.write(struct.pack("<I4s",len(j),b"JSON")+j+struct.pack("<I4s",len(data),b"BIN\0")+data)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("output",type=Path)
    parser.add_argument("--masked",action="store_true")
    args=parser.parse_args()
    make(args.output,args.masked)

"""Original static SSR fixture: same red card above polished and matte receivers."""
import argparse
import json
from pathlib import Path
import struct


def make(path, occluded=False):
    data = bytearray()
    views, accessors, primitives = [], [], []

    def accessor(values, kind, comp=5126, limits=False):
        flat = [v for row in values for v in (row if isinstance(row, tuple) else (row,))]
        data.extend(b"\0" * ((-len(data)) % 4))
        blob = struct.pack("<" + {5126: "f", 5123: "H"}[comp] * len(flat), *flat)
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(blob),
                      "target": 34962 if comp == 5126 else 34963})
        data.extend(blob)
        item = {"bufferView": len(views)-1, "componentType": comp,
                "count": len(values), "type": kind}
        if limits:
            item.update(min=[min(v[i] for v in values) for i in range(3)],
                        max=[max(v[i] for v in values) for i in range(3)])
        accessors.append(item)
        return len(accessors)-1

    def plate(points, normal, material):
        pos = accessor(points, "VEC3", limits=True)
        norm = accessor([normal]*4, "VEC3")
        uv = accessor([(0.,0.), (1.,0.), (1.,1.), (0.,1.)], "VEC2")
        indices = accessor([0,1,2,0,2,3], "SCALAR", 5123)
        primitives.append({"attributes": {"POSITION": pos, "NORMAL": norm, "TEXCOORD_0": uv},
                           "indices": indices, "material": material})

    def floor(left, right, material):
        plate([(left,0.,2.1),(right,0.,2.1),(right,0.,-1.2),(left,0.,-1.2)], (0.,1.,0.), material)

    floor(-2., 0., 0)
    floor(0., 2., 1)
    plate([(-1.75,0.10,-1.),(1.75,0.10,-1.),(1.75,1.35,-1.),(-1.75,1.35,-1.)], (0.,0.,1.), 2)

    if occluded:
        plate([(-1.85,.70,0.),(1.85,.70,0.),(1.85,1.7,0.),(-1.85,1.7,0.)], (0.,0.,1.), 3)

    def material(name, rgb, metal, rough):
        return {"name": name, "doubleSided": True,
                "pbrMetallicRoughness": {"baseColorFactor": [*rgb,1.], "metallicFactor": metal,
                                          "roughnessFactor": rough}}
    materials = [material("Polished metal", [.55,.55,.55], 1., .14),
                 material("Matte control", [.55,.55,.55], 0., .9),
                 material("Red source", [.9,.025,.025], 0., .85)]
    if occluded:
        materials.append(material("Blue occluder", [.025,.08,.9], 0., .9))
    data.extend(b"\0"*((-len(data))%4))
    doc = {"asset": {"version": "2.0", "generator": "PlusD original SSR test fixture"},
           "scene": 0, "scenes": [{"nodes":[0]}], "nodes": [{"mesh":0}],
           "meshes": [{"primitives":primitives}], "materials":materials,
           "buffers": [{"byteLength":len(data)}], "bufferViews":views, "accessors":accessors}
    j = json.dumps(doc,separators=(",",":")).encode()
    j += b" "*((-len(j))%4)
    with path.open("xb") as out:
        out.write(struct.pack("<4sII",b"glTF",2,12+8+len(j)+8+len(data)))
        out.write(struct.pack("<I4s",len(j),b"JSON")+j+struct.pack("<I4s",len(data),b"BIN\0")+data)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("output",type=Path)
    parser.add_argument("--occluded", action="store_true")
    args = parser.parse_args()
    make(args.output, args.occluded)

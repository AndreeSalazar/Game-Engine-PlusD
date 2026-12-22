"""Original two-joint GLB fixture for PlusD skin validation; no external assets."""
import argparse
import json
from pathlib import Path
import struct
import math


def make(path: Path):
    data = bytearray()
    views, accessors = [], []

    def accessor(values, kind, component=5126, target=None, limits=False):
        fmt = {5126: "f", 5123: "H"}[component]
        flat = [v for row in values for v in (row if isinstance(row, (tuple, list)) else [row])]
        while len(data) % 4:
            data.append(0)
        blob = struct.pack("<" + fmt * len(flat), *flat)
        view = {"buffer": 0, "byteOffset": len(data), "byteLength": len(blob)}
        if target is not None:
            view["target"] = target
        views.append(view)
        data.extend(blob)
        result = {"bufferView": len(views)-1, "componentType": component,
                  "count": len(values), "type": kind}
        if limits:
            if kind == "SCALAR":
                result.update(min=[min(values)], max=[max(values)])
            else:
                result.update(min=[min(v[i] for v in values) for i in range(len(values[0]))],
                              max=[max(v[i] for v in values) for i in range(len(values[0]))])
        accessors.append(result)
        return len(accessors)-1

    def plate(bottom, top, joint, material):
        pos = accessor([(-.25, bottom, 0.), (.25, bottom, 0.),
                        (.25, top, 0.), (-.25, top, 0.)], "VEC3", target=34962, limits=True)
        normal = accessor([(0., 0., 1.)]*4, "VEC3", target=34962)
        uv = accessor([(0., 0.), (1., 0.), (1., 1.), (0., 1.)], "VEC2", target=34962)
        joints = accessor([(joint, 0, 0, 0)]*4, "VEC4", 5123, 34962)
        weights = accessor([(1., 0., 0., 0.)]*4, "VEC4", target=34962)
        indices = accessor([0, 1, 2, 0, 2, 3], "SCALAR", 5123, 34963)
        return {"attributes": {"POSITION": pos, "NORMAL": normal, "TEXCOORD_0": uv,
                               "JOINTS_0": joints, "WEIGHTS_0": weights},
                "indices": indices, "material": material}

    primitives = [plate(0., 1., 0, 0), plate(1., 2., 1, 1)]
    identity = (1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.)
    inverse_tip = (*identity[:12], 0., -1., 0., 1.)
    inverse = accessor([identity, inverse_tip], "MAT4")
    times = accessor([0., .5, 1.], "SCALAR", limits=True)
    q = math.sqrt(.5)
    rotations = accessor([(0.,0.,0.,1.), (0.,0.,q,q), (0.,0.,0.,1.)], "VEC4")
    while len(data) % 4:
        data.append(0)
    materials = [
        {"name": "Root green", "doubleSided": True,
         "pbrMetallicRoughness": {"baseColorFactor": [.035,.80,.10,1.], "metallicFactor": 0., "roughnessFactor": .8}},
        {"name": "Tip orange", "doubleSided": True,
         "pbrMetallicRoughness": {"baseColorFactor": [.95,.26,.035,1.], "metallicFactor": 0., "roughnessFactor": .8}},
    ]
    doc = {"asset": {"version": "2.0", "generator": "PlusD synthetic two-joint fixture"},
           "scene": 0, "scenes": [{"nodes": [0, 1]}],
           "nodes": [{"name": "Probe", "mesh": 0, "skin": 0},
                     {"name": "Root joint", "children": [2]},
                     {"name": "Tip joint", "translation": [0., 1., 0.]}],
           "meshes": [{"primitives": primitives}],
           "skins": [{"joints": [1, 2], "skeleton": 1, "inverseBindMatrices": inverse}],
           "animations": [{"name": "Bend", "samplers": [{"input": times, "output": rotations, "interpolation": "LINEAR"}],
                           "channels": [{"sampler": 0, "target": {"node": 2, "path": "rotation"}}]}],
           "materials": materials, "buffers": [{"byteLength": len(data)}],
           "bufferViews": views, "accessors": accessors}
    j = json.dumps(doc, separators=(",", ":")).encode()
    j += b" " * ((-len(j)) % 4)
    glb = struct.pack("<4sII", b"glTF", 2, 12+8+len(j)+8+len(data))
    glb += struct.pack("<I4s", len(j), b"JSON") + j
    glb += struct.pack("<I4s", len(data), b"BIN\0") + data
    with path.open("xb") as out:
        out.write(glb)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    make(parser.parse_args().output)
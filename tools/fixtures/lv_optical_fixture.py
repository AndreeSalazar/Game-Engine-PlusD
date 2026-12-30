# Reproducible private QA geometry. Creates new directories only.
from pathlib import Path
import json
import struct
import sys

root = Path(sys.argv[1]).resolve()
if not root.is_dir():
    raise SystemExit("Provide existing parent workspace")
names = ["QA-LV-Optical", "QA-LV-Optical-Side", "QA-LV-Optical-Behind"]
if any((root / name).exists() for name in names):
    raise SystemExit("Fixture exists; refusing overwrite")
vertices, indices = [], []

def box(lo, hi, color):
    corners = [tuple(hi[j] if i & (1 << j) else lo[j] for j in range(3)) for i in range(8)]
    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        for side in range(2):
            a = side << axis
            b, c, d = a | 1 << u, a | 1 << u | 1 << v, a | 1 << v
            ids = [a, b, c, d] if side else [a, d, c, b]
            normal = [0., 0., 0.]
            normal[axis] = 1. if side else -1.
            base = len(vertices)
            vertices.extend((*corners[i], *normal, *color) for i in ids)
            indices.extend(base + i for i in (0, 1, 2, 0, 2, 3))

def ash(verts, inds):
    return struct.pack("<4sII", b"ASH1", len(verts), len(inds)) + b"".join(
        struct.pack("<9f", *v) for v in verts
    ) + struct.pack("<" + "I" * len(inds), *inds)

box((-2.4, -.5, 3.5), (2.4, 3., 4.), (.37, .42, .48))
for z in range(10):
    for y in range(9):
        for x in range(10):
            x0, y0, z0 = -2.1 + x*.43, .05 + y*.31, 5.5 + z*.5
            box((x0,y0,z0),(x0+.28,y0+.23,z0+.3),(.95,.25,.12))
for side in (-1,1):
    for z in range(8):
        for y in range(6):
            for x in range(3):
                x0 = side*(5.5+x*.36)
                if side < 0:
                    x0 -= .2
                y0,z0 = .1+y*.42,7.+z*.5
                box((x0,y0,z0),(x0+.2,y0+.26,z0+.3),(.12,.7,.88))
mesh = ash(vertices, indices)
proxy = ash([(100.,-100.,100.,0.,1.,0.,0.,0.,0.),(100.1,-100.,100.,0.,1.,0.,0.,0.,0.),(100.,-100.,100.1,0.,1.,0.,0.,0.,0.)],[0,1,2])
for name, eye in zip(names, [[0.,1.2,-2.],[5.8,1.2,-2.],[0.,1.2,4.8]]):
    p = root/name
    a=p/"Assets"
    a.mkdir(parents=True)
    (p/"ProjectSettings").mkdir()
    (a/"Optical.ashmesh").write_bytes(mesh)
    (a/"Proxy.ashmesh").write_bytes(proxy)
    scene={"origin":[-32,-32],"step":[64,64],"shape":[2,2],"heights":[-4.]*4,"water":[220,220,221,221,-10],
           "world_walk":False,"actor_position":[0,0,0],"prop_file":"Proxy.ashmesh",
           "layers":[{"file":"Optical.ashmesh","material":9,"bounds":[-32,-32,32,32]}],
           "daylight":{"weather":"clear","hour":12,"dir":[0.,1.,0.],"dir_col":[1.,.95,.85],"sky_col":[.25,.35,.45],
                       "dir_strength":1.0,"ambient":.25,"cloud_cover":0.,"exposure_ev":0.},
           "authored_camera":{"basis":[eye,[-1.,0.,0.],[0.,1.,0.],[0.,0.,1.]],"focal":1.5,"near":.025,"far":100.,
                              "start_seconds":0.,"playback_rate":0}}
    (a/"Optical.scene.json").write_text(json.dumps(scene,indent=2),encoding="utf-8")
    (p/"ProjectSettings"/"Project.json").write_text(json.dumps(
        {"format_version":1,"name":name,"start_scene":"Assets/Optical.scene.json","window_size":[1280,720],
         "surface_quality":"standard","max_fps":60},indent=2),encoding="utf-8")
print(len(indices)//3, "triangles,", len(indices), "indices; three camera views")

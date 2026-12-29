# Split the reproducible 0.6 bank; never overwrite any project.
from pathlib import Path
import json
import struct
import sys

root = Path(sys.argv[1]).resolve()
original = root / "QA-LV-Optical"
data = (original / "Assets/Optical.ashmesh").read_bytes()
magic, n, count = struct.unpack_from("<4sII", data)
assert magic == b"ASH1" and n == 28536 and count == 42804
verts = list(struct.iter_unpack("<9f", data[12:12 + 36*n]))
indices = list(struct.unpack_from(f"<{count}I", data, 12+36*n))
assert max(indices[:36]) == 23 and min(indices[36:]) == 24
def ash(v, i):
    return struct.pack("<4sII", b"ASH1", len(v), len(i)) + b"".join(
        struct.pack("<9f", *x) for x in v) + struct.pack(f"<{len(i)}I", *i)
cases = ["Closed", "Removed", "Broken", "Moved", "Noncert"]
if any((root / ("QA-LV-Multi-" + x)).exists() for x in cases):
    raise SystemExit("Refuse overwrite")
for case in cases:
    p = root / ("QA-LV-Multi-" + case)
    a = p / "Assets"
    a.mkdir(parents=True)
    (p / "ProjectSettings").mkdir()
    (a / "Targets.ashmesh").write_bytes(ash(verts[24:], [x-24 for x in indices[36:]]))
    (a / "Proxy.ashmesh").write_bytes((original / "Assets/Proxy.ashmesh").read_bytes())
    scene = json.loads((original / "Assets/Optical.scene.json").read_text(encoding="utf8"))
    scene["layers"] = [{"file":"Targets.ashmesh","material":9,"bounds":[-32,-32,32,32]}]
    if case != "Removed":
        v = verts[:24] if case != "Moved" else [(x[0]+20,*x[1:]) for x in verts[:24]]
        i = indices[:36] if case != "Broken" else indices[:33]
        if case == "Noncert":
            payload=struct.pack("<4sII", b"ASH2", len(v), len(i)) + b"".join(
                struct.pack("<12f", *x, .35, .08, .04) for x in v) + struct.pack(f"<{len(i)}I", *i)
            (a / "Wall.ashmesh").write_bytes(payload)
        else:
            (a / "Wall.ashmesh").write_bytes(ash(v, i))
        scene["layers"].append({"file":"Wall.ashmesh","material":438 if case=="Noncert" else 9,"bounds":[-32,-32,32,32]})
    (a / "Optical.scene.json").write_text(json.dumps(scene, indent=2), encoding="utf8")
    project = json.loads((original / "ProjectSettings/Project.json").read_text(encoding="utf8"))
    project["name"] = p.name
    (p/"ProjectSettings/Project.json").write_text(json.dumps(project, indent=2), encoding="utf8")
print("Five multimesh cases created")

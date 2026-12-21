"""Reabrir Estudio.blend en Blender antes de ejecutar esta verificación."""
import json
from math import isfinite
from pathlib import Path
import sys
import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rasgos import CONTROLES, NUEVOS, VERSION, validar

head = bpy.data.objects["Cabeza"]
assert head.data.uv_layers and head.vertex_groups.get("Unión al cuello")
assert head.data.color_attributes.get("Tono")
keys = head.data.shape_keys.key_blocks
scene = bpy.context.scene
assert scene["Version facial"] == VERSION
cfg = json.loads(scene["Perfil facial"])
validar(cfg)
for name in CONTROLES:
    assert abs(keys[name].value - cfg[name]) < 1e-5, name
    assert any((a.co-b.co).length > .0001
               for a, b in zip(keys[name].data, keys[0].data, strict=True)), name
eyes = [o for o in bpy.context.scene.objects if o.name.startswith(("Ojo.", "Pestañas"))]
assert len(eyes) == 4
samples = []
try:
    for label in ("base", "anterior", "maximo", "perfil"):
        for name in CONTROLES:
            if label == "base" or (label == "anterior" and name in NUEVOS):
                keys[name].value = 0
            else:
                keys[name].value = 1 if label == "maximo" else cfg[name]
        value = keys["ojos"].value
        bpy.context.view_layer.update()
        dg = bpy.context.evaluated_depsgraph_get()
        for o in eyes:
            assert abs(o.data.shape_keys.key_blocks["ojos"].value - value) < 1e-5
        triangles = 0
        for o in bpy.context.scene.objects:
            if o.type != "MESH":
                continue
            data = o.evaluated_get(dg).data
            assert all(isfinite(c) for v in data.vertices for c in v.co)
            triangles += len(data.loop_triangles)
            if o.name.startswith("Ceja"):
                assert all(v.co.y > -.2 for v in data.vertices)
        assert 0 < triangles <= 150000
        samples.append(triangles)
        print(f"{label}: ojos={value:.2f}, {triangles} triángulos evaluados")
    assert len(set(samples)) == 1
finally:
    for name in CONTROLES:
        keys[name].value = cfg[name]
    bpy.context.view_layer.update()

"""Reabrir Estudio.blend en Blender antes de ejecutar esta verificación."""
from math import isfinite
import bpy

head = bpy.data.objects["Cabeza"]
assert head.data.uv_layers and head.vertex_groups.get("Unión al cuello")
assert head.data.color_attributes.get("Tono")
keys = head.data.shape_keys.key_blocks
assert all(keys.get(name) for name in ("ojos", "nariz", "mandibula"))
eyes = [o for o in bpy.context.scene.objects if o.name.startswith(("Ojo.", "Pestañas"))]
assert len(eyes) == 4
original = keys["ojos"].value
try:
    for value in (0, 1, original):
        keys["ojos"].value = value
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
        print(f"ojos={value:.2f}, {triangles} triángulos evaluados")
finally:
    keys["ojos"].value = original
    bpy.context.view_layer.update()

"""Reabrir Estudio.blend en Blender antes de ejecutar esta verificación."""
import json
from math import isfinite
from pathlib import Path
import sys
import bpy
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rasgos import CONTROLES, NUEVOS, VERSION, validar
from actuacion import CANALES, POSES

head = bpy.data.objects["Cabeza"]
assert head.data.uv_layers and head.vertex_groups.get("Unión al cuello")
assert head.data.color_attributes.get("Tono")
keys = head.data.shape_keys.key_blocks
scene = bpy.context.scene
scene.frame_set(1)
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


def apertura(dg):
    """Contar rayos frontales que tocan el ojo antes de la piel en cada órbita."""
    piel = BVHTree.FromObject(head, dg)
    for lado in ("L", "R"):
        ojo = bpy.data.objects["Ojo." + lado]
        globo = BVHTree.FromObject(ojo, dg)
        signo = 1 if sum(v.co.x for v in ojo.data.vertices) > 0 else -1
        visibles = 0
        for x in range(25, 113):
            for z in range(3150, 3206):
                origen = (signo*x*.0005, -.24, z*.0005)
                distancia = globo.ray_cast(origen, (0, 1, 0))[3]
                if distancia is not None and distancia < piel.ray_cast(origen, (0, 1, 0))[3]:
                    visibles += 1
        yield visibles


assert (scene.frame_start, scene.frame_end, scene.render.fps) == (1, 96, 24)
assert all(min(values) < 0 < max(values) for values in zip(*(p[1:3] for p in POSES)))
assert all(max(p[i] for p in POSES) >= .9 for i in range(4, 7))
assert [p[0] for p in POSES if p[3] == 1] == [24, 25, 78, 79]
assert POSES[0][1:] == POSES[-1][1:] == (0,) * len(CANALES)
assert sum(o.name.startswith("Ceja") for o in scene.objects) == 2
for frame, *pose in POSES:
    scene.frame_set(frame)
    dg = bpy.context.evaluated_depsgraph_get()
    for canal, valor in zip(CANALES, pose, strict=True):
        if canal in CANALES[:2]:
            for lado in ("L", "R"):
                nodes = bpy.data.objects["Ojo." + lado].active_material.node_tree.nodes
                assert abs(nodes[canal].inputs["Angle"].default_value - valor) < 1e-5
        else:
            assert abs(keys[canal].value - valor) < 1e-5
            prefijo = "Pestañas" if canal == "parpadeo" else "Ceja"
            for obj in scene.objects:
                if obj.name.startswith(prefijo):
                    assert abs(obj.data.shape_keys.key_blocks[canal].value - valor) < 1e-5
    if frame in (1, 24, 25, 35, 78, 79, 96):
        conteo = tuple(apertura(dg))
        print(frame, conteo)
        if frame == 1:
            inicial = conteo
            assert min(inicial) > 0
            reposo = [v.co.copy() for v in head.evaluated_get(dg).data.vertices]
        elif frame == 96:
            assert conteo == inicial
            assert all((v.co-p).length < 1e-6 for v, p in
                       zip(head.evaluated_get(dg).data.vertices, reposo, strict=True))
        elif frame == 35:
            assert min(conteo) > 0
        else:
            assert max(conteo) == 0, conteo

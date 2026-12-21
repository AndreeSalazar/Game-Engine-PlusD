"""Verify one generated study after reopening it in Blender."""

import json
from math import isfinite
from pathlib import Path

import bpy

guide = Path(__file__).resolve().parents[3] / "docs/Guia de Modelos 3D Triple A"
scene = bpy.context.scene
profile = scene["Perfil"]
config = json.loads((guide / "Femenina" / profile / "perfil.json").read_text(encoding="utf-8"))
figure = bpy.data.collections["Figura"]
body = figure.objects["Cuerpo"]
assert len(figure.objects) == 3 and body["Origen"] == config["source"]
assert len(body.data.uv_layers) > 0 and len(body.data.polygons) > 10_000
assert not body.library and not body.data.library
assert all(isfinite(axis) for vertex in body.data.vertices for axis in vertex.co)
points = [vertex.co.z for vertex in body.data.vertices]
assert abs(min(points)) < 0.00001
assert abs(max(points) - config["height_m"]) < 0.00001
assert body.modifiers[0].type == "SUBSURF"
for eye_name in ("Ojo.L", "Ojo.R"):
    eye = figure.objects[eye_name]
    assert eye.type == "MESH" and eye.data.vertices
    assert all(vertex.co.z > config["height_m"] * 0.8 for vertex in eye.data.vertices)
if profile == "Glamur adulto":
    assert body.data.shape_keys.key_blocks["Ajuste de silueta"].value == 1
else:
    assert body.data.shape_keys is None

views = ("frente", "perfil", "espalda", "rostro")
assert {obj.name for obj in scene.objects if obj.type == "CAMERA"} == set(views)
assert scene.camera.name == "frente"
output = Path(bpy.data.filepath).parent
for view in views:
    with (output / (view + ".png")).open("rb") as stream:
        assert stream.read(8) == b"\x89PNG\r\n\x1a\n"
print(f"{profile}: {max(points):.2f} m, {len(body.data.vertices)} vértices, UV, ojos y cuatro vistas")

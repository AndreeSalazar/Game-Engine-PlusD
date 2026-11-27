"""Build the original winter outpost props for PlusD."""

import importlib.util
import math
from pathlib import Path

import bpy


TOOLS = Path(__file__).resolve().parent
OUT = TOOLS.parent / "Test 3D World/Labs/Nieves/Assets/Environment"
spec = importlib.util.spec_from_file_location("dock_tools", TOOLS / "make-dock.py")
dock = importlib.util.module_from_spec(spec)
spec.loader.exec_module(dock)


def palette():
    return {
        "wood": dock.textured("Larch siding", (0.20, 0.115, 0.065), 0.82, True),
        "concrete": dock.textured("Slate concrete", (0.19, 0.21, 0.24), 0.9, False),
        "roof": dock.textured("Galvanized dark roof", (0.065, 0.095, 0.12), 0.52, True),
        "snow": dock.textured("Roof snow", (0.72, 0.81, 0.92), 0.9, False),
        "metal": dock.material("Graphite structure", (0.08, 0.11, 0.14), 0.53)[0],
        "paint": dock.material("Burnt orange safety paint", (0.58, 0.16, 0.035), 0.65)[0],
    }


def cube(name, xyz, dimensions, mat, pitch=0.0):
    bpy.ops.mesh.primitive_cube_add(size=1, location=xyz)
    obj = bpy.context.object
    obj.name = name
    obj.dimensions = dimensions
    obj.rotation_euler.x = pitch
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(mat)
    return obj


def beam(name, start, end, width, mat):
    from mathutils import Vector

    span = Vector(end) - Vector(start)
    center = (Vector(start) + Vector(end)) / 2
    obj = cube(name, center, (width, width, span.length), mat)
    obj.rotation_euler = span.to_track_quat("Z", "Y").to_euler()


def lamp_material():
    result, shader = dock.material("Warm enamel lamp", (0.94, 0.63, 0.28), 0.48)
    shader.inputs["Emission Color"].default_value = (1, 0.49, 0.16, 1)
    shader.inputs["Emission Strength"].default_value = 1.0
    return result


def roof_section(name, x, y, span, mat):
    pitch = math.radians(27)
    for side in (-1, 1):
        cube(name, (x, y + side * 1.34, 4.02), (span, 3.1, 0.14), mat, -side * pitch)


def refuge():
    p = palette()
    lamp = lamp_material()
    cube("Plinth", (0, 0, 0.22), (8.4, 5.6, 0.5), p["concrete"])
    cube("Shelter", (0, 0, 1.85), (8, 5.1, 2.84), p["wood"])
    for x in (-4, 4):
        for y in (-2.54, 2.54):
            cube("Corner trim", (x, y, 1.85), (0.19, 0.19, 2.9), p["metal"])
        beam("Gable cap", (x, -2.55, 3.24), (x, 0, 4.64), 0.17, p["wood"])
        beam("Gable cap", (x, 0, 4.64), (x, 2.55, 3.24), 0.17, p["wood"])
        mesh = bpy.data.meshes.new("Gable")
        points = [(x, -2.55, 3.22), (x, 2.55, 3.22), (x, 0, 4.70)]
        mesh.from_pydata(points, [], [(0, 1, 2) if x > 0 else (2, 1, 0)])
        gable = bpy.data.objects.new("Gable", mesh)
        bpy.context.collection.objects.link(gable)
        mesh.materials.append(p["wood"])
    roof_section("Pitched roof", 0, 0, 8.72, p["roof"])
    for x, y, z, span in ((-0.7, -1.37, 4.15, 6.5), (0.45, 1.24, 4.20, 7.35)):
        cube("Snow shelf", (x, y, z), (span, 2.7, 0.18), p["snow"], -math.copysign(math.radians(27), y))
    cube("Chimney", (2.85, -0.8, 4.41), (0.55, 0.54, 1.65), p["metal"])
    cube("Chimney cap", (2.85, -0.8, 5.25), (0.78, 0.72, 0.13), p["snow"])
    cube("Steel door", (0.95, -2.59, 1.46), (1.45, 0.17, 2.13), p["roof"])
    cube("Entry step", (0.95, -2.91, 0.24), (1.88, 0.76, 0.29), p["concrete"])
    cube("Porch lamp", (0.96, -2.70, 2.86), (0.34, 0.22, 0.19), lamp)
    for x in (-2.48, 2.93):
        cube("Window frame", (x, -2.58, 1.92), (1.66, 0.23, 1.10), p["metal"])
        for offset in (-0.39, 0.39):
            cube("Window light", (x + offset, -2.712, 1.94), (0.68, 0.04, 0.83), lamp)
        cube("Window sill", (x, -2.72, 1.40), (1.81, 0.32, 0.12), p["snow"])
    cube("Refuge signal strip", (0, -2.59, 3.06), (7.7, 0.1, 0.11), p["paint"])
    export("Refugio")


def relay():
    p = palette()
    lamp = lamp_material()
    cube("Footing", (0, 0, 0.2), (4.8, 4.8, 0.42), p["concrete"])
    cube("Service cabinet", (0, 0, 1.2), (2.55, 2.35, 1.9), p["roof"])
    cube("Cabinet snow", (0, 0, 2.21), (2.62, 2.41, 0.15), p["snow"])
    corners = [(-1.58, -1.58), (1.58, -1.58), (1.58, 1.58), (-1.58, 1.58)]
    for index, (x, y) in enumerate(corners):
        nx, ny = corners[(index + 1) % len(corners)]
        beam("Mast upright", (x, y, 0.39), (x * 0.42, y * 0.42, 8.45), 0.17, p["metal"])
        for z in (1.05, 3.15, 5.25, 7.35):
            lower = 1.03 - z * 0.068
            upper = 1.03 - (z + 1.1) * 0.068
            beam("Mast bracing", (x * lower, y * lower, z),
                 (nx * upper, ny * upper, z + 1.1), 0.12, p["paint"])
    cube("Antenna deck", (0, 0, 8.45), (2.05, 2.05, 0.2), p["metal"])
    cube("Antenna", (0, 0, 9.25), (0.12, 0.12, 1.6), p["metal"])
    cube("Beacon", (0, 0, 10.08), (0.27, 0.27, 0.22), lamp)
    for x in (-0.60, 0.60):
        cube("Signal panel", (x, -0.78, 8.75), (0.46, 0.14, 0.75), p["concrete"])
    export("Rele")


def trail_post():
    p = palette()
    cube("Post", (0, 0, 0.69), (0.12, 0.13, 1.4), p["metal"])
    cube("Reflector", (0, 0, 1.14), (0.31, 0.15, 0.28), p["paint"])
    cube("Snow cap", (0, 0, 1.31), (0.31, 0.18, 0.07), p["snow"])
    export("Baliza")


def pine():
    bark = dock.material("Spruce bark", (0.10, 0.075, 0.05), 0.92)[0]
    needles = dock.material("Cold spruce needles", (0.035, 0.09, 0.075), 0.89)[0]
    snow = dock.material("Snow on spruce", (0.64, 0.73, 0.83), 0.95)[0]
    bpy.ops.mesh.primitive_cone_add(vertices=9, radius1=0.25, radius2=0.11, depth=6.6, location=(0, 0, 3.3))
    bpy.context.object.data.materials.append(bark)
    for ring, (z, radius) in enumerate(((2.2, 2.1), (3.45, 1.81), (4.65, 1.43), (5.7, 1.07), (6.61, 0.68))):
        vertices = []
        for index in range(32):
            angle = math.tau * index / 32 + ring * 0.32
            spread = radius * (1 if index % 4 == 0 else 0.72)
            tip = z - (0.20 if index % 4 == 0 else 0)
            vertices.append((math.cos(angle) * spread, math.sin(angle) * spread, tip))
        vertices.extend([(0, 0, z + 1.65), (0, 0, z - 0.1)])
        faces = []
        for i in range(32):
            nxt = (i + 1) % 32
            faces.extend([(i, nxt, 32), (nxt, i, 33)])
        mesh = bpy.data.meshes.new("Needle skirt")
        mesh.from_pydata(vertices, [], faces)
        obj = bpy.data.objects.new("Needle skirt", mesh)
        bpy.context.collection.objects.link(obj)
        mesh.materials.append(needles)
        mesh.materials.append(snow)
        for polygon in mesh.polygons:
            index = polygon.index // 2
            polygon.material_index = int(polygon.index % 2 == 0 and (index + ring * 5) % 13 < 7)
    export("Abeto")


def export(name):
    bpy.ops.object.select_all(action="SELECT")
    bpy.context.view_layer.objects.active = bpy.context.selected_objects[0]
    bpy.ops.object.join()
    obj = bpy.context.object
    mesh = obj.data
    uv = mesh.uv_layers.active or mesh.uv_layers.new(name="UVMap")
    for polygon in mesh.polygons:
        axis = max(range(3), key=lambda i: abs((obj.matrix_world.to_3x3() @ polygon.normal)[i]))
        u, v = ((1, 2), (0, 2), (0, 1))[axis]
        for loop in polygon.loop_indices:
            point = obj.matrix_world @ mesh.vertices[mesh.loops[loop].vertex_index].co
            uv.data[loop].uv = (point[u] * 0.65, point[v] * 0.65)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(OUT / f"{name}.glb"), export_format="GLB")


if __name__ == "__main__":
    for build in (refuge, relay, trail_post, pine):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        build()

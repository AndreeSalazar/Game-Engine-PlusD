"""Build the original Test 3D World architecture kit in Blender."""

import math
import random
import sys
from pathlib import Path

import bpy


OUT = Path(__file__).resolve().parent.parent / "projects/Test 3D World/Assets/Environment"


def material(name, rgb, pattern):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*rgb, 1)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (*rgb, 1)
    shader.inputs["Roughness"].default_value = 0.84
    if pattern is None:
        return mat

    side = 128
    rng = random.Random(name)
    def tone(x, y):
        course = y // 16
        variation = 0.94 + 0.12 * rng.random()
        if pattern == "brick":
            brick_x = (x + 16 * (course % 2)) % 32
            if y % 16 < 2 or brick_x < 2:
                return 0.48
        elif pattern == "roof" and (y % 16 < 2 or x % 32 == 0):
            return 0.56
        elif pattern == "wood":
            if y % 16 < 2:
                return 0.55
            variation *= 0.94 + 0.10 * math.sin(math.tau * (y * 13 + x) / side)
        return variation

    pixels = []
    for y in range(side):
        for x in range(side):
            shade = tone(x, y)
            pixels.extend((*[min(1.0, value * shade) for value in rgb], 1.0))
    tex = bpy.data.images.new(name, side, side, alpha=False)
    tex.colorspace_settings.name = "Linear Rec.709"
    tex.pixels.foreach_set(pixels)
    tex.pack()
    node = mat.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = tex
    mat.node_tree.links.new(node.outputs["Color"], shader.inputs["Base Color"])
    return mat


def box(name, location, size, mat, pitch=0):
    bpy.ops.mesh.primitive_cube_add(size=1, location=location, rotation=(0, pitch, 0))
    obj = bpy.context.object
    obj.name = name
    obj.dimensions = size
    # Set local dimensions before pitching the two roof panels.
    if pitch:
        obj.rotation_euler.y = 0
        obj.dimensions = size
        obj.rotation_euler.y = pitch
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(mat)


def cottage_front(width, front, height, facade, stone, trim, glass, door):
    # The three openings share a deeper backing wall. The casing stays proud.
    windows = (-width * .29, width * .29)
    openings = [(windows[0], .66, 1.02, 2.22), (0, .63, .17, 2.25),
                (windows[1], .66, 1.02, 2.22)]

    def panel(x0, x1, z0, z1):
        box("Facade panel", ((x0 + x1) / 2, front + .14, (z0 + z1) / 2),
            (x1 - x0, .28, z1 - z0), facade)

    cursor = -width / 2
    for x, radius, z0, z1 in openings:
        panel(cursor, x - radius, 0, height)
        panel(x - radius, x + radius, 0, z0)
        panel(x - radius, x + radius, z1, height)
        cursor = x + radius
    panel(cursor, width / 2, 0, height)

    for x in windows:
        box("Recessed glazing", (x, front + .17, 1.62), (1.22, .045, 1.08), glass)
        box("Window sill", (x, front - .08, 1.025), (1.52, .4, .12), stone)
        box("Window lintel", (x, front - .025, 2.235), (1.48, .19, .13), trim)
        for offset in (-.655, .655):
            box("Window jamb", (x + offset, front + .025, 1.62), (.11, .23, 1.19), trim)
        box("Window mullion", (x, front + .13, 1.62), (.065, .06, 1.08), trim)
        box("Window crossbar", (x, front + .13, 1.62), (1.2, .06, .065), trim)

    box("Door slab", (0, front + .155, 1.21), (1.08, .08, 2.08), door)
    for x in (-.615, .615):
        box("Door jamb", (x, front + .015, 1.21), (.12, .23, 2.08), trim)
    box("Door lintel", (0, front - .015, 2.27), (1.43, .28, .14), trim)
    box("Door handle", (.41, front + .085, 1.05), (.11, .08, .045), stone)
    box("Landing", (0, front - .29, .103), (1.57, .65, .206), stone)
    box("Bottom step", (0, front - .72, .055), (1.65, .29, .11), stone)


def build(name, width, depth, floors, wall_color, pitched):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    facade = material("Facade", wall_color, "wood" if pitched else "brick")
    stone = material("Foundation and lintels", (0.29, 0.25, 0.19), "brick")
    trim = material("Painted frames", (0.58, 0.46, 0.29), "wood")
    glass = material("Window backing", (0.047, 0.095, 0.125), None)
    roof = material("Roof", (0.22, 0.09, 0.075) if pitched else (0.14, 0.17, 0.16), "roof")
    height = 2.7 * floors
    front = -depth / 2
    box("Foundation", (0, 0, -0.65), (width + .12, depth + .12, 1.6), stone)
    if name == "Cottage":
        box("Building", (0, .14, height / 2), (width, depth - .28, height), facade)
        cottage_front(width, front, height, facade, stone, trim, glass, roof)
    else:
        box("Building", (0, 0, height / 2), (width, depth, height), facade)
        box("Door frame", (0, front - .05, 1.12), (1.25, .16, 2.22), trim)
        box("Door", (0, front - .14, 1.04), (.96, .08, 2), roof)
    for floor in range(0 if name == "Cottage" else floors):
        z = 1.62 + floor * 2.7
        box("Facade band", (0, front - .03, (floor + 1) * 2.7 - .13),
            (width + .12, .18, .16), stone)
        for x in (-width * .29, width * .29):
            box("Window surround", (x, front - .05, z), (1.29, .14, 1.25), trim)
            box("Window", (x, front - .14, z), (1.06, .06, 1.02), glass)
            box("Window mullion", (x, front - .18, z), (.06, .035, 1.02), trim)
    if pitched:
        pitch = math.radians(25)
        run = width / 2 + .28
        for sign in (-1, 1):
            box("Roof panel", (sign * run / 2, 0, height + run * math.tan(pitch) / 2),
                (run / math.cos(pitch), depth + .6, .16), roof, sign * pitch)
        # Close the triangular ends under the two roof panels.
        mesh = bpy.data.meshes.new("Gables")
        ridge = height + run * math.tan(pitch)
        mesh.from_pydata(
            [(-width / 2, y, height - .02) for y in (front, -front)]
            + [(width / 2, y, height - .02) for y in (front, -front)]
            + [(0, y, ridge) for y in (front, -front)],
            [], [(0, 2, 4), (1, 5, 3)],
        )
        gables = bpy.data.objects.new("Gables", mesh)
        bpy.context.collection.objects.link(gables)
        gables.data.materials.append(facade)
    else:
        box("Cornice", (0, 0, height + .12), (width + .46, depth + .46, .28), roof)
    bpy.ops.object.select_all(action="SELECT")
    bpy.context.view_layer.objects.active = bpy.context.selected_objects[0]
    bpy.ops.object.join()
    obj = bpy.context.object
    mesh = obj.data
    uv = mesh.uv_layers.active or mesh.uv_layers.new(name="UVMap")
    for polygon in mesh.polygons:
        axis = max(range(3), key=lambda i: abs(polygon.normal[i]))
        u, v = ((1, 2), (0, 2), (0, 1))[axis]
        for loop_index in polygon.loop_indices:
            coord = obj.matrix_world @ mesh.vertices[mesh.loops[loop_index].vertex_index].co
            uv.data[loop_index].uv = (coord[u] * 0.5, coord[v] * 0.5)
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(OUT / f"{name}.glb"), export_format="GLB")


if __name__ == "__main__":
    kits = {
        "Cottage": (6, 5, 1, (.54, .38, .24), True),
        "Workshop": (8, 6, 1, (.37, .27, .19), True),
        "CornerBlock": (9, 7, 3, (.47, .32, .25), False),
        "Depot": (11, 8, 2, (.45, .43, .37), False),
    }
    selected = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else list(kits)
    for name in selected:
        build(name, *kits[name])

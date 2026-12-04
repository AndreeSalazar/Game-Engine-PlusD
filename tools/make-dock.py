"""Generate the original modular dock fixture with Blender Python."""

import math
import random
from pathlib import Path

import bpy


def material(name, color, roughness=.85):
    result = bpy.data.materials.new(name)
    result.diffuse_color = (*color, 1)
    result.use_nodes = True
    shader = result.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*color, 1)
    shader.inputs["Roughness"].default_value = roughness
    return result, shader


def textured(name, color, roughness, grain):
    result, shader = material(name, color, roughness)
    size = 128
    rng = random.Random(name)
    noise = [[rng.random() for _ in range(size)] for _ in range(size)]

    def surface(u, v):
        u %= size
        v %= size
        a = math.tau * u / size
        b = math.tau * v / size
        if grain:
            return .48 + .29 * math.sin(a * 14 + .45 * math.sin(b * 2)) + .12 * noise[v][u]
        return .36 + .26 * noise[v][u] + .16 * math.sin(a * 7 + b * 3)

    base, relief = [], []
    for v in range(size):
        for u in range(size):
            h = surface(u, v)
            color_scale = .54 + h * .80
            base.extend((*[c * color_scale for c in color], 1))
            dx = (surface(u - 1, v) - surface(u + 1, v)) * .52
            dy = (surface(u, v - 1) - surface(u, v + 1)) * .52
            scale = .5 / math.sqrt(1 + dx * dx + dy * dy)
            relief.extend((.5 + dx * scale, .5 + dy * scale, .5 + scale, 1))
    links = result.node_tree.links

    def texture(suffix, pixels, color_space):
        image = bpy.data.images.new(f"{name} {suffix}", size, size, alpha=False)
        image.colorspace_settings.name = color_space
        image.pixels.foreach_set(pixels)
        image.pack()
        node = result.node_tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        return node.outputs["Color"]

    links.new(texture("color", base, "Linear Rec.709"), shader.inputs["Base Color"])
    normal = result.node_tree.nodes.new("ShaderNodeNormalMap")
    links.new(texture("normal", relief, "Non-Color"), normal.inputs["Color"])
    links.new(normal.outputs["Normal"], shader.inputs["Normal"])
    return result


def box(name, location, size, surface, pitch=0.0):
    bpy.ops.mesh.primitive_cube_add(size=1, location=location)
    obj = bpy.context.object
    obj.name = name
    obj.dimensions = size
    obj.rotation_euler.y = pitch
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(surface)


def export(name):
    bpy.ops.object.select_all(action="SELECT")
    bpy.context.view_layer.objects.active = bpy.context.selected_objects[0]
    bpy.ops.object.join()
    obj = bpy.context.object
    mesh = obj.data
    uv = mesh.uv_layers.active or mesh.uv_layers.new(name="UVMap")
    for polygon in mesh.polygons:
        axis = max(range(3), key=lambda i: abs(polygon.normal[i]))
        u, v = ((1, 2), (0, 2), (1, 0))[axis]
        for index in polygon.loop_indices:
            point = obj.matrix_world @ mesh.vertices[mesh.loops[index].vertex_index].co
            uv.data[index].uv = (point[u] * .65, point[v] * .65)
    destination = (
        Path(__file__).resolve().parent.parent
        / "projects/Embarcadero PlusD/Assets/Environment" / f"{name}.glb"
    )
    destination.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(destination), export_format="GLB")


def dock():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    timber = textured("Weathered oak", (.30, .19, .11), .77, True)
    pale = textured("Sun bleached oak", (.44, .33, .22), .84, True)
    dark = textured("Wet timber", (.18, .107, .058), .37, True)
    trim, _ = material("Oxidized painted iron", (.050, .085, .078), .66)
    lens, shader = material("Warm lantern", (.82, .58, .26), .31)
    shader.inputs["Emission Color"].default_value = (.95, .56, .22, 1)
    shader.inputs["Emission Strength"].default_value = .65
    for index in range(44):
        face = dark if index >= 32 and index % 3 == 0 else (pale if index % 5 == 1 else timber)
        box("Deck plank", (0, index * .29, .28), (2.5, .273, .10), face)
    for x in (-.94, .94):
        box("Deck beam", (x, 6.15, .14), (.19, 12.8, .22), dark)
        for y in (.3, 2.8, 5.3, 7.8, 10.3, 12.2):
            box("Pile", (x, y, -.42), (.24, .24, 2.6), dark)
            box("Collar", (x, y, .41), (.28, .28, .14), trim)
    for x in (-1.12, 1.12):
        for y in (2.8, 5.3, 7.8, 10.3, 12.2):
            box("Guard post", (x, y, .81), (.11, .11, 1.04), trim)
        for z in (.76, 1.27):
            box("Handrail", (x, 7.5, z), (.10, 9.5, .10), trim)
    for x, y in ((-1.06, 4.0), (1.06, 10.8)):
        box("Lamp pole", (x, y, 1.54), (.12, .12, 2.4), trim)
        box("Lamp lens", (x * .86, y, 2.78), (.21, .20, .17), lens)
        box("Lamp cap", (x * .86, y, 2.89), (.30, .27, .055), trim)
    export("Dock")


def shore():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    stone = textured("Damp river stone", (.24, .23, .19), .54, False)
    reed, _ = material("Sedge", (.19, .28, .076))
    rng = random.Random(8941)
    for index in range(11):
        bpy.ops.mesh.primitive_ico_sphere_add(
            subdivisions=2, radius=1, location=(rng.uniform(-1.4, 1.4), rng.uniform(-1, 1), -.06)
        )
        obj = bpy.context.object
        obj.name = "Rubble"
        factor = .42 if index < 4 else .18
        obj.scale = (factor * 1.35, factor, factor * .65)
        bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
        obj.data.materials.append(stone)
    for x, y in ((-.95, .40), (.82, -.56), (1.18, .36)):
        for blade in range(5):
            box("Sedge blade", (x + blade * .045, y, .20), (.025, .028, .45),
                reed, (blade - 2) * .12)
    export("Shore")


if __name__ == "__main__":
    dock()
    shore()

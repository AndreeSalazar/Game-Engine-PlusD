"""Generate a self-contained glTF PBR comparison chart with Blender."""

import math
from pathlib import Path

import bpy


def material(name, color):
    item = bpy.data.materials.new(name)
    item.diffuse_color = (*color, 1.0)
    item.use_nodes = True
    surface = item.node_tree.nodes["Principled BSDF"]
    surface.inputs["Base Color"].default_value = (*color, 1.0)
    surface.inputs["Metallic"].default_value = 0.0
    return item, surface


def image_texture(item, name, size, pixels, color_space):
    image = bpy.data.images.new(name, size, size, alpha=False)
    image.colorspace_settings.name = color_space
    image.pixels.foreach_set(pixels)
    image.pack()
    node = item.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    return node


def relief_maps(item, surface, name, color, pattern):
    size = 192

    def height(x, y):
        if pattern == "brick":
            row = y // 24
            u = (x + 24 * (row % 2)) % 48
            v = y % 24
            edge = min(u, 47 - u, v, 23 - v)
            bevel = min(1.0, max(0, edge - 1) / 3)
            return bevel * (0.91 + 0.09 * math.sin(math.tau * (x * 7 + y * 5) / size))
        grain = math.sin(math.tau * (y * 14 / size + .35 * math.sin(math.tau * x / size)))
        fiber = math.sin(math.tau * (y * 37 / size + .15 * math.sin(math.tau * x * 3 / size)))
        return 0.5 + 0.33 * grain + 0.13 * fiber

    base, normals = [], []
    for y in range(size):
        for x in range(size):
            h = height(x, y)
            shade = (0.45 + 0.71 * h) if pattern == "brick" else (0.57 + 0.62 * h)
            base.extend((*[min(1.0, component * shade) for component in color], 1.0))
            dx = (height(x - 1, y) - height(x + 1, y)) * 0.7
            dy = (height(x, y - 1) - height(x, y + 1)) * 0.7
            length = math.sqrt(dx * dx + dy * dy + 1.0)
            normals.extend((0.5 + dx / (2 * length), 0.5 + dy / (2 * length),
                            0.5 + 1.0 / (2 * length), 1.0))
    albedo = image_texture(item, f"{name} albedo", size, base, "Linear Rec.709")
    packed_normal = image_texture(item, f"{name} normals", size, normals, "Non-Color")
    normal = item.node_tree.nodes.new("ShaderNodeNormalMap")
    links = item.node_tree.links
    links.new(albedo.outputs["Color"], surface.inputs["Base Color"])
    links.new(packed_normal.outputs["Color"], normal.inputs["Color"])
    links.new(normal.outputs["Normal"], surface.inputs["Normal"])


def mapped(name, color, metal, roughness, pattern):
    item, surface = material(name, color)
    pixels = []
    for y in range(64):
        for x in range(64):
            wave = math.sin(math.tau * (x + 4.0 * math.sin(y * math.tau / 64)) / 16)
            variation = 0.04 * wave if pattern == "wood" else 0.0
            if pattern == "brick":
                seam = y % 16 < 2 or (x + 16 * ((y // 16) % 2)) % 32 < 2
                variation = 0.09 if seam else -0.04
            pixels.extend((1.0, min(1.0, roughness + variation), metal, 1.0))
    nodes = item.node_tree.nodes
    tex = image_texture(item, f"{name} roughness and metalness", 64, pixels, "Non-Color")
    channels = nodes.new("ShaderNodeSeparateColor")
    links = item.node_tree.links
    links.new(tex.outputs["Color"], channels.inputs["Color"])
    links.new(channels.outputs["Green"], surface.inputs["Roughness"])
    links.new(channels.outputs["Blue"], surface.inputs["Metallic"])
    if pattern is not None:
        relief_maps(item, surface, name, color, pattern)
    return item


def pedestal(x, mat):
    bpy.ops.mesh.primitive_cube_add(size=1, location=(x, 0, .2))
    obj = bpy.context.object
    obj.name = "Plinth"
    obj.scale = (1.8, 1.7, .4)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(mat)


def label(x, text, mat):
    bpy.ops.object.text_add(location=(x, -.855, .2), rotation=(math.pi / 2, 0, 0))
    obj = bpy.context.object
    obj.data.body = text
    obj.data.align_x = "CENTER"
    obj.data.align_y = "CENTER"
    obj.data.size = .23
    obj.data.materials.append(mat)
    bpy.ops.object.convert(target="MESH")


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    plinth, _ = material("Plinth", (.16, .16, .16))
    lettering, _ = material("Lettering", (.75, .75, .75))
    samples = [
        ("Madera", (.42, .21, .085), 0.0, .57, "wood"),
        ("Ladrillo", (.46, .125, .065), 0.0, .82, "brick"),
        ("Metal", (.67, .65, .60), 1.0, .28, None),
        ("Vidrio opaco", (.09, .28, .37), 0.0, .10, None),
    ]
    for index, (name, color, metal, roughness, pattern) in enumerate(samples):
        x = (index - 1.5) * 2.15
        pedestal(x, plinth)
        bpy.ops.mesh.primitive_uv_sphere_add(segments=48, ring_count=24, radius=.76, location=(x, 0, 1.16))
        obj = bpy.context.object
        obj.name = name
        for polygon in obj.data.polygons:
            polygon.use_smooth = True
        obj.data.materials.append(mapped(name, color, metal, roughness, pattern))
        label(x, name, lettering)
    path = (
        Path(__file__).resolve().parent.parent
        / "projects/Test 3D World/Labs/PBR/Assets/Materials/Surface chart.glb"
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(path), export_format="GLB")


if __name__ == "__main__":
    main()

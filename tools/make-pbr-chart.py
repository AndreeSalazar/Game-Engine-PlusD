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


def mapped(name, color, metal, roughness, pattern):
    item, surface = material(name, color)
    image = bpy.data.images.new(f"{name} roughness and metalness", 64, 64, alpha=False)
    image.colorspace_settings.name = "Non-Color"
    pixels = []
    for y in range(64):
        for x in range(64):
            wave = math.sin(math.tau * (x + 4.0 * math.sin(y * math.tau / 64)) / 16)
            variation = 0.04 * wave if pattern == "wood" else 0.0
            if pattern == "brick":
                seam = y % 16 < 2 or (x + 16 * ((y // 16) % 2)) % 32 < 2
                variation = 0.09 if seam else -0.04
            pixels.extend((1.0, min(1.0, roughness + variation), metal, 1.0))
    image.pixels.foreach_set(pixels)
    image.pack()
    nodes = item.node_tree.nodes
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = image
    channels = nodes.new("ShaderNodeSeparateColor")
    links = item.node_tree.links
    links.new(tex.outputs["Color"], channels.inputs["Color"])
    links.new(channels.outputs["Green"], surface.inputs["Roughness"])
    links.new(channels.outputs["Blue"], surface.inputs["Metallic"])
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
        / "Test 3D World/Labs/PBR/Assets/Materials/Surface chart.glb"
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(path), export_format="GLB")


if __name__ == "__main__":
    main()

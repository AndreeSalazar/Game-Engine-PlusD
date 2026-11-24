"""Generate the original modular dock fixture with Blender Python."""

from pathlib import Path

import bpy


def material(name, color):
    result = bpy.data.materials.new(name)
    result.diffuse_color = (*color, 1)
    return result


def box(name, location, size, surface):
    bpy.ops.mesh.primitive_cube_add(size=1, location=location)
    obj = bpy.context.object
    obj.name = name
    obj.dimensions = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(surface)


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    timber = material("Weathered oak", (0.33, 0.18, 0.085))
    pale = material("Faded oak", (0.43, 0.25, 0.13))
    dark = material("Wet timber", (0.15, 0.082, 0.04))
    for index in range(18):
        box("Deck plank", (0, index * 0.29, 0.28), (2.3, 0.27, 0.10),
            pale if index % 3 == 0 else timber)
    for x in (-0.86, 0.86):
        box("Deck beam", (x, 2.45, 0.15), (0.17, 5.25, 0.18), dark)
        for y in (0.25, 2.55, 4.85):
            box("Pile", (x, y, -0.2), (0.23, 0.23, 1.75), dark)
    bpy.ops.object.select_all(action="SELECT")
    bpy.context.view_layer.objects.active = bpy.context.selected_objects[0]
    bpy.ops.object.join()
    destination = (
        Path(__file__).resolve().parent.parent
        / "Embarcadero PlusD/Assets/Environment/Dock.glb"
    )
    destination.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(destination), export_format="GLB")


if __name__ == "__main__":
    main()

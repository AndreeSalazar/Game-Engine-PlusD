"""Bake static mesh transforms for PlusD and optionally preserve PBR maps."""

import argparse
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--pbr", action="store_true", help="preserve glTF material maps")
    parser.add_argument("--sink", type=float, default=0.0, metavar="METERS",
                        help="offset the baked mesh down from ground level")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    source, output = args.source.resolve(), args.output.resolve()
    if source == output or any(path.suffix.lower() != ".glb" for path in (source, output)):
        parser.error("provide distinct source and output GLB paths")
    if not math.isfinite(args.sink) or args.sink < 0:
        parser.error("sink must be a finite, nonnegative distance")

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(source))
    objects = tuple(bpy.context.scene.objects)
    if any(obj.type not in {"MESH", "EMPTY"} for obj in objects):
        raise ValueError("expected static mesh and transform nodes")
    if any(obj.animation_data or (obj.type == "MESH" and obj.data.shape_keys) for obj in objects):
        raise ValueError("animated or morphing meshes require a different export")

    bounds = [
        obj.matrix_world @ Vector(corner)
        for obj in objects if obj.type == "MESH" for corner in obj.bound_box
    ]
    if not bounds:
        raise ValueError("source has no mesh")
    center = [0.5 * (min(p[i] for p in bounds) + max(p[i] for p in bounds)) for i in range(2)]
    offset = Vector((-center[0], -center[1], -min(p.z for p in bounds) - args.sink))
    transforms = [(obj, obj.matrix_world.copy()) for obj in objects if obj.type == "MESH"]
    for obj, world in transforms:
        obj.data = obj.data.copy()
        obj.data.transform(Matrix.Translation(offset) @ world)
        if world.to_3x3().determinant() < 0:
            obj.data.flip_normals()
        obj.parent = None
        obj.matrix_world = Matrix.Identity(4)
    for obj in objects:
        if obj.type == "EMPTY":
            bpy.data.objects.remove(obj, do_unlink=True)

    for material in () if args.pbr else bpy.data.materials:
        if material.node_tree is None:
            continue
        for node in tuple(material.node_tree.nodes):
            if node.type == "GROUP":
                material.node_tree.nodes.remove(node)
                continue
            if node.type == "BSDF_PRINCIPLED":
                for socket in node.inputs:
                    if socket.name != "Base Color":
                        for link in tuple(socket.links):
                            material.node_tree.links.remove(link)
    output.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(output), export_format="GLB", export_animations=False,
        export_tangents=False, export_image_format="AUTO",
    )


if __name__ == "__main__":
    main()

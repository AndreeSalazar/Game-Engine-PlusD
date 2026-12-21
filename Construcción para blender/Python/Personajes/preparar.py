"""Prepare editable Blender studies from the Blender Studio CC0 bundle."""

import argparse
import hashlib
import json
from math import exp, isfinite
from pathlib import Path
import sys
from zipfile import ZipFile

import bpy
from mathutils import Matrix, Vector

GUIDE = Path(__file__).resolve().parents[3] / "docs/Guia de Modelos 3D Triple A"
BUNDLE = "human-base-meshes-bundle-v1.4.1"
MEMBER = BUNDLE + "/human_base_meshes_bundle.blend"
BUNDLE_SHA256 = "811f43accbb31a88266d932f8f5563b2d13586fca0ba2693aad1f5fe582b3515"
PROFILES = ("Anime", "Hiperrealista", "Glamur adulto")


def source_library():
    reference = GUIDE / "Referencias"
    archive = reference / (BUNDLE + ".zip")
    if not archive.is_file():
        raise FileNotFoundError(f"Descarga el paquete de Blender Studio en {archive}")
    with archive.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    if digest != BUNDLE_SHA256:
        raise ValueError(f"El SHA-256 del paquete no coincide: {digest}")
    with ZipFile(archive) as bundle:
        # Read the exact member and verify its CRC.
        dest = reference / MEMBER
        data = bundle.read(MEMBER)
    if dest.is_file() and dest.read_bytes() == data:
        return dest
    dest.parent.mkdir(parents=True, exist_ok=True)
    pending = dest.with_suffix(".tmp")
    pending.write_bytes(data)
    pending.replace(dest)
    return dest


def color_material(name, color, roughness):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*color, 1)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = mat.diffuse_color
    shader.inputs["Roughness"].default_value = roughness
    return mat


def bounds(obj):
    points = [obj.matrix_world @ vertex.co for vertex in obj.data.vertices]
    return (
        Vector(tuple(min(point[axis] for point in points) for axis in range(3))),
        Vector(tuple(max(point[axis] for point in points) for axis in range(3))),
    )


def load_figure(library, config):
    body_name = config["source"]
    names = [body_name, body_name + ".eye.L", body_name + ".eye.R"]
    with bpy.data.libraries.load(str(library), link=False) as (source, loaded):
        missing = set(names) - set(source.objects)
        if missing:
            raise ValueError(f"Objetos faltantes en la biblioteca: {sorted(missing)}")
        loaded.objects = names.copy()

    objects = loaded.objects
    if any(obj is None or obj.type != "MESH" for obj in objects):
        raise ValueError("La figura requiere un cuerpo y dos ojos de tipo malla")
    scene = bpy.context.scene
    collection = bpy.data.collections.new("Figura")
    scene.collection.children.link(collection)
    for obj in objects:
        collection.objects.link(obj)
    bpy.context.view_layer.update()
    transforms = [obj.matrix_world.copy() for obj in objects]
    body = objects[0]
    for obj, transform in zip(objects, transforms):
        obj.parent = None
        obj.animation_data_clear()
        obj.modifiers.clear()
        obj.hide_render = False
        obj.hide_viewport = False
        obj.hide_set(False)
        obj.matrix_world = transform
    bpy.context.view_layer.update()
    lo, hi = bounds(body)
    size = hi.z - lo.z
    if not isfinite(size) or size <= 0:
        raise ValueError("Altura de origen inválida")
    center = Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))
    normalize = Matrix.Scale(config["height_m"] / size, 4) @ Matrix.Translation(-center)
    clay = color_material("Arcilla del estudio", config["clay"], 0.69)
    eyes = color_material("Ojos del estudio", (0.22, 0.26, 0.30), 0.40)
    for index, (obj, transform) in enumerate(zip(objects, transforms)):
        obj.data.transform(normalize @ transform)
        obj.matrix_world = Matrix.Identity(4)
        obj.data.materials.clear()
        obj.data.materials.append(clay if index == 0 else eyes)
        for polygon in obj.data.polygons:
            polygon.material_index = 0
            polygon.use_smooth = True
        obj["Origen"] = names[index]
    body.name = "Cuerpo"
    objects[1].name = "Ojo.L"
    objects[2].name = "Ojo.R"

    if "waist_width" in config or "hip_width" in config:
        # A relative shape key preserves the neutral mesh and UVs for review.
        body.shape_key_add(name="Base", from_mix=False)
        shape = body.shape_key_add(name="Ajuste de silueta", from_mix=False)
        for point in shape.data:
            x, _, z = point.co
            height = z / config["height_m"]
            # Localize the adjustment around the torso to preserve hands in pose A.
            mask = exp(-((abs(x) / 0.20) ** 8))
            waist = (config.get("waist_width", 1) - 1) * exp(-((height - 0.60) / 0.055) ** 2)
            hip = (config.get("hip_width", 1) - 1) * exp(-((height - 0.52) / 0.060) ** 2)
            point.co.x *= 1 + mask * (waist + hip)
        shape.value = 1

    sub = body.modifiers.new("Suavizado de vista previa", "SUBSURF")
    sub.levels = config["subdivision"]
    sub.render_levels = config["subdivision"]
    bpy.context.view_layer.update()
    bpy.ops.object.select_all(action="DESELECT")
    body.select_set(True)
    bpy.context.view_layer.objects.active = body
    return body


def orient(obj, target):
    obj.rotation_euler = (Vector(target) - obj.location).to_track_quat("-Z", "Y").to_euler()


def studio(height):
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.world = bpy.data.worlds.new("Fondo neutro")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.08, 0.095, 0.12, 1)
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 20
    scene.cycles.use_denoising = True
    scene.render.resolution_x = 520
    scene.render.resolution_y = 800
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"

    for name, location, power, width in (
        ("Principal", (-1.8, -2.2, 2.8), 200, 1.6),
        ("Relleno", (2.4, -1.4, 1.8), 85, 2.0),
        ("Recorte", (0.3, 2.0, 2.5), 180, 1.5),
    ):
        data = bpy.data.lights.new(name, "AREA")
        data.energy = power
        data.shape = "DISK"
        data.size = width
        obj = bpy.data.objects.new(name, data)
        scene.collection.objects.link(obj)
        obj.location = location
        orient(obj, (0, 0, height / 2))

    center = height / 2
    head = height * 0.917
    views = (
        ("frente", (0, -4, center), center, height * 1.13),
        ("perfil", (4, 0, center), center, height * 1.13),
        ("espalda", (0, 4, center), center, height * 1.13),
        ("rostro", (1.2, -4, head), head, height * 0.29),
    )
    cameras = []
    for name, location, aim, scale in views:
        data = bpy.data.cameras.new(name)
        data.type = "ORTHO"
        data.ortho_scale = scale
        obj = bpy.data.objects.new(name, data)
        scene.collection.objects.link(obj)
        obj.location = location
        orient(obj, (0, 0, aim))
        cameras.append(obj)
    return cameras


def prepare(library, profile, destination, render):
    config = json.loads((GUIDE / "Femenina" / profile / "perfil.json").read_text(encoding="utf-8"))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    body = load_figure(library, config)
    scene = bpy.context.scene
    cameras = studio(config["height_m"])
    scene.camera = cameras[0]
    scene["Perfil"] = profile
    scene["Procedencia"] = f"Blender Studio {BUNDLE}, CC0-1.0"
    scene["Altura objetivo (m)"] = config["height_m"]
    destination.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = "//frente.png"
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                area.spaces.active.region_3d.view_perspective = "CAMERA"
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.preferences.filepaths.file_preview_type = "NONE"
    bpy.ops.wm.save_as_mainfile(filepath=str(destination / "Estudio.blend"), compress=True)
    print(f"{profile}: {len(body.data.vertices)} vértices, {len(body.data.uv_layers)} capas UV")
    if render:
        for view in cameras:
            scene.camera = view
            scene.render.filepath = str(destination / (view.name + ".png"))
            bpy.ops.render.render(write_still=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--perfil", choices=PROFILES)
    parser.add_argument("--sin-render", action="store_true")
    parser.add_argument("--salidas", type=Path, default=GUIDE / "Salidas")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    library = source_library()
    output = args.salidas.resolve()
    for profile in (args.perfil,) if args.perfil else PROFILES:
        prepare(library, profile, output / profile, not args.sin_render)


if __name__ == "__main__":
    main()

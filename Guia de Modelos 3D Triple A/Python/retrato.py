"""Build Sasha's editable head study in Blender. Dimensions are in meters."""

import argparse
import json
from math import acos, cos, exp, pi, sin, sqrt, tau
from pathlib import Path
import sys

import bmesh
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from preparar import GUIDE, color_material, load_figure, source_library

DESIGN = GUIDE / "Dibujo Manga o Realistic" / "Sasha"
OUTPUT = GUIDE / "Salidas" / "Sasha" / "Retrato"


def collection(name):
    result = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(result)
    return result


def move(obj, target):
    for source in tuple(obj.users_collection):
        source.objects.unlink(obj)
    target.objects.link(obj)


def surface(target, name, vertices, faces, mat):
    data = bpy.data.meshes.new(name)
    data.from_pydata(vertices, [], faces)
    data.update()
    obj = bpy.data.objects.new(name, data)
    target.objects.link(obj)
    data.materials.append(mat)
    for face in data.polygons:
        face.use_smooth = True
    return obj


def stroke(target, name, points, radius, mat):
    data = bpy.data.curves.new(name, "CURVE")
    data.dimensions = "3D"
    data.resolution_u = 16
    data.bevel_depth = radius
    data.bevel_resolution = 3
    spline = data.splines.new("BEZIER")
    spline.bezier_points.add(len(points) - 1)
    for point, coord in zip(spline.bezier_points, points, strict=True):
        point.co = coord
        point.handle_left_type = point.handle_right_type = "AUTO"
    obj = bpy.data.objects.new(name, data)
    target.objects.link(obj)
    data.materials.append(mat)
    return obj


def trim_body(body, cutoff):
    bm = bmesh.new()
    bm.from_mesh(body.data)
    bmesh.ops.bisect_plane(
        bm, geom=list(bm.verts) + list(bm.edges) + list(bm.faces),
        dist=0.00001, plane_co=(0, 0, cutoff), plane_no=(0, 0, 1),
        clear_inner=True,
    )
    bm.to_mesh(body.data)
    bm.free()
    body.data.update()


def reshape_face(body):
    body.shape_key_add(name="Base CC0", from_mix=False)
    shape = body.shape_key_add(name="Mandíbula de Sasha", from_mix=False)
    for vertex in shape.data:
        x, y, z = vertex.co
        lower_face = exp(-((z - 1.433) / .056)**4)
        front = max(0, min(1, (.042 - y) / .086))
        vertex.co.x = x * (1 - .14 * lower_face * front)
        ear = exp(-((z - 1.485) / .044)**4) * max(0, min(1, (abs(x) - .102) / .031))
        vertex.co.x *= 1 - .16 * ear
    shape.value = 1


def face_cast(body):
    bpy.context.view_layer.update()
    return BVHTree.FromObject(body, bpy.context.evaluated_depsgraph_get())


def on_face(tree, coordinates, lift=0.0007):
    points = []
    for x, z in coordinates:
        hit, normal, _, _ = tree.ray_cast((x, -0.42, z), (0, 1, 0))
        if hit is None:
            raise ValueError(f"Punto facial fuera de la malla: {(x, z)}")
        points.append(hit + normal * lift)
    return points


def facial_details(body, target, lips, ink):
    tree = face_cast(body)
    for side in (-1, 1):
        def path(name, points, thickness):
            xyz = on_face(tree, [(side * x, z) for x, z in points])
            return stroke(target, name, xyz, thickness, ink)

        path("Línea del implante", ((.035, 1.487), (.043, 1.472), (.063, 1.466), (.082, 1.479)), .0008)
        path("Marca superior", ((.057, 1.462), (.069, 1.469), (.086, 1.480)), .0025)
        path("Marca inferior", ((.062, 1.450), (.075, 1.457), (.091, 1.470)), .0022)
        path("Delineado", ((.026, 1.516), (.036, 1.524), (.052, 1.532), (.068, 1.533), (.085, 1.530)), .0024)
    mouth = ((-.022, 1.424), (-.013, 1.421), (0, 1.422), (.013, 1.421), (.022, 1.424))
    stroke(target, "Labios · línea", on_face(tree, mouth, 0.00035), .00105, lips)


def iris(eye, target, z, radius, mats):
    xyz = [v.co for v in eye.data.vertices]
    limits = [(min(p[i] for p in xyz), max(p[i] for p in xyz)) for i in range(3)]
    center = [(a + b) / 2 for a, b in limits]
    ry = (limits[1][1] - limits[1][0]) / 2
    rz = (limits[2][1] - limits[2][0]) / 2
    rx = (limits[0][1] - limits[0][0]) / 2
    vertices, faces = [], []
    count = 64
    bands = (0.001, 0.26, 0.43, 0.79, 0.92, 1.0)
    for fraction in bands:
        for i in range(count):
            a = tau * i / count
            x = center[0] + cos(a) * radius * fraction
            iz = z + sin(a) * radius * fraction
            d = ((x - center[0]) / rx)**2 + ((iz - center[2]) / rz)**2
            y = center[1] - ry * sqrt(max(0.0, 1.0 - d)) - 0.0034
            vertices.append((x, y, iz))
    faces.append(tuple(range(count)))
    for ring in range(len(bands) - 1):
        for i in range(count):
            a = ring * count + i
            b = ring * count + (i + 1) % count
            faces.append((a, a + count, b + count, b))
    obj = surface(target, "Iris · " + eye.name, vertices, faces, mats[0])
    for mat in mats[1:]:
        obj.data.materials.append(mat)
    for face in list(obj.data.polygons)[1:]:
        face.material_index = (face.index - 1) // count


def hair_position(data, angle, t, added=0.0, hem=0.0):
    center, radii = data["centro"], data["radios"]
    # Keep the fringe level across both eyes. Bend into the side locks at the temples.
    front = max(0.0, min(1.0, (cos(angle) - .30) / .50))
    front = front * front * (3 - 2 * front)
    end = data["fin_nuca"] + (data["fin_laterales"] - data["fin_nuca"]) * abs(sin(angle))
    end += (data["fin_flequillo"] - end) * front
    end += (0.0022 * cos(17 * angle) + 0.001 * cos(43 * angle) + hem) * t**4
    polar = 0.015 + t * (acos((end - center[2]) / radii[2]) - 0.015)
    # Guide the mass inward at the tips, leaving a rounded bob above them.
    drift = angle + 0.12 * sin(angle) * t * (1 - t)
    fullness = 1.0 + .035 * sin(pi * t) - .06 * t**6
    x = center[0] + (radii[0] * fullness + added) * sin(polar) * sin(drift)
    y = center[1] - (radii[1] * fullness + added) * sin(polar) * cos(drift)
    z = center[2] + (radii[2] + added) * cos(polar)
    return x, y, z


def hairstyle(target, data, cap, locks):
    sectors, rows = 128, 40
    vertices = [
        hair_position(data, tau * i / sectors, j / rows)
        for j in range(rows + 1) for i in range(sectors)
    ]
    faces = [tuple(range(sectors))]
    for j in range(rows):
        for i in range(sectors):
            a, b = j * sectors + i, j * sectors + (i + 1) % sectors
            faces.append((a, a + sectors, b + sectors, b))
    obj = surface(target, "Bob · masa principal", vertices, faces, cap)
    solid = obj.modifiers.new("Espesor del pelo", "SOLIDIFY")
    solid.thickness = 0.002
    for index in range(43):
        a = tau * index / 43
        sections = 26
        ribbon = []
        for j in range(sections + 1):
            t = .14 + j / sections * .86
            for i in range(7):
                across = i / 3 - 1
                width = .071 * (0.38 + .62 * sin(pi * t * .87))
                offset = .00125 * (1 - across**2) * sin(pi * (t + .05) / 1.15)
                sweep = .20 * (1 - t) * sin(a)
                ribbon.append(hair_position(data, a + width * across + sweep, t, offset + .00025))
        quads = [
            (j * 7 + i, (j + 1) * 7 + i, (j + 1) * 7 + i + 1, j * 7 + i + 1)
            for j in range(sections) for i in range(6)
        ]
        surface(target, f"Mechón {index + 1:02}", ribbon, quads, locks[index % len(locks)])


def collar(body, target, fabric, lining, trim):
    sectors = 50
    rows = []
    # Leave the closure open at the front. The collar rises on the back.
    for rx, ry, cy, z, rise in (
        (.112, .103, .027, 1.252, .005),
        (.106, .095, .028, 1.292, .010),
        (.091, .082, .028, 1.326, .026),
    ):
        rows.append([
            (rx * sin(a), cy - ry * cos(a), z + rise * (1 - cos(a)) / 2)
            for a in (.37 + (tau - .74) * i / sectors for i in range(sectors + 1))
        ])
    n = sectors + 1
    faces = [(j * n + i, j * n + i + 1, (j + 1) * n + i + 1, (j + 1) * n + i)
             for j in range(2) for i in range(sectors)]
    obj = surface(target, "Chaqueta · cuello abierto", sum(rows, []), faces, fabric)
    obj.data.materials.append(lining)
    solid = obj.modifiers.new("Forro", "SOLIDIFY")
    solid.thickness = .005
    solid.material_offset = 1
    bevel = obj.modifiers.new("Canto", "BEVEL")
    bevel.width = .0015
    bevel.segments = 3
    stroke(target, "Costura del cuello", rows[-1], .0018, trim)
    tree = face_cast(body)
    choker = []
    for i in range(49):
        angle = tau * i / 48
        x, y = sin(angle), -cos(angle)
        z = 1.353 - .006 * max(0, cos(angle))
        hit, normal, _, _ = tree.ray_cast((x * .20, .028 + y * .20, z), (-x, -y, 0))
        if hit is None:
            raise ValueError("La gargantilla no alcanza la malla del cuello")
        choker.append(hit + .002 * normal)
    stroke(target, "Gargantilla", choker, .0025, trim)


def garment_material(body, skin, cloth, suit):
    # Store the garment masks on the underlying bust so the edge stays smooth
    # through subdivision. The standing collar remains separate geometry.
    mesh = body.data
    mask = mesh.attributes.new("Prendas", "FLOAT_VECTOR", "POINT")
    for vertex, value in zip(mesh.vertices, mask.data, strict=True):
        x, y, z = vertex.co
        neckline = 1.322 - .056 * exp(-(x / .072)**2)
        clothing = max(0, min(1, (neckline - z) / .006 + .5))
        opening = max(0, min(1, (.107 - abs(x)) / .018 + .5))
        front = max(0, min(1, (.024 - y) / .025))
        value.vector = (clothing, clothing * opening * front, 0)
    nodes, links = skin.node_tree.nodes, skin.node_tree.links
    skin_shader = nodes["Principled BSDF"]
    output = nodes["Material Output"]
    attribute = nodes.new("ShaderNodeAttribute")
    attribute.attribute_name = "Prendas"
    channels = nodes.new("ShaderNodeSeparateXYZ")
    links.new(attribute.outputs["Vector"], channels.inputs[0])
    previous = skin_shader.outputs[0]
    for channel, material in (("X", cloth), ("Y", suit)):
        source = material.node_tree.nodes["Principled BSDF"]
        shader = nodes.new("ShaderNodeBsdfPrincipled")
        for field in ("Base Color", "Roughness"):
            shader.inputs[field].default_value = source.inputs[field].default_value
        mix = nodes.new("ShaderNodeMixShader")
        links.new(channels.outputs[channel], mix.inputs[0])
        links.new(previous, mix.inputs[1])
        links.new(shader.outputs[0], mix.inputs[2])
        previous = mix.outputs[0]
    links.new(previous, output.inputs["Surface"])


def light(target, name, position, aim, watts, size, color):
    data = bpy.data.lights.new(name, "AREA")
    data.energy, data.size, data.color = watts, size, color
    obj = bpy.data.objects.new(name, data)
    target.objects.link(obj)
    obj.location = position
    obj.rotation_euler = (Vector(aim) - obj.location).to_track_quat("-Z", "Y").to_euler()
    return obj


def studio(target, resolution):
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.world = bpy.data.worlds.new("Fondo azul nocturno")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (.022, .027, .053, 1)
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 32
    scene.cycles.use_denoising = True
    scene.render.resolution_x = resolution
    scene.render.resolution_y = resolution
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    aim = (0, 0, 1.47)
    lights = [
        light(target, "Principal", (-.37, -.60, 1.89), aim, 23, .40, (1, .85, .94)),
        light(target, "Relleno", (.46, -.40, 1.57), aim, 11, .48, (.63, .78, 1)),
        light(target, "Borde rosa", (.38, .23, 1.80), aim, 38, .25, (1, .09, .56)),
        light(target, "Borde cian", (-.42, .11, 1.63), aim, 18, .24, (.12, .66, 1)),
    ]
    views = []
    for name, position in (
        ("01-tres-cuartos", (.43, -1.10, 1.53)),
        ("02-frente", (0, -1.3, 1.46)),
        ("03-perfil", (1.3, 0, 1.46)),
        ("04-espalda", (0, 1.3, 1.46)),
    ):
        data = bpy.data.cameras.new(name)
        data.type, data.ortho_scale = "ORTHO", .56
        obj = bpy.data.objects.new(name, data)
        target.objects.link(obj)
        obj.location = position
        obj.rotation_euler = (Vector((0, 0, 1.459)) - obj.location).to_track_quat("-Z", "Y").to_euler()
        views.append(obj)
    scene.camera = views[0]
    return views, lights


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--salida", type=Path, default=OUTPUT)
    parser.add_argument("--resolucion", type=int, default=800)
    parser.add_argument("--sin-render", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    output = args.salida.resolve()
    output.mkdir(parents=True, exist_ok=True)
    settings = json.loads((DESIGN / "retrato.json").read_text(encoding="utf-8"))
    design = json.loads((DESIGN / "sasha.json").read_text(encoding="utf-8"))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    config = {"source": "GEO-body_female_stylized", "height_m": settings["escala_m"],
              "clay": (.7, .43, .36), "subdivision": 2}
    body = load_figure(source_library(), config)
    base = bpy.data.collections["Figura"]
    base.name = "01 · Rostro y soporte"
    eyes_layer = collection("02 · Ojos e iris")
    face_layer = collection("03 · Marcas y maquillaje")
    hair_layer = collection("04 · Pelo")
    clothing = collection("05 · Cuello y gargantilla")
    stage = collection("06 · Cámaras e iluminación")
    eyes = [base.objects[name] for name in ("Ojo.L", "Ojo.R")]
    trim_body(body, settings["corte_z"])
    reshape_face(body)
    skin = body.data.materials[0]
    skin_shader = skin.node_tree.nodes["Principled BSDF"]
    skin_shader.inputs["Subsurface Weight"].default_value = .075
    skin_shader.inputs["Roughness"].default_value = .46
    cloth = color_material("Rosa · tejido", (.59, .093, .35), .68)
    suit = color_material("Traje · azul negro", (.009, .010, .028), .33)
    garment_material(body, skin, cloth, suit)
    sclera = color_material("Esclerótica", (.68, .73, .82), .25)
    inks = [color_material(name, color, .27) for name, color in (
        ("Pupila", (.008, .005, .023)), ("Anillo rosa", (.46, .025, .23)),
        ("Iris cian", (.025, .55, .74)), ("Borde violeta", (.053, .035, .22)),
        ("Limbo oscuro", (.011, .013, .059)),
    )]
    for eye in eyes:
        move(eye, eyes_layer)
        eye.data.materials[0] = sclera
        iris(eye, eyes_layer, settings["altura_ojos"], settings["radio_iris"], inks)
    ink = color_material("Implantes · ciruela", (.041, .015, .072), .43)
    facial_details(body, face_layer, color_material("Labios", (.35, .086, .105), .47), ink)
    hair_base = color_material("Pelo · negro violeta", (.006, .004, .016), .36)
    strands = [color_material(f"Pelo · tono {i}", (.007 + i*.001, .004 + i*.0006, .017 + i*.003), .34)
               for i in range(3)]
    hairstyle(hair_layer, settings["pelo"], hair_base, strands)
    collar(body, clothing, cloth, color_material("Forro lila", (.63, .37, .61), .7),
           color_material("Ribete magenta", (.55, .023, .16), .43))
    views, lights = studio(stage, args.resolucion)
    scene = bpy.context.scene
    scene["Referencia de diseño"] = design["origen_dibujo"]
    scene["Etapa"] = "Estudio de cabeza por capas"
    scene.render.filepath = "//01-tres-cuartos.png"
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                area.spaces.active.region_3d.view_perspective = "CAMERA"
                area.spaces.active.shading.color_type = "MATERIAL"
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.preferences.filepaths.file_preview_type = "NONE"
    bpy.ops.wm.save_as_mainfile(filepath=str(output / "Sasha - Retrato.blend"), compress=True)
    if not args.sin_render:
        for view in views:
            scene.camera = view
            scene.render.filepath = str(output / (view.name + ".png"))
            bpy.ops.render.render(write_still=True)
        lights[2].hide_render = lights[3].hide_render = True
        for key in lights[:2]:
            key.data.color = (1, 1, 1)
        scene.camera = views[0]
        scene.render.filepath = str(output / "05-luz-neutra.png")
        bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()

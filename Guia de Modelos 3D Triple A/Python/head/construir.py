"""Build the independent Sasha head study and compare it to the design sheet."""

import argparse
from base64 import b64encode
from bisect import bisect_right
from hashlib import sha256
import json
from math import cos, exp, isfinite, sin, tau
from pathlib import Path
import sys

import bmesh
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from preparar import color_material, load_figure, source_library

sys.path.insert(0, str(Path(__file__).resolve().parent))
from guia import OUTPUT, SASHA, compare, load_landmarks, read_json


def layer(name):
    result = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(result)
    return result


def isolate_neck(head, height):
    bm = bmesh.new()
    bm.from_mesh(head.data)
    try:
        result = bmesh.ops.bisect_plane(
            bm, geom=list(bm.verts) + list(bm.edges) + list(bm.faces),
            dist=0.000001, plane_co=(0, 0, height), plane_no=(0, 0, 1), clear_inner=True,
        )
        rim = [edge for edge in result["geom_cut"] if isinstance(edge, bmesh.types.BMEdge) and edge.is_boundary]
        if len(rim) < 3 or any(abs(vertex.co.z - height) > 0.00001 for edge in rim for vertex in edge.verts):
            raise ValueError("El corte debe producir un borde en la base del cuello")
        group = head.vertex_groups.new(name="Unión al cuello")
        weights = bm.verts.layers.deform.verify()
        for vertex in {vertex for edge in rim for vertex in edge.verts}:
            vertex[weights][group.index] = 1
        bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
        bm.to_mesh(head.data)
        head.data.update()
    finally:
        bm.free()


def section_shape(rows, z):
    i = max(0, min(len(rows) - 2, bisect_right([r[0] for r in rows], z) - 1))
    a, b = rows[i], rows[i + 1]
    before, after = rows[max(0, i - 1)], rows[min(len(rows) - 1, i + 2)]
    delta = b[0] - a[0]
    t = max(0, min(1, (z - a[0]) / delta))
    out = []
    for col in range(1, 5):
        start, end = a[col], b[col]
        left = delta * (end - before[col]) / (b[0] - before[0])
        right = delta * (after[col] - start) / (after[0] - a[0])
        value = (
            (2*t**3 - 3*t**2 + 1) * start + (t**3 - 2*t**2 + t) * left
            + (-2*t**3 + 3*t**2) * end + (t**3 - t**2) * right
        )
        out.append(max(min(start, end), min(max(start, end), value)))
    return out


def reshape_head(head, rows, details):
    if any(a[0] >= b[0] or a[1] >= b[1] for a, b in zip(rows, rows[1:])):
        raise ValueError("Las alturas de las secciones deben crecer")
    head.shape_key_add(name="Base CC0 recortada", from_mix=False)
    fitted = head.shape_key_add(name="Bóveda, cara y mandíbula", from_mix=False)
    for vertex in fitted.data:
        x, y, z = vertex.co
        height, width, face_depth, rear_depth = section_shape(rows, z)
        ear = max(0, min(1, (abs(x) - .095) / .038)) * exp(-((z - 1.498) / .061)**4)
        anterior = max(0, min(1, (-y - .04) / .04))
        lips = .005 * exp(-((z - 1.427) / .010)**2 - (x / .039)**4)
        nose_base = .004 * exp(-((z - 1.451) / .009)**2 - (x / .019)**4)
        vertex.co = (
            x * width * (1 - .20 * ear),
            y * (face_depth if y < 0 else rear_depth),
            height + (1.503 - height) * .17 * ear + anterior * (lips + nose_base),
        )
    fitted.value = 1
    # Keep this correction additive and editable on top of the volume study.
    detail = head.shape_key_add(name="Nariz, labios y transición de mandíbula", from_mix=False)
    nose = details["base_nasal"]
    lips = details["labios"]
    jaw = details["mandibula"]
    for vertex, fitted_vertex in zip(detail.data, fitted.data, strict=True):
        x, y, z = fitted_vertex.co
        front = max(0, min(1, (-y - .037) / .038))
        lift = nose["subir_m"] * exp(-((z - nose["altura_m"]) / nose["radio_z_m"])**2
                                     - (x / nose["radio_x_m"])**4)
        mouth = exp(-((z - lips["altura_m"]) / lips["radio_z_m"])**2
                    - (x / lips["radio_x_m"])**4)
        side = exp(-((abs(x) - jaw["centro_x_m"]) / jaw["radio_x_m"])**2)
        narrow = jaw["reduccion"] * side * exp(-((z - jaw["altura_m"]) / jaw["radio_z_m"])**2)
        vertex.co = (
            x * (1 - narrow * front),
            y + lips["retraer_m"] * mouth * front,
            z + (lift - lips["bajar_m"] * mouth) * front,
        )
    detail.relative_key = fitted
    detail.value = 1


def prepare_eyes(eyes, target, rows, material):
    prepared = []
    for eye in eyes:
        points = [v.co.copy() for v in eye.data.vertices]
        low = Vector([min(p[i] for p in points) for i in range(3)])
        high = Vector([max(p[i] for p in points) for i in range(3)])
        center = (low + high) / 2
        radii = (high - low) / 2
        z, width, front, _ = section_shape(rows, center.z)
        name = eye.name
        bpy.data.objects.remove(eye, do_unlink=True)
        bpy.ops.mesh.primitive_uv_sphere_add(segments=48, ring_count=32)
        globe = bpy.context.object
        globe.name = name
        for old in tuple(globe.users_collection):
            old.objects.unlink(globe)
        target.objects.link(globe)
        for vertex in globe.data.vertices:
            x, y, v = vertex.co
            vertex.co = (
                x * radii.x * .86 + center.x * width,
                y * radii.y * .87 + center.y * front,
                v * radii.z * .87 + z,
            )
        globe.data.materials.append(material)
        for face in globe.data.polygons:
            face.use_smooth = True
        prepared.append(globe)
    return prepared


def evaluated_tree(obj):
    return BVHTree.FromObject(obj, bpy.context.evaluated_depsgraph_get())


def cast(tree, origin, direction):
    point, _, _, _ = tree.ray_cast(origin, direction)
    if point is None:
        raise ValueError(f"No se encontró superficie desde {origin}")
    return point


def bezier(target, name, points, material, closed=False):
    data = bpy.data.curves.new(name, "CURVE")
    data.dimensions = "3D"
    data.resolution_u = 10
    data.bevel_depth = .00075
    data.bevel_resolution = 2
    spline = data.splines.new("BEZIER")
    spline.bezier_points.add(len(points) - 1)
    for point, position in zip(spline.bezier_points, points, strict=True):
        point.co = position
        point.handle_left_type = point.handle_right_type = "AUTO"
    spline.use_cyclic_u = closed
    obj = bpy.data.objects.new(name, data)
    target.objects.link(obj)
    data.materials.append(material)


def guide_curves(tree, target):
    accent = color_material("Guía · arcilla azul", (.038, .34, .56), .55)
    for name, height, cy in (
        ("Bóveda · sección superior", 1.606, .035),
        ("Bóveda · sección media", 1.552, .028),
        ("Arco cigomático · sección", 1.499, .020),
        ("Unión al cuello · sección", 1.349, .031),
    ):
        center = Vector((0, cy, height))
        points = []
        for i in range(48):
            a = tau * i / 48
            direction = Vector((sin(a), -cos(a), 0))
            points.append(cast(tree, center + .35 * direction, -direction) + .001 * direction)
        bezier(target, name, points, accent, closed=True)

    heights = (1.490, 1.515, 1.542, 1.573, 1.602, 1.625, 1.645, 1.653)
    for name, sign in (("Frente · curva media", -1), ("Occipucio · curva media", 1)):
        points = [cast(tree, (0, .4 * sign, z), (0, -sign, 0)) + Vector((0, .001 * sign, 0))
                  for z in heights]
        bezier(target, name, points, accent)
    for sign, label in ((1, "izquierdo"), (-1, "derecho")):
        points = [cast(tree, (sign*x, -.4, z), (0, 1, 0)) + Vector((0, -.001, 0))
                  for x, z in ((0, 1.428), (.021, 1.437), (.040, 1.449), (.060, 1.462), (.074, 1.475))]
        bezier(target, f"Mandíbula · lado {label}", points, accent)


def front_surface(tree, x, z):
    return cast(tree, (x, -.4, z), (0, 1, 0))


def lip_contact(tree, probe):
    # The first hits jump into the mouth at the opening. Measure the two
    # adjacent skin edges, avoiding the groove above the upper lip.
    samples = [front_surface(tree, 0, probe["inicio_m"] + i * probe["paso_m"])
               for i in range(probe["muestras"])]
    interior = [i for i, point in enumerate(samples) if point.y > probe["profundidad_limite_m"]]
    if (not interior or interior[0] == 0 or interior[-1] == len(samples) - 1
            or len(interior) != interior[-1] - interior[0] + 1):
        raise ValueError("No se pudo delimitar un único cierre entre los labios")
    return (samples[interior[0] - 1] + samples[interior[-1] + 1]) / 2


def marks(head, eyes, target, probe):
    """Sample real mesh surfaces in windows that enclose the donor features."""
    tree = evaluated_tree(head)
    gaze = []
    for eye in sorted(eyes, key=lambda obj: sum(v.co.x for v in obj.data.vertices)):
        # The neutral globes use the point where the forward viewing axis meets the surface.
        surface = [v.co for v in eye.data.vertices]
        x = (min(v.x for v in surface) + max(v.x for v in surface)) / 2
        z = (min(v.z for v in surface) + max(v.z for v in surface)) / 2
        gaze.append(front_surface(evaluated_tree(eye), x, z))
    nose = min((front_surface(tree, 0, 1.474 + i*.0005) for i in range(39)), key=lambda p: p.y)
    # Scan beneath the tip for the curvature change at the base of the nose.
    samples = [front_surface(tree, 0, 1.474 + i*.00025) for i in range(48)]
    base = max(samples[1:-1], key=lambda p: p.y)
    mouth = lip_contact(tree, probe)
    # Scan upward in front of the neck. Report the lowest jaw point in this strip.
    chin = min((cast(tree, (0, -.055 - i*.0005, 1.350), (0, 0, 1))
                for i in range(13)), key=lambda p: p.z)
    measured = {
        "Frente": dict(zip(
            ("iris_izq_imagen", "iris_der_imagen", "base_nariz", "centro_boca", "menton"),
            (*gaze, base, mouth, chin), strict=True,
        )),
        "Perfil": dict(zip(
            ("iris_visible", "punta_nariz", "cierre_labios", "menton"),
            (gaze[0], nose, mouth, chin), strict=True,
        )),
    }
    for view, points in measured.items():
        for name, point in points.items():
            obj = bpy.data.objects.new(f"{view} · {name}", None)
            target.objects.link(obj)
            obj.empty_display_type = "SPHERE"
            obj.empty_display_size = .0015
            obj.location = point
    return measured


def write_measurements(measured, frames, height, out):
    pixels = {}
    for name, points in measured.items():
        frame = frames[name]
        scale = height / (frame["suelo_y"] - frame["coronilla_y"])
        pixels[name] = {
            key: [round(frame["eje_x"] + (p.x if name == "Frente" else -p.y) / scale, 2),
                  round(frame["suelo_y"] - p.z / scale, 2)]
            for key, p in points.items()
        }
    (out / "Mediciones.json").write_text(json.dumps(pixels, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return pixels


def studio(target, frames, sheet, height, size):
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.world = bpy.data.worlds.new("Fondo neutro")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (.058, .067, .078, 1)
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 24
    scene.cycles.use_denoising = True
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    for name, location, power, width in (
        ("Principal", (-.43, -.52, 1.93), 20, .39),
        ("Relleno", (.52, -.29, 1.58), 8, .43),
        ("Recorte neutro", (.24, .43, 1.84), 16, .38),
    ):
        data = bpy.data.lights.new(name, "AREA")
        data.energy, data.size = power, width
        obj = bpy.data.objects.new(name, data)
        target.objects.link(obj)
        obj.location = location
        obj.rotation_euler = (Vector((0, 0, 1.50)) - obj.location).to_track_quat("-Z", "Y").to_euler()
    views = {}
    for name, direction in (
        ("Frente", (0, -1, 0)), ("Perfil", (-1, 0, 0)),
        ("Tres cuartos", (-.52, -1, .07)), ("Espalda", (0, 1, 0)),
    ):
        center = Vector((0, 0, 1.501))
        ortho_scale = .331
        if name in sheet["vistas"]:
            left, top, right, bottom = sheet["vistas"][name]["recorte"]
            frame = frames[name]
            # Expand the reference crop for the full neck while preserving its axes.
            bottom += 78
            scale = height / (frame["suelo_y"] - frame["coronilla_y"])
            u = ((left + right) / 2 - frame["eje_x"]) * scale
            center = Vector((u, 0, 0)) if name == "Frente" else Vector((0, -u, 0))
            center.z = (frame["suelo_y"] - (top + bottom) / 2) * scale
            ortho_scale = max(right - left, bottom - top) * scale
        data = bpy.data.cameras.new(name)
        data.type, data.ortho_scale = "ORTHO", ortho_scale
        obj = bpy.data.objects.new(name, data)
        target.objects.link(obj)
        obj.location = center + Vector(direction)
        obj.rotation_euler = (center - obj.location).to_track_quat("-Z", "Y").to_euler()
        views[name] = obj
    scene.camera = views["Tres cuartos"]
    return views


def overlay(out, sheet, source, frames, views, height, pixels):
    raw = (SASHA / "Referencias locales" / source["archivo"]).read_bytes()
    if sha256(raw).hexdigest() != source["sha256"]:
        raise ValueError("Cambió la lámina de referencia")
    reference = "data:image/webp;base64," + b64encode(raw).decode("ascii")
    svg = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="1020" height="575" viewBox="0 0 1020 575">',
        '<rect width="1020" height="575" fill="#edf0f2"/>',
        '<g font-family="Segoe UI,Arial" fill="#172732">',
        '<text x="24" y="37" font-size="25" font-weight="bold">Sasha · Comparación de la malla en arcilla</text>',
        '<text x="24" y="546" font-size="15">Magenta: lámina. Azul: superficie medida. El cabello del dibujo oculta la bóveda.</text>',
    ]
    for index, name in enumerate(("Frente", "Perfil")):
        camera = views[name]
        frame = frames[name]
        scale = height / (frame["suelo_y"] - frame["coronilla_y"])
        span = camera.data.ortho_scale / scale
        u = camera.location.x if name == "Frente" else -camera.location.y
        left = frame["eje_x"] + u / scale - span / 2
        top = frame["suelo_y"] - camera.location.z / scale - span / 2
        render = "data:image/png;base64," + b64encode((out / f"{name}.png").read_bytes()).decode("ascii")
        x = 24 + index*508
        svg.extend((
            f'<text x="{x}" y="71" font-size="18">{name}</text>',
            f'<svg x="{x}" y="83" width="455" height="440" viewBox="{left:.3f} {top:.3f} {span:.3f} {span:.3f}">',
            f'<image x="{left:.3f}" y="{top:.3f}" width="{span:.3f}" height="{span:.3f}" href="{render}"/>',
            f'<image width="{source["ancho"]}" height="{source["alto"]}" opacity=".30" href="{reference}"/>',
        ))
        for key, mark in sheet["vistas"][name]["hitos"].items():
            tx, ty = mark["px"]
            px, py = pixels[name][key]
            svg.extend((
                f'<line x1="{tx}" y1="{ty}" x2="{px}" y2="{py}" stroke="#272830" stroke-width="1"/>',
                f'<circle cx="{tx}" cy="{ty}" r="2.6" fill="#e91b90"/>',
                f'<circle cx="{px}" cy="{py}" r="2" fill="#0079c2"/>',
            ))
        svg.append("</svg>")
    svg.append("</g></svg>")
    (out / "Comparacion.svg").write_text("\n".join(svg), encoding="utf-8")


def validate(head, stage):
    if len(stage.objects) != 7 or not head.data.uv_layers:
        raise ValueError("El archivo requiere cuatro cámaras, tres luces y UV")
    if not all(isfinite(value) for vertex in head.data.vertices for value in vertex.co):
        raise ValueError("La malla contiene una coordenada inválida")
    bm = bmesh.new()
    bm.from_mesh(head.data)
    try:
        for edge in bm.edges:
            if len(edge.link_faces) > 2 or not edge.link_faces:
                raise ValueError("Hay una arista con conectividad inválida")
    finally:
        bm.free()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--salida", type=Path, default=OUTPUT / "Revision 04")
    parser.add_argument("--resolucion", type=int, choices=(512, 800), default=800)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    out = args.salida.resolve()
    if (out / "Sasha - Cabeza.blend").exists():
        raise FileExistsError("El .blend ya existe. Elige otra carpeta con --salida.")
    out.mkdir(parents=True, exist_ok=True)
    shape = read_json(SASHA / "forma-cabeza.json")
    design = read_json(SASHA / "sasha.json")
    sheet, source, scales = load_landmarks()
    height = design["altura_trabajo_m"]
    frames = {view["nombre"]: view for view in design["vistas"]}
    bpy.ops.wm.read_factory_settings(use_empty=True)
    head = load_figure(source_library(), {
        "source": shape["base"], "height_m": shape["altura_base_m"],
        "clay": (.48, .43, .38), "subdivision": 2,
    })
    head.name = "Cabeza y cuello"
    bpy.data.collections["Figura"].name = "01 · Malla continua"
    eyes = [bpy.data.objects[name] for name in ("Ojo.L", "Ojo.R")]
    eye_layer = layer("02 · Globos oculares")
    guides = layer("03 · Curvas de revisión")
    probes = layer("04 · Puntos medidos")
    stage = layer("05 · Cámaras y luces")
    isolate_neck(head, shape["corte_cuello_m"])
    reshape_head(head, shape["secciones"], shape["detalle"])
    eyes = prepare_eyes(eyes, eye_layer, shape["secciones"],
                        color_material("Globos · arcilla clara", (.59, .57, .54), .58))
    bpy.context.view_layer.update()
    guide_curves(evaluated_tree(head), guides)
    points = marks(head, eyes, probes, shape["sonda_labios"])
    pixels = write_measurements(points, frames, height, out)
    result = compare(sheet, source, scales, pixels)
    views = studio(stage, frames, sheet, height, args.resolucion)
    validate(head, stage)
    scene = bpy.context.scene
    scene["Referencia de diseño"] = design["origen_dibujo"]
    scene["Bóveda"] = "La lámina oculta el cráneo. La sección superior es una decisión del estudio."
    scene["Medición"] = "Sondas de superficie y ejes oculares. Revisar cada punto frente al dibujo."
    for obj in (*guides.objects, *probes.objects):
        obj.hide_render = True
        obj.hide_set(True)
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                area.spaces.active.region_3d.view_perspective = "CAMERA"
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.preferences.filepaths.file_preview_type = "NONE"
    bpy.ops.wm.save_as_mainfile(filepath=str(out / "Sasha - Cabeza.blend"), compress=True)
    for name, view in views.items():
        scene.camera = view
        scene.render.filepath = str(out / (name + ".png"))
        bpy.ops.render.render(write_still=True)
    scene.camera = views["Tres cuartos"]
    for obj in guides.objects:
        obj.hide_render = False
    scene.render.filepath = str(out / "Curvas.png")
    bpy.ops.render.render(write_still=True)
    overlay(out, sheet, source, frames, views, height, pixels)
    print("Estado de la comparación:", "dentro de las bandas" if result == 0 else "requiere revisión")


if __name__ == "__main__":
    main()

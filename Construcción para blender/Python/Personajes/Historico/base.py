"""Editable adult figure study. Blender coordinates in meters, facing -Y."""

import math
from pathlib import Path
import sys

import bmesh
import bpy
from mathutils import Vector


# Ring rows: height, X center, Y center, half-width, front depth, back depth.
# The landmarks are design choices for this figure, not universal proportions.
TORSO = [
    (0.854, 0, 0.007, 0.035, 0.049, 0.047),
    (0.886, 0, 0.015, 0.114, 0.071, 0.081),
    (0.923, 0, 0.016, 0.146, 0.084, 0.093),
    (0.978, 0, 0.009, 0.163, 0.085, 0.106),
    (1.030, 0, 0.001, 0.154, 0.080, 0.099),
    (1.080, 0, 0.000, 0.132, 0.072, 0.087),
    (1.139, 0, 0.004, 0.112, 0.067, 0.076),
    (1.190, 0, 0.009, 0.119, 0.071, 0.079),
    (1.245, 0, 0.011, 0.139, 0.080, 0.084),
    (1.299, 0, 0.011, 0.150, 0.088, 0.088),
    (1.351, 0, 0.013, 0.158, 0.083, 0.089),
    (1.402, 0, 0.014, 0.161, 0.070, 0.082),
    (1.446, 0, 0.013, 0.151, 0.055, 0.069),
    (1.470, 0, 0.011, 0.111, 0.047, 0.057),
    (1.492, 0, 0.010, 0.053, 0.039, 0.044),
    (1.541, 0, 0.004, 0.041, 0.039, 0.041),
    (1.571, 0, 0.003, 0.046, 0.042, 0.045),
]
LEG = [
    (0.068, 0.097, 0.007, 0.036, 0.040, 0.033),
    (0.124, 0.095, 0.009, 0.036, 0.035, 0.034),
    (0.207, 0.094, 0.014, 0.045, 0.042, 0.045),
    (0.304, 0.092, 0.023, 0.058, 0.046, 0.058),
    (0.398, 0.090, 0.013, 0.058, 0.050, 0.050),
    (0.467, 0.088, -0.001, 0.050, 0.053, 0.040),
    (0.511, 0.086, -0.007, 0.052, 0.057, 0.042),
    (0.561, 0.082, -0.004, 0.060, 0.059, 0.048),
    (0.635, 0.079, 0.003, 0.067, 0.069, 0.061),
    (0.722, 0.079, 0.014, 0.078, 0.084, 0.073),
    (0.803, 0.080, 0.014, 0.089, 0.088, 0.081),
    (0.874, 0.083, 0.015, 0.084, 0.087, 0.089),
    (0.929, 0.082, 0.022, 0.081, 0.081, 0.087),
    (0.972, 0.078, 0.021, 0.075, 0.064, 0.075),
    (1.000, 0.068, 0.016, 0.047, 0.048, 0.056),
]
ARM = [
    (0.925, 0.363, -0.012, 0.026, 0.020, 0.019),
    (0.969, 0.349, -0.007, 0.026, 0.024, 0.021),
    (1.028, 0.327, 0.000, 0.032, 0.029, 0.028),
    (1.097, 0.302, 0.011, 0.041, 0.038, 0.034),
    (1.152, 0.278, 0.014, 0.043, 0.036, 0.038),
    (1.189, 0.260, 0.022, 0.039, 0.035, 0.036),
    (1.235, 0.243, 0.021, 0.043, 0.040, 0.039),
    (1.298, 0.220, 0.016, 0.052, 0.047, 0.043),
    (1.359, 0.196, 0.010, 0.058, 0.051, 0.047),
    (1.405, 0.174, 0.009, 0.059, 0.048, 0.048),
    (1.435, 0.163, 0.010, 0.049, 0.041, 0.042),
    (1.454, 0.150, 0.011, 0.035, 0.032, 0.034),
    (1.466, 0.134, 0.012, 0.019, 0.021, 0.023),
]
HEAD = [
    (1.541, 0, -0.018, 0.027, 0.032, 0.032),
    (1.555, 0, -0.019, 0.040, 0.044, 0.047),
    (1.574, 0, -0.014, 0.055, 0.053, 0.064),
    (1.602, 0, -0.006, 0.065, 0.057, 0.079),
    (1.634, 0, 0.000, 0.075, 0.058, 0.085),
    (1.667, 0, 0.003, 0.078, 0.061, 0.086),
    (1.702, 0, 0.007, 0.078, 0.068, 0.084),
    (1.731, 0, 0.012, 0.074, 0.066, 0.077),
    (1.757, 0, 0.016, 0.061, 0.055, 0.067),
    (1.775, 0, 0.017, 0.038, 0.038, 0.042),
    (1.784, 0, 0.018, 0.011, 0.013, 0.014),
]


def material(name, color, roughness):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*color, 1)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = mat.diffuse_color
    shader.inputs["Roughness"].default_value = roughness
    return mat


def gaussian(value, center, width):
    return math.exp(-((value - center) / width) ** 2)


def interpolate(rows, steps):
    # Hermite interpolation keeps a continuous tangent at anatomical landmarks.
    for index, (start, end) in enumerate(zip(rows, rows[1:])):
        previous = rows[max(0, index - 1)]
        following = rows[min(len(rows) - 1, index + 2)]
        dz = end[0] - start[0]
        for step in range(steps):
            t = step / steps
            a = 2 * t**3 - 3 * t**2 + 1
            b = t**3 - 2 * t**2 + t
            c = 1 - a
            d = t**3 - t**2
            yield (start[0] + dz * t, *(
                a * p + b * dz * (q - r) / (end[0] - previous[0])
                + c * q + d * dz * (s - p) / (following[0] - start[0])
                for p, q, r, s in zip(start[1:], end[1:], previous[1:], following[1:])
            ))
    yield rows[-1]


def mesh_object(name, vertices, faces, mat):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.data.materials.append(mat)
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    return obj


def loft(name, rows, mat, side=1, segments=48, steps=5, sculpt=None):
    vertices = []
    for z, cx, cy, width, front, back in interpolate(rows, steps):
        for segment in range(segments):
            theta = math.tau * segment / segments
            sn, cs = math.sin(theta), math.cos(theta)
            x = cx + width * cs
            y = cy + sn * (front if sn < 0 else back)
            if sculpt is not None:
                y += sculpt(x, z, sn)
            vertices.append((side * x, y, z))
    faces = [tuple(reversed(range(segments)))]
    for row in range(0, len(vertices) - segments, segments):
        for segment in range(segments):
            a, b = row + segment, row + (segment + 1) % segments
            faces.append((a, b, b + segments, a + segments))
    faces.append(tuple(range(len(vertices) - segments, len(vertices))))
    return mesh_object(name, vertices, faces, mat)


def torso_profile(x, z, sn):
    if sn < 0:
        bust = gaussian(abs(x), 0.074, 0.047) * gaussian(z, 1.332, 0.060)
        sternum = gaussian(x, 0, 0.037) * gaussian(z, 1.391, 0.06)
        return sn**2 * (-0.046 * bust - 0.008 * sternum)
    glute = gaussian(abs(x), 0.078, 0.057) * gaussian(z, 0.944, 0.052)
    blades = gaussian(abs(x), 0.078, 0.049) * gaussian(z, 1.391, 0.073)
    return sn**2 * (0.014 * glute + 0.009 * blades)


def face_profile(x, z, sn):
    if sn >= 0:
        return 0
    ax = abs(x)
    eye = gaussian(ax, 0.032, 0.019) * gaussian(z, 1.663, 0.016)
    brow = gaussian(ax, 0.033, 0.021) * gaussian(z, 1.683, 0.012)
    cheek = gaussian(ax, 0.048, 0.023) * gaussian(z, 1.637, 0.025)
    bridge = gaussian(x, 0, 0.009) * gaussian(z, 1.647, 0.029)
    nose_tip = gaussian(x, 0, 0.013) * gaussian(z, 1.627, 0.009)
    mouth = gaussian(x, 0, 0.024) * gaussian(z, 1.599, 0.012)
    mouth_line = gaussian(x, 0, 0.021) * gaussian(z, 1.601, 0.0022)
    return sn**2 * (
        0.011 * eye - 0.008 * brow - 0.013 * cheek
        - 0.013 * bridge - 0.019 * nose_tip - 0.012 * mouth + 0.004 * mouth_line
    )


def ellipsoid(name, center, radii, mat, tilt=0):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=32, ring_count=20, location=center)
    obj = bpy.context.object
    obj.name = name
    obj.scale = radii
    obj.rotation_euler.y = tilt
    obj.data.materials.append(mat)
    for face in obj.data.polygons:
        face.use_smooth = True
    return obj


def foot(side, mat):
    # Longitudinal sections run from toe box to heel.
    rows = [
        (-0.164, 0.110, -0.037, 0.020, 0.009, 0.011),
        (-0.148, 0.108, -0.037, 0.041, 0.020, 0.019),
        (-0.106, 0.105, -0.043, 0.049, 0.025, 0.025),
        (-0.056, 0.100, -0.055, 0.041, 0.039, 0.031),
        (-0.015, 0.097, -0.061, 0.036, 0.047, 0.037),
        (0.023, 0.096, -0.053, 0.035, 0.037, 0.034),
        (0.055, 0.094, -0.042, 0.022, 0.026, 0.027),
    ]
    obj = loft("Pie", rows, mat, side)
    for v in obj.data.vertices:
        v.co.y, v.co.z = v.co.z, max(0.003, -v.co.y)
    # The coordinate swap has positive determinant.
    return obj


def hand(side, mat):
    parts = [
        loft("Palma", [
            (0.847, 0.388, -0.019, 0.024, 0.013, 0.012),
            (0.872, 0.381, -0.019, 0.038, 0.015, 0.014),
            (0.900, 0.374, -0.016, 0.034, 0.018, 0.017),
            (0.929, 0.364, -0.012, 0.027, 0.019, 0.019),
            (0.950, 0.355, -0.008, 0.021, 0.017, 0.017),
        ], mat, side)
    ]
    for index, (x, top, bottom, width) in enumerate([
        (0.362, 0.878, 0.809, 0.0105),
        (0.381, 0.872, 0.792, 0.0107),
        (0.399, 0.868, 0.801, 0.0097),
        (0.416, 0.874, 0.821, 0.0086),
    ], start=1):
        length = top - bottom
        parts.append(loft(f"Dedo {index}", [
            (bottom, x + 0.017, -0.035, 0.003, 0.003, 0.003),
            (bottom + 0.13 * length, x + 0.016, -0.035, width * 0.78, 0.007, 0.007),
            (bottom + 0.55 * length, x + 0.010, -0.027, width, 0.009, 0.008),
            (top, x, -0.020, width, 0.010, 0.010),
        ], mat, side, segments=24))
    parts.append(loft("Pulgar", [
        (0.841, 0.338, -0.047, 0.004, 0.004, 0.004),
        (0.856, 0.338, -0.041, 0.009, 0.010, 0.009),
        (0.880, 0.342, -0.028, 0.013, 0.011, 0.011),
        (0.910, 0.355, -0.019, 0.013, 0.012, 0.012),
    ], mat, side, segments=24))
    return parts


def sculpt_body(clay):
    body = loft("Base anatómica", TORSO, clay, sculpt=torso_profile)
    parts = [body, loft("Cabeza", HEAD, clay, segments=112, steps=16, sculpt=face_profile)]
    for side in (-1, 1):
        parts.extend((loft("Brazo", ARM, clay, side), loft("Pierna", LEG, clay, side), foot(side, clay)))
        parts.extend(hand(side, clay))
        parts.append(ellipsoid(
            "Pabellón auricular", (side * 0.073, 0.008, 1.636),
            (0.015, 0.018, 0.027), clay, tilt=side * 0.16,
        ))
    bpy.ops.object.select_all(action="DESELECT")
    for part in parts:
        part.select_set(True)
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.join()
    union = body.modifiers.new("Unión de volúmenes", "REMESH")
    union.mode = "VOXEL"
    union.voxel_size = 0.0026
    union.use_remove_disconnected = False
    union.use_smooth_shade = True
    bpy.ops.object.modifier_apply(modifier=union.name)
    smooth = body.modifiers.new("Suavizado de uniones", "SMOOTH")
    smooth.factor = 0.72
    smooth.iterations = 18
    body["Uso"] = "Escultura base para revisión de silueta y referencias"
    return body


def camera(name, position, target, scale):
    data = bpy.data.cameras.new(name)
    data.type = "ORTHO"
    data.ortho_scale = scale
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    obj.location = position
    obj.rotation_euler = (Vector(target) - obj.location).to_track_quat("-Z", "Y").to_euler()
    return obj


def light(name, position, energy, size, color):
    data = bpy.data.lights.new(name, "AREA")
    data.energy = energy
    data.shape = "DISK"
    data.size = size
    data.color = color
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    obj.location = position
    obj.rotation_euler = (Vector((0, 0, 0.95)) - obj.location).to_track_quat("-Z", "Y").to_euler()


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out = Path(args[0]).resolve() if args else Path(__file__).resolve().parents[4] / "docs/Guia de Modelos 3D Triple A" / "Salidas/Historico"
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 20
    scene.cycles.use_denoising = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.resolution_x = 500
    scene.render.resolution_y = 800
    scene.render.resolution_percentage = 100
    scene.world = bpy.data.worlds.new("Fondo del estudio")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes.get("Background").inputs[0].default_value = (0.071, 0.087, 0.11, 1)
    clay = material("Arcilla gris", (0.46, 0.49, 0.51), 0.78)
    body = sculpt_body(clay)
    light("Luz principal", (-2.1, -2.0, 3.0), 200, 2.0, (1.0, 0.92, 0.85))
    light("Relleno", (2.1, -1.2, 1.8), 95, 2.2, (0.82, 0.89, 1.0))
    light("Luz posterior", (0.6, 2.3, 2.8), 235, 1.9, (0.89, 0.94, 1.0))
    center = (0, 0, 0.893)
    cameras = [
        ("01-frente", (0, -4, center[2]), center, 2.02),
        ("02-perfil", (4, 0, center[2]), center, 2.02),
        ("03-espalda", (0, 4, center[2]), center, 2.02),
        ("04-cabeza", (1.0, -3, 1.655), (0, 0, 1.655), 0.33),
    ]
    views = [(name, camera(name, eye, aim, scale)) for name, eye, aim, scale in cameras]
    scene.camera = views[0][1]
    bpy.context.view_layer.objects.active = body
    scene.render.filepath = str(out / "01-frente.png")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(out / "Base anatomica.blend"))
    print(f"Base: {len(body.data.vertices):,} vertices, {len(body.data.polygons):,} faces")
    for name, view in views:
        scene.camera = view
        scene.render.filepath = str(out / (name + ".png"))
        bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()

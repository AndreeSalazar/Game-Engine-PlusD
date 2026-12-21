"""Build the original winter outpost props for PlusD."""

import importlib.util
import math
from pathlib import Path
import random

import bpy


TOOLS = Path(__file__).resolve().parent
OUT = TOOLS.parents[2] / "projects/Test 3D World/Labs/Nieves/Assets/Environment"
spec = importlib.util.spec_from_file_location("dock_tools", TOOLS / "make-dock.py")
dock = importlib.util.module_from_spec(spec)
spec.loader.exec_module(dock)


def palette():
    return {
        "wood": dock.textured("Larch siding", (0.20, 0.115, 0.065), 0.82, True),
        "concrete": dock.textured("Slate concrete", (0.19, 0.21, 0.24), 0.9, False),
        "roof": dock.textured("Galvanized dark roof", (0.065, 0.095, 0.12), 0.52, True),
        "snow": dock.textured("Roof snow", (0.72, 0.81, 0.92), 0.9, False),
        "metal": dock.material("Graphite structure", (0.08, 0.11, 0.14), 0.53)[0],
        "paint": dock.material("Burnt orange safety paint", (0.58, 0.16, 0.035), 0.65)[0],
    }


def cube(name, xyz, dimensions, mat, pitch=0.0, bevel=0.0):
    bpy.ops.mesh.primitive_cube_add(size=1, location=xyz)
    obj = bpy.context.object
    obj.name = name
    obj.dimensions = dimensions
    obj.rotation_euler.x = pitch
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(mat)
    if bevel:
        modifier = obj.modifiers.new("Rounded edges", "BEVEL")
        modifier.width = bevel
        modifier.segments = 2
        bpy.ops.object.modifier_apply(modifier=modifier.name)
    return obj


def beam(name, start, end, width, mat):
    from mathutils import Vector

    span = Vector(end) - Vector(start)
    center = (Vector(start) + Vector(end)) / 2
    obj = cube(name, center, (width, width, span.length), mat, bevel=width * 0.08)
    obj.rotation_euler = span.to_track_quat("Z", "Y").to_euler()


def lamp_material():
    result, shader = dock.material("Warm enamel lamp", (0.94, 0.63, 0.28), 0.48)
    shader.inputs["Emission Color"].default_value = (1, 0.49, 0.16, 1)
    shader.inputs["Emission Strength"].default_value = 1.0
    return result


def roof_section(name, x, y, span, mat):
    pitch = math.radians(27)
    for side in (-1, 1):
        cube(name, (x, y + side * 1.34, 4.02), (span, 3.1, 0.14), mat, -side * pitch)


def roof_powder(side, snow):
    rng = random.Random(118 + side)
    cols, rows = 27, 7
    vertices = []
    for row in range(rows):
        for col in range(cols):
            x = -3.94 + 7.88 * col / (cols - 1)
            limit = 2.58 + 0.18 * math.sin(x * 2.3) + rng.uniform(-0.07, 0.07)
            distance = 0.025 + limit * row / (rows - 1)
            roof_z = 4.02 + (1.34 - distance) * math.tan(math.radians(27))
            thickness = 0.095 + 0.12 * (math.cos(x * 0.8 + row * 0.44) * 0.5 + 0.5)
            vertices.append((x, side * distance, roof_z + thickness))
    faces = []
    for row in range(rows - 1):
        for col in range(cols - 1):
            first = row * cols + col
            face = (first, first + 1, first + cols + 1, first + cols)
            faces.append(face if side > 0 else face[::-1])
    mesh = bpy.data.meshes.new("Uneven snow roof")
    mesh.from_pydata(vertices, [], faces)
    obj = bpy.data.objects.new("Uneven snow roof", mesh)
    bpy.context.collection.objects.link(obj)
    mesh.materials.append(snow)
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    bpy.context.view_layer.objects.active = obj
    modifier = obj.modifiers.new("Snow shelf depth", "SOLIDIFY")
    modifier.thickness = 0.12
    bpy.ops.object.modifier_apply(modifier=modifier.name)


def refuge(interior=False):
    p = palette()
    lamp = lamp_material()
    cube("Plinth", (0, 0, 0.22), (8.4, 5.6, 0.5), p["concrete"], bevel=0.075)
    door_cut = (0.205, 1.695, 0.47, 2.65)
    window_cuts = [(-3.22, -1.74, 1.49, 2.39), (2.19, 3.67, 1.49, 2.39)]
    apertures = [door_cut, *window_cuts]
    if interior:
        cube("Rear wall", (0, 2.48, 1.86), (8.0, 0.16, 2.78), p["wood"])
        for x in (-3.93, 3.93):
            cube("Side wall", (x, 0, 1.86), (0.14, 4.95, 2.78), p["wood"])
        wall_with_openings(p["wood"], apertures)
    else:
        cube("Shelter", (0, 0, 1.85), (8, 5.1, 2.84), p["wood"])
    for x in (-4, 4):
        for y in (-2.54, 2.54):
            cube("Corner trim", (x, y, 1.85), (0.19, 0.19, 2.9), p["metal"])
        beam("Gable cap", (x, -2.55, 3.24), (x, 0, 4.64), 0.17, p["wood"])
        beam("Gable cap", (x, 0, 4.64), (x, 2.55, 3.24), 0.17, p["wood"])
        mesh = bpy.data.meshes.new("Gable")
        points = [(x, -2.55, 3.22), (x, 2.55, 3.22), (x, 0, 4.70)]
        mesh.from_pydata(points, [], [(0, 1, 2) if x > 0 else (2, 1, 0)])
        gable = bpy.data.objects.new("Gable", mesh)
        bpy.context.collection.objects.link(gable)
        mesh.materials.append(p["wood"])
    roof_section("Pitched roof", 0, 0, 8.72, p["roof"])
    roof_snow = dock.textured("Soft wind-packed roof powder", (0.67, 0.77, 0.87), 0.94, False)
    for side in (-1, 1):
        roof_powder(side, roof_snow)
    cube("Chimney", (2.85, -0.8, 4.41), (0.55, 0.54, 1.65), p["metal"])
    cube("Chimney cap", (2.85, -0.8, 5.25), (0.78, 0.72, 0.13), p["snow"])
    if interior:
        door, _ = dock.material("Refuge hinged door", (0.18, 0.101, 0.055), 0.80)
        iron, _ = dock.material("Refuge hinged hardware", (0.095, 0.093, 0.087), 0.61)
        cube("Door leaf - pivot X0.23 Z2.64", (0.955, -2.64, 1.56), (1.45, 0.095, 2.10), door, bevel=0.023)
        for level in (1.05, 2.13):
            cube("Door iron strap", (0.83, -2.700, level), (1.08, 0.032, 0.073), iron, bevel=0.010)
        for depth in (-2.72, -2.55):
            cube("Door handle", (1.44, depth, 1.56), (0.19, 0.075, 0.05), iron, bevel=0.012)
        for x in (0.17, 1.74):
            cube("Entrance jamb", (x, -2.58, 1.56), (0.096, 0.26, 2.18), p["wood"], bevel=0.010)
        cube("Door lintel", (0.955, -2.58, 2.69), (1.66, 0.28, 0.1), p["wood"], bevel=0.01)
        for index in range(3):
            h = (index + 1) * 0.166
            toe = 4.02 - 0.43 * index
            length = toe - 2.65
            cube("Broad stone step", (0.955, -(toe + 2.65) / 2, h / 2),
                 (1.91, length, h), p["concrete"], bevel=0.035)
    else:
        cube("Steel door", (0.95, -2.59, 1.46), (1.45, 0.17, 2.13), p["roof"], bevel=0.025)
        cube("Door handle", (1.43, -2.71, 1.56), (0.16, 0.08, 0.045), p["metal"], bevel=0.01)
        cube("Entry step", (0.95, -2.91, 0.24), (1.88, 0.76, 0.29), p["concrete"], bevel=0.045)
    tones = [p["wood"], dock.textured("Sun-worn larch", (0.25, 0.149, 0.088), 0.84, True),
             dock.textured("Damp larch", (0.16, 0.095, 0.062), 0.71, True)]
    for index in range(16):
        z = 0.54 + index * 0.167
        tone = tones[(index * 7 + index // 4) % 3]
        sections = cut_sections(-3.93, 3.93, z - 0.077, z + 0.077, apertures) if interior else [(-3.93, 3.93)]
        for lo, hi in sections:
            cube("Siding board", ((lo + hi) / 2, -2.554, z), (hi - lo, 0.035, 0.153), tone, bevel=0.007)
    cube("Porch lamp", (0.96, -2.70, 2.86), (0.34, 0.22, 0.19), lamp)
    glass, shader = dock.material("Deep amber glazing", (0.31, 0.22, 0.13), 0.31)
    shader.inputs["Emission Color"].default_value = (0.48, 0.25, 0.10, 1)
    shader.inputs["Emission Strength"].default_value = 0.38
    for x in (-2.48, 2.93):
        if not interior:
            cube("Recess backing", (x, -2.57, 1.92), (1.65, 0.07, 1.10), p["metal"])
        cube("Glazing", (x, -2.62, 1.94), (1.49, 0.04, 0.91), glass)
        for offset in (-0.79, 0.0, 0.79):
            cube("Window jamb", (x + offset, -2.74, 1.94), (0.095, 0.28, 1.03), p["wood"], bevel=0.012)
        for offset in (-0.49, 0.49):
            cube("Window rail", (x, -2.74, 1.94 + offset), (1.66, 0.28, 0.09), p["wood"], bevel=0.012)
        cube("Window sill", (x, -2.75, 1.40), (1.81, 0.34, 0.12), roof_snow)
    cube("Refuge signal strip", (0, -2.59, 3.06), (7.7, 0.1, 0.11), p["paint"])
    if interior:
        furnish(p)
        # Save the editable source before export joins parts into render batches.
        edit = OUT.parent / "Source" / "RefugioHabitable.blend"
        edit.parent.mkdir(parents=True, exist_ok=True)
        bpy.context.preferences.filepaths.save_version = 0
        organize_refuge()
        bpy.ops.file.pack_all()
        bpy.ops.wm.save_as_mainfile(filepath=str(edit))
        export("RefugioHabitable")
    else:
        export("Refugio")


def organize_refuge():
    scene = bpy.context.scene
    names = ("01 Envolvente", "02 Techo desmontable", "03 Interior", "04 Interactivos", "05 Iluminacion exterior")
    groups = [bpy.data.collections.new(name) for name in names]
    for group in groups:
        scene.collection.children.link(group)
    interact = ("Door leaf", "Door iron", "Door handle", "Chest lid", "Lantern")
    roof = ("Pitched roof", "Uneven snow roof", "Chimney", "Ceiling", "Rafter", "Gable")
    interior = ("Floorboard", "Workbench", "Work map", "Map route", "Enamel cup", "Chest ",
                "Folded quilt", "Bunk", "Wool mattress", "Fold across", "Canvas pillow", "Cast iron",
                "Stove", "Supply shelf", "Field supplies")
    for obj in list(scene.objects):
        group = 3 if obj.name.startswith(interact) else (1 if obj.name.startswith(roof) else (
                2 if obj.name.startswith(interior) else (4 if obj.name.startswith("Porch lamp") else 0)))
        for previous in list(obj.users_collection):
            previous.objects.unlink(obj)
        groups[group].objects.link(obj)
        if group == 3:
            obj["PlusD"] = "F en el juego. Conserva el nombre del material al exportar."
    bpy.ops.object.select_all(action="DESELECT")


def cut_sections(lo, hi, bottom, top, openings):
    sections = [(lo, hi)]
    for a, b, y0, y1 in openings:
        if top <= y0 or bottom >= y1:
            continue
        sections = [(l, r) for x, y in sections for l, r in ((x, min(y, a)), (max(x,b), y)) if r-l > 0.012]
    return sections


def wall_with_openings(wood, openings):
    y_values = sorted({0.47, 3.25, *(y for _, _, y0, y1 in openings for y in (y0, y1))})
    for low, high in zip(y_values, y_values[1:]):
        for a, b in cut_sections(-4.0, 4.0, low, high, openings):
            cube("Framed front wall", ((a+b)/2, -2.49, (low+high)/2),
                 (b-a, 0.16, high-low), wood)


def furnish(p):
    boards = p["wood"]
    canvas, _ = dock.material("Faded wool", (0.19, 0.26, 0.23), 0.97)
    blanket, _ = dock.material("Rust red blanket", (0.33, 0.092, 0.051), 0.94)
    paper, _ = dock.material("Weathered maps", (0.51, 0.40, 0.24), 0.90)
    enamel, _ = dock.material("Forest enamel", (0.115, 0.20, 0.18), 0.56)
    warm_glass, _ = dock.material("Refuge lantern switch glass", (0.83, 0.46, 0.14), 0.48)
    lid, _ = dock.material("Refuge chest hinge lid", (0.22, 0.127, 0.063), 0.86)
    for i in range(26):
        cube("Floorboard", (0, -2.38+i*0.190, 0.486), (7.70, 0.185, 0.029), boards)
    cube("Ceiling", (0, 0, 3.33), (7.9, 5.03, 0.14), boards)
    for q in (-1.71, 0.0, 1.71):
        cube("Rafter", (0, q, 3.14), (7.8, 0.145, 0.24), boards, bevel=0.015)

    # Workbench and a practical light you can toggle in PlusD.
    cube("Workbench top", (2.27, 1.19, 1.36), (1.58, 0.78, 0.095), boards, bevel=0.026)
    for x in (1.63, 2.91):
        for y in (0.93, 1.45):
            cube("Workbench leg", (x, y, 0.92), (0.12, 0.12, 0.84), boards, bevel=0.009)
    cube("Work map", (1.96, 1.01, 1.413), (0.58, 0.46, 0.012), paper, bevel=0.006)
    for i in range(5):
        dash = cube("Map route ink", (1.82 + i*0.065, 1.04 + (i%2)*0.045, 1.421),
                    (0.09, 0.009, 0.002), enamel)
        dash.rotation_euler.z = (-1 if i % 2 else 1)*0.46
    cube("Lantern foot", (2.52, 1.25, 1.46), (0.27, 0.23, 0.10), p["metal"], bevel=0.026)
    cube("Lantern glass", (2.52, 1.25, 1.63), (0.18, 0.17, 0.26), warm_glass, bevel=0.024)
    cube("Lantern cap", (2.52, 1.25, 1.79), (0.254, 0.223, 0.075), p["metal"], bevel=0.019)
    cube("Lantern handle", (2.52, 1.25, 1.88), (0.115, 0.028, 0.035), p["metal"], bevel=0.012)
    bpy.ops.mesh.primitive_cylinder_add(vertices=16, radius=0.074, depth=0.135, location=(2.88, 1.01, 1.47))
    bpy.context.object.name = "Enamel cup"
    bpy.context.object.data.materials.append(enamel)

    # Chest; only the lid rotates. Leave real volume for the contents.
    cx, cy = -2.05, 1.0
    cube("Chest bottom", (cx,cy,0.535), (1.26,0.68,0.07), boards, bevel=0.02)
    for dy in (-0.31,0.31):
        cube("Chest long wall", (cx,cy+dy,0.765), (1.26,0.065,0.43), boards, bevel=0.015)
    for dx in (-0.60,0.60):
        cube("Chest end wall", (cx+dx,cy,0.765), (0.065,0.59,0.43), boards, bevel=0.012)
    cube("Chest lid - pivot Y1.01 Z-1.34", (cx,cy,1.01), (1.29,0.70,0.085), lid, bevel=0.024)
    cube("Folded quilt", (cx-0.25,cy-0.08,0.75), (0.54,0.37,0.27), blanket, bevel=0.08)
    cube("Chest notebook", (cx+0.36,cy+0.03,0.675), (0.27,0.31,0.17), paper, bevel=0.018)

    # Bunk and cast-iron stove are set dressing with solid footprints.
    cube("Bunk frame", (-2.93, -0.97, 0.79), (1.30, 2.03, 0.45), boards, bevel=0.035)
    cube("Wool mattress", (-2.93, -0.97, 1.07), (1.16, 1.91, 0.17), canvas, bevel=0.071)
    cube("Fold across bed", (-2.93, -1.28, 1.17), (1.18, 1.25, 0.10), blanket, bevel=0.038)
    cube("Canvas pillow", (-2.93, -0.26, 1.20), (0.69, 0.32, 0.12), paper, bevel=0.054)
    cube("Cast iron stove", (-0.66, 1.92, 0.96), (0.70, 0.62, 0.83), p["metal"], bevel=0.062)
    cube("Stove door", (-0.66, 1.58, 0.98), (0.51, 0.072, 0.52), enamel, bevel=0.029)
    cube("Stove handle", (-0.49, 1.531, 1.01), (0.14, 0.057, 0.035), p["metal"], bevel=0.009)
    bpy.ops.mesh.primitive_cylinder_add(vertices=18, radius=0.112, depth=1.91, location=(-0.66,1.98,2.27))
    bpy.context.object.name = "Stovepipe"
    bpy.context.object.data.materials.append(p["metal"])
    for z in (0.82, 1.43, 2.02):
        cube("Supply shelf", (2.85, 2.23, z), (1.58, 0.38, 0.065), boards, bevel=0.015)
        for i in range(4):
            cube("Field supplies", (2.25+i*0.36, 2.23, z+0.16), (0.26,0.26,0.25),
                 (paper,canvas,boards,enamel)[i], bevel=0.027)


def relay():
    p = palette()
    lamp = lamp_material()
    concrete, shader = dock.material("Exposed aggregate footing", (0.22, 0.24, 0.25), 0.92)
    shader.inputs["Metallic"].default_value = 0.0
    cube("Footing", (0, 0, 0.2), (4.8, 4.8, 0.42), concrete, bevel=0.065)
    cube("Service cabinet", (0, 0, 1.2), (2.55, 2.35, 1.9), p["roof"])
    cube("Cabinet snow", (0, 0, 2.21), (2.62, 2.41, 0.15), p["snow"])
    corners = [(-1.58, -1.58), (1.58, -1.58), (1.58, 1.58), (-1.58, 1.58)]
    for index, (x, y) in enumerate(corners):
        nx, ny = corners[(index + 1) % len(corners)]
        beam("Mast upright", (x, y, 0.39), (x * 0.42, y * 0.42, 8.45), 0.17, p["metal"])
        cube("Anchor plate", (x, y, 0.44), (0.42, 0.42, 0.075), p["metal"], bevel=0.019)
        for sx in (-1, 1):
            for sy in (-1, 1):
                bpy.ops.mesh.primitive_cylinder_add(vertices=6, radius=0.037, depth=0.041,
                    location=(x + sx * 0.139, y + sy * 0.139, 0.49))
                bpy.context.object.data.materials.append(p["metal"])
        for z in (1.05, 3.15, 5.25, 7.35):
            lower = 1.03 - z * 0.068
            upper = 1.03 - (z + 1.1) * 0.068
            beam("Mast bracing", (x * lower, y * lower, z),
                 (nx * upper, ny * upper, z + 1.1), 0.12, p["paint"])
    cube("Antenna deck", (0, 0, 8.45), (2.05, 2.05, 0.2), p["metal"])
    cube("Antenna", (0, 0, 9.25), (0.12, 0.12, 1.6), p["metal"])
    cube("Beacon", (0, 0, 10.08), (0.27, 0.27, 0.22), lamp)
    for x in (-0.60, 0.60):
        cube("Signal panel", (x, -0.78, 8.75), (0.46, 0.14, 0.75), p["concrete"])
    export("Rele")


def trail_post():
    p = palette()
    cube("Post", (0, 0, 0.69), (0.12, 0.13, 1.4), p["metal"])
    cube("Reflector", (0, 0, 1.14), (0.31, 0.15, 0.28), p["paint"])
    cube("Snow cap", (0, 0, 1.31), (0.31, 0.18, 0.07), p["snow"])
    export("Baliza")


def tuft(name, start, end, width, mat, rng):
    mesh = bpy.data.meshes.new(name)
    dx, dy = end[0] - start[0], end[1] - start[1]
    span = math.hypot(dx, dy)
    cross = (-dy / span, dx / span)
    vertices = [start]
    for along, radius in ((0.24, 0.66), (0.53, 1), (0.79, 0.57)):
        center = tuple(a + (b - a) * along for a, b in zip(start, end))
        for i in range(7):
            angle = math.tau * i / 7
            w = radius * width * rng.uniform(0.78, 1.18)
            vertices.append((center[0] + cross[0] * w * math.cos(angle),
                center[1] + cross[1] * w * math.cos(angle),
                center[2] + w * 0.57 * math.sin(angle)))
    vertices.append(end)
    faces = []
    for i in range(7):
        j = (i + 1) % 7
        faces.append((0, 1 + j, 1 + i))
        for ring in (1, 8):
            faces.append((ring + i, ring + j, ring + j + 7, ring + i + 7))
        faces.append((15 + i, 15 + j, 22))
    mesh.from_pydata(vertices, [], faces)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    mesh.materials.append(mat)
    for polygon in mesh.polygons:
        polygon.use_smooth = True


def spruce_trunk(height, lean, bark):
    sides, rows = 11, 13
    vertices = []
    for j in range(rows):
        t = j / (rows - 1)
        radius = height * (0.026 * (1 - t) ** 0.72 + 0.0023)
        for i in range(sides):
            a = math.tau * i / sides
            grain = 1 + 0.12 * math.sin(3 * a + t * 2) + 0.07 * math.sin(7 * a - t * 4)
            foot = 1 + 0.26 * (1 - min(1, t * 12)) * math.cos(3 * a)
            vertices.append((lean * t * t + radius * math.cos(a) * grain * foot,
                             radius * math.sin(a) * grain * foot, height * (0.92 * t - 0.006)))
    faces = [(i + j*sides, (i+1)%sides + j*sides,
              (i+1)%sides + (j+1)*sides, i + (j+1)*sides)
             for j in range(rows-1) for i in range(sides)]
    faces += [tuple(range(sides-1,-1,-1)), tuple(range((rows-1)*sides,rows*sides))]
    mesh = bpy.data.meshes.new("Tapered spruce trunk")
    mesh.from_pydata(vertices, [], faces)
    obj = bpy.data.objects.new(mesh.name, mesh)
    bpy.context.collection.objects.link(obj)
    mesh.materials.append(bark)
    for face in mesh.polygons:
        face.use_smooth = len(face.vertices) == 4


def pine(name, height, lean, seed, detailed=False, fine=False):
    rng = random.Random(seed)
    bark = dock.material("Spruce bark", (0.085, 0.058, 0.043), 0.92)[0]
    needles = [dock.material(f"Needles {i}", color, 0.91)[0] for i, color in enumerate(
        ((0.029, 0.071, 0.058), (0.035, 0.091, 0.065), (0.046, 0.105, 0.077)))]
    snow = dock.material("Snow on spruce", (0.57, 0.66, 0.74), 0.92)[0]
    if fine:
        spruce_trunk(height, lean, bark)
    else:
        beam("Tapered trunk", (0, 0, 0), (lean * 0.7, 0, height * 0.82), height * 0.039, bark)
    for ring in range(11):
        t = 0.21 + ring * 0.072
        z = t * height
        branches = (5 + ring % 2) if fine else (7 if detailed else 5)
        for branch in range(branches):
            if rng.random() < 0.09:
                continue
            angle = branch * math.tau / branches + ring * 0.78 + rng.uniform(-0.22, 0.22)
            reach = height * 0.32 * (1 - t) * rng.uniform(0.64, 1.32)
            ux, uy = math.cos(angle), math.sin(angle)
            start = (lean * t * t, 0, z + rng.uniform(-0.11, 0.11))
            end = (start[0] + reach * ux, start[1] + reach * uy, z - reach * rng.uniform(0.02, 0.23))
            if fine:
                # A visible brown axis and narrow, separate shoots leave sky gaps.
                twig_base = tuple(a + (b - a) * 0.34 for a, b in zip(start, end))
                beam("Spruce branch axis", start, end, max(0.009, reach * 0.028), bark)
                tuft("Spruce leader shoot", twig_base, end, reach * 0.086, rng.choice(needles), rng)
                for j in range(8):
                    k = 0.20 + 0.087 * j + rng.uniform(-0.02, 0.025)
                    side = (-1.0 if j % 2 else 1.0)
                    root = tuple(a + (b - a) * k for a, b in zip(start, end))
                    extension = reach * (1 - k) * rng.uniform(0.42, 0.80)
                    tip = (root[0] + extension * (ux * 0.62 - side * uy),
                           root[1] + extension * (uy * 0.62 + side * ux),
                           root[2] + extension * rng.uniform(-0.12, 0.25))
                    tuft("Split needle spray", root, tip, extension * 0.17, rng.choice(needles), rng)
                    if j < 6 and rng.random() < 0.27:
                        a = (root[0], root[1], root[2] + extension * 0.06)
                        b = tuple(x + (y - x) * 0.77 for x, y in zip(a, tip))
                        tuft("Broken snow cap", a, b, extension * 0.12, snow, rng)
                continue
            tuft("Needle branch", start, end, reach * 0.28, rng.choice(needles), rng)
            for i in (-1, 1):
                root = tuple(a + (b - a) * 0.43 for a, b in zip(start, end))
                tip = (root[0] + reach * (ux - i * uy) * 0.53,
                       root[1] + reach * (uy + i * ux) * 0.53, end[2] + reach * 0.13)
                tuft("Lateral needles", root, tip, reach * 0.13, rng.choice(needles), rng)
                if detailed:
                    for along in (0.42, 0.67, 0.83):
                        base = tuple(a + (b - a) * along for a, b in zip(root, tip))
                        twig = (base[0] + reach * (0.18 * ux + i * 0.13 * uy),
                                base[1] + reach * (0.18 * uy - i * 0.13 * ux),
                                base[2] + reach * rng.uniform(-0.07, 0.1))
                        tuft("Needle tips", base, twig, reach * 0.045, rng.choice(needles), rng)
            if rng.random() < 0.65:
                pad = (start[0] + reach * ux * 0.14, start[1] + reach * uy * 0.14, start[2] + reach * 0.14)
                tip = (end[0] - reach * ux * 0.21, end[1] - reach * uy * 0.21, end[2] + reach * 0.13)
                tuft("Snow on branch", pad, tip, reach * 0.17, snow, rng)
    tuft("Leader", (lean * 0.7, 0, height * 0.78), (lean, 0.17, height), height * 0.055, needles[1], rng)
    export(name)


def drift():
    mat = dock.textured("Hard-packed drift", (0.62, 0.71, 0.81), 0.91, False)
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=4, radius=1)
    obj = bpy.context.object
    for vertex in obj.data.vertices:
        x, y, z = vertex.co
        ripple = 0.11 * math.sin(x * 10 + y * 4) * math.sin(y * 8 - x)
        vertex.co = (x * 1.35, y * 2.6, -0.15 + (0.43 + 0.16 * y + ripple) * z)
    obj.data.materials.append(mat)
    for polygon in obj.data.polygons:
        polygon.use_smooth = True
    export("Ventisquero")


def outcrop():
    p = palette()
    rng = random.Random(779)
    rock = dock.textured("Weathered outcrop", (0.17, 0.20, 0.24), 0.93, False)
    for x, y, h, sx, sy in ((0, 0, 3.1, 3.3, 1.6), (-3.1, 0.6, 2.3, 2.4, 1.7),
                            (3.1, 0.9, 3.9, 3.0, 1.3), (5.1, 1.0, 2.2, 1.6, 1.5)):
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=3, radius=1, location=(x, y, h * 0.24))
        obj = bpy.context.object
        obj.data.materials.append(rock)
        obj.data.materials.append(p["snow"])
        for vertex in obj.data.vertices:
            vx, vy, vz = vertex.co
            jitter = rng.uniform(0.90, 1.11)
            vertex.co = ((vx + vz * 0.19) * sx * jitter, vy * sy * jitter, vz * h * 0.69 * jitter)
        for polygon in obj.data.polygons:
            polygon.material_index = int(polygon.normal.z > 0.54 and rng.random() > 0.20)
    export("Afloramiento")


def portal():
    frame, _ = dock.material("Portal frame", (0.06, 0.10, 0.13), 0.58)
    strip, shader = dock.material("Portal cyan indicator", (0.08, 0.56, 0.72), 0.55)
    shader.inputs["Emission Color"].default_value = (0.06, 0.64, 0.95, 1)
    shader.inputs["Emission Strength"].default_value = 1.5
    for x in (-1.25, 1.25):
        cube("Portal foot", (x, 0, 0.13), (0.46, 0.66, 0.28), frame, bevel=0.035)
        cube("Portal upright", (x, 0, 1.47), (0.26, 0.42, 2.90), frame, bevel=0.035)
        cube("Status strip", (x, -0.225, 1.54), (0.07, 0.04, 2.32), strip)
    cube("Portal lintel", (0, 0, 2.93), (2.76, 0.42, 0.26), frame, bevel=0.035)
    cube("Portal lintel indicator", (0, -0.225, 2.93), (2.22, 0.04, 0.07), strip)
    export("MarcoBoreal")


def export(name):
    bpy.ops.object.select_all(action="SELECT")
    bpy.context.view_layer.objects.active = bpy.context.selected_objects[0]
    bpy.ops.object.join()
    obj = bpy.context.object
    mesh = obj.data
    uv = mesh.uv_layers.active or mesh.uv_layers.new(name="UVMap")
    for polygon in mesh.polygons:
        axis = max(range(3), key=lambda i: abs((obj.matrix_world.to_3x3() @ polygon.normal)[i]))
        u, v = ((1, 2), (0, 2), (0, 1))[axis]
        for loop in polygon.loop_indices:
            point = obj.matrix_world @ mesh.vertices[mesh.loops[loop].vertex_index].co
            uv.data[loop].uv = (point[u] * 0.65, point[v] * 0.65)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(OUT / f"{name}.glb"), export_format="GLB")


if __name__ == "__main__":
    import sys
    if "--exportar-refugio" in sys.argv:
        export("RefugioHabitable")
        sys.exit(0)
    if "--abeto-refugio-fino" in sys.argv:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        pine("AbetoRefugioFino", 7.4, 0.30, 445, fine=True)
        sys.exit(0)
    if "--refugio-habitable" in sys.argv:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        refuge(interior=True)
        sys.exit(0)
    for build in (refuge, relay, trail_post, drift, outcrop, portal):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        build()
    for variant in (("Abeto", 9.2, 0.36, 174), ("AbetoJoven", 5.8, -0.36, 182),
                    ("AbetoViento", 7.9, 1.31, 215), ("AbetoDetalle", 7.4, 0.30, 445, True)):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        pine(*variant)

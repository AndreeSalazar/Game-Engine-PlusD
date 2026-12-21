"""Build the annotated SVG and reference planes for the Sasha study in Blender."""

from array import array
from base64 import b64encode
import hashlib
from html import escape
import json
from pathlib import Path

import bpy
from mathutils import Euler


GUIDE = Path(__file__).resolve().parents[3] / "docs/Guia de Modelos 3D Triple A"
SASHA = GUIDE / "Dibujo Manga o Realistic" / "Sasha"
REFS = SASHA / "Referencias locales"
OUT = GUIDE / "Salidas" / "Sasha"


def load_reference(data):
    path = REFS / data["archivo"]
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != data["sha256"]:
        raise ValueError(f"La referencia cambió: {path.name}")
    image = bpy.data.images.load(str(path))
    if tuple(image.size) != (data["ancho"], data["alto"]):
        raise ValueError(f"Dimensiones distintas en {path.name}: {tuple(image.size)}")
    return image, "data:image/webp;base64," + b64encode(raw).decode("ascii")


def placement(view, height):
    left, top, right, bottom = view["recorte"]
    crown, ground, axis = view["coronilla_y"], view["suelo_y"], view["eje_x"]
    if not (0 <= left < axis < right <= 1500 and 0 <= top <= crown < ground <= bottom <= 1509):
        raise ValueError(f"Encuadre inválido: {view['nombre']}")
    scale = height / (ground - crown)
    return (right - left) * scale, (bottom - top) * scale, (axis - left) * scale, (ground - top) * scale


def svg_sheet(config, body_uri, face_uri):
    y_crown, height = 166, 662
    front = config["vistas"][0]
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1480 940">',
        '<style>text{font-family:Segoe UI,Arial,sans-serif;fill:#222034} .note{fill:#555169;font-size:15px}'
        ' .view{font-size:16px;font-weight:600} .guide{stroke:#78678e;stroke-dasharray:4 5;stroke-width:1;opacity:.42}</style>',
        '<rect width="1480" height="940" fill="#f2eff6"/>',
        '<text x="40" y="63" font-size="35" font-weight="700">Sasha Yakovleva</text>',
        '<text x="42" y="93" class="note">Estudio de proporciones · Diseño de Ilya Kuvshinov</text>',
    ]
    for view, center in zip(config["vistas"], (235, 460, 690), strict=True):
        left, top, right, bottom = view["recorte"]
        width, panel_height, offset, to_ground = placement(view, height)
        x, y = center - offset, y_crown + height - to_ground
        parts.extend((
            f'<text x="{center}" y="132" text-anchor="middle" class="view">{escape(view["nombre"])}</text>',
            f'<svg x="{x:.2f}" y="{y:.2f}" width="{width:.2f}" height="{panel_height:.2f}"'
            f' viewBox="{left} {top} {right - left} {bottom - top}">',
            f'<image width="1500" height="1509" href="{body_uri}"/></svg>',
        ))
    distance = front["suelo_y"] - front["coronilla_y"]
    for label, source_y in config["hitos_frente_px"].items():
        y = y_crown + height * (source_y - front["coronilla_y"]) / distance
        label_y = y + (10 if label == "Cintura" else 3)
        parts.extend((
            f'<line x1="118" y1="{y:.2f}" x2="806" y2="{y:.2f}" class="guide"/>',
            f'<text x="108" y="{label_y:.2f}" text-anchor="end" class="note">{escape(label)}</text>',
        ))
    parts.extend((
        '<line x1="118" y1="828" x2="806" y2="828" class="guide"/>',
        '<text x="108" y="833" text-anchor="end" class="note">Suelo</text>',
        '<text x="848" y="132" class="view">Rostro y expresiones</text>',
        f'<image x="848" y="154" width="590" height="{590 * 1060 / 1500:.2f}" href="{face_uri}"/>',
        '<text x="848" y="620" class="view">Paleta de estudio</text>',
    ))
    for i, (label, color) in enumerate(config["paleta_estimada"].items()):
        x = 848 + (i % 3) * 189
        y = 638 + (i // 3) * 66
        parts.extend((
            f'<rect x="{x}" y="{y}" width="31" height="31" rx="5" fill="{escape(color, quote=True)}"/>',
            f'<text x="{x + 42}" y="{y + 21}" class="note">{escape(label)}</text>',
        ))
    parts.extend((
        '<text x="848" y="798" class="note">Líneas tomadas del frente. Las poses laterales tienen su propio apoyo.</text>',
        '<text x="848" y="822" class="note">1,67 m es la escala de trabajo en Blender.</text>',
        '<text x="42" y="902" class="note">Material de referencia local · Láminas © Ilya Kuvshinov / sus titulares</text>',
        '</svg>',
    ))
    (OUT / "Model sheet - Sasha.svg").write_text("\n".join(parts), encoding="utf-8")


def cropped_image(source, view):
    left, top, right, bottom = view["recorte"]
    width, height = right - left, bottom - top
    source_width, source_height = source.size
    pixels = array("f", [0]) * (source_width * source_height * 4)
    source.pixels.foreach_get(pixels)
    cropped = array("f")
    for row in range(source_height - bottom, source_height - top):
        start = 4 * (row * source_width + left)
        cropped.extend(pixels[start:start + width * 4])
    image = bpy.data.images.new(view["nombre"] + " · Sasha", width=width, height=height, alpha=True)
    image.pixels.foreach_set(cropped)
    image.pack()
    return image


def image_plane(collection, name, image, width, height, origin, rotation, size):
    plane = bpy.data.objects.new(name, None)
    collection.objects.link(plane)
    plane.empty_display_type = "IMAGE"
    plane.data = image
    plane.empty_display_size = size
    plane.empty_image_offset = (-origin[0] / width, -1 + origin[1] / height)
    plane.rotation_euler = Euler(rotation)
    plane.empty_image_depth = "BACK"
    plane.show_empty_image_perspective = False
    plane.show_empty_image_only_axis_aligned = True
    plane.empty_image_side = "FRONT"
    return plane


def blend_sheet(config, body):
    from math import pi

    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene["Fuente de diseño"] = config["origen_dibujo"]
    scene["Escala de trabajo (m)"] = config["altura_trabajo_m"]
    planes = bpy.data.collections.new("Sasha · Láminas ortográficas")
    marks = bpy.data.collections.new("Sasha · Hitos del frente")
    for collection in (planes, marks):
        scene.collection.children.link(collection)
    height = config["altura_trabajo_m"]
    # Sasha faces screen-right in the source profile, so the plane faces -X.
    for view, rotation in zip(config["vistas"], ((pi / 2, 0, 0), (pi / 2, 0, -pi / 2), (pi / 2, 0, pi)), strict=True):
        width, panel_height, axis, ground = placement(view, height)
        plane = image_plane(planes, view["nombre"], cropped_image(body, view), width, panel_height, (axis, ground), rotation, panel_height)
        plane["Fuente"] = config["origen_dibujo"]
    front = config["vistas"][0]
    distance = front["suelo_y"] - front["coronilla_y"]
    for label, source_y in config["hitos_frente_px"].items():
        mark = bpy.data.objects.new(label, None)
        marks.objects.link(mark)
        mark.empty_display_size = 0.025
        mark.show_name = True
        mark.location = (-0.34, -0.012, height * (front["suelo_y"] - source_y) / distance)
        mark["Píxel Y del frente"] = source_y
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                region = area.spaces.active.region_3d
                region.view_perspective = "ORTHO"
                region.view_rotation = Euler((pi / 2, 0, 0)).to_quaternion()
                region.view_distance = 2.35
                region.view_location.z = height / 2
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.preferences.filepaths.file_preview_type = "NONE"
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "Sasha - Planos de referencia.blend"), compress=True)


def main():
    config = json.loads((SASHA / "sasha.json").read_text(encoding="utf-8"))
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    body, body_uri = load_reference(config["cuerpo"])
    _, face_uri = load_reference(config["rostro"])
    svg_sheet(config, body_uri, face_uri)
    blend_sheet(config, body)


if __name__ == "__main__":
    main()

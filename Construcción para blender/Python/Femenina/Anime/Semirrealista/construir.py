"""Estudio de cabeza adulta. Ejecutar con Blender en segundo plano."""
import argparse
import json
from math import cos, exp, radians, sin
from pathlib import Path
import sys

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "Personajes"))
sys.path.insert(0, str(HERE))
from actuacion import animar
from acabado import finish, follow
from cuello import isolate_neck
from preparar import BUNDLE, bounds, load_figure, orient, source_library, studio
from rasgos import NUEVOS, VERSION, validar


def eye_offset(p, centers):
    c = centers[p.x < 0]
    dx, dy, dz = p - c
    weight = exp(-((dx/.031)**4 + (dz/.025)**4 + (dy/.041)**4))
    return Vector((dx*.36, dy*.20, dz*.33+dx*.105)) * weight


def nose_offset(p):
    w = exp(-((p.x/.019)**2 + ((p.z-1.55)/.025)**2 + ((p.y+.142)/.025)**2))
    return Vector((-.24*p.x, .010, .001)) * w


def jaw_offset(p):
    w = exp(-(((p.z-1.50)/.042)**2 + ((p.y+.070)/.079)**4))
    return Vector((-.18*p.x, .002, .004)) * w


def key(obj, name, transform, value):
    k = obj.shape_key_add(name=name, from_mix=False)
    for point in k.data:
        point.co += transform(point.co)
    k.value = value
    return k


def iris(mat):
    # Proyección del iris en XZ local. La mirada se evalúa en posición neutra.
    tree = mat.node_tree
    nodes = tree.nodes
    coords = nodes.new("ShaderNodeTexCoord")
    scale = nodes.new("ShaderNodeVectorMath")
    scale.operation = "MULTIPLY"
    scale.inputs[1].default_value = (1, 0, 1)
    distance = nodes.new("ShaderNodeVectorMath")
    distance.operation = "DISTANCE"
    distance.inputs[1].default_value = (.5, 0, .51)
    ramp = nodes.new("ShaderNodeValToRGB")
    colors = ramp.color_ramp.elements
    colors[0].color = (.008, .006, .009, 1)
    colors[1].position = .256
    colors[1].color = (.78, .75, .70, 1)
    for pos, rgb in [(.103, (.006,.004,.009)), (.115,(.11,.06,.028)),
                     (.192,(.29,.122,.028)), (.219,(.036,.018,.015)), (.247,(.018,.01,.01))]:
        colors.new(pos).color = (*rgb, 1)
    for i, node in enumerate((coords, scale, distance, ramp)):
        node.location = (-1020+i*222, 270)
    tree.links.new(coords.outputs["Generated"], scale.inputs[0])
    tree.links.new(scale.outputs[0], distance.inputs[0])
    tree.links.new(distance.outputs["Value"], ramp.inputs[0])
    tree.links.new(ramp.outputs[0], nodes["Principled BSDF"].inputs["Base Color"])


def sculpt(cfg):
    library = source_library()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    head = load_figure(library, cfg)
    isolate_neck(head, cfg["corte_m"])
    head.name = "Cabeza"
    eyes = [bpy.data.objects[name] for name in ("Ojo.L", "Ojo.R")]
    centers = [(lo+hi)/2 for lo, hi in map(bounds, eyes)]
    iris(eyes[0].active_material)
    for obj in [head, *eyes]:
        obj.shape_key_add(name="Base", from_mix=False)
    def orbit(p):
        return eye_offset(p, centers)
    control = key(head, "ojos", orbit, cfg["ojos"])
    # La misma deformación en párpados y globos evita desajustes al editar.
    for eye in eyes:
        k = key(eye, "ojos", orbit, cfg["ojos"])
        follow(control, k)
    key(head, "nariz", nose_offset, cfg["nariz"])
    key(head, "mandibula", jaw_offset, cfg["mandibula"])
    for name, offset in NUEVOS.items():
        key(head, name, lambda p: Vector(offset(*p)), cfg[name])
    finish(head)
    return head


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--salida", type=Path, default=HERE.parents[3]/"Salidas"/f"Semirrealista-{VERSION}")
    parser.add_argument("--perfil", type=Path, default=HERE/"perfil.json")
    parser.add_argument("--sin-render", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    dest = args.salida.resolve()
    cfg = json.loads(args.perfil.read_text(encoding="utf-8-sig"))
    validar(cfg)
    if dest.exists() and any(dest.iterdir()):
        raise FileExistsError("Usa --salida con una carpeta vacía para conservar la revisión anterior")
    dest.mkdir(parents=True, exist_ok=True)
    head = sculpt(cfg)
    scene = bpy.context.scene
    scene["Procedencia"] = f"Blender Studio {BUNDLE} · CC0"
    scene["Version facial"] = VERSION
    scene["Perfil facial"] = json.dumps(cfg, sort_keys=True)
    (dest/"perfil.json").write_text(json.dumps(cfg, indent=2)+"\n", encoding="utf8")
    cameras = studio(cfg["height_m"])
    target = Vector((0, -.031, 1.575))
    for obj in scene.objects:
        if obj.type == "LIGHT":
            orient(obj, target)
    for cam, name, angle in zip(cameras, ["Frente","Tres cuartos","Perfil","Espalda"], [0,38,90,180]):
        cam.name = name
        cam.location = target + Vector((sin(radians(angle)), -cos(radians(angle)), 0))*2
        cam.data.ortho_scale = .298
        orient(cam, target)
    scene.camera = cameras[1]
    scene.view_settings.view_transform = "Khronos PBR Neutral"
    scene.render.resolution_x = scene.render.resolution_y = 640
    scene.cycles.samples = 10
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                area.spaces.active.region_3d.view_perspective = "CAMERA"
                area.spaces.active.overlay.show_overlays = False
                area.spaces.active.shading.type = "MATERIAL"

    def foto(cam, nombre):
        scene.camera = cam
        scene.render.filepath = str(dest/(nombre+".png"))
        bpy.ops.render.render(write_still=True)

    if not args.sin_render:
        foto(cameras[1], "Anterior")
        foto(cameras[0], "Antes-frente")
    animar(scene, head)
    scene.camera = cameras[1]
    scene.frame_set(72)
    scene.render.filepath = "//Secuencia/"
    bpy.ops.wm.save_as_mainfile(filepath=str(dest/"Estudio.blend"))
    if not args.sin_render:
        for cam in cameras:
            foto(cam, cam.name)
        for frame, nombre in [(18,"Atencion"), (24,"Cierre"), (35,"Sorpresa"), (52,"Abajo")]:
            scene.frame_set(frame)
            foto(cameras[1], nombre)


if __name__ == "__main__":
    main()

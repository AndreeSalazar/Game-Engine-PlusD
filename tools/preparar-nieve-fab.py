"""Convert two acquired Fab meshes locally. No asset is downloaded or tracked."""
import json
import math
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector


ROOT = Path(__file__).resolve().parents[1] / "projects/Test 3D World/Labs/Nieves"
OUT = ROOT / "Assets/Imported/Fab"
MANIFEST = ROOT / "ProjectSettings/LocalModels.json"
SPECS = [
    ("EntradaRocaFab.glb", 2.60, 3600, 1024, -22.0, 0.074, [-12.06, 6.91], [1.45, 1.20]),
    ("EntradaNieveFab.glb", 0.86, 1800, 512, 27.0, 0.048, [-7.52, 6.03], [0.54, 0.48]),
]


def bounds(mesh):
    return (
        [min(v.co[i] for v in mesh.vertices) for i in range(3)],
        [max(v.co[i] for v in mesh.vertices) for i in range(3)],
    )


def pack_images(obj, limit):
    images = set()
    for material in obj.data.materials:
        if material is None or not material.use_nodes:
            continue
        for node in material.node_tree.nodes:
            if node.type == "TEX_IMAGE" and node.image:
                images.add(node.image)
    for im in images:
        w, h = im.size
        if min(w, h) < 1:
            raise ValueError("Missing embedded Fab image")
        if max(w,h) > limit:
            ratio = limit / max(w,h)
            im.scale(max(1, round(w*ratio)), max(1,round(h*ratio)))
            im.pack()
    return sorted(tuple(image.size) for image in images)


def convert(src, spec):
    name, width, budget, texture, yaw, sink, position, radii = spec
    if not src.is_file() or src.suffix.lower() != ".glb":
        raise ValueError(f"Missing downloaded GLB: {src.name}")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(src))
    bpy.ops.object.select_all(action="DESELECT")
    meshes = [obj for obj in bpy.context.scene.objects if obj.type == "MESH"]
    if len(meshes) != 1:
        raise ValueError("Expected exactly one static mesh for this Fab snow asset")
    obj = meshes[0]
    world = obj.matrix_world.copy()
    obj.parent = None
    obj.matrix_world = Matrix.Identity(4)
    obj.data.transform(Matrix.Rotation(math.radians(yaw), 4, "Z") @ world)
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    obj.data.calc_loop_triangles()
    original = len(obj.data.loop_triangles)
    if original > budget:
        decimate = obj.modifiers.new("Nieves triangle budget", "DECIMATE")
        decimate.ratio = budget / original
        bpy.ops.object.modifier_apply(modifier=decimate.name)
    lo, hi = bounds(obj.data)
    extent = max(hi[0]-lo[0],hi[1]-lo[1])
    if not math.isfinite(extent) or extent < 1e-5:
        raise ValueError("Invalid snow scan bounds")
    scale = width / extent
    offset = Vector((-(lo[0]+hi[0])/2,-(lo[1]+hi[1])/2,-lo[2]))
    for vert in obj.data.vertices:
        vert.co = (vert.co + offset) * scale
        vert.co.z -= sink
    obj.data.update()
    obj.data.calc_loop_triangles()
    triangles = len(obj.data.loop_triangles)
    if triangles > budget + 12 or triangles < 20:
        raise ValueError("Fab mesh is outside its triangle budget")
    dimensions = pack_images(obj, texture)
    obj.name = Path(name).stem
    output = OUT / name
    bpy.ops.export_scene.gltf(filepath=str(output), export_format="GLB", use_selection=True)
    print(json.dumps({"type":"nieves_fab_mesh","file":name,"source":src.name,
                      "triangles_before":original,"triangles":triangles,
                      "texture_dimensions":dimensions,"width_m":width,
                      "bytes":output.stat().st_size},ensure_ascii=False))
    return {
        "model": f"Assets/Imported/Fab/{name}", "position": position,
        "contacts": [{"offset": [0,0.025,0], "radii": radii,
                      "height_fade": 0.24, "strength": 0.40}],
    }


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else []
    if len(args) != 2:
        raise SystemExit("Pass the downloaded Rocky Snow Pile GLB, then Snow Clump GLB.")
    OUT.mkdir(parents=True, exist_ok=True)
    # Preserve the user's existing selection and only add/replace our two named placements.
    data = json.loads(MANIFEST.read_text(encoding="utf-8-sig")) if MANIFEST.exists() else {"decorations":[]}
    decorations = [convert(Path(path).resolve(),spec) for path,spec in zip(args,SPECS)]
    names = {item["model"] for item in decorations}
    data["decorations"] = [item for item in data.get("decorations",[]) if item["model"] not in names] + decorations
    tmp = MANIFEST.with_suffix(".json.new")
    tmp.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    tmp.replace(MANIFEST)

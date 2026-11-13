"""Convert the recovered tree01 to two PlusD GLBs."""

import hashlib
import io
import json
import math
from pathlib import Path
import struct

from PIL import Image


ROOT = Path(__file__).resolve().parents[1] / "Family time test"
SOURCE = ROOT / "Assets/Source/UnityRecovered"
DEST = ROOT / "Assets/Imported/Vegetation"
CONTAINER = "sharedassets0.assets"
LEAF_COLOR = (0.14, 0.29, 0.065)


def obj_data(path):
    data = {"v": [], "vn": [], "vt": [], "f": []}
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        kind, *fields = line.split()
        if kind == "f":
            corners = [list(map(int, field.split("/"))) for field in fields]
            if len(corners) != 3 or any(a != b or a != c or a <= 0 for a, b, c in corners):
                raise ValueError("Expected aligned triangle indices")
            data[kind].append([corner[0] - 1 for corner in corners])
        elif kind in {"v", "vn", "vt"}:
            data[kind].append(tuple(map(float, fields)))
    if not data["v"] or not data["f"] or not len(data["v"]) == len(data["vn"]) == len(data["vt"]):
        raise ValueError("Invalid tree mesh attributes")
    if any(index >= len(data["v"]) for face in data["f"] for index in face):
        raise ValueError("Face index outside tree mesh")
    return data["v"], data["vn"], data["vt"], data["f"]


def build_near(mesh, bark_threshold, leaf_size):
    positions, normals, uvs, faces = mesh
    bark = []
    leaves = {}
    for face in faces:
        leaf = [uvs[index][0] >= bark_threshold for index in face]
        if not any(leaf):
            bark.extend(face)
        elif all(leaf):
            # Consecutive groups of six vertices hold the foliage patches.
            key = min(face) // 6
            if any(index // 6 != key for index in face):
                raise ValueError("Unexpected indices spanning leaf-anchor groups")
            leaves.setdefault(key, set()).update(face)
        else:
            raise ValueError("Unexpected face crossing bark and foliage UV regions")
    if not bark or not leaves or any(len(vertices) != 6 for vertices in leaves.values()):
        raise ValueError("Unexpected bark or leaf-anchor topology")
    center_y = min(positions[i][1] for i in bark)
    points = [(x, y - center_y, z) for x, y, z in positions]
    texcoords = [(u, 1 - v) for u, v in uvs]
    foliage = []
    for number, vertices in enumerate(leaves.values()):
        group = sorted(vertices)
        center = [sum(positions[i][axis] for i in group) / len(group) for axis in range(3)]
        for angle in (number * 2.399963, number * 2.399963 + math.pi / 2):
            dx, dz = math.cos(angle), math.sin(angle)
            first = len(points)
            for u, v in ((0.055, 0.01), (0.99, 0.01), (0.99, 0.99), (0.055, 0.99)):
                side = (u - 0.5225) * leaf_size * 2
                height = (v - 0.5) * leaf_size * 1.6
                points.append((center[0] + dx * side, center[1] - center_y + height, center[2] + dz * side))
                normals.append((-dz, 0.0, dx))
                texcoords.append((u, 1 - v))
            foliage.extend(first + i for i in (0, 1, 2, 0, 2, 3))
    return points, normals, texcoords, [bark, foliage]


def png(image):
    data = io.BytesIO()
    image.save(data, format="PNG")
    return data.getvalue()


def match_impostor_palette(tile):
    # The baked leaf RGB is very dark compared to the white near leaf mask.
    # Keep the original coverage, bark and tonal variation in the leaf pixels.
    def srgb(value):
        return round(255 * (12.92 * value if value <= 0.0031308
                            else 1.055 * value ** (1 / 2.4) - 0.055))

    colors = []
    rgba = tile.tobytes()
    for r, g, b, alpha in zip(rgba[0::4], rgba[1::4], rgba[2::4], rgba[3::4]):
        if g >= r and g > b + 2:
            light = 0.67 + 0.42 * min(g / 40, 1.0)
            colors.append((*[srgb(channel * light) for channel in LEAF_COLOR], alpha))
        else:
            colors.append((r, g, b, alpha))
    result = Image.new("RGBA", tile.size)
    result.putdata(colors)
    return result


def write_model(path, mesh, image, materials):
    points, normals, texcoords, groups = mesh
    blob = bytearray()
    views, accessors = [], []

    def view(data, target=None):
        blob.extend(b"\0" * (-len(blob) % 4))
        item = {"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)}
        if target is not None:
            item["target"] = target
        views.append(item)
        blob.extend(data)
        return len(views) - 1

    def accessor(values, width, target, component="f", **bounds):
        fmt = {"f": 5126, "H": 5123}[component]
        data = b"".join(struct.pack("<" + component * width, *row) for row in values)
        accessors.append({
            "bufferView": view(data, target), "componentType": fmt,
            "type": {1: "SCALAR", 2: "VEC2", 3: "VEC3"}[width], "count": len(values), **bounds,
        })
        return len(accessors) - 1

    # Use f32 bounds matching the binary accessor values.
    points = [struct.unpack("<3f", struct.pack("<3f", *point)) for point in points]
    bounds = {"min": list(map(min, zip(*points))), "max": list(map(max, zip(*points)))}
    attributes = {
        "POSITION": accessor(points, 3, 34962, **bounds),
        "NORMAL": accessor([tuple(v / math.hypot(*normal) for v in normal) for normal in normals], 3, 34962),
        "TEXCOORD_0": accessor(texcoords, 2, 34962),
    }
    primitives = [
        {"attributes": attributes, "indices": accessor([(i,) for i in indices], 1, 34963, "H"),
         "material": index}
        for index, indices in enumerate(groups)
    ]
    image_view = view(image)
    document = {
        "asset": {"version": "2.0", "generator": "Game PlusD tree01 conversion"},
        "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": primitives}], "materials": materials,
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9729, "minFilter": 9729, "wrapS": 33071, "wrapT": 33071}],
        "images": [{"bufferView": image_view, "mimeType": "image/png"}],
        "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(blob)}],
    }
    metadata = json.dumps(document, separators=(",", ":")).encode()
    metadata += b" " * (-len(metadata) % 4)
    blob.extend(b"\0" * (-len(blob) % 4))
    data = (
        struct.pack("<4sII", b"glTF", 2, 28 + len(metadata) + len(blob))
        + struct.pack("<I4s", len(metadata), b"JSON") + metadata
        + struct.pack("<I4s", len(blob), b"BIN\0") + blob
    )
    path.write_bytes(data)
    return {"triangles": sum(map(len, groups)) // 3, "bounds": bounds, "sha256": hashlib.sha256(data).hexdigest()}


def material(name, color=(1.0, 1.0, 1.0), cutoff=None):
    data = {"name": name, "pbrMetallicRoughness": {
        "baseColorTexture": {"index": 0}, "baseColorFactor": [*color, 1.0],
        "metallicFactor": 0.0, "roughnessFactor": 1.0,
    }}
    if cutoff is not None:
        data.update(alphaMode="MASK", alphaCutoff=cutoff, doubleSided=True)
    return data


def main():
    materials = json.loads((SOURCE / "Structure" / CONTAINER / "Material.json").read_text(encoding="utf-8"))
    near_mat = materials["16"]["m_SavedProperties"]
    far_mat = materials["2"]["m_SavedProperties"]
    floats = dict(near_mat["m_Floats"])
    far_cutoff = dict(far_mat["m_Floats"])["_Cutoff"]
    textures = SOURCE / "Media/Texture2D" / CONTAINER
    mesh = obj_data(SOURCE / "Media/Mesh" / CONTAINER / "198-tree01_LOD0.obj")
    near = build_near(mesh, floats["_BarkUVXThreshold"], floats["_LeafSize"])
    DEST.mkdir(parents=True, exist_ok=True)
    near_meta = write_model(
        DEST / "tree01-near.glb", near, (textures / "130-tree01.png").read_bytes(),
        [material("Bark"), material("Leaves", LEAF_COLOR, floats["_AlphaClip"])],
    )

    atlas = Image.open(textures / "68-tree01_Albedo.png").convert("RGBA")
    columns = int(dict(far_mat["m_Floats"])["_FramesPerAxis"])
    width, height = atlas.width // columns, atlas.height // columns
    col, row = 5, 3
    tile = atlas.crop((col * width, row * height, (col + 1) * width, (row + 1) * height))
    alpha = tile.getchannel("A")
    bounds = alpha.point(lambda value: 255 if value >= math.ceil(far_cutoff * 255) else 0).getbbox()
    if bounds is None:
        raise ValueError("Selected atlas tile is empty")
    left, top, right, bottom = bounds
    tile = tile.crop((max(0, left - 1), max(0, top - 1), min(width, right + 1), min(height, bottom + 1)))
    tall = near_meta["bounds"]["max"][1]
    half = tall * tile.width / tile.height * 0.5
    far = ([(-half, 0, 0), (half, 0, 0), (half, tall, 0), (-half, tall, 0)],
           [(0, 0, 1)] * 4, [(0, 1), (1, 1), (1, 0), (0, 0)], [[0, 1, 2, 0, 2, 3]])
    far_meta = write_model(
        DEST / "tree01-far.glb", far, png(match_impostor_palette(tile)),
        [material("Impostor", cutoff=far_cutoff)],
    )
    report = {
        "container": CONTAINER, "mesh": 198, "near_material": 16, "near_texture": 130,
        "far_material": 2, "atlas": 68, "atlas_tile": [col, row],
        "leaf_color_linear": LEAF_COLOR, "near": near_meta, "far": far_meta,
    }
    (DEST / "procedencia-tree01.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()

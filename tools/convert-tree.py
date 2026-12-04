"""Convert the recovered tree01 to two PlusD GLBs."""

import io
import json
import math
from pathlib import Path

from PIL import Image

from recovered_glb import material, obj_data, write_model


ROOT = Path(__file__).resolve().parents[1] / "projects/Family time test"
SOURCE = ROOT / "Assets/Source/UnityRecovered"
DEST = ROOT / "Assets/Imported/Vegetation"
CONTAINER = "sharedassets0.assets"
LEAF_COLOR = (0.14, 0.29, 0.065)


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
        generator="Game PlusD tree01 conversion",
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
        generator="Game PlusD tree01 conversion",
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

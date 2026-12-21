"""Write textured GLBs from recovered Unity OBJ meshes."""

import hashlib
import json
import math
import struct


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
            values = tuple(map(float, fields))
            if len(values) != (2 if kind == "vt" else 3) or not all(map(math.isfinite, values)):
                raise ValueError("Invalid OBJ vector")
            data[kind].append(values)
    if not data["v"] or not data["f"] or not len(data["v"]) == len(data["vn"]) == len(data["vt"]):
        raise ValueError("Invalid OBJ mesh attributes")
    if any(index >= len(data["v"]) for face in data["f"] for index in face):
        raise ValueError("Face index outside OBJ mesh")
    return data["v"], data["vn"], data["vt"], data["f"]


def write_model(path, mesh, image, materials, *, generator):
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
        "asset": {"version": "2.0", "generator": generator},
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

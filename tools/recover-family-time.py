"""Recover Family Time authoring data from the Windows Unity build."""

import argparse
import base64
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import shutil
import tempfile

import UnityPy
from UnityPy.enums import TextureFormat
from UnityPy.helpers.MeshHelper import MeshHandler


CONTAINERS = (
    "level0", "globalgamemanagers", "globalgamemanagers.assets", "resources.assets",
    "sharedassets0.assets", "Resources/unity default resources", "Resources/unity_builtin_extra",
)
STREAMS = (
    "globalgamemanagers.assets.resS", "resources.assets.resS",
    "sharedassets0.assets.resS", "sharedassets0.resource",
)
MEDIA_TYPES = {"Mesh", "Texture2D", "Sprite", "AudioClip", "Font", "TextAsset"}
DATA_TYPES = {
    "AnimationClip", "Animator", "AnimatorController", "AudioListener", "AudioManager",
    "AudioSource", "Avatar", "BuildSettings", "Camera", "Canvas", "CanvasGroup",
    "CanvasRenderer", "Cubemap", "GameObject", "GraphicsSettings", "InputManager",
    "Light", "LightmapSettings", "Material", "MeshCollider", "MeshFilter", "MeshRenderer",
    "MonoScript", "NavMeshSettings", "PhysicsManager", "QualitySettings", "RectTransform",
    "RenderSettings", "SkinnedMeshRenderer", "TagManager", "TimeManager", "Transform",
    "VisualEffect", "VisualEffectAsset",
}


class EmptyPayload(ValueError):
    pass


def encode_blob(value):
    if isinstance(value, (bytes, bytearray, memoryview)):
        return {"base64": base64.b64encode(value).decode("ascii")}
    raise TypeError(f"Cannot serialize {type(value).__name__}")


def dump_json(path, value, indent=None):
    with path.open("w", encoding="utf-8", newline="\n") as stream:
        json.dump(value, stream, indent=indent, default=encode_blob, allow_nan=False)
        stream.write("\n")


def write_blob(path, payload):
    if not payload:
        raise ValueError("Empty payload")
    path.write_bytes(payload)
    return path


def recover_media(obj, kind, stem):
    if kind == "Texture2D" and (obj.m_Width <= 0 or obj.m_Height <= 0):
        raise EmptyPayload("Texture has no pixels in the build")
    if kind == "Texture2D" and obj.m_Name.endswith("_GAT"):
        payload = obj.get_image_data()
        binary = write_blob(stem.with_name(stem.name + ".texture.bin"), payload)
        metadata = stem.with_name(stem.name + ".texture.json")
        dump_json(metadata, {
            "width": obj.m_Width, "height": obj.m_Height, "mips": obj.m_MipCount,
            "format": TextureFormat(obj.m_TextureFormat).name, "bytes": len(payload),
        })
        return [binary, metadata]
    if kind in {"Sprite", "Texture2D"}:
        path = stem.with_name(stem.name + ".png")
        obj.image.save(path, format="PNG")
        return [path]
    if kind == "Mesh":
        geometry = obj.export()
        if not isinstance(geometry, str) or "\nf " not in geometry:
            raise ValueError("Mesh has no exported triangle faces")
        path = write_blob(stem.with_name(stem.name + ".obj"), geometry.encode("utf-8", "surrogateescape"))
        return [path]
    if kind == "AudioClip":
        samples = list(obj.samples.values())
        if not samples or any(sample[:4] != b"RIFF" or sample[8:12] != b"WAVE" for sample in samples):
            raise ValueError("Expected decoded WAV samples")
        return [
            write_blob(stem.with_name(f"{stem.name}-{index:02d}.wav"), sample)
            for index, sample in enumerate(samples, start=1)
        ]
    if kind == "Font":
        data = bytes(obj.m_FontData or [])
        if not data:
            raise EmptyPayload("Font has no embedded font file")
        extension = "otf" if data.startswith(b"OTTO") else "ttf"
        return [write_blob(stem.with_name(f"{stem.name}.{extension}"), data)]
    if kind == "TextAsset":
        data = obj.m_Script
        if isinstance(data, str):
            data = data.encode("utf-8", "surrogateescape")
        return [write_blob(stem.with_name(stem.name + ".bin"), data)]
    raise ValueError(f"Unsupported media type {kind}")


def recover_data(reader, obj, kind):
    if kind == "MonoBehaviour":
        return reader.parse_as_dict(check_read=False)
    tree = reader.parse_as_dict()
    if kind == "Mesh":
        handler = MeshHandler(obj)
        handler.process()
        tree = {
            "coordinate_system": "Unity mesh coordinates; the OBJ export reflects X",
            "joints_per_vertex": handler.m_BoneIndices,
            "weights_per_vertex": handler.m_BoneWeights,
            "m_BindPose": tree["m_BindPose"],
            "m_BoneNameHashes": tree["m_BoneNameHashes"],
            "m_RootBoneNameHash": tree["m_RootBoneNameHash"],
            "m_SubMeshes": tree["m_SubMeshes"],
        }
    return tree


def collect(build, data, destination):
    archive = destination / "Containers"
    containers = {}
    for relative in (*CONTAINERS, *STREAMS):
        copied = archive / relative
        copied.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(data / relative, copied)
        with copied.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        containers[relative] = {"bytes": copied.stat().st_size, "sha256": digest}

    environment = UnityPy.Environment()
    for name in containers:
        path = archive / name
        # Memory readers let the staged directory be renamed on Windows.
        environment.load_file(path.read_bytes(), name=str(path))
    names = {Path(name).name: name for name in CONTAINERS}
    counts = Counter()
    records = []
    structure = defaultdict(dict)
    readers = sorted(environment.objects, key=lambda reader: (reader.assets_file.name, reader.path_id))
    for reader in readers:
        kind = reader.type.name
        source = names[reader.assets_file.name]
        info = containers[source]
        info["unity_version"] = reader.assets_file.unity_version
        info["externals"] = [item.path for item in reader.assets_file.externals]
        try:
            name = reader.peek_name() or None
        except (ValueError, TypeError, KeyError, NotImplementedError):
            name = None
        record = {
            "container": source, "path_id": reader.path_id, "type": kind,
            "name": name, "bytes": reader.byte_size, "offset": reader.byte_start,
        }
        records.append(record)
        counts[(source, kind)] += 1
        obj = None
        errors = {}
        if kind in MEDIA_TYPES:
            label = re.sub(r"[^A-Za-z0-9._-]+", "_", name or kind).strip("._")[:100]
            folder = destination / "Media" / kind / Path(source).name
            folder.mkdir(parents=True, exist_ok=True)
            try:
                obj = reader.parse_as_object()
                files = recover_media(obj, kind, folder / f"{reader.path_id}-{label}")
                record["files"] = [file.relative_to(destination).as_posix() for file in files]
            except EmptyPayload as error:
                record["empty_payload"] = str(error)
            except Exception as error:
                errors["media"] = f"{type(error).__name__}: {error}"

        skinned = kind == "Mesh" and obj is not None and bool(obj.m_BindPose)
        if kind in DATA_TYPES or kind in {"Sprite", "MonoBehaviour"} or skinned:
            try:
                tree = recover_data(reader, obj, kind)
                json.dumps(tree, default=encode_blob, allow_nan=False)
                group = Path("Structure") / Path(source).name / f"{kind}.json"
                structure[group][str(reader.path_id)] = tree
                record["data"] = {"file": group.as_posix(), "key": str(reader.path_id)}
                if kind == "MonoBehaviour":
                    record["data_scope"] = "fields exposed by UnityPy; raw payload in Containers"
            except Exception as error:
                errors["data"] = f"{type(error).__name__}: {error}"
        if errors:
            record["errors"] = errors

    for relative, values in structure.items():
        path = destination / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        dump_json(path, values)
    for (source, kind), count in counts.items():
        containers[source].setdefault("records", {})[kind] = count
    if any(not containers[source].get("records") for source in CONTAINERS):
        raise ValueError("A declared serialized container produced no records")
    media = Counter(record["type"] for record in records if record.get("files"))
    decoded = Counter(record["type"] for record in records if record.get("data"))
    failures = Counter(record["type"] for record in records if record.get("errors"))
    empty = Counter(record["type"] for record in records if record.get("empty_payload"))
    summary = {
        "records": len(records), "media_records": dict(media),
        "media_files": sum(len(record.get("files", [])) for record in records),
        "decoded_records": dict(decoded), "records_with_errors": dict(failures),
        "empty_payload_records": dict(empty),
        "archive_only_records": sum(not (record.get("files") or record.get("data")) for record in records),
    }
    files = [
        {"path": path.relative_to(build).as_posix(), "bytes": path.stat().st_size}
        for path in sorted(build.rglob("*")) if path.is_file()
    ]
    dump_json(destination / "manifest.json", {
        "format_version": 1, "source_build": str(build), "build_files": files,
        "serialized_inputs": containers, "summary": summary, "records": records,
    }, indent=2)
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path, help="directory containing FamilyTime_Data")
    parser.add_argument("--output", type=Path, default=Path(__file__).resolve().parents[1]
                        / "projects/Family time test/Assets/Source/UnityRecovered")
    args = parser.parse_args()
    build = args.build.resolve(strict=True)
    data = build / "FamilyTime_Data"
    destination = args.output.resolve()
    if not data.is_dir() or destination.is_relative_to(build):
        parser.error("Expected a FamilyTime_Data input and an output outside the build")
    if destination.exists():
        parser.error(f"Output already exists: {destination}. Choose a fresh --output.")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="unity-recovery-", dir=destination.parent) as staging:
        pending = Path(staging) / "export"
        summary = collect(build, data, pending)
        pending.rename(destination)
    print(json.dumps(summary, indent=2))
    print(destination)


if __name__ == "__main__":
    main()

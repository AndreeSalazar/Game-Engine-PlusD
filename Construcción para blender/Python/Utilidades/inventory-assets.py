"""Inventory candidate source files without opening or converting assets."""

import argparse
import json
import os
from collections import Counter
from pathlib import Path


KINDS = {
    **dict.fromkeys((".glb", ".gltf"), "gltf"),
    **dict.fromkeys((".fbx", ".obj", ".blend", ".usd", ".usda", ".usdc", ".usdz"), "dcc"),
    **dict.fromkeys((".png", ".jpg", ".jpeg", ".tga", ".exr", ".hdr", ".dds", ".ktx2"), "image"),
    **dict.fromkeys((".wav", ".ogg", ".flac", ".mp3"), "audio"),
    **dict.fromkeys((".uasset", ".umap", ".uproject"), "unreal-editor"),
    **dict.fromkeys((".pak", ".ucas", ".utoc"), "cooked-package"),
    **dict.fromkeys((".zip", ".7z", ".rar"), "archive"),
    ".uplugin": "unreal-plugin",
}


def inventory(root):
    files = []
    errors = []

    def record_error(error):
        errors.append(str(error))

    for directory, subdirs, entries in os.walk(root, onerror=record_error):
        parent = Path(directory)
        subdirs[:] = [
            name for name in sorted(subdirs)
            if name not in {".git", "target", "__pycache__"}
            and not (parent / name).is_symlink()
            and not (parent / name).is_junction()
        ]
        for name in sorted(entries):
            path = parent / name
            kind = KINDS.get(path.suffix.lower())
            if kind is None or path.is_symlink():
                continue
            try:
                size = path.stat().st_size
            except OSError as error:
                record_error(error)
                continue
            files.append({
                "path": path.relative_to(root).as_posix(),
                "kind": kind,
                "bytes": size,
            })

    return {
        "root": str(root),
        "counts": dict(sorted(Counter(item["kind"] for item in files).items())),
        "files": sorted(files, key=lambda item: item["path"]),
        "errors": errors,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots", nargs="+", type=Path, help="content directories")
    args = parser.parse_args()
    roots = [root.resolve() for root in args.roots]
    for root in roots:
        if not root.is_dir():
            parser.error(f"not a directory: {root}")
    scans = [inventory(root) for root in dict.fromkeys(roots)]
    print(json.dumps({"schema": 1, "scans": scans}, indent=2, ensure_ascii=True))
    return int(any(scan["errors"] for scan in scans))


if __name__ == "__main__":
    raise SystemExit(main())

"""Convert the recovered chicken drumstick into the local PlusD scene prop."""

import json
from pathlib import Path

from recovered_glb import material, obj_data, write_model


def main():
    project = Path(__file__).resolve().parents[1] / "projects/Family time test"
    source = project / "Assets/Source/UnityRecovered"
    destination = project / "Assets/Imported/Props"
    container = "sharedassets0.assets"
    mesh_id, material_id, texture_id = 210, 9, 120
    materials = json.loads((source / "Structure" / container / "Material.json").read_text(encoding="utf-8"))
    ration = materials[str(material_id)]
    albedo = dict(ration["m_SavedProperties"]["m_TexEnvs"])["_MainTex"]["m_Texture"]
    if ration["m_Name"] != "chicken_drumstick" or albedo != {"m_FileID": 0, "m_PathID": texture_id}:
        raise ValueError("Expected the original chicken_drumstick material and albedo")

    mesh_path = source / "Media/Mesh" / container / "210-chicken_drumstick.obj"
    texture_path = source / "Media/Texture2D" / container / "120-chicken_drumstick_Albedo.png"
    points, normals, uv, faces = obj_data(mesh_path)
    center = tuple((min(axis) + max(axis)) / 2 for axis in zip(*points))
    # Keep the source dimensions and align the mesh center with the existing pickup target.
    points = [tuple(value - offset for value, offset in zip(point, center)) for point in points]
    mesh = (points, normals, [(u, 1 - v) for u, v in uv], [[i for face in faces for i in face]])
    destination.mkdir(parents=True, exist_ok=True)
    glb = write_model(
        destination / "chicken_drumstick.glb", mesh, texture_path.read_bytes(),
        [material(ration["m_Name"])], generator="Game PlusD chicken_drumstick conversion",
    )
    report = {
        "container": container, "mesh": mesh_id, "material": material_id, "albedo": texture_id,
        "vertices": len(points), "source_center": center, **glb,
    }
    (destination / "procedencia-chicken_drumstick.json").write_text(
        json.dumps(report, indent=2) + "\n", encoding="utf-8",
    )
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()

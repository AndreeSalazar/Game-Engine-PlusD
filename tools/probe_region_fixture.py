"""Reproduce the private static QA clone; never overwrite the source."""
import argparse
import json
import shutil
from pathlib import Path

def load(p):
    return json.loads(p.read_text(encoding="utf-8-sig"))

def save(p, data):
    p.write_text(json.dumps(data, indent=2, ensure_ascii=False), encoding="utf-8")

def clone(source, target):
    if target.exists():
        raise FileExistsError(target)
    (target / "Assets").mkdir(parents=True)
    (target / "ProjectSettings").mkdir()
    for name in ("Surfaces.vxl", "Surfaces.color.rgba", "Surfaces.surface.rgba",
                 "Surfaces.ashmesh", "Rei.ashmesh", "Rei.locomocion"):
        shutil.copy2(source / "Assets" / name, target / "Assets" / name)
    scene = load(source / "Assets/Sector.scene.json")
    scene.pop("outbreak", None)
    scene.pop("camera_target", None)
    scene["world_walk"] = False
    scene["daylight"]["weather"] = "clear"
    lights = load(source / "Assets/Sector.scene.lights.json")
    for light in lights:
        light.pop("shadow", None)
    for name, eye in (("WorldA", [0, 2, 14.5]), ("WorldB", [-3, 2.2, 7.5])):
        scene["authored_camera"] = {"basis": [eye, [1,0,0], [0,1,0], [0,0,-1]],
           "focal": 1.4, "near": 0.025, "far": 100, "start_seconds": 0, "playback_rate": 0}
        save(target / "Assets" / f"{name}.scene.json", scene)
        save(target / "Assets" / f"{name}.scene.lights.json", lights)
    project = load(source / "ProjectSettings/Project.json")
    project.pop("controller", None)
    project.pop("combat", None)
    project["start_scene"] = "Assets/WorldA.scene.json"
    project["name"] = "GI Probe Region Static QA"
    save(target / "ProjectSettings/Project.json", project)
    lighting = load(source / "ProjectSettings/Lighting.json")
    lighting["daylight"]["weather"] = "clear"
    for light in lighting["lights"]:
        light.pop("shadow", None)
    save(target / "ProjectSettings/Lighting.json", lighting)

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("target", type=Path)
    args = parser.parse_args()
    clone(args.source, args.target)

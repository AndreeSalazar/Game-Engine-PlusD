"""Run fixed-light/smoke steps against the cold-history oracle, not a FPS test."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from PIL import Image, ImageChops, ImageStat

def compare(a, b):
    diff = ImageChops.difference(Image.open(a).convert("RGB"), Image.open(b).convert("RGB"))
    r, g, bl = diff.split()
    h = ImageChops.lighter(ImageChops.lighter(r, g), bl).histogram()
    return {"pixels": sum(h), "exact_pixels": h[0], "max_rgb8": max(i for i, n in enumerate(h) if n),
            "mae_rgb8": sum(ImageStat.Stat(diff).mean) / 3}

def main(exe, out, width, height, water=False):
    out.mkdir()
    fixture = out / "Fixture"
    fixture.mkdir()
    subprocess.run([sys.executable, str(Path(__file__).with_name("cine-room-fixture.py")), str(fixture)], check=True)
    project = fixture / "ProjectSettings" / "Project.json"
    d = json.loads(project.read_text())
    d.update(name="CINE temporal light smoke test", window_size=[width, height])
    project.write_text(json.dumps(d, indent=2))
    if water:
        scene = fixture / "Assets" / "CineRoom.scene.json"
        data = json.loads(scene.read_text())
        data["water"] = [-2, -2, 2, 2, 0.25]
        scene.write_text(json.dumps(data, indent=2))
    base = {k: v for k, v in os.environ.items() if not k.startswith(("PLUSD_", "VK_LAYER_"))}
    base.update(PLUSD_CINE_EMISSION="4", PLUSD_CINE_INDIRECT="3", PLUSD_CINE_FILTER="1",
                PLUSD_CINE_FILTER_DELTA="1", PLUSD_VK_ENTRADA_FIJA="1", PLUSD_VK_FRAMES="36",
                PLUSD_VK_VALIDATION="1", VK_LAYER_VALIDATE_SYNC="1")
    hashes={}; frames={}
    for mode in ("warm", "cold", "warm-repeat"):
        folder = out / mode
        folder.mkdir()
        env = {**base, "PLUSD_CINE_TEMPORAL_QA": str(folder)}
        if mode == "cold":
            env["PLUSD_CINE_EVENT_COLD"] = "1"
        log = out / (mode + ".log")
        with log.open("xb") as file:
            r = subprocess.run([str(exe), "--project", str(fixture)], cwd=fixture, env=env,
                               stdout=file, stderr=subprocess.STDOUT, timeout=180)
        t = log.read_text(encoding="utf8", errors="replace")
        assert r.returncode == 0 and f"swapchain {width}x{height}" in t and "indirect mode 3" in t, (mode, t[-3000:])
        assert "SMOKE_TRAIL_PIPELINE ready" in t and "compact signed delta" in t, (mode, t[-3000:])
        assert not any(x in t for x in ("VUID-", "Validation Error", "SYNC-HAZARD", "CINE fallback")), (mode,t[-3000:])
        events = re.findall(r"CINE_EVENT_QA frame=(\d+) light=(\w+) day=(\w+) smoke=([-\d.]+) cold=(\w+)", t)
        assert [int(x[0]) for x in events] == list(range(36)), events
        frames[mode] = [folder / f"frame-{i:03}.png" for i in range(36)]
        hashes[mode] = [hashlib.sha256(x.read_bytes()).hexdigest() for x in frames[mode]]
        assert all(Image.open(f).size == (width,height) for f in frames[mode])
        print(mode,"done",flush=True)
    ab = [compare(a,b) for a,b in zip(frames["warm"],frames["cold"])]
    aa = [compare(a,b) for a,b in zip(frames["warm"],frames["warm-repeat"])]
    # Same-world-state checks: first frame after smoke extinguishes vs original
    # no-smoke state; daylight and local changes vs the cold reference.
    pairs=[(0,28),(0,35),(4,16),(7,19),(8,12),(4,8),(16,20),(20,24)]
    transitions={str(i):ab[i] for i in (0,4,8,12,16,20,24,28)}
    state_checks=[{"pair":[a,b],**compare(frames["warm"][a],frames["warm"][b])} for a,b in pairs]
    evidence={"resolution":[width,height],"water_refraction_proxy":water,"captures":108,"warm_repeat":aa,"warm_cold":ab,
              "transitions":transitions,"state_checks":state_checks,"hashes":hashes}
    (out/"evidence.json").write_text(json.dumps(evidence,indent=2))
    print("A/A max",max(x["max_rgb8"] for x in aa),"A/B max",max(x["max_rgb8"] for x in ab))
    print("transitions",transitions,"same/different state checks",state_checks)

if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(),Path(sys.argv[2]).resolve(),int(sys.argv[3]),int(sys.argv[4]),len(sys.argv)>5 and sys.argv[5]=="water")

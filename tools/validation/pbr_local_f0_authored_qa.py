"""Author-owned legacy 437 geometry; copy only inputs, never edit the game.
Two fixtures: unchanged atlas with zero metallic, and a material-labelled
variant on the same geometry to exercise metallic response under authored lights.
"""
import hashlib
import json
import math
from pathlib import Path
import shutil
import sys

import numpy as np
from PIL import Image

from pbr_local_f0_qa import run, verify

FILES = ("Rei.ashmesh", "Rei.locomocion", "Sector.scene.json",
         "Sector.scene.lights.json", "Surfaces.vxl",
         "Surfaces.color.rgba", "Surfaces.surface.rgba")


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def fixture(source, target, metal, calibration):
    a = target/"Assets"
    a.mkdir(parents=True)
    (target/"ProjectSettings").mkdir()
    for name in FILES:
        shutil.copyfile(source/name, a/name)
    scene = json.loads((a/"Sector.scene.json").read_text(encoding="utf-8-sig"))
    scene.pop("outbreak",None)
    scene["world_walk"] = False
    if calibration:
        # Freeze environment and exclude the animated actor only in the
        # diagnostic. The original authored geometry/atlas/lights remain.
        scene["daylight"]["weather"]="clear"
        scene.pop("prop_file",None)
        scene.pop("motion_file",None)
        scene["props"]={"source":"QA placeholder outside view","vertices":[[40,0,40,0,1,0,.5,.5,.5],[41,0,40,0,1,0,.5,.5,.5],[40,0,41,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]}

    pitch=math.radians(9)
    c,s=math.cos(pitch),math.sin(pitch)
    scene["authored_camera"]={"basis":[[0,2.5,14],[1,0,0],[0,c,-s],[0,-s,-c]],
                              "focal":1.1,"near":.03,"far":150.,"start_seconds":.25,"playback_rate":0.}
    (a/"Sector.scene.json").write_text(json.dumps(scene),encoding="utf8")
    (target/"ProjectSettings"/"Project.json").write_text(json.dumps({
        "format_version":1,"name":"QA F0 Authored Sector","start_scene":"Assets/Sector.scene.json",
        "window_size":[1920,1080],"surface_quality":"high","max_fps":60
    }),encoding="utf8")
    if metal:
        v=json.loads((a/"Surfaces.vxl").read_text(encoding="utf-8-sig"))
        for index,tile in [(3,1),(7,2)]:
            assert not v["palette"][index]["wet"] and v["palette"][index]["glow"] == 0
            v["palette"][index]["atlas_tile"]=tile
        (a/"Surfaces.vxl").write_text(json.dumps(v),encoding="utf8")
        p=a/"Surfaces.surface.rgba"
        raw=bytearray(p.read_bytes())
        offset=0
        for side in (2048,1024,512,256,128,64):
            n=side*side*4
            ar=np.frombuffer(raw,dtype=np.uint8,count=n,offset=offset).reshape(side,side,4)
            assert np.max(ar[...,3])==0, "original atlas changed"
            for tile in (1,2):
                y,x=divmod(tile,2)
                ar[y*side//2:(y+1)*side//2,x*side//2:(x+1)*side//2,3]=255
            offset+=n
        assert offset==len(raw)
        p.write_bytes(raw)


def evaluate(root):
    result={}
    for scene in ("Original","MetalVariant"):
        for stage in ("direct","final"):
            im={}
            for mode in ("A1","B1","B2","A2"):
                with Image.open(root/f"{mode}-{scene}-{stage}.png") as pic:
                    im[mode]=np.asarray(pic.convert("RGB"),dtype=np.int16)
            row={}
            for x,y in [("A1","A2"),("B1","B2"),("A1","B1"),("A2","B2")]:
                d=np.abs(im[x]-im[y]);v=d.max(axis=2)
                row[x+"/"+y]={"mae":float(d.mean()),"max":int(v.max()),"changed_gt2":int((v>2).sum()),"within2":float((v<=2).mean())}
            result[scene+"-"+stage]=row
    (root/"real437-result.json").write_text(json.dumps(result,indent=2),encoding="utf8")
    print(json.dumps(result,indent=2),flush=True)
    # The rainy control is reported without requiring exact temporal
    # equality. The isolated clear fixture supplies the exact gate.
    if json.loads((root/"identity.json").read_text()).get("calibration"):
        assert all(v["max"]==0 for v in result["Original-direct"].values())
        assert all(v["max"]<=1 for v in result["Original-final"].values())
        metal=result["MetalVariant-direct"]
        assert metal["A1/A2"]["max"]==metal["B1/B2"]["max"]==0
        assert metal["A1/B1"]["changed_gt2"]==metal["A2/B2"]["changed_gt2"]>=50000
        for key in ("A1/A2","B1/B2"):
            assert result["MetalVariant-final"][key]["max"]<=1



def main():
    source,exe_a,exe_b,root=map(lambda x:Path(x).resolve(),sys.argv[1:5])
    resume="--resume" in sys.argv[5:]
    calibration="--calibration" in sys.argv[5:]
    identity={"source":{n:sha(source/n) for n in FILES},"A":sha(exe_a),"B":sha(exe_b),"calibration":calibration}
    if resume:
        assert json.loads((root/"identity.json").read_text())==identity
    else:
        root.mkdir()
        (root/"identity.json").write_text(json.dumps(identity,indent=2),encoding="utf8")
        for scene,metal in (("Original",False),("MetalVariant",True)):
            fixture(source,root/scene,metal,calibration)
        (root/"fixture-hashes.json").write_text(json.dumps({
            scene:{str(p.relative_to(root/scene)):sha(p) for p in (root/scene).rglob("*") if p.is_file()}
            for scene in ("Original","MetalVariant")},indent=2),encoding="utf8")
    for scene in ("Original","MetalVariant"):
        for stage in ("direct","final"):
            for mode,exe in (("A1",exe_a),("B1",exe_b),("B2",exe_b),("A2",exe_a)):
                label=f"{mode}-{scene}-{stage}"
                if resume and ((root/(label+".log")).exists() or (root/(label+".png")).exists()):
                    verify(root,label)
                else:
                    run(exe,root/scene,root,label,stage=="direct")
    assert {n:sha(source/n) for n in FILES}==identity["source"],"original changed during test"
    evaluate(root)
if __name__=="__main__":
    main()

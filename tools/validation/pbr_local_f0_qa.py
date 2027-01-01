"""Material chart for the world-atlas F0 local light contract."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

import numpy as np
from PIL import Image
from wet_material_fixture import write_atlas

COLORS = [(205, 117, 60, 255), (205, 117, 60, 255), (228, 190, 56, 255), (228, 190, 56, 255)]
SURFACE = [(128, 128, 102, m) for m in (0, 255, 0, 255)]
CENTERS = [-3., -1., 1., 3.]


def fixture(root, day, lit):
    a = root / "Assets"
    a.mkdir(parents=True)
    settings = root / "ProjectSettings"
    settings.mkdir()
    palette = [{"rgb": [128,128,128], "glow": 0., "wet": False, "atlas_tile": i} for i in range(4)]
    boxes = [[int(x*8)-6,8,0,int(x*8)+6,24,1,i+1] for i,x in enumerate(CENTERS)]
    (a/"Surfaces.vxl").write_text(json.dumps({"version":1,"cell":.125,"palette":palette,"boxes":boxes}))
    write_atlas(a/"Surfaces.color.rgba", COLORS)
    write_atlas(a/"Surfaces.surface.rgba", SURFACE)
    scene = {
        "origin":[0,0],"shape":[65,65],"step":[2,2],"heights":[-2]*4225,
        "water":[-30,-30,-25,-25,-4],
        "props":{"source":"placeholder","vertices":[[40,0,40,0,1,0,.5,.5,.5],[41,0,40,0,1,0,.5,.5,.5],[40,0,41,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]},
        "layers":[{"file":"Surfaces.vxl","material":437,"bounds":[-4,0,4,.125]}],
        "authored_camera":{"basis":[[0,2,7],[1,0,0],[0,1,0],[0,0,-1]],"focal":1.35,"near":.03,"far":150,"start_seconds":.25,"playback_rate":0},
        "daylight":{"weather":"clear","hour":12 if day else 22,"dir":[0,1,0],"dir_col":[1,1,1],"sky_col":[.65,.76,1] if day else [.05,.05,.05],
                    "dir_strength":1.2 if day else .0,"ambient":1.0 if day else .06,"cloud_cover":0,"exposure_ev":0}
    }
    (a/"Sector.scene.json").write_text(json.dumps(scene))
    lights = [{"position":[x,2,2],"radius":2.5,"color":[1,1,1],"lumens":700} for x in CENTERS] if lit else []
    if lit:
        (a/"Sector.scene.lights.json").write_text(json.dumps(lights))
    (settings/"Project.json").write_text(json.dumps({"format_version":1,"name":"QA F0 Material Chart","start_scene":"Assets/Sector.scene.json","window_size":[1920,1080],"surface_quality":"high","max_fps":60}))


def run(exe, project, root, name, diag):
    for app in ("plusd-vulkan.exe","blender.exe"):
        if app.casefold() in subprocess.check_output(["tasklist","/FI",f"IMAGENAME eq {app}","/NH"],text=True,errors="replace",timeout=5).casefold():
            raise RuntimeError("active render; defer")
    util = int(subprocess.check_output(["nvidia-smi","--query-gpu=utilization.gpu","--format=csv,noheader,nounits"],text=True,timeout=5).splitlines()[0])
    if util > 30:
        raise RuntimeError(f"GPU busy: {util}")
    env={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    env.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_FRAMES="24",PLUSD_VK_VALIDATION="1",
               PLUSD_VK_CAPTURA_PNG=str(root/(name+".png")))
    if diag:
        env["PLUSD_SHADOW_STAGE"]="local-direct"
    log = root/(name+".log")
    with log.open("xb") as f:
        ret = subprocess.run([str(exe),"--project",str(project),"--resolution","1920x1080","--surface-quality","high","--world-lighting","raster","--planar-reflections","false"],env=env,stdout=f,stderr=subprocess.STDOUT,timeout=120)
    assert ret.returncode==0,log.read_text(encoding="utf8",errors="replace")[-3000:]
    verify(root,name)


def verify(root,name):
    log=root/(name+".log")
    t=log.read_text(encoding="utf8",errors="replace")
    assert "24 frames presentados" in t,t[-3000:]
    with Image.open(root/(name+".png")) as im:
        assert im.size==(1920,1080)
    assert not any(v in t for v in ("VUID-","SYNC-HAZARD","Validation Error")),t[-3000:]
    print(name,"24/24",flush=True)


def evaluate(root):
    result = {}
    for scene in ("NightOn","NightOff","DayOn"):
        for stage in ("direct","final"):
            x,y=(np.asarray(Image.open(root/f"{m}-{scene}-{stage}.png").convert("RGB"),dtype=np.int16) for m in ("A","B"))
            rois=[]
            for i,c in enumerate(CENTERS):
                px=round(960+540*1.35*c/(7-.125))
                a,b=x[495:585,px-40:px+40],y[495:585,px-40:px+40]
                d=np.abs(a-b)
                rois.append({"material":i,"a_mean":a.mean(axis=(0,1)).tolist(),"b_mean":b.mean(axis=(0,1)).tolist(),"mae":float(d.mean()),"max":int(d.max()),"changed_gt1":int((d.max(axis=2)>1).sum())})
            result[scene+"-"+stage]={"rois":rois,"whole_mae":float(np.abs(x-y).mean()),"whole_max":int(np.abs(x-y).max())}
    (root/"result.json").write_text(json.dumps(result,indent=2),encoding="utf8")
    print(json.dumps(result["NightOn-direct"],indent=2),flush=True)
    # Fail closed on lost controls or a metal that still evaluates white F0.
    assert result["NightOff-direct"]["whole_max"] == 0
    assert result["NightOff-final"]["whole_max"] <= 1
    for scene in ("NightOn","DayOn"):
        for stage in ("direct","final"):
            rois=result[scene+"-"+stage]["rois"]
            assert all(rois[i]["max"]<=1 for i in (0,2))
            for i in (1,3):
                a,b=rois[i]["a_mean"],rois[i]["b_mean"]
                assert rois[i]["changed_gt1"] >= 7000
                assert b[0]>b[1]>b[2] and b[0]>a[0]+20
        for i in (1,3):
            a=result[scene+"-direct"]["rois"][i]["a_mean"]
            assert max(a)-min(a)<=1



def main():
    a,b,root=map(lambda s: Path(s).resolve(),sys.argv[1:4])
    resume = len(sys.argv)==7 and sys.argv[4]=="--resume-known"
    if resume:
        assert hashlib.sha256(a.read_bytes()).hexdigest().upper()==sys.argv[5].upper()
        assert hashlib.sha256(b.read_bytes()).hexdigest().upper()==sys.argv[6].upper()
        assert root.is_dir()
    else:
        assert len(sys.argv)==4
        root.mkdir()
    for name,day,lit in [("NightOn",False,True),("NightOff",False,False),("DayOn",True,True)]:
        if not (resume and (root/name).is_dir()):
            fixture(root/name,day,lit)
        else:
            assert json.loads((root/name/"ProjectSettings"/"Project.json").read_text())["name"]=="QA F0 Material Chart"
        for stage in ("direct","final"):
            for mode,exe in (("A",a),("B",b)):
                label=f"{mode}-{name}-{stage}"
                if resume and ((root/(label+".png")).exists() or (root/(label+".log")).exists()):
                    verify(root,label)
                else:
                    run(exe,root/name,root,label,stage=="direct")
    evaluate(root)
if __name__=="__main__":
    main()

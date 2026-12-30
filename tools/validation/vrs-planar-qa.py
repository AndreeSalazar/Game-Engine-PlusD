"""Native VRS planar-only pilot: compare same 1080p water/light/smoke replay."""
import csv
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
from PIL import Image, ImageChops, ImageStat

def diff(a,b):
    d=ImageChops.difference(Image.open(a).convert("RGB"),Image.open(b).convert("RGB"))
    r,g,bl=d.split();h=ImageChops.lighter(ImageChops.lighter(r,g),bl).histogram()
    return {"exact_pixels":h[0],"pixels":sum(h),"max_rgb8":max(i for i,n in enumerate(h) if n),
            "mae_rgb8":sum(ImageStat.Stat(d).mean)/3,"bbox":d.getbbox()}

def main(exe,source,out):
    out.mkdir();fixture=out/"Fixture";shutil.copytree(source,fixture)
    base={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    base.update(PLUSD_CINE_EMISSION="4",PLUSD_CINE_INDIRECT="3",PLUSD_CINE_FILTER="1",PLUSD_CINE_FILTER_DELTA="1",PLUSD_VK_ENTRADA_FIJA="1")
    def run(name,vrs,flags):
        env={**base,**flags}
        if vrs:env["PLUSD_VRS_PLANAR"]="1"
        log=out/(name+".log")
        with log.open("xb") as f:r=subprocess.run([str(exe),"--project",str(fixture)],cwd=fixture,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=180)
        t=log.read_text(encoding="utf8",errors="replace")
        assert r.returncode==0 and "swapchain 1920x1080" in t and "indirect mode 3" in t,(name,t[-3000:])
        assert ("VRS_PLANAR negotiated pipeline 2x2 sample1" in t)==vrs and ("VRS_PLANAR active static pipeline 2x2" in t)==vrs,(name,t[-3000:])
        assert not any(x in t for x in ("VUID-","Validation Error","SYNC-HAZARD","CINE fallback")),(name,t[-3000:])
        return t
    frames={}
    for name,vrs in (("a1",False),("b1",True),("b2",True),("a2",False)):
        folder=out/name;folder.mkdir()
        t=run("visual-"+name,vrs,{"PLUSD_VK_FRAMES":"36","PLUSD_VK_VALIDATION":"1","VK_LAYER_VALIDATE_SYNC":"1","PLUSD_CINE_TEMPORAL_QA":str(folder)})
        assert "SMOKE_TRAIL_PIPELINE ready" in t
        frames[name]=[folder/f"frame-{i:03}.png" for i in range(36)]
        assert all(f.is_file() for f in frames[name])
        print("capture",name,"ok",flush=True)
    e={}
    for a,b in (("a1","a2"),("b1","b2"),("a1","b1")):
        rows=[diff(x,y) for x,y in zip(frames[a],frames[b])]
        e[a+"-"+b]=rows
        print(a,b,sum(x["exact_pixels"] for x in rows),sum(x["pixels"] for x in rows),max(x["max_rgb8"] for x in rows),statistics.mean(x["mae_rgb8"] for x in rows),flush=True)
    (out/"visual-evidence.json").write_text(json.dumps(e,indent=2))
    for inst in ("profile","measure"):
        rows=[]
        for name,vrs in (("a1",False),("b1",True),("b2",True),("a2",False)):
            flags={"PLUSD_VK_FRAMES":"361","PLUSD_FRAME_PACING":"1","PLUSD_MAX_FPS":"0","PLUSD_VK_ENCUENTRO":"1","PLUSD_UNCAPPED_EXAM":inst}
            if inst=="profile":flags["PLUSD_GPU_TIMINGS"]="1"
            t=run(inst+"-"+name,vrs,flags);assert "chosen=IMMEDIATE" in t
            if inst=="profile":
                batches=[{k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",l)} for l in re.findall(r"PlusD passes_ms ([^\r\n]+)",t)]
                assert len(batches)>=6;row={k:statistics.mean(d[k] for d in batches[2:6]) for k in batches[0]};assert row["planar"]>0
            else:
                m=re.findall(r"PlusD pacing: ([^\r\n]+)",t);assert len(m)==1
                row={k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",m[0])};assert row["samples"]==240
            rows.append({"case":name,"vrs":vrs,"metrics":row});print(inst,name,row,flush=True)
            (out/(inst+"-evidence.json")).write_text(json.dumps(rows,indent=2))
if __name__=="__main__":main(*[Path(a).resolve() for a in sys.argv[1:]])

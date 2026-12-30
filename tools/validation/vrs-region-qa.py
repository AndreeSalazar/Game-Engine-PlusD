"""Validate authored VRS tile attachment, explicit full-rate guards, and revocation."""
import csv
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
from PIL import Image,ImageChops,ImageStat

def diff(a,b):
    d=ImageChops.difference(Image.open(a).convert("RGB"),Image.open(b).convert("RGB"))
    r,g,bl=d.split();h=ImageChops.lighter(ImageChops.lighter(r,g),bl).histogram()
    return {"exact":h[0],"total":sum(h),"max":max(i for i,n in enumerate(h) if n),"mae":sum(ImageStat.Stat(d).mean)/3,"bbox":d.getbbox()}

def main(exe,source,out):
    out.mkdir();fixture=out/"Fixture";shutil.copytree(source,fixture)
    # Artist-specified mask for the half-resolution planar target 960x540:
    # central protected rectangle covers sharp shapes, exterior is candidate.
    w,h=60,34
    mask=bytes(0 if 16<=x<44 and 6<=y<31 else 5 for y in range(h) for x in range(w))
    guarded=bytes(5 if 0<x<w-1 and 0<y<h-1 and all(mask[j*w+i]==5 for j in range(y-1,y+2) for i in range(x-1,x+2)) else 0 for y in range(h) for x in range(w))
    (out/"artist-region.bin").write_bytes(mask);(out/"invalid.bin").write_bytes(mask[:-1])
    policy=Image.new("RGB",(w,h));policy.putdata([(30,180,110) if x==5 else (25,38,70) for x in guarded]);policy.resize((w*16,h*16),Image.Resampling.NEAREST).save(out/"mask.png")
    coarse=guarded.count(5);full=len(guarded)-coarse
    base={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    base.update(PLUSD_CINE_EMISSION="4",PLUSD_CINE_INDIRECT="3",PLUSD_CINE_FILTER="1",PLUSD_CINE_FILTER_DELTA="1",PLUSD_VK_ENTRADA_FIJA="1",PLUSD_COMPARAR_PASEO="1")
    def run(name,mode,flags,expect_used=True):
        env={**base,**flags}
        if mode in ("region","invalid"):
            env.update(PLUSD_VRS_PLANAR="region",PLUSD_VRS_REGION_MASK=str(out/("artist-region.bin" if mode=="region" else "invalid.bin")))
        if mode=="full":env["PLUSD_VRS_PLANAR"]="1"
        log=out/(name+".log")
        with log.open("xb") as f:r=subprocess.run([str(exe),"--project",str(fixture)],cwd=fixture,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=180)
        t=log.read_text(encoding="utf8",errors="replace")
        assert r.returncode==0 and "swapchain 1920x1080" in t and "indirect mode 3" in t,(name,t[-3000:])
        assert not any(x in t for x in ("VUID-","Validation Error","SYNC-HAZARD","CINE fallback")),(name,t[-3000:])
        if mode=="region":
            assert f"VRS_REGION mask {w}x{h} coarse={coarse} full={full} guard=1" in t and "VRS_REGION active static pipeline attachment" in t
            assert ("VRS_REGION used guarded attachment" in t)==expect_used,(name,t[-3000:])
        if mode=="invalid":assert "VRS_REGION fallback 1x1" in t and "VRS_REGION used guarded attachment" not in t
        if mode=="full":assert "VRS_PLANAR active static pipeline 2x2" in t
        return t
    cases=[("a1","off"),("b1","region"),("b2","region"),("a2","off"),("c","full"),("bad","invalid")]
    frames={}
    for name,mode in cases:
        folder=out/name;folder.mkdir()
        run("visual-"+name,mode,{"PLUSD_VK_FRAMES":"36","PLUSD_VK_VALIDATION":"1","VK_LAYER_VALIDATE_SYNC":"1","PLUSD_VK_ENCUENTRO":"1","PLUSD_VK_SECUENCIA":str(folder)})
        frames[name]=sorted(folder.glob("*.png"));assert len(frames[name])==9,(name,len(frames[name]))
        print("visual",name,"ok",flush=True)
    visual={}
    for a,b in (("a1","a2"),("b1","b2"),("a1","b1"),("a1","c"),("a1","bad")):
        rows=[diff(x,y) for x,y in zip(frames[a],frames[b])]
        visual[a+"-"+b]=rows;print(a,b,sum(r["exact"] for r in rows),sum(r["total"] for r in rows),max(r["max"] for r in rows),statistics.mean(r["mae"] for r in rows),flush=True)
    (out/"visual-evidence.json").write_text(json.dumps({"tiles":[w,h],"coarse":coarse,"full":full,"comparisons":visual},indent=2))
    # Native event harness changes light on frame 4; the mask must revoke
    # and never rearm in that session.
    for name,mode in (("event-control","off"),("event-region","region")):
        folder=out/name;folder.mkdir()
        t=run(name,mode,{"PLUSD_VK_FRAMES":"36","PLUSD_VK_VALIDATION":"1","VK_LAYER_VALIDATE_SYNC":"1","PLUSD_CINE_TEMPORAL_QA":str(folder)})
        frames[name]=sorted(folder.glob("*.png"));assert len(frames[name])==36
        if mode=="region":assert t.count("VRS_REGION revoked by scene/light/clock/camera; fallback 1x1")==1
    ev=[diff(a,b) for a,b in zip(frames["event-control"],frames["event-region"])]
    (out/"events-evidence.json").write_text(json.dumps(ev,indent=2));print("events after frame4 max",max(x["max"] for x in ev[4:]),flush=True)
    for inst in ("profile","measure"):
        rows=[]
        for name,mode in (("a1","off"),("b1","region"),("b2","region"),("a2","off")):
            flags={"PLUSD_VK_FRAMES":"361","PLUSD_FRAME_PACING":"1","PLUSD_MAX_FPS":"0","PLUSD_VK_ENCUENTRO":"1","PLUSD_UNCAPPED_EXAM":inst}
            if inst=="profile":flags["PLUSD_GPU_TIMINGS"]="1"
            t=run(inst+"-"+name,mode,flags);assert "chosen=IMMEDIATE" in t
            if inst=="profile":
                b=[{k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",l)} for l in re.findall(r"PlusD passes_ms ([^\r\n]+)",t)]
                assert len(b)>=6;row={k:statistics.mean(d[k] for d in b[2:6]) for k in b[0]};assert row["planar"]>0
            else:
                m=re.findall(r"PlusD pacing: ([^\r\n]+)",t);assert len(m)==1
                row={k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",m[0])};assert row["samples"]==240
            rows.append({"case":name,"mode":mode,"metrics":row});print(inst,name,row,flush=True)
            (out/(inst+"-evidence.json")).write_text(json.dumps(rows,indent=2))
    mem=[]
    for mode in ("off","region"):
        trace=out/("memory-"+mode+".csv")
        run("memory-"+mode,mode,{"PLUSD_VK_FRAMES":"4","PLUSD_VK_ENCUENTRO":"1","PLUSD_VK_MEMORY_TRACE":str(trace)})
        live={};totals={};peaks={};a=f=0
        with trace.open() as file:
            for row in csv.DictReader(file):
                k=(row["device"],row["memory"])
                if row["event"]=="alloc":
                    assert k not in live
                    hp=int(row["heap"]);n=int(row["bytes"]);live[k]=(hp,n);totals[hp]=totals.get(hp,0)+n;peaks[hp]=max(peaks.get(hp,0),totals[hp]);a+=1
                elif row["event"]=="free":
                    hp,n=live.pop(k);totals[hp]-=n;f+=1
        assert not live and a==f
        mem.append({"mode":mode,"peak_heap_bytes":peaks,"allocs":a,"frees":f});print(mem[-1],flush=True)
        (out/"memory-evidence.json").write_text(json.dumps(mem,indent=2))
if __name__=="__main__":main(*[Path(a).resolve() for a in sys.argv[1:]])

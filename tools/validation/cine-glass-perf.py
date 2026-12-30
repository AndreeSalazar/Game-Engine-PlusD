"""Static authored pane: same scene and renderer, A/B/B/A with separate timing."""
import csv
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys

def main(exe, fixture, out):
    out.mkdir()
    control=out/"control";shutil.copytree(fixture,control)
    pane=out/"pane";shutil.copytree(fixture,pane)
    scene=pane/"Assets"/"CineRoom.scene.json"
    data=json.loads(scene.read_text())
    data["glass_pane"]={"center":[-.3,1.28,.42],"half_size":[.73,1.02],"yaw":.55,"ior":1.52,"thickness":.18,"absorption":[.65,.12,.2]}
    scene.write_text(json.dumps(data,indent=2))
    base={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    base.update(PLUSD_CINE_EMISSION="4",PLUSD_CINE_INDIRECT="3",PLUSD_CINE_FILTER="1",PLUSD_CINE_FILTER_DELTA="1",
                PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1")
    def run(name,enabled,flags):
        root=pane if enabled else control
        with (out/(name+".log")).open("xb") as f:
            r=subprocess.run([str(exe),"--project",str(root)],cwd=root,env={**base,**flags},stdout=f,stderr=subprocess.STDOUT,timeout=180)
        t=(out/(name+".log")).read_text(encoding="utf8",errors="replace")
        assert r.returncode==0 and "swapchain 1920x1080" in t and "indirect mode 3" in t,(name,t[-3000:])
        assert ("GLASS_PANE ready" in t)==enabled and ("GLASS_PANE authored" in t)==enabled
        assert not any(x in t for x in ("VUID-","Validation Error","SYNC-HAZARD","CINE fallback"))
        return t
    for enabled in (False,True):
        name="pane" if enabled else "control"
        run("visual-"+name,enabled,{"PLUSD_VK_VALIDATION":"1","VK_LAYER_VALIDATE_SYNC":"1","PLUSD_VK_FRAMES":"12","PLUSD_VK_CAPTURA_PNG":str(out/(name+".png"))})
    for inst in ("measure","profile"):
        rows=[]
        for name,enabled in (("a1",False),("b1",True),("b2",True),("a2",False)):
            flags={"PLUSD_VK_FRAMES":"361","PLUSD_FRAME_PACING":"1","PLUSD_MAX_FPS":"0","PLUSD_UNCAPPED_EXAM":inst}
            if inst=="profile":flags["PLUSD_GPU_TIMINGS"]="1"
            t=run(inst+"-"+name,enabled,flags);assert "chosen=IMMEDIATE" in t
            if inst=="measure":
                m=re.findall(r"PlusD pacing: ([^\r\n]+)",t);assert len(m)==1
                row={k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",m[0])};assert row["samples"]==240
            else:
                b=[{k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",l)} for l in re.findall(r"PlusD passes_ms ([^\r\n]+)",t)];assert len(b)>=6
                row={k:statistics.mean(d[k] for d in b[2:6]) for k in b[0]}
            rows.append({"case":name,"glass":enabled,"metrics":row});print(inst,name,row,flush=True)
            (out/(inst+"-evidence.json")).write_text(json.dumps(rows,indent=2))
    mem=[]
    for enabled in (False,True):
        name="pane" if enabled else "control";trace=out/("memory-"+name+".csv")
        run("memory-"+name,enabled,{"PLUSD_VK_FRAMES":"4","PLUSD_VK_MEMORY_TRACE":str(trace)})
        live={};total={};peaks={};a=f=0
        with trace.open() as file:
            for row in csv.DictReader(file):
                k=(row["device"],row["memory"])
                if row["event"]=="alloc":
                    assert k not in live
                    heap=int(row["heap"]);size=int(row["bytes"]);live[k]=(heap,size);total[heap]=total.get(heap,0)+size;peaks[heap]=max(peaks.get(heap,0),total[heap]);a+=1
                elif row["event"]=="free":
                    h,n=live.pop(k);total[h]-=n;f+=1
        assert not live and a==f
        mem.append({"glass":enabled,"allocs":a,"frees":f,"peak_heap_bytes":peaks})
        (out/"memory-evidence.json").write_text(json.dumps(mem,indent=2));print(mem[-1],flush=True)
if __name__=="__main__":
    main(*[Path(a).resolve() for a in sys.argv[1:]])

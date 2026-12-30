"""N05 static AABB reduction on real Vulkan cohort. Reject any movement/visual regression."""
import json,os,re,statistics,subprocess,sys
from pathlib import Path
from PIL import Image,ImageChops
root=Path(sys.argv[1]);exe=Path(sys.argv[2]);out=Path(sys.argv[3]);out.mkdir(exist_ok=False)
fixture=root/"No incluye/Loading-05/Cohort/QA-Loading-Corridor"
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",PLUSD_VK_FRAMES="360",PLUSD_LOADING_REPLAY="1",
PLUSD_LOADING_AUDIT="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_GPU_STAGE="1",PLUSD_LOADING_GPU_BURST="1",PLUSD_CPU_PACK="reuse-nasm",
PLUSD_ASH_DECODE="block-nasm",PLUSD_CPU_BOUNDS_AUDIT="1")
expected={"legacy":"Legacy","rust":"Rust","nasm":"Nasm"}
def run(mode,log,extra):
    env=base.copy();env.update(extra);env["PLUSD_CPU_BOUNDS"]=mode
    with log.open("wb") as f:subprocess.run([str(exe),"--project",str(fixture),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=90)
    t=log.read_text(encoding="utf8",errors="replace");assert "360 frames presentados" in t
    bounds=[(m,int(v),int(i),int(ns))for m,v,i,ns in re.findall(r"C07_CPU_BOUNDS mode=(\w+) vertices=(\d+) indices=(\d+) elapsed_ns=(\d+)",t)]
    selected=[ns for m,v,i,ns in bounds if v==32400 and m==expected[mode]]
    positions=re.findall(r"C07_STREAM id=(\d+) hit=\w+ prepare_us=\d+ upload_us=\d+ pos_x=([-\d.]+) pos_z=([-\d.]+)",t)
    assert len(selected)==24 and len(positions)==24,(mode,len(selected),len(positions),bounds)
    pacing=re.findall(r"PlusD pacing: ([^\n]+)",t)
    row={"mode":mode,"bounds_ns":selected,"median_us":statistics.median(selected)/1000,"sum_us":sum(selected)/1000,"positions":positions,"pacing":pacing[-1] if pacing else None}
    return row
rows=[]
for i,mode in enumerate(["legacy","rust","nasm","nasm","rust","legacy"],1):
    row=run(mode,out/f"{i}-{mode}.log",{"PLUSD_FRAME_PACING":"1"});rows.append(row);print({k:v for k,v in row.items()if k not in ("bounds_ns","positions")},flush=True)
    (out/"runs.json").write_text(json.dumps(rows,indent=2))
assert all(r["positions"]==rows[0]["positions"] for r in rows)
summary={m:statistics.median([x["median_us"] for x in rows if x["mode"]==m])for m in expected}
print("median",summary,flush=True)
images={}
for label,mode in [("A","legacy"),("B","nasm"),("A2","legacy")]:
    p=out/f"capture-{label}.png";r=run(mode,out/f"capture-{label}.log",{"PLUSD_VK_CAPTURA_PNG":str(p.resolve())})
    assert r["positions"]==rows[0]["positions"];images[label]=Image.open(p).convert("RGB")
diffs={k:ImageChops.difference(images["A"],im).getextrema() for k,im in images.items()}
result={"median_us":summary,"RGB8":diffs}
(out/"summary.json").write_text(json.dumps(result,indent=2));print(result,flush=True)
assert max(h for ranges in diffs.values() for l,h in ranges)<=1
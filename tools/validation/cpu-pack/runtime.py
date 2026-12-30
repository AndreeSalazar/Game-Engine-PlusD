"""Actual Vulkan CPU-pack timing; fixed route and identical source meshes."""
import json,os,re,statistics,subprocess,sys
from pathlib import Path
from PIL import Image,ImageChops
root=Path(sys.argv[1]);exe=Path(sys.argv[2]);fixture=Path(sys.argv[3]);out=Path(sys.argv[4]);out.mkdir(exist_ok=False)
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",PLUSD_VK_FRAMES="360",
            PLUSD_LOADING_REPLAY="1",PLUSD_LOADING_AUDIT="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_GPU_STAGE="1",PLUSD_LOADING_GPU_BURST="1",PLUSD_CPU_PACK_AUDIT="1")
expected={"rust":"Rust","nasm":"Nasm","reuse-rust":"ReuseRust","reuse-nasm":"ReuseNasm"}
rows=[]
def execute(mode,log,extra):
    e=base.copy();e.update(extra);e["PLUSD_CPU_PACK"]=mode
    with log.open("wb") as f:
        subprocess.run([str(exe),"--project",str(fixture),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=e,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=90)
    return log.read_text(encoding="utf8",errors="replace")
modes=list(expected)*1+list(reversed(expected))
for i,mode in enumerate(modes,1):
    t=execute(mode,out/f"{i}-{mode}.log",{"PLUSD_FRAME_PACING":"1"})
    allpacks=[(k,int(n),u=="true",int(ns))for k,n,u,ns in re.findall(r"C07_CPU_PACK mode=(\w+) vertices=(\d+) uv=(true|false) elapsed_ns=(\d+)",t)]
    pack=[ns for k,n,u,ns in allpacks if n==32400 and u]
    positions=re.findall(r"C07_STREAM id=(\d+) hit=\w+ prepare_us=\d+ upload_us=\d+ pos_x=([-\d.]+) pos_z=([-\d.]+)",t)
    assert len(pack)==24 and all(k==expected[mode] for k,n,u,ns in allpacks) and len(positions)==24,(mode,allpacks,positions)
    assert "360 frames presentados" in t
    pacing=re.findall(r"PlusD pacing: ([^\n]+)",t)
    row={"mode":mode,"actual_mode":expected[mode],"pack_samples_ns":pack,"pack_median_us":statistics.median(pack)/1000,
         "pack_sum_us":sum(pack)/1000,"positions":positions,"pacing":pacing[-1]}
    rows.append(row);print(json.dumps({k:v for k,v in row.items() if k not in ("pack_samples_ns","positions")}),flush=True)
    (out/"results.json").write_text(json.dumps(rows,indent=2))
assert all(row["positions"]==rows[0]["positions"] for row in rows)
summary={m:statistics.median([r["pack_median_us"] for r in rows if r["mode"]==m])for m in expected}
print("median of repeats",summary,flush=True)
# Validate rendered output separately from timings on clear scene. A/A establishes control.
best=min(summary,key=summary.get)
captures={}
for label,mode in [("A","rust"),("B",best),("N","nasm"),("A2","rust")]:
    p=out/f"capture-{label}.png"
    execute(mode,out/f"capture-{label}.log",{"PLUSD_VK_CAPTURA_PNG":str(p.resolve())})
    captures[label]=Image.open(p).convert("RGB")
diffs={}
for label,img in captures.items():
    d=ImageChops.difference(captures["A"],img);diffs[label]=d.getextrema()
result={"median_us":summary,"best":best,"pixel_max":diffs,"max_rgb8":max(h for ranges in diffs.values() for l,h in ranges)}
(out/"summary.json").write_text(json.dumps(result,indent=2));print(result,flush=True)
assert result["max_rgb8"]<=1
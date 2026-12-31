"""E02/L08 geometry worker A/B/B/A on an existing isolated corridor fixture."""
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

root,exe,fixture,out=(Path(p).resolve() for p in sys.argv[1:5])
physical=int(sys.argv[5])
if not 1 <= physical <= 128:
    raise ValueError("explicit homogeneous physical cores")
out.mkdir(exist_ok=False)
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def inputs():
    data=[("binary",digest(exe))]
    data.extend((str(p.relative_to(fixture)),digest(p)) for p in sorted(fixture.rglob("*")) if p.is_file())
    return hashlib.sha256(json.dumps(data).encode()).hexdigest()
before=inputs()
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",
            PLUSD_LOADING_REPLAY="1",PLUSD_LOADING_AUDIT="1",PLUSD_VK_FRAMES="360",
            PLUSD_FRAME_PACING="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_GPU_STAGE="1",
            PLUSD_LOADING_GPU_BURST="1")
rows=[]
reference=None
modes=("C",) if "--default-only" in sys.argv[6:] else ("A","B","B","A")
for i,mode in enumerate(modes,1):
    # No overlap with other editing/playing processes, never terminate them.
    busy=subprocess.run(["powershell","-NoProfile","-Command",
        "if (Get-Process PlusD*,blender,cargo,rustc -ErrorAction SilentlyContinue) { exit 1 } else { exit 0 }"],
        capture_output=True,timeout=15)
    if busy.returncode!=0:
        raise RuntimeError("another engine/build process active")
    env=base.copy()
    if mode=="A":
        env["PLUSD_LOADING_WORKERS"]="2"
    else:
        env.update(PLUSD_LOADING_MASTER="1",PLUSD_LOADING_MASTER_PHYSICAL=str(physical))
        if mode=="B":
            env["PLUSD_LOADING_WORKERS"]="4"
    log=out/f"{i}-{mode}.log"
    with log.open("wb") as f:
        subprocess.run([str(exe),"--project",str(fixture),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=90)
    t=log.read_text(encoding="utf8",errors="replace")
    streams=[dict(id=int(i),hit=h=="true",prepare_us=int(p),upload_us=int(u),x=float(x),z=float(z)) for i,h,p,u,x,z in re.findall(r"C07_STREAM id=(\d+) hit=(true|false) prepare_us=(\d+) upload_us=(\d+) pos_x=([-\d.]+) pos_z=([-\d.]+)",t)]
    burst=[s for s in streams if s["id"]==4 or s["id"]>=10]
    positions=[(s["id"],s["x"],s["z"]) for s in streams]
    if reference is None:
        reference=positions
    assert len(burst)==19 and len(streams)==24 and positions==reference,(mode,streams)
    pacing=re.findall(r"PlusD pacing: ([^\n]+)",t)
    budget=re.findall(r"C07_LOADING_BUDGET peak_estimated_bytes=(\d+) limit_bytes=(\d+)",t)
    gpu_peak=re.findall(r"C07_GPU_BUDGET peak_payload_bytes=(\d+)",t)
    master=re.findall(r"C07_MASTER_CPU [^\n]+",t)
    assert pacing and budget and gpu_peak and "360 frames presentados" in t
    assert (len(master)==1)==(mode in ("B","C"))
    if mode in ("B","C"):
        expected=4 if mode=="B" else 2
        assert f"optional_workers={expected}" in master[0] and "live_memory=false" in master[0],master
    assert int(budget[-1][0])<=int(budget[-1][1]) and int(gpu_peak[-1])<=64*1024*1024
    assert "C07_GPU_STAGE_DISABLED" not in t
    assert inputs()==before,"input changed"
    row={"run":i,"mode":mode,"master":master,"cpu_peak_estimate":int(budget[-1][0]),
         "gpu_peak_payload":int(gpu_peak[-1]),"hits":sum(s["hit"] for s in burst),
         "burst_prepare_us":sum(s["prepare_us"] for s in burst),"burst_upload_us":sum(s["upload_us"] for s in burst),
         "requests":t.count("PlusD loading request "),"pacing":pacing[-1],"streams":streams}
    rows.append(row)
    (out/"results.json").write_text(json.dumps({"inputs_sha256":before,"runs":rows},indent=2))
    print(json.dumps({k:v for k,v in row.items() if k!="streams"}),flush=True)

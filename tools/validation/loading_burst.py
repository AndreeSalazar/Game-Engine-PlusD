"""EXTREME LOAD pilot: 19 coincident geometry residency deadlines.
Isolated fixtures only; no fake VRAM allocation and no global cache manipulation.
"""
import json,os,re,shutil,struct,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]);exe=Path(sys.argv[2]);source=Path(sys.argv[3]);out=Path(sys.argv[4])
out.mkdir(exist_ok=False);fixture=out/"QA-Loading-Corridor";shutil.copytree(source,fixture)
scene=fixture/"Assets/Sector.scene.json";j=json.loads(scene.read_text())
# Stack separate vertical panels, all at z=-51 (same distance deadline, no overlapping surfaces).
original=(scene.parent/"loading-04.ashmesh").read_bytes()
nv,ni=struct.unpack_from("<II",original,4)
for i in range(10,28):
    data=bytearray(original)
    for k in range(nv):
        pos=12+k*48+4
        y=struct.unpack_from("<f",data,pos)[0]
        struct.pack_into("<f",data,pos,y+4.5*(i-9))
    name=f"loading-{i:02}.ashmesh";(scene.parent/name).write_bytes(data)
    j["layers"].append({"file":name,"material":438,"bounds":[-3,-51,3,-51]})
scene.write_text(json.dumps(j))
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",
            PLUSD_LOADING_REPLAY="1",PLUSD_LOADING_AUDIT="1",PLUSD_VK_FRAMES="360",PLUSD_FRAME_PACING="1")
rows=[]
modes=("gpu","adaptive","adaptive","gpu") if "--adaptive" in sys.argv[5:] else ("sync","cpu","gpu")
for run,mode in enumerate(modes,1):
    env=base.copy()
    if mode!="sync":env.update(PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_WORKERS="2")
    if mode in ("gpu","adaptive"):env["PLUSD_LOADING_GPU_STAGE"]="1"
    if mode=="adaptive":env["PLUSD_LOADING_GPU_BURST"]="1"
    log=out/f"{run}-{mode}.log"
    with log.open("wb") as f:
        subprocess.run([str(exe),"--project",str(fixture),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=90)
    t=log.read_text(encoding="utf8",errors="replace")
    streams=[dict(id=int(i),hit=h=="true",prepare_us=int(p),upload_us=int(u),x=float(x),z=float(z)) for i,h,p,u,x,z in re.findall(r"C07_STREAM id=(\d+) hit=(true|false) prepare_us=(\d+) upload_us=(\d+) pos_x=([-\d.]+) pos_z=([-\d.]+)",t)]
    burst=[s for s in streams if s["id"]==4 or s["id"]>=10]
    assert len(burst)==19 and len(streams)==24 and len({s["z"] for s in burst})==1,(mode,streams)
    pacing=re.findall(r"PlusD pacing: ([^\n]+)",t)
    assert pacing and "360 frames presentados" in t
    gpu_peak=re.findall(r"C07_GPU_BUDGET peak_payload_bytes=(\d+)",t)
    row={"mode":mode,"gpu_peak_payload_bytes":int(gpu_peak[-1]) if gpu_peak else 0,"streams":streams,"burst_hits":sum(s["hit"] for s in burst),"burst_prepare_us":sum(s["prepare_us"] for s in burst),"burst_upload_us":sum(s["upload_us"] for s in burst),
         "gpu_stage":t.count("C07_GPU_STAGE id="),"gpu_activate":t.count("C07_GPU_ACTIVATE id="),"pacing":pacing[-1]}
    print(json.dumps({k:v for k,v in row.items() if k!="streams"}),flush=True)
    rows.append(row);(out/"results.json").write_text(json.dumps(rows,indent=2))
assert all([(s["id"],s["x"],s["z"]) for s in r["streams"]]==[(s["id"],s["x"],s["z"]) for s in rows[0]["streams"]] for r in rows)
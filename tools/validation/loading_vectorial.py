"""Vectorial Loader A/B: isolated rear/front priority fixture and unchanged corridor deadlines."""
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

root,exe,source,out=(Path(p).resolve() for p in sys.argv[1:5])
out.mkdir(exist_ok=False)
fixture=out/"QA-Loading-Vectorial"
shutil.copytree(source,fixture)
scene=fixture/"Assets/Sector.scene.json"
data=json.loads(scene.read_text(encoding="utf8"))
# Keep only four independently authored ASH2 panels. Move actual geometry
# and AABBs together: two nearer rear panels and two farther front panels.
layers=[]
for i,z in enumerate([118.,120.,-105.,-107.]):
    file=scene.parent/f"loading-{i:02}.ashmesh"
    mesh=bytearray(file.read_bytes())
    assert mesh[:4]==b"ASH2"
    nv,ni=struct.unpack_from("<II",mesh,4)
    for n in range(nv):
        struct.pack_into("<f",mesh,12+n*48+8,z)
    file.write_bytes(mesh)
    layers.append({"file":file.name,"material":438,"bounds":[-3,z,3,z]})
data["layers"]=layers
scene.write_text(json.dumps(data),encoding="utf8")
# The original QA name intentionally remains: fixed replay stands still until frame 120.
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",
    PLUSD_LOADING_REPLAY="1",PLUSD_LOADING_AUDIT="1",PLUSD_STREAM_ASYNC="1",
    PLUSD_LOADING_WORKERS="2",PLUSD_LOADING_MASTER="1",PLUSD_LOADING_MASTER_PHYSICAL="6",
    PLUSD_LOADING_GPU_STAGE="1",PLUSD_LOADING_GPU_BURST="1")
rows=[]
def sha(path):
    data=[(str(p.relative_to(path)),hashlib.sha256(p.read_bytes()).hexdigest()) for p in sorted(path.rglob("*")) if p.is_file()]
    return hashlib.sha256(json.dumps(data).encode()).hexdigest()
binary_hash=hashlib.sha256(exe.read_bytes()).hexdigest()
for case,path,frames in [("front-rear",fixture,120),("burst",source,360)]:
    before=sha(path)
    reference=None
    for mode in ("A","B"):
        busy=subprocess.run(["powershell","-NoProfile","-Command","if (Get-Process PlusD*,blender,cargo,rustc -ErrorAction SilentlyContinue) {exit 1} else {exit 0}"],capture_output=True,timeout=15)
        if busy.returncode:raise RuntimeError("another play/build process active")
        env=base.copy();env["PLUSD_VK_FRAMES"]=str(frames)
        if frames>=122:env["PLUSD_FRAME_PACING"]="1"
        if mode=="B":env["PLUSD_LOADING_VECTORIAL"]="1"
        log=out/f"{case}-{mode}.log"
        with log.open("wb") as f:
            subprocess.run([str(exe),"--project",str(path),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=90)
        t=log.read_text(encoding="utf8",errors="replace")
        assert f"{frames} frames presentados" in t and sha(path)==before
        assert hashlib.sha256(exe.read_bytes()).hexdigest()==binary_hash
        requests=[int(i) for i in re.findall(r"PlusD loading request (\d+),",t)]
        streams=[dict(id=int(i),hit=h=="true",prepare=int(p),upload=int(u),x=float(x),z=float(z)) for i,h,p,u,x,z in re.findall(r"C07_STREAM id=(\d+) hit=(true|false) prepare_us=(\d+) upload_us=(\d+) pos_x=([-\d.]+) pos_z=([-\d.]+)",t)]
        budget=re.findall(r"C07_LOADING_BUDGET peak_estimated_bytes=(\d+) limit_bytes=(\d+)",t)
        assert budget and int(budget[-1][0])<=int(budget[-1][1])
        priority=re.findall(r"C07_LV_LOADING id=(\d+) priority=(\w+)",t)
        sums=re.findall(r"C07_LV_LOADING_SUMMARY ranked_observations=(\d+) deferred_observations=(\d+)",t)
        if mode=="B":assert sums and int(sums[-1][0])>0
        if case=="front-rear":
            assert not streams,(mode,streams)
            if mode=="A":assert set(requests)=={0,1,2,3} and requests[0] in (0,1),requests
            else:assert set(requests)=={2,3} and int(sums[-1][1])>0,(requests,sums)
        else:
            burst=[s for s in streams if s["id"]==4 or s["id"]>=10]
            assert len(streams)==24 and len(burst)==19,(mode,streams)
            assert all(s["hit"] and s["prepare"]==0 and s["upload"]==0 for s in burst),(mode,burst)
            positions=[(s["id"],s["x"],s["z"]) for s in streams]
            if reference is None:reference=positions
            else:assert positions==reference
        row={"case":case,"mode":mode,"requests":requests,"priority":priority,"view_observations":sums,"cpu_peak_reservation":int(budget[-1][0]),"streams":streams,
            "pacing":re.findall(r"PlusD pacing: ([^\n]+)",t)}
        rows.append(row)
        (out/"results.json").write_text(json.dumps({"binary_sha256":binary_hash,"runs":rows},indent=2))
        print(json.dumps({k:v for k,v in row.items() if k!="streams"}),flush=True)

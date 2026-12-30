"""C07-L02 controlled real Vulkan corridor. Does not touch the original project."""
import ctypes, ctypes.wintypes as wt, hashlib, json, os, re, shutil, struct, subprocess, sys, time
from pathlib import Path

root=Path(sys.argv[1]).resolve()
exe=Path(sys.argv[2]).resolve()
out=Path(sys.argv[3]).resolve()
out.mkdir(exist_ok=False)
fixture=out/"QA-Loading-Corridor"
source=root/"No incluye/H5-C06-09/QA-Encuentro-02"
shutil.copytree(source,fixture)
settings=fixture/"ProjectSettings/Project.json"
project=json.loads(settings.read_text(encoding="utf8"))
project.pop("combat",None)
project.update(name="QA-Loading-Corridor",surface_quality="standard")
settings.write_text(json.dumps(project),encoding="utf8")
scene=fixture/"Assets/Sector.scene.json"
data=json.loads(scene.read_text(encoding="utf8"))
data.update(shape=[33,33],heights=[0]*1089,step=[6,6],obstacles=[],outbreak=None,
            irradiance_probes=[],irradiance_occluders=[],actor_position=[0,0,12])
data["layers"]=[]
# 10 separate authored meshes, actual bounds, planar tessellated panels.
# Four slightly nearer speculative panels behind the actor fill the four staging slots.
zs=[79.0,79.1,79.2,79.3,-51.,-52.5,-54.,-55.5,-57.,-58.5]
n=180
for i,z in enumerate(zs):
    name=f"loading-{i:02}.ashmesh"
    with (scene.parent/name).open("wb") as f:
        f.write(struct.pack("<4sII",b"ASH2",n*n,6*(n-1)**2))
        for y in range(n):
            for x in range(n):
                f.write(struct.pack("<12f",-3+6*x/(n-1),.2+4*y/(n-1),z,0,0,1,.15+.04*i,.35,.5,.65,.0,.04))
        for y in range(n-1):
            for x in range(n-1):
                a=y*n+x;b=a+n
                f.write(struct.pack("<6I",a,a+1,b,a+1,b+1,b))
    data["layers"].append({"file":name,"material":438,"bounds":[-3,z,3,z]})
scene.write_text(json.dumps(data),encoding="utf8")
def manifest():
    return hashlib.sha256(json.dumps([(str(p.relative_to(fixture)),hashlib.sha256(p.read_bytes()).hexdigest()) for p in sorted(fixture.rglob("*")) if p.is_file()]).encode()).hexdigest()
before=manifest()
class PMC(ctypes.Structure):
    _fields_=[("cb",wt.DWORD),("faults",wt.DWORD)]+[(x,ctypes.c_size_t) for x in ("peak_working","working","peak_paged","paged","peak_nonpaged","nonpaged","pagefile","peak_pagefile","private_bytes")]
ps=ctypes.WinDLL("psapi",use_last_error=True)
ps.GetProcessMemoryInfo.argtypes=[wt.HANDLE,ctypes.POINTER(PMC),wt.DWORD]
ps.GetProcessMemoryInfo.restype=wt.BOOL
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",
            PLUSD_FRAME_PACING="1",PLUSD_LOADING_REPLAY="1",PLUSD_LOADING_AUDIT="1",
            PLUSD_LOAD_AUDIT="1",PLUSD_VK_FRAMES="360")
gpu_compare="--gpu-stage" in sys.argv[4:]
results=[]
for run,mode in enumerate(("A","B","B","A"),1):
    env=base.copy()
    if gpu_compare or mode=="B":env.update(PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_WORKERS="2")
    if gpu_compare and mode=="B":env.update(PLUSD_LOADING_GPU_STAGE="1")
    log=out/f"{run}-{mode}.log"
    start=time.perf_counter()
    peak=0
    with log.open("wb") as f:
        proc=subprocess.Popen([str(exe),"--project",str(fixture),"--resolution","1280x720","--surface-quality","standard"],env=env,cwd=root,stdout=f,stderr=subprocess.STDOUT)
        try:
            while proc.poll() is None:
                m=PMC();m.cb=ctypes.sizeof(m)
                if ps.GetProcessMemoryInfo(wt.HANDLE(int(proc._handle)),ctypes.byref(m),m.cb):
                    peak=max(peak,m.peak_working)
                if time.perf_counter()-start>90:raise RuntimeError("bounded timeout")
                time.sleep(.1)
        finally:
            if proc.poll() is None:proc.terminate();proc.wait(timeout=10)
    logtext=log.read_text(encoding="utf8",errors="replace")
    streams=[dict(id=int(i),hit=h=="true",prepare_us=int(p),upload_us=int(u),x=float(x),z=float(z)) for i,h,p,u,x,z in re.findall(r"C07_STREAM id=(\d+) hit=(true|false) prepare_us=(\d+) upload_us=(\d+) pos_x=([-\d.]+) pos_z=([-\d.]+)",logtext)]
    pacing=re.findall(r"PlusD pacing: ([^\n]+)",logtext)
    assert proc.returncode==0 and "360 frames presentados" in logtext and pacing and streams,(mode,logtext[-3000:])
    budget=re.findall(r"C07_LOADING_BUDGET peak_estimated_bytes=(\d+) limit_bytes=(\d+)",logtext)
    if mode=="B" and budget:
        assert int(budget[-1][0]) <= int(budget[-1][1])
    staged=re.findall(r"C07_GPU_STAGE id=(\d+) upload_us=(\d+) pos_x=([-\d.]+) pos_z=([-\d.]+)",logtext)
    active=re.findall(r"C07_GPU_ACTIVATE id=(\d+) activate_us=(\d+) pos_x=([-\d.]+) pos_z=([-\d.]+)",logtext)
    gpu_budget=re.findall(r"C07_GPU_BUDGET peak_payload_bytes=(\d+)",logtext)
    row={"gpu_staged":staged,"gpu_activated":active,"gpu_peak_payload_bytes":int(gpu_budget[-1]) if gpu_budget else None,"peak_staging_estimate_bytes":int(budget[-1][0]) if budget else None,"run":run,"mode":mode,"peak_working_set_bytes":peak,"elapsed_s":time.perf_counter()-start,
         "streams":streams,"pacing":pacing[-1],"reprioritized":logtext.count("PlusD loading reprioritize"),
         "requests":logtext.count("PlusD loading request"),"ready":logtext.count("PlusD loading ready")}
    print(json.dumps(row),flush=True);results.append(row)
    (out/"results.json").write_text(json.dumps({"manifest_before":before,"manifest_after":manifest(),"runs":results},indent=2))
assert before==manifest()
reference=[(s["id"],s["x"],s["z"]) for s in results[0]["streams"]]
assert [x[0] for x in reference]==list(range(4,10))
assert all([(s["id"],s["x"],s["z"]) for s in row["streams"]]==reference for row in results)
assert all(all(s["hit"] for s in row["streams"]) for row in results if row["mode"]=="B")
if gpu_compare:
    assert all(row["gpu_activated"] for row in results if row["mode"]=="B")
    # Capture only separately from timings, match decoded pixels.
    from PIL import Image,ImageChops
    paths=[]
    for mode in ("A","B"):
        env=base.copy()
        env.pop("PLUSD_FRAME_PACING",None)
        env.update(PLUSD_STREAM_ASYNC="1", PLUSD_LOADING_WORKERS="2")
        if mode=="B":env.update(PLUSD_LOADING_GPU_STAGE="1")
        path=out/f"capture-{mode}.png";paths.append(path)
        env["PLUSD_VK_CAPTURA_PNG"]=str(path)
        with (out/f"capture-{mode}.log").open("wb") as f:
            subprocess.run([str(exe),"--project",str(fixture),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=90)
    a,b=(Image.open(p).convert("RGB") for p in paths)
    diff=ImageChops.difference(a,b)
    metrics={"same_dimensions":a.size==b.size,"extrema":diff.getextrema(),"identical_rgb":diff.getbbox() is None}
    print("capture comparison",metrics,flush=True)
    (out/"image-comparison.json").write_text(json.dumps(metrics,indent=2))
    # Animated weather is not a deterministic oracle. Run loading_visibility.py for the controlled A/A and A/B visual gate.
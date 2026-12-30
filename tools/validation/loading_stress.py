"""L07 bounded reversal, reentry, actual Vulkan budget and forced lower cap."""
import csv,json,os,re,shutil,struct,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]);exe=Path(sys.argv[2]);source=Path(sys.argv[3]);out=Path(sys.argv[4])
out.mkdir(exist_ok=False); fixture=out/"QA-Loading-Corridor";shutil.copytree(source,fixture)
project=fixture/"ProjectSettings/Project.json";p=json.loads(project.read_text());p["controller"]["walk_speed"]=6.0;project.write_text(json.dumps(p))
scene=fixture/"Assets/Sector.scene.json"; j=json.loads(scene.read_text())
# Two large panels that enter predicted range, but the actor reverses before crossing.
for i,z in [(10,-80.0),(11,-84.0)]:
    data=bytearray((scene.parent/"loading-04.ashmesh").read_bytes())
    nv,ni=struct.unpack_from("<II",data,4)
    for k in range(nv):struct.pack_into("<f",data,12+k*48+8,z)
    name=f"loading-{i:02}.ashmesh";(scene.parent/name).write_bytes(data)
    j["layers"].append({"file":name,"material":438,"bounds":[-3,z,3,z]})
j["daylight"]["weather"]="clear";j["daylight"]["cloud_cover"]=0
scene.write_text(json.dumps(j))
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",
PLUSD_LOADING_REPLAY="stress",PLUSD_LOADING_AUDIT="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_WORKERS="2",
PLUSD_LOADING_GPU_STAGE="1",PLUSD_VK_FRAMES="1300")
rows=[]
for mode in ("normal","cap0"):
    env=base.copy()
    if mode=="cap0":env["PLUSD_LOADING_GPU_CAP_MIB"]="0"
    env["PLUSD_VK_BUDGET_TRACE"]=str((out/f"{mode}-budget.csv").resolve())
    env["PLUSD_VK_FENCE_TRACE"]=str((out/f"{mode}-fence.csv").resolve())
    log=out/f"{mode}.log"; start=time.perf_counter()
    with log.open("wb") as f:
        subprocess.run([str(exe),"--project",str(fixture),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=120)
    t=log.read_text(encoding="utf8",errors="replace")
    streams=[(int(i),h=="true",float(x),float(z)) for i,h,x,z in re.findall(r"C07_STREAM id=(\d+) hit=(true|false) prepare_us=\d+ upload_us=\d+ pos_x=([-\d.]+) pos_z=([-\d.]+)",t)]
    revokes=[int(i) for i in re.findall(r"C07_GPU_REVOKE id=(\d+)",t)]
    stages=[int(i) for i in re.findall(r"C07_GPU_STAGE id=(\d+)",t)]
    active=[int(i) for i in re.findall(r"C07_GPU_ACTIVATE id=(\d+)",t)]
    admits=re.findall(r"C07_GPU_ADMIT id=(\d+) required=(\d+) allowance=(\d+) headroom=Some\((\d+)\)",t)
    denied=t.count("C07_GPU_DENY")
    budget=list(csv.DictReader((out/f"{mode}-budget.csv").open()))
    assert budget and all(int(r["budget"])<=int(r["size"]) for r in budget)
    assert "1300 frames presentados" in t and streams
    assert len([s for s in streams if s[0]==9])>=2,streams
    assert all(int(n)<=int(a) for _,n,a,_ in admits)
    assert len(stages)==len(admits),(stages,admits)
    fences=list(csv.DictReader((out/f"{mode}-fence.csv").open()))
    pending={};retired=0
    for event in fences:
        kind=event["event"];key=(event["device"],event["sync"],event["mesh"])
        if kind=="defer":
            assert key not in pending
            pending[key]=int(event["epoch"])
        if kind=="release":
            assert key in pending and int(event["completed"])>=pending.pop(key)
            retired+=1
        if kind=="immediate":
            assert int(event["completed"])>=int(event["epoch"])
            retired+=1
    assert not pending and retired>0,(pending,retired)
    row={"retired_after_fence":retired,"fence_events":len(fences),"mode":mode,"wall_s":time.perf_counter()-start,"streams":streams,
         "stages":stages,"activated":active,"revoked":revokes,"denied":denied,
         "budget_rows":len(budget),"max_usage_per_heap":{h:max(int(r["usage"]) for r in budget if r["heap"]==h) for h in {r["heap"] for r in budget}},
         "min_headroom_at_admission":min([int(h) for _,_,_,h in admits],default=None),
         "budget_excess_samples":sum(int(r["usage"])>int(r["budget"]) for r in budget),
         "fence_trace_bytes":(out/f"{mode}-fence.csv").stat().st_size}
    rows.append(row);print(json.dumps(row),flush=True)
    (out/"results.json").write_text(json.dumps(rows,indent=2))
assert [(i,x,z) for i,h,x,z in rows[0]["streams"]]==[(i,x,z) for i,h,x,z in rows[1]["streams"]]
assert rows[0]["stages"] and rows[0]["revoked"] and rows[1]["denied"] and not rows[1]["stages"]
"""Bounded one-process LVC soak. No game project is edited or restarted.
Windows process RAM is separate from Vulkan heap usage and GPU-wide VRAM.
A stop.request file ends only this child and records an interrupted exam.
"""
import argparse,csv,ctypes,ctypes.wintypes as wt,hashlib,json,math,os,pathlib,re,shutil,statistics,subprocess,time
def memory_metrics(p):
    class Counters(ctypes.Structure):
        _fields_=[("cb",wt.DWORD),("PageFaultCount",wt.DWORD)]+[(k,ctypes.c_size_t) for k in
          ("PeakWorkingSetSize","WorkingSetSize","QuotaPeakPagedPoolUsage","QuotaPagedPoolUsage","QuotaPeakNonPagedPoolUsage","QuotaNonPagedPoolUsage","PagefileUsage","PeakPagefileUsage","PrivateUsage")]
    ps=ctypes.WinDLL("psapi",use_last_error=True)
    ps.GetProcessMemoryInfo.argtypes=[wt.HANDLE,ctypes.POINTER(Counters),wt.DWORD];ps.GetProcessMemoryInfo.restype=wt.BOOL
    k=ctypes.WinDLL("kernel32",use_last_error=True)
    k.GetProcessHandleCount.argtypes=[wt.HANDLE,ctypes.POINTER(wt.DWORD)];k.GetProcessHandleCount.restype=wt.BOOL
    k.GetProcessTimes.argtypes=[wt.HANDLE]+[ctypes.POINTER(wt.FILETIME)]*4;k.GetProcessTimes.restype=wt.BOOL
    handle=wt.HANDLE(int(p._handle));c=Counters();c.cb=ctypes.sizeof(c)
    if not ps.GetProcessMemoryInfo(handle,ctypes.byref(c),c.cb):return None
    h=wt.DWORD();files=[wt.FILETIME() for _ in range(4)]
    hc=h.value if k.GetProcessHandleCount(handle,ctypes.byref(h)) else None
    hc=h.value if hc is not None else None
    cpu=None
    if k.GetProcessTimes(handle,*[ctypes.byref(f) for f in files]):
        cpu=sum((f.dwHighDateTime<<32)+f.dwLowDateTime for f in files[2:])/1e7
    return {"working_set":int(c.WorkingSetSize),"private_bytes":int(c.PrivateUsage),"peak_working_set":int(c.PeakWorkingSetSize),"handles":hc,"cpu_seconds":cpu}
def gpu_metrics():
    exe=shutil.which("nvidia-smi")
    if not exe:return {}
    try:
        raw=subprocess.run([exe,"--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu","--format=csv,noheader,nounits"],capture_output=True,text=True,timeout=2,check=True,creationflags=0x08000000).stdout.splitlines()
        if len(raw)!=1:return {}
        load,used,total,temp=map(lambda x:int(x.strip()),raw[0].split(","))
        return {"gpu_percent_global":load,"gpu_used_mib_global":used,"gpu_total_mib_global":total,"gpu_temp_c":temp}
    except (OSError,ValueError,subprocess.SubprocessError):return {}
def atomic(path,data):
    temp=path.with_suffix(".pending");temp.write_text(json.dumps(data,indent=2));temp.replace(path)
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def parse_kv(line):
    return {k:float(v) if "." in v else int(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",line)}
def verify(out,frames,requested,hz,source,before,process_samples):
    log=(out/"run.log").read_text(encoding="utf8",errors="replace")
    windows=[parse_kv(l) for l in log.splitlines() if l.startswith("PLUSD_SOAK_WINDOW ")]
    totals=[parse_kv(l) for l in log.splitlines() if l.startswith("PLUSD_SOAK_TOTAL ")]
    errors=re.findall(r"Validation Error|VUID-.*ERROR|device lost|DEVICE_LOST|LVC base lost|trace: .*failed",log,re.I)
    swaps=re.findall(r"LVC_SWAP id=(\d+) tier=(\w+) triangles=(\d+) old_token=(\d+) new_token=Some\((\d+)\) reserved=(\d+)",log)
    probes=re.findall(r"LVC_FIELD_QA frame=(\d+) indices=(\[[^\]]+\])",log)
    meta=json.loads((source/"authoring.json").read_text())
    variants={i:{t["triangles"]*3 for t in m["tiers"]} for i,m in enumerate(meta["models"])}
    valid_checkpoints=all(len(json.loads(arr))==16 and all(n in variants[i] for i,n in enumerate(json.loads(arr))) for _,arr in probes)
    caps=[tuple(map(int,x)) for x in re.findall(r"LVC_GLOBAL reserved=(\d+) cap=(\d+) objects=(\d+)",log)]
    # Driver budgets are advisory. Rows over the budget are reported, never silently erased.
    heaps={};budget_rows=0;budget_excess=0
    with (out/"budget.csv").open() as f:
        for r in csv.DictReader(f):
            budget_rows+=1;usage=int(r["usage"]);budget=int(r["budget"]);size=int(r["size"]);assert budget<=size
            key=(r["device"],r["heap"]);h=heaps.setdefault(key,{"flags":int(r["flags"]),"size":size,"peak":0,"first":usage,"last":usage,"min_budget":budget})
            h["peak"]=max(h["peak"],usage);h["last"]=usage;h["min_budget"]=min(h["min_budget"],budget)
            if int(r["time_us"])>=60_000_000:
                h.setdefault("steady_first",usage);h["steady_last"]=usage;h["steady_peak"]=max(h.get("steady_peak",usage),usage)
            budget_excess+=usage>budget
    pending={};retires=0
    with (out/"fence.csv").open() as f:
        for row in csv.DictReader(f):
            k=(row["device"],row["sync"],row["mesh"]);ev=row["event"]
            if ev=="defer":assert k not in pending;pending[k]=int(row["epoch"])
            elif ev=="release":assert k in pending and int(row["completed"])>=pending.pop(k);retires+=1
            elif ev=="immediate":assert int(row["completed"])>=int(row["epoch"]);retires+=1
    live={};by_heap={};peak={};allocs=frees=0
    with (out/"memory.csv").open() as f:
        for row in csv.DictReader(f):
            k=(row["device"],row["memory"]);ev=row["event"]
            if ev=="alloc":
                assert k not in live;heap=row["heap"];size=int(row["bytes"]);live[k]=(heap,size);by_heap[heap]=by_heap.get(heap,0)+size;peak[heap]=max(peak.get(heap,0),by_heap[heap]);allocs+=1
            elif ev=="free":
                heap,size=live.pop(k);by_heap[heap]-=size;frees+=1
    wall=float(re.findall(r"wall_seconds=([\d.]+)",log)[-1])
    assert len(totals)==1 and totals[0]["samples"]==frames-121 and sum(w["samples"] for w in windows)==totals[0]["samples"],(totals,frames)
    assert f"{frames} frames presentados" in log and wall>=requested and not errors
    assert len(probes)==frames//160 and valid_checkpoints and len(re.findall(r"LVC_BASE id=",log))==16
    assert caps and all(n<=cap and objects==16 for n,cap,objects in caps) and swaps
    assert not pending and retires>0 and not live and allocs==frees and budget_rows>0
    assert all(sha(pathlib.Path(p))==h for p,h in before.items())
    def metric(k):
        seq=[s[k] for s in process_samples if s.get(k) is not None]
        if not seq:return None
        result={"first":seq[0],"last":seq[-1],"peak":max(seq),"samples":len(seq)}
        if process_samples and process_samples[-1]["elapsed_s"]>=180:
            early=[s[k] for s in process_samples if 60<=s["elapsed_s"]<120 and s.get(k) is not None]
            late=[s[k] for s in process_samples if s["elapsed_s"]>=process_samples[-1]["elapsed_s"]-60 and s.get(k) is not None]
            if early and late:
                result.update(steady_first_median=statistics.median(early),steady_last_median=statistics.median(late),steady_delta=statistics.median(late)-statistics.median(early))
        return result
    return {"integrity_pass":True,"frames":frames,"requested_seconds":requested,"wall_seconds":wall,"target_hz":hz,"pacing":totals[0],"windows":windows,
        "p99_window_target_met":all(w["p99_ms"]<=1000/hz for w in windows),
        "p99_window_within_1ms":all(w["p99_ms"]<=1000/hz+1 for w in windows),
        "process":{"working_set_bytes":metric("working_set"),"private_commit_bytes":metric("private_bytes"),"handles":metric("handles"),"gpu_temperature_global":metric("gpu_temp_c"),"gpu_vram_used_global_mib":metric("gpu_used_mib_global")},
        "vulkan_heaps":list(heaps.values()),"budget_rows":budget_rows,"budget_excess_samples":budget_excess,"allocation_peak_bytes_by_heap":peak,"allocs":allocs,"frees":frees,
        "swaps":len(swaps),"retirements":retires,"checkpoint_count":len(probes)}
def main():
    ap=argparse.ArgumentParser();ap.add_argument("root",type=pathlib.Path);ap.add_argument("exe",type=pathlib.Path);ap.add_argument("fixture",type=pathlib.Path);ap.add_argument("out",type=pathlib.Path)
    ap.add_argument("--seconds",type=int,default=20);ap.add_argument("--hz",type=int,default=120);ap.add_argument("--window",type=int,default=480);ap.add_argument("--width",type=int,default=1280);ap.add_argument("--height",type=int,default=720);ap.add_argument("--reduced",action="store_true");ap.add_argument("--phase-locked",action="store_true")
    a=ap.parse_args();root,exe,source,out=(x.resolve() for x in (a.root,a.exe,a.fixture,a.out))
    assert 10<=a.seconds<=3600 and 30<=a.hz<=240 and 120<=a.window<=7200 and 640<=a.width<=3840 and 360<=a.height<=2160
    frames=math.ceil((a.seconds*a.hz+121)/480)*480;assert frames<=864000
    assert json.loads((source/"ProjectSettings/Project.json").read_text())["name"]=="QA-LVC-Field"
    before={str(p):sha(p) for p in source.rglob("*") if p.is_file()}
    out.mkdir(exist_ok=False);env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
    env.update(PLUSD_LVC="1",PLUSD_LVC_FADE="1",PLUSD_LVC_QA="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_WORKERS="2",
        PLUSD_VK_FRAMES=str(frames),PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS=str(a.hz),PLUSD_LVC_QA_OUTPUT=str(out),
        PLUSD_FRAME_PACING="1",PLUSD_SOAK="1",PLUSD_SOAK_HZ=str(a.hz),PLUSD_SOAK_WINDOW=str(a.window),PLUSD_VK_BUDGET_TRACE=str(out/"budget.csv"),
        PLUSD_VK_BUDGET_EVERY=str(max(8,a.hz)),PLUSD_VK_FENCE_TRACE=str(out/"fence.csv"),PLUSD_FENCE_RETIRE_ONLY="1",PLUSD_VK_MEMORY_TRACE=str(out/"memory.csv"))
    if a.phase_locked:env["PLUSD_PHASE_PACING"]="1"
    if a.reduced:
        m=json.loads((source/"authoring.json").read_text());env["PLUSD_LVC_CAP_BYTES"]=str(m["base_payload"]+max(x["tiers"][1]["gpu_bytes"] for x in m["models"])+max(x["tiers"][0]["gpu_bytes"] for x in m["models"]))
    start=time.monotonic();samples=[];last_gpu={};gpu_at=-100;hot=0;reason=None;code=None
    with (out/"run.log").open("wb") as f:
        p=subprocess.Popen([str(exe),"--project",str(source),"--resolution",f"{a.width}x{a.height}","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
        atomic(out/"status.json",{"state":"running","pid":p.pid,"target_hz":a.hz,"frames":frames,"requested_seconds":a.seconds})
        try:
            while p.poll() is None:
                elapsed=time.monotonic()-start
                if elapsed-gpu_at>=10:
                    last_gpu=gpu_metrics();gpu_at=elapsed
                    hot=hot+1 if last_gpu.get("gpu_temp_c",0)>=85 else 0
                m=memory_metrics(p)
                if m:samples.append({"elapsed_s":round(elapsed,3),**m,**last_gpu})
                atomic(out/"status.json",{"state":"running","pid":p.pid,"elapsed_s":round(elapsed,1),"target_hz":a.hz,"frames":frames,"last_sample":samples[-1] if samples else None})
                # Cancel only our own child, never other programs or processes.
                if (out/"stop.request").exists():reason="requested_stop"
                elif hot>=3:reason="temperature_guard"
                elif elapsed>a.seconds*1.35+60:reason="timeout_guard"
                if reason:p.terminate();break
                time.sleep(1 if a.seconds<=60 else 2)
            code=p.wait(timeout=20)
        finally:
            if p.poll() is None:p.terminate();p.wait(timeout=20)
    (out/"process_samples.json").write_text(json.dumps(samples,indent=2))
    if reason or code!=0:
        atomic(out/"status.json",{"state":"interrupted" if reason else "failed","reason":reason,"code":code,"elapsed_s":time.monotonic()-start})
        raise SystemExit(2)
    try:
        result=verify(out,frames,a.seconds,a.hz,source,before,samples);result.update(resolution=[a.width,a.height],reduced=a.reduced,phase_locked=a.phase_locked)
        (out/"result.json").write_text(json.dumps(result,indent=2));atomic(out/"status.json",{"state":"complete","result":"result.json","integrity_pass":True,"p99_window_target_met":result["p99_window_target_met"]})
        print(json.dumps({k:v for k,v in result.items() if k!="windows"}),flush=True)
    except Exception as e:
        atomic(out/"status.json",{"state":"failed","reason":str(e)});raise
if __name__=="__main__":main()

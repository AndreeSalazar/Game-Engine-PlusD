"""C07-L milestone probe. Existing QA banks only; no global-cache commands.
Uses replay movement, not OS-generated input. Process IO is logical, not SSD bytes.
"""
import ctypes,ctypes.wintypes as wt,json,os,shutil,subprocess,sys,time,hashlib,re
from pathlib import Path
root=Path(sys.argv[1]).resolve();exe=Path(sys.argv[2]).resolve()
out=root/"No incluye"/"H5-C07L02";out.mkdir(exist_ok=False)
class IO(ctypes.Structure):
 _fields_=[(x,ctypes.c_ulonglong) for x in ("read_ops","write_ops","other_ops","read_bytes","write_bytes","other_bytes")]
class PMC(ctypes.Structure):
 _fields_=[("cb",wt.DWORD),("faults",wt.DWORD)]+[(x,ctypes.c_size_t) for x in ("peak_working","working","peak_paged","paged","peak_nonpaged","nonpaged","pagefile","peak_pagefile","private_bytes")]
k=ctypes.WinDLL("kernel32",use_last_error=True)
ps=ctypes.WinDLL("psapi",use_last_error=True)
k.GetProcessIoCounters.argtypes=[wt.HANDLE,ctypes.POINTER(IO)];k.GetProcessIoCounters.restype=wt.BOOL
ps.GetProcessMemoryInfo.argtypes=[wt.HANDLE,ctypes.POINTER(PMC),wt.DWORD];ps.GetProcessMemoryInfo.restype=wt.BOOL
def counters(proc):
 h=wt.HANDLE(int(proc._handle));io=IO();m=PMC();m.cb=ctypes.sizeof(m)
 ok1=k.GetProcessIoCounters(h,ctypes.byref(io));ok2=ps.GetProcessMemoryInfo(h,ctypes.byref(m),m.cb)
 return {"read_ops":io.read_ops,"read_bytes":io.read_bytes,"write_bytes":io.write_bytes} if ok1 else {}, {"peak_working":m.peak_working,"peak_pagefile":m.peak_pagefile,"private_bytes":m.private_bytes,"faults":m.faults} if ok2 else {}
def manifest(p):
 rows=[(str(f.relative_to(p)),f.stat().st_size,hashlib.sha256(f.read_bytes()).hexdigest()) for f in sorted(p.rglob("*")) if f.is_file()]
 return {"files":len(rows),"bytes":sum(x[1] for x in rows),"sha256":hashlib.sha256(json.dumps(rows).encode()).hexdigest()}
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",PLUSD_LOAD_AUDIT="1",PLUSD_VK_FRAMES="12")
results=[]
for bank in ("QA-S17-Cine-Accent","QA-Encuentro-02"):
 fixture=out/bank;shutil.copytree(root/"No incluye/H5-C06-09"/bank,fixture);before=manifest(fixture)
 rows=[]
 for i in range(3):
  log=out/(bank+f"-{i+1}.log");start=time.perf_counter()
  with log.open("wb") as f:
   proc=subprocess.Popen([str(exe),"--project",str(fixture),"--resolution","1920x1080","--surface-quality","standard"],env=base,cwd=root,stdout=f,stderr=subprocess.STDOUT)
   peak=0;peak_private=0;last_io={};faults=0
   try:
    while proc.poll() is None:
     io,m=counters(proc)
     if io:last_io=io
     peak=max(peak,m.get("peak_working",0));peak_private=max(peak_private,m.get("peak_pagefile",0));faults=max(faults,m.get("faults",0))
     if time.perf_counter()-start>90:proc.terminate();proc.wait(timeout=10);raise RuntimeError("bounded timeout")
     time.sleep(.025)
    io,m=counters(proc)
    if io:last_io=io
    peak=max(peak,m.get("peak_working",0));peak_private=max(peak_private,m.get("peak_pagefile",0));faults=max(faults,m.get("faults",0))
   finally:
    if proc.poll() is None:proc.terminate();proc.wait(timeout=10)
  wall=time.perf_counter()-start;text=log.read_text(encoding="utf8",errors="replace")
  phases={p:int(t) for p,t in re.findall(r"C07_LOAD phase=(\w+) elapsed_us=(\d+)",text)}
  assert proc.returncode==0 and "12 frames presentados" in text and "first_present_returned" in phases,(bank,text[-3000:])
  row={"run":i+1,"phases_us":phases,"process_wall_s":wall,"process_logical_io":last_io,"peak_working_set_bytes":peak,"peak_commit_bytes":peak_private,"page_faults_all_types":faults}
  print(bank,row,flush=True);rows.append(row)
 results.append({"bank":bank,"manifest_before":before,"manifest_after":manifest(fixture),"runs":rows})
(out/"evidence.json").write_text(json.dumps(results,indent=2)+"\n")

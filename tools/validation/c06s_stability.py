"""Capped 60 FPS, 10 minute control on cloned encounter QA bank.
Scripted encounter replay, not global train/port coverage.
"""
import json,os,re,hashlib,shutil,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();exe=Path(sys.argv[2]).resolve()
out=root/"No incluye"/"H5-C06S";out.mkdir(exist_ok=False)
fixture=out/"Fixture";shutil.copytree(root/"No incluye/H5-C06-09/QA-Encuentro-02",fixture)
def digest(p):
 rows=[(str(f.relative_to(p)),f.stat().st_size,hashlib.sha256(f.read_bytes()).hexdigest()) for f in sorted(p.rglob("*")) if f.is_file()]
 return {"files":len(rows),"bytes":sum(x[1] for x in rows),"sha256":hashlib.sha256(json.dumps(rows).encode()).hexdigest()}
before=digest(fixture)
env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
env.update(PLUSD_VK_FRAMES="36121",PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",PLUSD_FRAME_PACING="1")
def gpu():
 r=subprocess.run(["nvidia-smi","--query-gpu=temperature.gpu,memory.used,memory.total,utilization.gpu,power.draw","--format=csv,noheader,nounits"],capture_output=True,text=True,timeout=6)
 return list(map(float,r.stdout.splitlines()[0].split(",")))
samples=[];start=time.monotonic();last=0;status="running"
with (out/"run.log").open("wb") as f:
 proc=subprocess.Popen([str(exe),"--project",str(fixture),"--resolution","1920x1080","--surface-quality","standard","--max-fps","60"],env=env,cwd=root,stdout=f,stderr=subprocess.STDOUT)
 try:
  while proc.poll() is None:
   g=gpu();elapsed=time.monotonic()-start; samples.append([round(elapsed,3),*g])
   if elapsed-last>=60:
    print("elapsed_s",round(elapsed),"GPU",g,flush=True);last=elapsed
   if g[0]>=82 or g[1]>g[2]-2048 or elapsed>780:
    status="controlled_stop";proc.terminate();proc.wait(timeout=10);break
   time.sleep(5)
 finally:
  if proc.poll() is None:proc.terminate();proc.wait(timeout=10)
elapsed=time.monotonic()-start
log=(out/"run.log").read_text(encoding="utf8",errors="replace")
pacing=next((l for l in log.splitlines() if "PlusD pacing:" in l),None)
parsed={k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",pacing or "")}
if status=="running":status="complete" if proc.returncode==0 and "36121 frames presentados" in log and parsed.get("samples")==36000 else "failed"
results={"scope":"scripted encounter only; not heterogeneous four-bank C06-S","status":status,"elapsed_s":elapsed,"pacing":parsed,"gpu_samples":samples,"gpu_peak_temperature":max([s[1] for s in samples],default=0),"gpu_peak_used_MiB":max([s[2] for s in samples],default=0),"fixture_before":before,"fixture_after":digest(fixture),"binary_sha256":hashlib.sha256(exe.read_bytes()).hexdigest(),"strict_cadence_pass":status=="complete" and parsed.get("over_60hz")==0 and parsed.get("p95_ms",1e6)<=16.67 and parsed.get("p99_ms",1e6)<=20.0}
(out/"evidence.json").write_text(json.dumps(results,indent=2)+"\n")
print(status,pacing,"elapsed",round(elapsed,2),"thermal",results["gpu_peak_temperature"],"VRAM",results["gpu_peak_used_MiB"],flush=True)
if status!="complete":print(log[-3000:]);sys.exit(1)

"""Paired capped-pacing pilot, candidate A/B/B/A (not ten-minute certification)."""
import os,sys,json,subprocess,re,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();exe=Path(sys.argv[2]).resolve();fixture=root/"No incluye/H5-C06S/Fixture"
out=root/"No incluye/H5-C06S-phase";out.mkdir(exist_ok=False)
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_FRAMES="1921",PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",PLUSD_FRAME_PACING="1")
rows=[]
for label,enabled in [("A1",False),("B1",True),("B2",True),("A2",False)]:
 e=base.copy()
 if enabled:e["PLUSD_PHASE_PACING"]="1"
 log=out/(label+".log");start=time.monotonic()
 with log.open("wb") as f:
  proc=subprocess.Popen([str(exe),"--project",str(fixture),"--resolution","1920x1080","--surface-quality","standard","--max-fps","60"],env=e,cwd=root,stdout=f,stderr=subprocess.STDOUT)
  peak=0
  try:
   while proc.poll() is None:
    s=subprocess.run(["nvidia-smi","--query-gpu=temperature.gpu,memory.used,memory.total","--format=csv,noheader,nounits"],capture_output=True,text=True,timeout=5)
    t,u,m=map(float,s.stdout.splitlines()[0].split(","));peak=max(peak,t)
    if t>=82 or u>m-2048 or time.monotonic()-start>90:proc.terminate();proc.wait(timeout=10);raise RuntimeError("controlled stop")
    time.sleep(3)
  finally:
   if proc.poll() is None:proc.terminate();proc.wait(timeout=10)
 logtext=log.read_text(encoding="utf8",errors="replace")
 assert proc.returncode==0 and "1921 frames presentados" in logtext and "samples=1800" in logtext,(label,logtext[-2000:])
 pacing=next(l for l in logtext.splitlines() if "PlusD pacing:" in l)
 row={"case":label,"phase_locked":enabled,"pacing":{k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",pacing)},"temp_peak":peak};rows.append(row);print(label,pacing,"peak",peak,flush=True)
(out/"evidence.json").write_text(json.dumps(rows,indent=2)+"\n")

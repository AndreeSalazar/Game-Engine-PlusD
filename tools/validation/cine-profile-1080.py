import json,os,re,sys,subprocess,shutil
from pathlib import Path
r=Path(sys.argv[1]);out=r/"No incluye"/"H3-PT07";src=r/"No incluye"/"H2-PT01"/"Fixture";fixture=out/"Fixture-1080"
shutil.copytree(src,fixture)
p=fixture/"ProjectSettings"/"Project.json";d=json.loads(p.read_text(encoding="utf8"));d["window_size"]=[1920,1080];p.write_text(json.dumps(d,indent=2)+"\n",encoding="utf8")
exe=out/"PlusD-PT07-release.exe"
base={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_CINE_EMISSION="4",PLUSD_CINE_INDIRECT="3",PLUSD_VK_FRAMES="241",
PLUSD_FRAME_PACING="1",PLUSD_MAX_FPS="0",PLUSD_UNCAPPED_EXAM="profile",PLUSD_GPU_TIMINGS="1")
results=[]
for name,on in [("1080-raw-a",False),("1080-filter-a",True),("1080-filter-b",True),("1080-raw-b",False)]:
 e=base.copy()
 if on:e["PLUSD_CINE_FILTER"]="1"
 with (out/(name+".log")).open("xb") as f:
  ret=subprocess.run([str(exe),"--project",str(fixture)],cwd=r,env=e,stdout=f,stderr=subprocess.STDOUT,timeout=100)
 log=(out/(name+".log")).read_text(encoding="utf8",errors="replace")
 assert ret.returncode==0 and "1920x1080" in log and "chosen=IMMEDIATE" in log and "indirect mode 3" in log,(name,log[-3000:])
 assert ("CINE_PATH_FRAME ready" in log)==on
 batches=[{k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",line)} for line in re.findall(r"PlusD passes_ms ([^\r\n]+)",log)]
 assert len(batches)>=4
 warm=batches[2:4]
 mean={k:sum(d[k] for d in warm)/2 for k in warm[0]}
 results.append({"case":name,"filter":on,"warm_mean_ms":mean,"batches":batches})
 print(name,mean,flush=True)
(out/"profile-1080-evidence.json").write_text(json.dumps({"scope":"1080p instrumented profile only, not FPS; same authored geometry","rows":results},indent=2)+"\n",encoding="utf8")
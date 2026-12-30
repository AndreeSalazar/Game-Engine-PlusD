"""Bounded full-length UNCAPPED control runs on two available QA banks.
No production save, no global cache purge, no GPU clock/power changes.
C07 pilot records process-to-first-frame-run completion, not time-to-input.
"""
import json,os,re,hashlib,shutil,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve(); exe=Path(sys.argv[2]).resolve()
source=Path(sys.argv[3]).resolve()
out=root/"No incluye"/"H5-C06-09";out.mkdir(exist_ok=False)
def digest(p):
    files=[]
    for f in sorted(p.rglob("*")):
        if f.is_file():files.append((str(f.relative_to(p)),f.stat().st_size,hashlib.sha256(f.read_bytes()).hexdigest()))
    return {"files":len(files),"bytes":sum(x[1] for x in files),"sha256_manifest":hashlib.sha256(json.dumps(files).encode()).hexdigest()}
def gpu():
    r=subprocess.run(["nvidia-smi","--query-gpu=temperature.gpu,memory.used,memory.total,utilization.gpu,power.draw","--format=csv,noheader,nounits"],capture_output=True,text=True,timeout=6)
    return [float(x.strip()) for x in r.stdout.splitlines()[0].split(",")]
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_COMPARAR_PASEO="1",PLUSD_MAX_FPS="0")
results=[]
for name in ("QA-S17-Cine-Accent","QA-Encuentro-02"):
    fixture=out/name;shutil.copytree(source/name,fixture)
    manifest=digest(fixture);rows=[]
    for i in range(3):
        env={**base,"PLUSD_VK_FRAMES":"3721","PLUSD_UNCAPPED_EXAM":"measure","PLUSD_FRAME_PACING":"1"}
        log=out/(name+f"-U{i+1}.log")
        samples=[];start=time.monotonic()
        with log.open("wb") as f:
            proc=subprocess.Popen([str(exe),"--project",str(fixture),"--resolution","1920x1080"],env=env,cwd=root,stdout=f,stderr=subprocess.STDOUT)
            try:
                while proc.poll() is None:
                    vals=gpu()
                    samples.append(vals)
                    if vals[0]>=82 or vals[1]>vals[2]-2048 or time.monotonic()-start>180:
                        proc.terminate();proc.wait(timeout=10);raise RuntimeError("controlled thermal/memory/time stop: "+str(vals))
                    time.sleep(2)
            finally:
                if proc.poll() is None: proc.terminate();proc.wait(timeout=10)
        elapsed=time.monotonic()-start
        text=log.read_text(encoding="utf8",errors="replace")
        assert proc.returncode==0 and "3721 frames presentados" in text and "chosen=IMMEDIATE" in text and "samples=3600" in text and "VUID-" not in text,(name,text[-2000:])
        pacing=next(l for l in text.splitlines() if "PlusD pacing:" in l)
        parsed={k:float(v) for k,v in re.findall(r'(\w+)=([0-9.]+)',pacing)}
        row={"run":i+1,"pacing":parsed,"wall_seconds_including_poll":elapsed,"gpu_peak_temperature":max(x[0] for x in samples),"gpu_peak_used_MiB":max(x[1] for x in samples),"gpu_peak_watts":max(x[4] for x in samples),"gpu_samples":samples}
        rows.append(row);print(name,i+1,pacing,"peak",row["gpu_peak_temperature"],row["gpu_peak_used_MiB"],flush=True)
    load=[]
    for i in range(3):
        env={**base,"PLUSD_VK_FRAMES":"1","PLUSD_UNCAPPED_EXAM":"validate","PLUSD_VK_VALIDATION":"1","VK_LAYER_VALIDATE_SYNC":"1"}
        start=time.perf_counter();log=out/(name+f"-L{i+1}.log")
        with log.open("wb") as f:ret=subprocess.run([str(exe),"--project",str(fixture),"--resolution","1920x1080"],env=env,cwd=root,stdout=f,stderr=subprocess.STDOUT,timeout=90)
        wall=time.perf_counter()-start;text=log.read_text(encoding="utf8",errors="replace")
        assert ret.returncode==0 and "1 frames presentados" in text and "VUID-" not in text and "Validation Error" not in text,(name,text[-2000:])
        load.append({"run":i+1,"process_wall_s_first_present_and_exit":wall});print(name,"first-frame-run",i+1,round(wall,3),flush=True)
    results.append({"bank":name,"manifest_before":manifest,"manifest_after":digest(fixture),"uncapped":rows,"load_first_frame_run":load})
    (out/"results.json").write_text(json.dumps(results,indent=2)+"\n")

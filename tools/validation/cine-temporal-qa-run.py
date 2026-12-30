"""Run bounded CINE temporal and profiling exams. Separate validation/capture and timing."""
import hashlib,json,os,re,subprocess,sys
from pathlib import Path

def main(exe,project,out):
    base={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    base.update(PLUSD_CINE_EMISSION="4",PLUSD_CINE_INDIRECT="3",PLUSD_VK_ENTRADA_FIJA="1")
    def run(name,flags,mode):
        env={**base,**flags}
        if mode!="raw":env["PLUSD_CINE_FILTER"]="1"
        if mode=="fused":env["PLUSD_CINE_FILTER_FUSED"]="1"
        if mode=="fast":env["PLUSD_CINE_FILTER_FAST"]="1"
        log=out/(name+".log")
        with log.open("xb") as f:
            ret=subprocess.run([str(exe),"--project",str(project)],cwd=project.parent,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=120)
        text=log.read_text(encoding="utf8",errors="replace")
        if ret.returncode!=0 or "indirect mode 3" not in text:raise RuntimeError((name,ret.returncode,text[-5000:]))
        if any(x in text for x in ("Validation Error","VUID-","SYNC-HAZARD")):raise RuntimeError((name,text[-5000:]))
        assert ("CINE_PATH_FRAME ready" in text)==(mode!="raw")
        assert ("fused two RGBA16F images" in text)==(mode=="fused")
        assert ("fast ordered stencil" in text)==(mode=="fast")
        return text
    captures=[]
    for mode in ("raw","graphics"):
        folder=out/("motion-"+mode);folder.mkdir()
        text=run("motion-"+mode,{"PLUSD_VK_FRAMES":"36","PLUSD_VK_VALIDATION":"1","VK_LAYER_VALIDATE_SYNC":"1",
              "PLUSD_CINE_TEMPORAL_QA":str(folder)},mode)
        frames=[folder/f"frame-{i:03}.png" for i in range(36)]
        assert all(p.is_file() for p in frames)
        rows=re.findall(r"CINE_TEMPORAL_QA frame=(\d+) step=(-?\d+) offset=([0-9.]+)",text)
        assert [int(i) for i,_,_ in rows]==list(range(36)),rows
        captures.append({"mode":mode,"validation_errors_observed":0,"frames":[{"frame":i,"step":int(rows[i][1]),"offset":float(rows[i][2]),
              "sha256":hashlib.sha256(p.read_bytes()).hexdigest()} for i,p in enumerate(frames)]})
        print("motion complete",mode,flush=True)
    (out/"capture-evidence.json").write_text(json.dumps(captures,indent=2)+"\n",encoding="utf8")
    prof=[]
    for name,mode in [("profile-raw","raw"),("profile-graphics-a","graphics"),("profile-fused","fused"),("profile-fast","fast"),("profile-graphics-b","graphics")]:
        text=run(name,{"PLUSD_VK_FRAMES":"361","PLUSD_FRAME_PACING":"1","PLUSD_MAX_FPS":"0",
                       "PLUSD_UNCAPPED_EXAM":"profile","PLUSD_GPU_TIMINGS":"1"},mode)
        assert "chosen=IMMEDIATE" in text
        batches=[]
        for line in re.findall(r"PlusD passes_ms ([^\r\n]+)",text):
            d={k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",line)}
            assert "scene_geometry" in d and "path_filter" in d
            assert abs(d["scene"]-d["scene_geometry"]-d["path_filter"])<.0003
            batches.append(d)
        assert len(batches)>=6,(name,len(batches),text[-5000:])
        warm=batches[2:6]
        avg={k:sum(d[k] for d in warm)/len(warm) for k in warm[0]}
        prof.append({"case":name,"mode":mode,"all_batches":batches,"warm_mean_ms":avg})
        print(name,avg,flush=True)
    (out/"profile-evidence.json").write_text(json.dumps({"scope":"GPU timestamps, 60 frame means, skip first 120; not FPS","cases":prof},indent=2)+"\n",encoding="utf8")

if __name__=="__main__":
    main(*[Path(a).resolve() for a in sys.argv[1:]])

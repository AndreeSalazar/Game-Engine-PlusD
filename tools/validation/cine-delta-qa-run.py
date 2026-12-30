"""CINE delta candidate: 1080p motion, separate GPU profile and FPS runs."""
from pathlib import Path
import os,sys,json,subprocess,re,hashlib,csv

def main(exe,fixture,out):
    env={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    env.update(PLUSD_CINE_EMISSION="4",PLUSD_CINE_INDIRECT="3",PLUSD_VK_ENTRADA_FIJA="1")
    def run(name,flags,mode):
        e={**env,**flags}
        if mode!="raw":e["PLUSD_CINE_FILTER"]="1"
        if mode=="delta":e["PLUSD_CINE_FILTER_DELTA"]="1"
        log=out/(name+".log")
        with log.open("xb") as f:
            ret=subprocess.run([str(exe),"--project",str(fixture)],cwd=fixture.parent,env=e,stdout=f,stderr=subprocess.STDOUT,timeout=150)
        t=log.read_text(encoding="utf8",errors="replace")
        assert ret.returncode==0 and "indirect mode 3" in t and "swapchain 1920x1080" in t,(name,ret.returncode,t[-5000:])
        assert not any(x in t for x in ("VUID-","Validation Error","SYNC-HAZARD")),(name,t[-5000:])
        assert ("CINE_PATH_FRAME ready" in t)==(mode!="raw")
        assert ("compact signed delta" in t)==(mode=="delta")
        return t
    captures=[]
    for mode in ("graphics","delta","raw"):
        folder=out/("motion-"+mode);folder.mkdir()
        text=run("motion-"+mode,{"PLUSD_VK_FRAMES":"36","PLUSD_VK_VALIDATION":"1","VK_LAYER_VALIDATE_SYNC":"1","PLUSD_CINE_TEMPORAL_QA":str(folder)},mode)
        rows=re.findall(r"CINE_TEMPORAL_QA frame=(\d+) step=(-?\d+) offset=([0-9.]+)",text);assert [int(i) for i,_,_ in rows]==list(range(36))
        files=[folder/f"frame-{i:03}.png" for i in range(36)];assert all(p.is_file() for p in files)
        captures.append({"mode":mode,"validation_errors_observed":0,"frames":[{"frame":i,"step":int(rows[i][1]),"offset":float(rows[i][2]),"sha256":hashlib.sha256(p.read_bytes()).hexdigest()} for i,p in enumerate(files)]})
        print("motion complete",mode,flush=True)
    (out/"capture-evidence.json").write_text(json.dumps(captures,indent=2)+"\n",encoding="utf8")
    for instrument in ("profile","measure"):
        rr=[]
        for name,mode in [("a1","graphics"),("b1","delta"),("b2","delta"),("a2","graphics")]:
            flags={"PLUSD_MAX_FPS":"0","PLUSD_VK_FRAMES":"361","PLUSD_FRAME_PACING":"1","PLUSD_UNCAPPED_EXAM":instrument}
            if instrument=="profile":flags["PLUSD_GPU_TIMINGS"]="1"
            log=run(instrument+"-"+name,flags,mode)
            assert "chosen=IMMEDIATE" in log
            if instrument=="profile":
                batches=[{k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",l)} for l in re.findall(r"PlusD passes_ms ([^\r\n]+)",log)]
                assert len(batches)>=6
                warm=batches[2:6];avg={k:sum(d[k] for d in warm)/4 for k in warm[0]}
                row={"case":name,"mode":mode,"warm_mean_ms":avg,"batches":batches}
            else:
                matches=re.findall(r"PlusD pacing: ([^\r\n]+)",log);assert len(matches)==1
                m={k:float(v) for k,v in re.findall(r"(\w+)=([0-9.]+)",matches[0])};assert m["samples"]==240
                row={"case":name,"mode":mode,"metrics":m}
            rr.append(row);print(instrument,row.get("warm_mean_ms",row.get("metrics")),flush=True)
        (out/(instrument+"-evidence.json")).write_text(json.dumps({"scope":"1080p A/B/B/A with 120 warm and 240 intervals, not global C06","rows":rr},indent=2)+"\n",encoding="utf8")
    mem=[]
    for mode in ("graphics","delta"):
        trace=out/("memory-"+mode+".csv")
        run("memory-"+mode,{"PLUSD_VK_FRAMES":"4","PLUSD_VK_MEMORY_TRACE":str(trace)},mode)
        live={};totals={};peaks={};allocs=frees=0
        with trace.open() as f:
            for row in csv.DictReader(f):
                k=(row["device"],row["memory"]);ev=row["event"]
                if ev=="alloc":
                    assert k not in live
                    heap=int(row["heap"]);size=int(row["bytes"]);live[k]=(heap,size);totals[heap]=totals.get(heap,0)+size;peaks[heap]=max(peaks.get(heap,0),totals[heap]);allocs+=1
                elif ev=="free":
                    heap,size=live.pop(k);totals[heap]-=size;frees+=1
        assert not live and allocs==frees
        mem.append({"mode":mode,"allocations":allocs,"frees":frees,"peak_heap_bytes":peaks})
    (out/"memory-evidence.json").write_text(json.dumps({"scope":"engine-tracked allocations, excludes driver/swapchain","rows":mem},indent=2)+"\n",encoding="utf8")
    print("memory",mem)
if __name__=="__main__":main(*[Path(a).resolve() for a in sys.argv[1:]])

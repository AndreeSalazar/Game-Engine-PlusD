"""Physical authored Blender LVC cohort, full/reduced payload caps.
No modification of scene assets; screenshots and fence trace per run.
"""
import csv,hashlib,json,os,pathlib,re,subprocess,sys
def main():
    root,exe,project,out=(pathlib.Path(x).resolve() for x in sys.argv[1:5])
    out.mkdir(exist_ok=False)
    meta=json.loads((project/"authoring.json").read_text())
    assert len(meta["models"])==16 and meta["blender"].startswith("5.")
    files=[f for f in (project/"Assets").glob("*") if f.is_file()]
    sha=lambda f:hashlib.sha256(f.read_bytes()).hexdigest()
    before={str(f):sha(f) for f in files}
    base=meta["base_payload"]
    low_max=max(x["tiers"][0]["gpu_bytes"] for x in meta["models"])
    med_max=max(x["tiers"][1]["gpu_bytes"] for x in meta["models"])
    # Low bases + one medium + one low release margin. Not actual VRAM pressure.
    pressure=base+med_max+low_max
    expected={i:{x["triangles"]*3 for x in m["tiers"]} for i,m in enumerate(meta["models"])}
    stats=[]
    for tag,cap in (("full",8*1024*1024),("reduced",pressure)):
        d=out/tag;d.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
        env.update(PLUSD_LVC="1",PLUSD_LVC_FADE="1",PLUSD_LVC_QA="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_WORKERS="2",PLUSD_VK_FRAMES="480",
            PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS="60",PLUSD_VK_FENCE_TRACE=str(d/"fence.csv"),PLUSD_LVC_CAP_BYTES=str(cap),PLUSD_LVC_QA_OUTPUT=str(d),
            PLUSD_FRAME_PACING="1",PLUSD_GPU_TIMINGS="1")
        with (d/"run.log").open("wb") as f:
            subprocess.run([str(exe),"--project",str(project),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=180)
        log=(d/"run.log").read_text(encoding="utf8",errors="replace")
        assert "480 frames presentados" in log and not re.search(r"Validation Error|VUID-.*ERROR",log)
        assert all(sha(pathlib.Path(f))==v for f,v in before.items())
        assert len(re.findall(r"LVC_BASE id=",log))==16
        swaps=re.findall(r"LVC_SWAP id=(\d+) tier=(\w+) triangles=(\d+) old_token=(\d+) new_token=Some\((\d+)\) reserved=(\d+)",log)
        assert len(swaps)>=3,swaps
        trace=list(csv.DictReader((d/"fence.csv").open()))
        for id,tier,n,old,_,_ in swaps:
            assert int(n)*3 in expected[int(id)]
            defer=[x for x in trace if x["mesh"]==old and x["event"]=="defer"]
            release=[x for x in trace if x["mesh"]==old and x["event"]=="release"]
            assert len(defer)==len(release)==1 and int(release[0]["seq"])>int(defer[0]["seq"]) and int(release[0]["completed"])>=int(defer[0]["epoch"])
        budgets=[tuple(map(int,x)) for x in re.findall(r"LVC_GLOBAL reserved=(\d+) cap=(\d+) objects=(\d+)",log)]
        assert all(n<=c==cap and o==16 for n,c,o in budgets)
        checkpoints=[]
        for frame,arr in re.findall(r"LVC_FIELD_QA frame=(\d+) indices=(\[[^\]]+\])",log):
            indices=json.loads(arr);assert len(indices)==16
            assert all(n in expected[i] for i,n in enumerate(indices))
            checkpoints.append({"frame":int(frame),"triangles":sum(indices)//3,"indices":indices})
        assert [c["frame"] for c in checkpoints]==[159,319,479]
        stats.append({"tag":tag,"cap":cap,"peak_payload":max(x[0] for x in budgets),"objects":16,"swaps":swaps,"checkpoints":checkpoints,
            "retention_pressure":re.findall(r"LVC_RETENTION_PRESSURE id=(\d+) tier=(\w+)",log),
            "trace_rows":len(trace),"pacing":[s for s in log.splitlines() if "PlusD pacing" in s or "PlusD GPU" in s]})
        print(json.dumps(stats[-1]),flush=True)
    (out/"result.json").write_text(json.dumps(stats,indent=2))
if __name__=="__main__":main()

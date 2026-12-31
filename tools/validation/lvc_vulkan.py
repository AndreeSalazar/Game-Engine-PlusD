"""Original, isolated LVC V3 physical fixture with camera depth steps."""
import csv,hashlib,json,os,pathlib,re,subprocess,sys
from lvc_manifest import ash2
def main():
    root,exe,out=(pathlib.Path(x).resolve() for x in sys.argv[1:4])
    project=out/"QA-LVC-V3";a=project/"Assets";a.mkdir(parents=True,exist_ok=False);p=project/"ProjectSettings";p.mkdir()
    (p/"Project.json").write_text(json.dumps({"format_version":1,"name":"QA-LVC-V3","start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
    paths=[a/f"{s}.ashmesh" for s in ("low","medium","high")]
    info=[ash2(f,n) for f,n in zip(paths,(8,32,128))]
    layer={"file":"high.ashmesh","material":438,"bounds":[-15,-15,15,15],"lvc":{"version":1,
        "low":{"file":"low.ashmesh","error_m":info[0]["error_bound_m"]},
        "medium":{"file":"medium.ashmesh","error_m":info[1]["error_bound_m"]},"bounds3":[[-15,0,-15],[15,30,15]]}}
    scene={"origin":[0,0],"step":[32,32],"shape":[65,65],"heights":[0]*4225,"water":[-30,-30,-25,-25,-2],
           "props":{"source":"LVC pilot placeholder","vertices":[[0,0,0,0,1,0,.5,.5,.5],[1,0,0,0,1,0,.5,.5,.5],[0,0,1,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]},
           "layers":[layer],"authored_camera":{"basis":[[0,15,1000],[1,0,0],[0,1,0],[0,0,-1]],"focal":1,"near":.03,"far":2000}}
    file=a/"Sector.scene.json";file.write_text(json.dumps(scene))
    sha=lambda f:hashlib.sha256(f.read_bytes()).hexdigest()
    before={str(f):sha(f) for f in [file,*paths]}
    env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
    env.update(PLUSD_LVC="1",PLUSD_LVC_QA="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_WORKERS="2",PLUSD_VK_FRAMES="240",
        PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS="60",PLUSD_VK_FENCE_TRACE=str(out/"fence.csv"))
    env["PLUSD_LVC_QA_OUTPUT"]=str(out)
    with (out/"run.log").open("wb") as f:
        subprocess.run([str(exe),"--project",str(project),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=90)
    log=(out/"run.log").read_text(encoding="utf8",errors="replace")
    assert "240 frames presentados" in log,log[-3000:]
    assert all(sha(pathlib.Path(f))==v for f,v in before.items())
    swaps=re.findall(r"LVC_SWAP id=0 tier=(\w+) triangles=(\d+) old_token=(\d+) new_token=Some\((\d+)\) reserved=(\d+)",log)
    assert [x[0] for x in swaps]==["Medium","High","Low"],swaps
    assert [int(x[1]) for x in swaps]==[128,512,32]
    checkpoints=re.findall(r"LVC_QA frame=(\d+) indices=(\d+)",log);assert [int(x[1]) for x in checkpoints]==[96,384,1536,96],checkpoints
    trace=list(csv.DictReader((out/"fence.csv").open()))
    for _,_,old,_,reserved in swaps:
        d=[x for x in trace if x["mesh"]==old and x["event"]=="defer"]
        release=[x for x in trace if x["mesh"]==old and x["event"]=="release"]
        assert len(d)==len(release)==1 and int(d[0]["seq"])<int(release[0]["seq"]),old
        assert int(release[0]["completed"])>=int(d[0]["epoch"]) and int(reserved)<=8*1024*1024
        assert f"LVC_RETIRED token={old}" in log
    assert not re.search(r"Validation Error|VUID-.*ERROR",log)
    (out/"result.json").write_text(json.dumps({"swaps":swaps,"checkpoints":checkpoints,"trace_rows":len(trace),"all_files_unchanged":True},indent=2))
    print(json.dumps({"swaps":swaps,"checkpoints":checkpoints,"trace_rows":len(trace)}))
if __name__=="__main__":main()

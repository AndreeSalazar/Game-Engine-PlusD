"""LVC V4 physical fixture. Distinct QA colors expose pixel ownership, never game assets."""
import csv,hashlib,json,os,pathlib,re,subprocess,sys,struct
from PIL import Image
from lvc_manifest import ash2
def main():
    root,exe,out=(pathlib.Path(x).resolve() for x in sys.argv[1:4])
    gradual="--gradual" in sys.argv[4:]
    project=out/"QA-LVC-V3";a=project/"Assets";a.mkdir(parents=True,exist_ok=False);p=project/"ProjectSettings";p.mkdir()
    (p/"Project.json").write_text(json.dumps({"format_version":1,"name":"QA-LVC-V3","start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
    paths=[a/f"{s}.ashmesh" for s in ("low","medium","high")]
    info=[ash2(f,n) for f,n in zip(paths,(8,32,128))]
    # Identical PBR coefficients/geometry as prior exam; RGB tags are
    # diagnostic instrumentation so that GPU sample coverage can be counted.
    for f,rgb in zip(paths,((.9,.04,.04),(.04,.9,.04),(.04,.04,.9))):
        if gradual:continue
        raw=bytearray(f.read_bytes())
        nv=struct.unpack_from("<I",raw,4)[0]
        for j in range(nv):struct.pack_into("<3f",raw,12+j*48+24,*rgb)
        f.write_bytes(raw)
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
    env.update(PLUSD_LVC="1",PLUSD_LVC_FADE="1",PLUSD_LVC_QA="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_WORKERS="2",PLUSD_VK_FRAMES="240",
        PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS="60",PLUSD_VK_FENCE_TRACE=str(out/"fence.csv"))
    env["PLUSD_LVC_QA_OUTPUT"]=str(out)
    if gradual:env["PLUSD_LVC_QA_GRADUAL"]="1"
    with (out/"run.log").open("wb") as f:
        subprocess.run([str(exe),"--project",str(project),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=90)
    log=(out/"run.log").read_text(encoding="utf8",errors="replace")
    assert "240 frames presentados" in log,log[-3000:]
    assert all(sha(pathlib.Path(f))==v for f,v in before.items())
    swaps=re.findall(r"LVC_SWAP id=0 tier=(\w+) triangles=(\d+) old_token=(\d+) new_token=Some\((\d+)\) reserved=(\d+)",log)
    if gradual:
        assert [x[0] for x in swaps][:2]==["Medium","High"] and swaps[-1][0]=="Low",swaps
    else:
        assert [x[0] for x in swaps]==["Medium","High","Low"],swaps
        assert [int(x[1]) for x in swaps]==[128,512,32]
    checkpoints=re.findall(r"LVC_QA frame=(\d+) indices=(\d+)",log);assert [int(x[1]) for x in checkpoints]==[96,384,1536,96],checkpoints
    blends=[tuple(map(int,x)) for x in re.findall(r"LVC_QA_BLEND frame=(\d+) q=(\d+) old=(\d+) new=(\d+)",log)]
    groups=[]
    for x in blends:
        if not groups or x[2:]!=groups[-1][-1][2:] or x[0]!=groups[-1][-1][0]+1:
            groups.append([])
        groups[-1].append(x)
    assert len(groups)==len(swaps),(groups,swaps)
    assert all(len(g)>=4 and g[0][1]==0 and all(a[1]<=b[1] for a,b in zip(g,g[1:])) for g in groups),groups
    pixels=[]
    # 32x32 interior: both authored silhouettes cover the full ROI. In
    # phase 1 count old red and new green, avoiding silhouette ambiguity.
    for phase,g in ([] if gradual else zip((1,2),groups[:2])):
        frame,q,_,_=min(g,key=lambda v:abs(v[1]-32))
        assert 12<=q<=52,(frame,q)
        im=Image.open(out/f"blend-{frame:03}-{q:02}.png").convert("RGB")
        ps=list(im.crop((624,344,656,376)).get_flattened_data())
        old_axis,new_axis=(0,1) if phase==1 else (1,2)
        old=sum(p[old_axis]>p[new_axis]+4 for p in ps)
        new=sum(p[new_axis]>p[old_axis]+4 for p in ps)
        assert old+new>=.92*len(ps),(old,new,q)
        assert abs(new/(old+new)-q/64)<.15,(old,new,q)
        pixels.append({"frame":frame,"q":q,"old_pixels":old,"new_pixels":new,"ambiguous":len(ps)-old-new})
    trace=list(csv.DictReader((out/"fence.csv").open()))
    for _,_,old,_,reserved in swaps:
        d=[x for x in trace if x["mesh"]==old and x["event"]=="defer"]
        release=[x for x in trace if x["mesh"]==old and x["event"]=="release"]
        assert len(d)==len(release)==1 and int(d[0]["seq"])<int(release[0]["seq"]),old
        assert int(release[0]["completed"])>=int(d[0]["epoch"]) and int(reserved)<=8*1024*1024
        assert f"LVC_RETIRED token={old}" in log
    assert not re.search(r"Validation Error|VUID-.*ERROR",log)
    (out/"result.json").write_text(json.dumps({"swaps":swaps,"checkpoints":checkpoints,"trace_rows":len(trace),"all_files_unchanged":True,"blends":blends,"pixel_checks":pixels},indent=2))
    print(json.dumps({"swaps":swaps,"checkpoints":checkpoints,"trace_rows":len(trace),"blend_counts":[len(g) for g in groups],"pixel_checks":pixels}))
if __name__=="__main__":main()

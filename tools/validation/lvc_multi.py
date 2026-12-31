"""Real Vulkan multi-LVC, near small vs distant dominant vs rear. Two caps."""
import csv,hashlib,json,os,pathlib,re,struct,subprocess,sys
from lvc_manifest import ash2

def main():
    root,exe,out=(pathlib.Path(x).resolve() for x in sys.argv[1:4])
    out.mkdir(exist_ok=False)
    project=out/"QA-LVC-Multi";a=project/"Assets";a.mkdir(parents=True);p=project/"ProjectSettings";p.mkdir()
    (p/"Project.json").write_text(json.dumps({"format_version":1,"name":"QA-LVC-Multi","start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
    layers=[]
    assets=[]
    # All three share geometry counts but different size/positions in world:
    # small close, distant dominant, rear that is only relevant after a turn.
    for id,(x,z,r) in enumerate(((-3,-12,1),(10,-100,15),(0,50,7))):
        tiers=[]
        for tier,n in zip(("low","medium","high"),(8,32,128)):
            f=a/f"obj{id}-{tier}.ashmesh";record=ash2(f,n)
            raw=bytearray(f.read_bytes());nv=struct.unpack_from("<I",raw,4)[0]
            s=r/15
            for j in range(nv):
                u,v,w=struct.unpack_from("<3f",raw,12+48*j)
                struct.pack_into("<3f",raw,12+48*j,u*s+x,v*s,w*s+z)
                color=((0.22,0.55,0.8),(0.75,0.45,0.2),(0.3,0.75,0.45))[id]
                struct.pack_into("<3f",raw,12+48*j+24,*color)
            f.write_bytes(raw);assets.append(f)
            tiers.append({"file":f.name,"error_m":record["error_bound_m"]*s+0.00001})
        bounds=[[x-r,0,z-r],[x+r,2*r,z+r]]
        layers.append({"file":tiers[2]["file"],"material":438,"bounds":[x-r,z-r,x+r,z+r],"lvc":{"version":1,"low":tiers[0],"medium":tiers[1],"bounds3":bounds}})
    scene={"origin":[0,0],"step":[32,32],"shape":[65,65],"heights":[0]*4225,"water":[-30,-30,-25,-25,-2],
           "props":{"source":"LVC multi placeholder","vertices":[[0,0,0,0,1,0,.5,.5,.5],[1,0,0,0,1,0,.5,.5,.5],[0,0,1,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]},
           "layers":layers,"authored_camera":{"basis":[[0,1,0],[1,0,0],[0,1,0],[0,0,-1]],"focal":1,"near":.03,"far":2000}}
    f=a/"Sector.scene.json";f.write_text(json.dumps(scene));assets.append(f)
    sha=lambda f:hashlib.sha256(f.read_bytes()).hexdigest()
    before=[sha(f) for f in assets]
    results=[]
    for mode,cap in (("full",8388608),("pressure",20000)):
        d=out/mode;d.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
        env.update(PLUSD_LVC="1",PLUSD_LVC_FADE="1",PLUSD_LVC_QA="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_WORKERS="2",PLUSD_VK_FRAMES="240",
            PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS="60",PLUSD_VK_FENCE_TRACE=str(d/"fence.csv"),PLUSD_LVC_CAP_BYTES=str(cap),PLUSD_LVC_QA_OUTPUT=str(d))
        with (d/"run.log").open("wb") as log:
            subprocess.run([str(exe),"--project",str(project),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT,check=True,timeout=100)
        log=(d/"run.log").read_text(encoding="utf8",errors="replace")
        assert "240 frames presentados" in log and not re.search(r"Validation Error|VUID-.*ERROR",log)
        assert before==[sha(f) for f in assets]
        selects=re.findall(r"LVC_SELECT id=(\d+) tier=(\w+) requested=(\w+) overlap=(\d+) cap=(\d+)",log)
        swaps=re.findall(r"LVC_SWAP id=(\d+) tier=(\w+) triangles=(\d+) old_token=(\d+) new_token=Some\((\d+)\) reserved=(\d+)",log)
        checkpoint=[tuple(map(int,x)) for x in re.findall(r"LVC_MULTI_QA frame=(\d+) indices=(\d+) (\d+) (\d+)",log)]
        assert selects[0][:2]==("1","Medium"),selects
        assert checkpoint==[(119,384 if mode=="full" else 96,384,96),(239,96,96,384)],checkpoint
        assert [int(x[0]) for x in swaps][:2]==([1,0] if mode=="full" else [1,1]),swaps
        assert any(x[:2]==("2","Medium") for x in swaps)
        budgets=[tuple(map(int,x)) for x in re.findall(r"LVC_GLOBAL reserved=(\d+) cap=(\d+) objects=(\d+)",log)]
        assert budgets and all(n<=c==cap and o==3 for n,c,o in budgets)
        trace=list(csv.DictReader((d/"fence.csv").open()))
        for _,_,_,old,_,_ in swaps:
            a1=[x for x in trace if x["mesh"]==old and x["event"]=="defer"]
            b1=[x for x in trace if x["mesh"]==old and x["event"]=="release"]
            assert len(a1)==len(b1)==1 and int(b1[0]["seq"])>int(a1[0]["seq"]) and int(b1[0]["completed"])>=int(a1[0]["epoch"])
        assert len(re.findall(r"LVC_BASE id=",log))==3
        result={"mode":mode,"cap":cap,"selects":selects,"swaps":swaps,"checkpoints":checkpoint,"peak_payload":max(x[0] for x in budgets),"trace_rows":len(trace)}
        results.append(result);print(json.dumps(result),flush=True)
    (out/"result.json").write_text(json.dumps(results,indent=2))
if __name__=="__main__":main()

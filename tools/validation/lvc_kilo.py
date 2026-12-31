"""Scale original Blender Sentinel from authored 25.88 m to exactly 180 km.
Modes: half/full on actual diagnostic raster, full normal/fade as later proof.
"""
import csv,hashlib,json,math,os,pathlib,re,struct,subprocess,sys
from PIL import Image
def main():
    root,exe,source,out=(pathlib.Path(x).resolve() for x in sys.argv[1:5])
    out.mkdir(exist_ok=False)
    project=out/"QA-LVC-Kilo";a=project/"Assets";a.mkdir(parents=True);(project/"ProjectSettings").mkdir()
    m=json.loads((source/"authoring.json").read_text())["models"][2]
    assert m["kind"]=="Sentinel"
    lo,hi=m["tiers"][2]["bounds"]
    scale=180000./(hi[1]-lo[1]);cx=(lo[0]+hi[0])/2;cz=(lo[2]+hi[2])/2
    tiers=[]
    for tier,src in zip(("low","medium","high"),m["tiers"]):
        raw=bytearray((source/"Assets"/src["file"]).read_bytes())
        assert raw[:4]==b"ASH2"
        n=struct.unpack_from("<I",raw,4)[0]
        coords=[]
        for i in range(n):
            o=12+48*i;x,y,z=struct.unpack_from("<3f",raw,o)
            struct.pack_into("<3f",raw,o,(x-cx)*scale,(y-lo[1])*scale,(z-cz)*scale)
            coords.append(struct.unpack_from("<3f",raw,o))
        b=[[fn(v[j] for v in coords) for j in range(3)] for fn in (min,max)]
        file=a/f"kilo-{tier}.ashmesh";file.write_bytes(raw)
        tiers.append({"file":file.name,"bounds":b,"error_m":0. if tier=="high" else src["error_m"]*scale+.05,"triangles":src["triangles"],"payload":src["gpu_bytes"]})
    b=tiers[2]["bounds"];assert b[0][1]==0. and b[1][1]==180000.,b
    layer={"file":tiers[2]["file"],"material":438,"bounds":[b[0][0],b[0][2],b[1][0],b[1][2]],"lvc":{"version":1,"low":{"file":tiers[0]["file"],"error_m":tiers[0]["error_m"]},"medium":{"file":tiers[1]["file"],"error_m":tiers[1]["error_m"]},"bounds3":b,"importance":1.5}}
    scene={"origin":[0,0],"step":[32,32],"shape":[65,65],"heights":[0]*4225,"water":[-30,-30,-25,-25,-2],
           "props":{"source":"kilo placeholder","vertices":[[0,0,0,0,1,0,.5,.5,.5],[1,0,0,0,1,0,.5,.5,.5],[0,0,1,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]},
           "layers":[layer],"authored_camera":{"basis":[[0,2,0],[1,0,0],[0,1,0],[0,0,-1]],"focal":1,"near":.03,"far":2000}}
    (a/"Sector.scene.json").write_text(json.dumps(scene))
    (project/"ProjectSettings/Project.json").write_text(json.dumps({"format_version":1,"name":"QA-LVC-Kilo","start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
    assets=list(a.glob("*"));before={str(f):hashlib.sha256(f.read_bytes()).hexdigest() for f in assets}
    validation=subprocess.run([str(exe),"--validate-lvc",str(project)],cwd=root,capture_output=True,text=True,encoding="utf8",errors="replace",check=True,timeout=30)
    (out/"validated.json").write_text(validation.stdout)
    eye = "--eye" in sys.argv[5:]
    modes=[("eye-albedo",True,True)] if eye else ([("half-albedo",False,True),("full-albedo",True,True)] if "--baseline" in sys.argv[5:] else [("full-normal",True,False)])
    results=[]
    for tag,full,diagnostic in modes:
        d=out/tag;d.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
        env.update(PLUSD_LVC="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_WORKERS="2",PLUSD_VK_FRAMES="320",PLUSD_LVC_QA="1",PLUSD_LVC_KILO_QA="1",
          PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS="60",PLUSD_VK_FENCE_TRACE=str(d/"fence.csv"),PLUSD_LVC_QA_OUTPUT=str(d))
        if full:env["PLUSD_LONG_RANGE_GEOMETRY"]="1"
        if eye:env["PLUSD_LVC_KILO_EYE"]="1"
        if diagnostic:env["PLUSD_LVC_KILO_ALBEDO"]="1"
        else:env["PLUSD_LVC_FADE"]="1"
        with (d/"run.log").open("wb") as f:
            subprocess.run([str(exe),"--project",str(project),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=180)
        log=(d/"run.log").read_text(encoding="utf8",errors="replace")
        assert "320 frames presentados" in log and not re.search(r"Validation Error|VUID-.*ERROR",log)
        checks=[{"frame":int(f),"indices":int(n),"depth":v,"covered":int(c),"camera_z":float(z)} for f,n,v,c,z in re.findall(r"LVC_KILO_QA frame=(\d+) indices=(\d+) depth=([^ ]+) covered=(\d+) camera_z=([^\n\r]+)",log)]
        assert [c["indices"] for c in checks]==[1116,2268,7452,1116],checks
        if eye:
            assert all(math.isfinite(float(c["depth"])) for c in checks),checks
            assert checks[2]["covered"]>0 and float(checks[2]["depth"])>65504,checks
            assert checks[2]["camera_z"]==checks[3]["camera_z"] and checks[3]["covered"]==0,checks
        elif full:
            depths=[float(c["depth"]) for c in checks]
            assert all(math.isfinite(z) and z>65504 and abs(z-c["camera_z"])<30000 and c["covered"]>0 for z,c in zip(depths,checks)),checks
        else:assert all(float(c["depth"])>=65504 and c["covered"]>0 for c in checks),checks
        swaps=re.findall(r"LVC_SWAP id=0 tier=(\w+) triangles=(\d+) old_token=(\d+) new_token=Some\((\d+)\) reserved=(\d+)",log)
        assert [x[0] for x in swaps]==["Medium","High","Low"],swaps
        trace=list(csv.DictReader((d/"fence.csv").open()))
        for _,_,old,_,_ in swaps:
            a1=[x for x in trace if x["mesh"]==old and x["event"]=="defer"];b1=[x for x in trace if x["mesh"]==old and x["event"]=="release"]
            assert len(a1)==len(b1)==1 and int(b1[0]["completed"])>=int(a1[0]["epoch"])
        for c in checks:
            im=Image.open(d/f"kilo-{c['frame']:03}.png").convert("RGB")
            c["center_rgb"]=im.getpixel((640,360))
        results.append({"mode":tag,"checks":checks,"swaps":swaps,"trace_rows":len(trace)})
        print(json.dumps(results[-1]),flush=True)
    assert all(hashlib.sha256(pathlib.Path(f).read_bytes()).hexdigest()==v for f,v in before.items())
    (out/"result.json").write_text(json.dumps({"height_m":b[1][1]-b[0][1],"scale":scale,"tiers":tiers,"results":results},indent=2))
if __name__=="__main__":main()

"""Exact per-cascade reuse with changing camera. All geometry synthetic."""
import json,os,pathlib,re,subprocess,sys,hashlib
from PIL import Image,ImageChops
def main():
    root,exe,out=(pathlib.Path(x).resolve() for x in sys.argv[1:4]);out.mkdir(exist_ok=False)
    pr=out/"QA-LVC-Kilo";a=pr/"Assets";a.mkdir(parents=True);(pr/"ProjectSettings").mkdir()
    verts=[];idx=[]
    def box(x,y,z,w,h,d,col):
        pts=[(x+i*w,y+j*h,z+k*d) for k in (-.5,.5) for j in (0,1) for i in (-.5,.5)]
        for face,n in (((0,2,3,1),(0,0,-1)),((4,5,7,6),(0,0,1)),((0,4,6,2),(-1,0,0)),((1,3,7,5),(1,0,0)),((0,1,5,4),(0,-1,0)),((2,6,7,3),(0,1,0))):
            base=len(verts)
            verts.extend([list(pts[q])+list(n)+list(col) for q in face]);idx.extend([base,base+1,base+2,base,base+2,base+3])
    for z,scale in ((-8,1),(-32,3),(-76,6),(-112,9)):
        for j in range(-3,4):
            box(j*scale*2.5,0,z,scale,scale*(2+(j%3)),scale,(.4,.45,.5))
    scene={"origin":[0,0],"step":[8,8],"shape":[65,65],"heights":[0]*4225,"water":[-30,-30,-25,-25,-2],
         "props":{"source":"original shadow bank","vertices":verts,"indices":idx,"placements":[[0,0,0]]},
         "authored_camera":{"basis":[[0,2.2,0],[1,0,0],[0,1,0],[0,0,-1]],"focal":1,"near":.1,"far":300}}
    (a/"Sector.scene.json").write_text(json.dumps(scene))
    (pr/"ProjectSettings/Project.json").write_text(json.dumps({"format_version":1,"name":"QA-LVC-Kilo","start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
    results=[]
    for diagnostic in (True,False):
        for regional,repeat in ((False,False),(True,False)) if diagnostic else ((False,False),(True,False),(False,True)):
            tag=("shadow" if diagnostic else "normal")+("-regional" if regional else "-control")+("-repeat" if repeat else "")
            d=out/tag;d.mkdir();env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
            env.update(PLUSD_LVC="1",PLUSD_STREAM_ASYNC="1",PLUSD_VK_FRAMES="320",PLUSD_LVC_QA="1",PLUSD_VK_ENTRADA_FIJA="1",
                PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS="60",PLUSD_LVC_QA_OUTPUT=str(d),PLUSD_SHADOW_CASCADE_QA="1",
                PLUSD_SHADOW_CACHE="1",PLUSD_SHADOW_CASCADE_TRACE="1",PLUSD_GPU_TIMINGS="1")
            if diagnostic:env["PLUSD_SHADOW_CASCADE_DIAG"]="1"
            if regional:env["PLUSD_SHADOW_CASCADE_CACHE"]="1"
            with (d/"run.log").open("wb") as f:
                subprocess.run([str(exe),"--project",str(pr),"--resolution","1280x720","--surface-quality","standard"],
                    cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=180)
            log=(d/"run.log").read_text(encoding="utf8",errors="replace")
            assert "320 frames presentados" in log and not re.search(r"Validation Error|VUID-.*ERROR",log)
            rows=[tuple(map(int,x)) for x in re.findall(r"LVC_SHADOW_CADENCE near=(\d) mid=(\d) far=(\d)",log)]
            assert len(rows)==320,len(rows)
            phases=[[sum(x[i] for x in rows[f:f+80]) for i in range(3)] for f in range(0,320,80)]
            partial=sum(0<sum(x)<3 for x in rows)
            results.append({"tag":tag,"hits":phases,"partial_frames":partial,"gpu":[s for s in log.splitlines() if "PlusD passes_ms" in s]})
    comparisons=[]
    for profile,target in (("shadow","shadow-regional"),("normal","normal-regional"),("normal","normal-control-repeat")):
        for frame in (79,159,239,319):
            p=out/(profile+"-control")/f"shadow-{frame:03}.png";q=out/target/f"shadow-{frame:03}.png"
            x=Image.open(p).convert("RGB");y=Image.open(q).convert("RGB")
            diff=ImageChops.difference(x,y)
            channels=diff.split();peak=ImageChops.lighter(ImageChops.lighter(channels[0],channels[1]),channels[2])
            exact=peak.histogram()[0]/(x.width*x.height)
            comparisons.append({"profile":profile,"target":target,"frame":frame,"exact_fraction":exact,"max":max(v[1] for v in diff.getextrema())})
    report={"runs":results,"comparisons":comparisons};(out/"result.json").write_text(json.dumps(report,indent=2))
    print(json.dumps(report))
    # Shadow visibility itself must be bit-identical. Normal A/B and A/A
    # each stay within one RGB8 code; do not attribute renderer variation
    # to the candidate without the repeated control.
    assert all(x["max"]==0 for x in comparisons if x["profile"]=="shadow"),comparisons
    assert all(x["max"]<=1 for x in comparisons if x["profile"]=="normal"),comparisons
    assert all(x["partial_frames"]>0 for x in results if "regional" in x["tag"]),results
if __name__=="__main__":main()

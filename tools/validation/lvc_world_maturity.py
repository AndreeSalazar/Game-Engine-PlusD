"""World-space probe grid and offscreen shadow invalidation, physical Vulkan."""
import json,os,pathlib,re,subprocess,sys
from PIL import Image,ImageChops
def compare(a,b):
    x=Image.open(a).convert("RGB");y=Image.open(b).convert("RGB")
    d=ImageChops.difference(x,y);channels=d.split();peak=ImageChops.lighter(ImageChops.lighter(channels[0],channels[1]),channels[2]);h=peak.histogram()
    return {"exact":h[0]/(x.width*x.height),"max":max(i for i,n in enumerate(h) if n),"changed":x.width*x.height-h[0]}
def project(out,scene):
    p=out/"QA-LVC-Kilo";a=p/"Assets";a.mkdir(parents=True);(p/"ProjectSettings").mkdir()
    (a/"Sector.scene.json").write_text(json.dumps(scene))
    (p/"ProjectSettings/Project.json").write_text(json.dumps({"format_version":1,"name":"QA-LVC-Kilo","start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
    return p
def run(root,exe,pr,d,flags):
    d.mkdir();env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
    env.update(PLUSD_LVC="1",PLUSD_STREAM_ASYNC="1",PLUSD_VK_FRAMES="320",PLUSD_LVC_QA="1",PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS="60",PLUSD_LVC_QA_OUTPUT=str(d),PLUSD_GPU_TIMINGS="1")
    env.update(flags)
    with (d/"run.log").open("wb") as f:
        subprocess.run([str(exe),"--project",str(pr),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=180)
    log=(d/"run.log").read_text(encoding="utf8",errors="replace")
    assert "320 frames presentados" in log and not re.search(r"Validation Error|VUID-.*ERROR",log)
    return log
def main():
    root,exe,source,out=(pathlib.Path(x).resolve() for x in sys.argv[1:5]);out.mkdir(exist_ok=False)
    original=json.loads(source.read_text())
    shadow=dict(original)
    shadow["props"]={"source":"flat receiver","vertices":[[0,0,0,0,1,0,.5,.5,.5],[1,0,0,0,1,0,.5,.5,.5],[0,0,1,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]}
    ep=project(out/"event",shadow)
    es=[]
    for adaptive in (False,True):
        tag="event-regional" if adaptive else "event-fresh"
        flags={"PLUSD_SHADOW_EVENT_QA":"1","PLUSD_SHADOW_CASCADE_TRACE":"1"}
        if adaptive:flags.update(PLUSD_SHADOW_CACHE="1",PLUSD_SHADOW_CASCADE_CACHE="1")
        log=run(root,exe,ep,out/tag,flags)
        masks=[list(map(int,x)) for x in re.findall(r"LVC_SHADOW_CADENCE near=(\d) mid=(\d) far=(\d)",log)]
        assert len(masks)==320 and all(sum(masks[i])==0 for i in (0,80,160,240)),masks[::80]
        es.append({"tag":tag,"hits":sum(map(sum,masks)),"event_masks":[masks[i] for i in (0,80,160,240)]})
    filenames=[f"shadow-{f:03}.png" for f in (79,159,239,319)]
    events=[compare(out/"event-fresh"/f,out/"event-regional"/f) for f in filenames]
    difference=[compare(out/"event-fresh"/a,out/"event-fresh"/b) for a,b in zip(filenames,filenames[1:])]
    print("EVENT",json.dumps({"runs":es,"compare":events,"fresh_transitions":difference}),flush=True)
    assert all(r["max"]==0 for r in events),events
    assert all(r["changed"]>100 for r in difference),difference
    assert es[1]["hits"]>0,es
    world=dict(original)
    world["irradiance_probes"]=[{"position":[(i%4-1.5)*25,2,-5-25*(i//4)],"radius":6,"direction":[0,1,0],"strength":.85,"tint":[.3+.15*(i%4),.5,.85]} for i in range(16)]
    world["irradiance_occluders"]=[[[j*4-4,0,-10-j*2],[j*4-3,3,-9-j*2]] for j in range(4)]
    gp=project(out/"grid",world);gr=[]
    for tag,adaptive,diag in (("probe-control",False,True),("probe-grid",True,True),("normal-control",False,False),("normal-grid",True,False),("normal-repeat",False,False)):
        flags={"PLUSD_PROBE_TURN_QA":"1","PLUSD_PROBE_REGION_MASK":"1"}
        if adaptive:flags["PLUSD_PROBE_WORLD_GRID"]="1"
        if diag:flags["PLUSD_PROBE_GRID_DIAG"]="1"
        log=run(root,exe,gp,out/tag,flags)
        counts=re.findall(r"LVC_WORLD_PROBES cells=25 relations=(\d+) full=(\d+)",log)
        if adaptive:assert counts and all(int(a)<int(b) for a,b in counts),counts
        else:assert not counts
        gr.append({"tag":tag,"grid":counts,"passes":[l for l in log.splitlines() if "PlusD passes_ms" in l]})
    gc=[]
    for a,b in (("probe-control","probe-grid"),("normal-control","normal-grid"),("normal-control","normal-repeat")):
        for f in filenames:
            gc.append({"pair":a+"/"+b,"file":f,**compare(out/a/f,out/b/f)})
    image=Image.open(out/"probe-control"/filenames[0]).convert("RGB")
    nonzero=sum(1 for rgb in image.getdata() if any(rgb))
    assert nonzero>100,nonzero

    unchanged=compare(out/"probe-control"/filenames[0],out/"probe-control"/filenames[2])
    changed=compare(out/"probe-control"/filenames[2],out/"probe-control"/filenames[3])

    result={"probe_return":unchanged,"light_change":changed,"events":es,"event_comparisons":events,"fresh_transitions":difference,"grid":gr,"grid_comparisons":gc,"nonzero_probe_pixels":nonzero}
    (out/"result.json").write_text(json.dumps(result,indent=2));print("WORLD",json.dumps(result),flush=True)
    assert all(x["max"]<=1 for x in gc),gc
    assert unchanged["max"]<=1 and changed["changed"]>100,(unchanged,changed)
if __name__=="__main__":main()

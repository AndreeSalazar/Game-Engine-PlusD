"""Run AFTER installing candidate Rust files and compiling.
python area_light_history_qa.py <root> <vulkan.exe> <new-output-dir> [--temporal]
"""
import json,os,pathlib,re,subprocess,sys
from PIL import Image,ImageChops
def diff(a,b):
    a=Image.open(a).convert("RGB");b=Image.open(b).convert("RGB")
    assert a.size==b.size
    rgb=ImageChops.difference(a,b).split()
    hist=ImageChops.lighter(ImageChops.lighter(rgb[0],rgb[1]),rgb[2]).histogram()
    return {"changed":sum(hist[1:]),"max":max(i for i,n in enumerate(hist) if n),"pixels":sum(hist)}
def main():
    root,exe,out=(pathlib.Path(x).resolve() for x in sys.argv[1:4])
    temporal="--temporal" in sys.argv[4:]
    out.mkdir(exist_ok=False)
    project=out/"QA-LVC-Kilo";a=project/"Assets";a.mkdir(parents=True)
    settings=project/"ProjectSettings";settings.mkdir()
    scene={"origin":[0,0],"step":[8,8],"shape":[65,65],"heights":[0]*4225,
           "water":[-30,-30,-25,-25,-2],
           "props":{"source":"flat receiver","vertices":[[0,0,0,0,1,0,.5,.5,.5],[1,0,0,0,1,0,.5,.5,.5],[0,0,1,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]},
           "authored_camera":{"basis":[[0.,2.2,0.],[1.,0.,0.],[0.,1.,0.],[0.,0.,-1.]],"focal":1.,"near":.1,"far":300.}}
    (a/"Sector.scene.json").write_text(json.dumps(scene))
    (settings/"Project.json").write_text(json.dumps({"format_version":1,"name":"QA-LVC-Kilo","start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
    hint=out/"hint.rgba"
    if temporal:
        hint.write_bytes(bytes([255,0,0,255])*(320*180))
    captures=[0,79,80,159,160,239,240,319]
    result={}
    for tag,forced in (("hot",False),("forced",True)):
        d=out/tag; d.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
        env.update(PLUSD_LVC="1",PLUSD_STREAM_ASYNC="1",PLUSD_VK_FRAMES="320",PLUSD_LVC_QA="1",
                   PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS="60",PLUSD_LVC_QA_OUTPUT=str(d),
                   PLUSD_AREA_LIGHT_HISTORY_QA="1",PLUSD_SHADOW_CACHE="1",PLUSD_SHADOW_CASCADE_CACHE="1")
        if forced:env["PLUSD_AREA_LIGHT_FORCE_RESET"]="1"
        if temporal:env.update(PLUSD_RADIANCE_HINT=str(hint),PLUSD_RADIANCE_TEMPORAL="1")
        with (d/"run.log").open("wb") as f:
            subprocess.run([str(exe),"--project",str(project),"--resolution","1280x720","--surface-quality","standard"],
                           cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=180)
        log=(d/"run.log").read_text(encoding="utf8",errors="replace")
        assert "320 frames presentados" in log and not re.search(r"Validation Error|VUID-.*ERROR|SYNC-HAZARD",log)
        event_frames=re.findall(r"AREA_LIGHT_EVENT frame=(\d+)",log)
        assert event_frames==["0","80","160","240"],event_frames
        assert all((d/f"area-{n:03}.png").is_file() for n in captures)
        if temporal:
            assert "RADIANCE_POINTS ready" in log and "RADIANCE_TEMPORAL" in log
            result[tag+"_cache"]=[s for s in log.splitlines() if "RADIANCE_TEMPORAL" in s]
    result["hot_vs_fresh"]=[{"frame":n,**diff(out/"hot"/f"area-{n:03}.png",out/"forced"/f"area-{n:03}.png")} for n in captures]
    result["orientation_changes"]=[{"frame":n,**diff(out/"forced"/f"area-{n-1:03}.png",out/"forced"/f"area-{n:03}.png")} for n in (80,160,240)]
    result["temporal"]=temporal
    (out/"result.json").write_text(json.dumps(result,indent=2))
    print(json.dumps(result,indent=2))
    assert all(x["max"]<=1 for x in result["hot_vs_fresh"]),result
    assert all(x["changed"]>100 for x in result["orientation_changes"]),"Fixture must actually change light."
if __name__=="__main__":main()

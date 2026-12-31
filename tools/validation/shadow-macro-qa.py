"""Directional depth span pilot: physical Vulkan, 320 frames per route.
Use only after root authorizes GPU execution. No official game assets.
python shadow-macro-qa.py <worktree> <vulkan-exe> <new-output-dir>
"""
from pathlib import Path
import hashlib,json,os,re,subprocess,sys
from PIL import Image,ImageChops,ImageStat
def compare(a,b,roi=None):
    a=Image.open(a).convert("RGB");b=Image.open(b).convert("RGB")
    assert a.size==b.size==(1280,720)
    if roi:a=a.crop(roi);b=b.crop(roi)
    rgb=ImageChops.difference(a,b).split()
    hist=ImageChops.lighter(ImageChops.lighter(rgb[0],rgb[1]),rgb[2]).histogram()
    return {"pixels":sum(hist),"exact":hist[0],"changed":sum(hist[1:]),"max":max(i for i,n in enumerate(hist) if n),
            "a_mean":sum(ImageStat.Stat(a).mean)/3,"b_mean":sum(ImageStat.Stat(b).mean)/3}
def main():
    root,exe,out=(Path(x).resolve() for x in sys.argv[1:4])
    out.mkdir(exist_ok=False)
    project=out/"QA-LVC-Kilo";a=project/"Assets";a.mkdir(parents=True)
    ps=project/"ProjectSettings";ps.mkdir()
    scene={"origin":[0,0],"step":[8,8],"shape":[65,65],"heights":[0]*4225,
      "water":[-30,-30,-25,-25,-2],
      "props":{"source":"flat receiver","vertices":[[0,0,0,0,1,0,.5,.5,.5],[1,0,0,0,1,0,.5,.5,.5],[0,0,1,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]},
      "authored_camera":{"basis":[[0.,2.2,0.],[1.,0.,0.],[0.,1.,0.],[0.,0.,-1.]],"focal":1.,"near":.1,"far":300.}}
    (a/"Sector.scene.json").write_text(json.dumps(scene))
    (ps/"Project.json").write_text(json.dumps({"format_version":1,"name":"QA-LVC-Kilo","start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
    cases=(("legacy",False,None),("legacy-explicit",False,"800"),("macro",False,"4096"),("macro-cache",True,"4096"))
    result={};shots={}
    for name,cache,span in cases:
        d=out/name;d.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
        env.update(PLUSD_LVC="1",PLUSD_STREAM_ASYNC="1",PLUSD_VK_FRAMES="320",PLUSD_LVC_QA="1",PLUSD_SHADOW_MACRO_QA="1",
            PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS="60",PLUSD_LVC_QA_OUTPUT=str(d),PLUSD_SHADOW_CASCADE_TRACE="1")
        if span:env["PLUSD_SHADOW_DEPTH_SPAN"]=span
        if cache:env.update(PLUSD_SHADOW_CACHE="1",PLUSD_SHADOW_CASCADE_CACHE="1")
        with (d/"run.log").open("wb") as f:
            proc=subprocess.run([str(exe),"--project",str(project),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=180)
        log=(d/"run.log").read_text(encoding="utf8",errors="replace")
        assert proc.returncode==0 and "320 frames presentados" in log
        assert not re.search(r"Validation Error|VUID-.*ERROR|SYNC-HAZARD",log)
        assert f"SHADOW_DEPTH_SPAN span={span or '800'} metres" in log
        assert re.findall(r"MACRO_SHADOW_EVENT frame=(\d+)",log)==["0","80","160","240"]
        masks=[list(map(int,x)) for x in re.findall(r"LVC_SHADOW_CADENCE near=(\d) mid=(\d) far=(\d)",log)]
        assert len(masks)==320 and all(sum(masks[i])==0 for i in (0,80,160,240)),masks[::80]
        if cache:assert sum(map(sum,masks))>0
        shots[name]=[d/f"macro-shadow-{n:03}.png" for n in (79,159,239,319)]
        assert all(x.is_file() for x in shots[name])
        result[name]={"event_masks":[masks[i] for i in (0,80,160,240)],"cache_hits":sum(map(sum,masks)),
                      "sha256":[hashlib.sha256(x.read_bytes()).hexdigest() for x in shots[name]]}
    result["default_vs_explicit_800"]=[compare(a,b) for a,b in zip(shots["legacy"],shots["legacy-explicit"])]
    result["macro_fresh_vs_cache"]=[compare(a,b) for a,b in zip(shots["macro"],shots["macro-cache"])]
    roi=(240,400,1080,680)
    result["legacy_900m_vs_clear"]=[compare(shots["legacy"][i],shots["legacy"][2],roi) for i in (0,1)]
    result["macro_900m_vs_clear"]=[compare(shots["macro"][i],shots["macro"][2],roi) for i in (0,1)]
    result["macro_moved"] = compare(shots["macro"][0],shots["macro"][1],roi)
    result["macro_sun_changed"] = compare(shots["macro"][3],shots["macro"][2],roi)
    result["clear_legacy_vs_macro"] = compare(shots["legacy"][2],shots["macro"][2],roi)
    result["roi"]=roi
    (out/"result.json").write_text(json.dumps(result,indent=2))
    print(json.dumps(result,indent=2))
    assert all(x["max"]<=1 for x in result["default_vs_explicit_800"]+result["macro_fresh_vs_cache"]),result
    assert all(x["max"]<=1 for x in result["legacy_900m_vs_clear"]),result
    assert all(x["changed"]>100 and x["a_mean"]<x["b_mean"] for x in result["macro_900m_vs_clear"]),result
    assert result["macro_moved"]["changed"]>100 and result["macro_sun_changed"]["changed"]>100
    assert result["clear_legacy_vs_macro"]["max"]<=1,result
    print("PASS: 900m caster, moving/removal/light event; cache and legacy contracts")
if __name__=="__main__":main()

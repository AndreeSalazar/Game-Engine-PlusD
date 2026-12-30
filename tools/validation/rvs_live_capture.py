"""Run live RVS with real raster producer; all PNG readbacks are diagnostic only."""
import os,sys,subprocess,hashlib,json
from pathlib import Path
from PIL import Image,ImageChops
root=Path(sys.argv[1]).resolve();exe=Path(sys.argv[2]).resolve();master=Path(sys.argv[3]).resolve()
out=root/"No incluye"/"H5-RVS08";out.mkdir(exist_ok=False)
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_VALIDATION="1",VK_LAYER_VALIDATE_SYNC="1",PLUSD_VK_FRAMES="12",PLUSD_COMPARAR_PASEO="1",PLUSD_VK_ENTRADA_FIJA="1",PLUSD_GPU_TIMINGS="1")
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def capture(folder,name,stage,program,fixture):
    png=folder/(name+".png");env={**base,"PLUSD_VK_CAPTURA_PNG":str(png)}
    if stage is not None:env.update(PLUSD_RVS_LIVE="1",PLUSD_SHADOW_STAGE=stage)
    with (folder/(name+".log")).open("wb") as f:
        ret=subprocess.run([str(program),"--project",str(fixture)],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=90)
    log=(folder/(name+".log")).read_text(encoding="utf8",errors="replace")
    assert ret.returncode==0 and png.is_file() and "VUID-" not in log and "Validation Error" not in log,(name,log[-3000:])
    if stage is not None:assert "RVS_LIVE ready" in log,(name,log[-3000:])
    im=Image.open(png).convert("RGB");assert im.size==(1280,720)
    if stage is not None:assert im.getbbox() is not None
    row={"name":name,"sha256":sha(png),"timing":[l for l in log.splitlines() if "passes_ms" in l]}
    print(folder.name,row,flush=True);return row
def compare(a,b):
    ai=Image.open(a).convert("RGB");bi=Image.open(b).convert("RGB")
    diff=ImageChops.difference(ai,bi)
    hist=[max(p) for p in diff.getdata()]
    hist.sort()
    return {"pixels":len(hist),"exact":hist.count(0),"p95":hist[(len(hist)-1)*95//100],"max":hist[-1],"mae_max_channel":sum(hist)/len(hist)}
evidence=[]
for variant in ("smooth","gradient"):
    folder=out/variant;folder.mkdir()
    fixture=root/"No incluye"/("H5-RVS05-"+variant+"-1")/"Fixture"
    rows=[]
    for name,stage in [("native","rvs-live-native"),("native_repeat","rvs-live-native"),("selective","rvs-live-selective"),("selective_repeat","rvs-live-selective"),("mask","rvs-live-mask")]:
        rows.append(capture(folder,name,stage,exe,fixture))
    assert rows[0]["sha256"]==rows[1]["sha256"] and rows[2]["sha256"]==rows[3]["sha256"],"A/A B/B mismatch"
    rgb=Image.open(folder/"mask.png").convert("RGB")
    counts=rgb.getcolors(maxcolors=10000)
    assert counts is not None
    counts=sorted(counts,reverse=True)
    assert len(counts)==4,counts[:15]
    report={"variant":variant,"captures":rows,"ab":compare(folder/"native.png",folder/"selective.png"),"mask_rgb_counts":counts}
    if variant=="smooth":
        report["raster_master"]=capture(folder,"master-raster",None,master,fixture)
        report["raster_live"]=capture(folder,"live-raster","rvs-live-raster",exe,fixture)
        report["raster_ab"]=compare(folder/"master-raster.png",folder/"live-raster.png")
        assert report["raster_ab"]["exact"]==1280*720
    evidence.append(report)
    print("RESULT",json.dumps(report,indent=2),flush=True)
(out/"evidence.json").write_text(json.dumps(evidence,indent=2)+"\n")

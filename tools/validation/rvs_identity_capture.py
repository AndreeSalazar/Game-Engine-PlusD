"""RVS identity proof: distinct layers, same local index, one invalid plane."""
import os,json,struct,hashlib,subprocess,shutil,sys
from pathlib import Path
from collections import Counter
from PIL import Image,ImageChops
root=Path(sys.argv[1]).resolve();exe=Path(sys.argv[2]).resolve();master=Path(sys.argv[3]).resolve()
out=root/"No incluye"/"H5-RVS09";out.mkdir(exist_ok=False);fixture=out/"Fixture"
shutil.copytree(root/"No incluye/H5-RVS05-smooth-1/Fixture",fixture)
assets=fixture/"Assets";scene_path=assets/"CineRoom.scene.json";scene=json.loads(scene_path.read_text())
for name,x0,x1,y0,y1,bent in [("IdentityA",-.78,-.08,.8,1.55,False),("IdentityB",.08,.78,.8,1.55,False),("IdentityBent",-.35,.35,.18,.67,True)]:
    # Two planar boards with identical local vertex indices and authored material.
    verts=[]
    for i,(x,y) in enumerate([(x0,y0),(x1,y0),(x1,y1),(x0,y1)]):
        z=-.75 if not bent or i!=3 else -.55
        verts.extend([x,y,z,0.,0.,-1.,.43,.55,.64,.6,0.,.04])
    (assets/(name+".ashmesh")).write_bytes(struct.pack("<4sII",b"ASH2",4,6)+struct.pack("<48f",*verts)+struct.pack("<6I",0,2,1,0,3,2))
    scene["layers"].append({"file":name+".ashmesh","material":438,"bounds":[-2,-2,2,2],"cine_ray_group":False})
# Topology order differs from prior room fixture but each board remains planar.
scene_path.write_text(json.dumps(scene,indent=2)+"\n")
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_VALIDATION="1",VK_LAYER_VALIDATE_SYNC="1",PLUSD_VK_FRAMES="12",PLUSD_COMPARAR_PASEO="1",PLUSD_VK_ENTRADA_FIJA="1")
def capture(name,stage,program):
    png=out/(name+".png");env={**base,"PLUSD_VK_CAPTURA_PNG":str(png)}
    if stage:env.update(PLUSD_RVS_LIVE="1",PLUSD_SHADOW_STAGE=stage)
    with (out/(name+".log")).open("wb") as f:
        res=subprocess.run([str(program),"--project",str(fixture)],env=env,cwd=root,stdout=f,stderr=subprocess.STDOUT,timeout=90)
    log=(out/(name+".log")).read_text(encoding="utf8",errors="replace");assert res.returncode==0 and png.is_file() and "VUID-" not in log and "Validation Error" not in log,(name,log[-2500:])
    sha=hashlib.sha256(png.read_bytes()).hexdigest();print(name,sha,flush=True)
    return {"name":name,"sha256":sha,"identities":[l for l in log.splitlines() if "RVS_ID" in l]}
rows=[]
for name,stage,program in [("identity","rvs-live-identity",exe),("identity_repeat","rvs-live-identity",exe),("native","rvs-live-native",exe),("selective","rvs-live-selective",exe),("mask","rvs-live-mask",exe),("master-raster",None,master),("live-raster","rvs-live-raster",exe)]:
    rows.append(capture(name,stage,program))
assert rows[0]["sha256"]==rows[1]["sha256"]
assert any("layer=2 certified_vertices=4/4" in l for l in rows[0]["identities"])
assert any("layer=3 certified_vertices=4/4" in l for l in rows[0]["identities"])
assert any("layer=4 certified_vertices=0/4" in l for l in rows[0]["identities"])
lut=[(i/255)/12.92 if i/255<=.04045 else ((i/255+.055)/1.055)**2.4 for i in range(256)]
counts=Counter()
for r,g,b in Image.open(out/"identity.png").convert("RGB").getdata():
    ns=round(lut[r]*63)+64*round(lut[g]*63);local=round(lut[b]*63)
    counts[(ns,local)]+=1
assert counts[(3,1)]>100 and counts[(4,1)]>100 and not any(ns==5 for ns,l in counts),counts
def compare(a,b):
    d=ImageChops.difference(Image.open(out/(a+".png")).convert("RGB"),Image.open(out/(b+".png")).convert("RGB"));v=sorted(max(p) for p in d.getdata())
    return {"pixels":len(v),"exact":v.count(0),"max":v[-1],"p95":v[(len(v)-1)*95//100]}
raster=compare("master-raster","live-raster");assert raster["exact"]==1280*720,raster
ab=compare("native","selective")
e={"captures":rows,"id_counts":[{"namespace":ns,"local_low6":l,"pixels":v} for (ns,l),v in sorted(counts.items())],"raster":raster,"diagnostic_ab":ab}
(out/"evidence.json").write_text(json.dumps(e,indent=2)+"\n")
print(json.dumps(e,indent=2))

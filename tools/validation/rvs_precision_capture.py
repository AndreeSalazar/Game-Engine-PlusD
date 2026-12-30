"""Upgrade the same frozen RVS05 captures to 18-bit diagnostic RGB channels."""
import array,hashlib,json,math,os,subprocess,sys
from pathlib import Path
from PIL import Image
root=Path(sys.argv[1]).resolve(); exe=Path(sys.argv[2]).resolve()
out=root/"No incluye"/"H5-RVS05-precision";out.mkdir(exist_ok=False)
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
lut=[(i/255)/12.92 if i/255<=.04045 else ((i/255+.055)/1.055)**2.4 for i in range(256)]
def packed(rgb):
    digits=[round(lut[c]*63) for c in rgb]
    assert all(abs(lut[c]*63-d)<.32 for c,d in zip(rgb,digits)),rgb
    return digits[0]+64*digits[1]+4096*digits[2]
env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
env.update(PLUSD_VK_VALIDATION="1",VK_LAYER_VALIDATE_SYNC="1",PLUSD_VK_FRAMES="4",PLUSD_COMPARAR_PASEO="1",PLUSD_VK_ENTRADA_FIJA="1")
for variant in ("smooth","gradient"):
    src=root/"No incluye"/("H5-RVS05-"+variant+"-1")
    sub=out/variant;sub.mkdir()
    meta=json.loads((src/"capture.json").read_text())
    for name in ("face","normal","depth"):
        assert sha(src/(name+".png"))==next(x["sha256"] for x in meta["capture_sha256"] if x["name"]==name)
    assert sha(src/"Fixture"/"Assets"/"Room-PBR.ashmesh")==meta["mesh_sha256"]
    fixture=src/"Fixture"
    rows=[]
    for name,stage in [("r","rvs-direct-r18"),("g","rvs-direct-g18"),("b","rvs-direct-b18"),("r_repeat","rvs-direct-r18")]:
        dest=sub/(name+".png"); e={**env,"PLUSD_VK_CAPTURA_PNG":str(dest),"PLUSD_SHADOW_STAGE":stage}
        with (sub/(name+".log")).open("wb") as f:
            res=subprocess.run([str(exe),"--project",str(fixture)],cwd=root,env=e,stdout=f,stderr=subprocess.STDOUT,timeout=90)
        log=(sub/(name+".log")).read_text(encoding="utf8",errors="replace")
        assert res.returncode==0 and dest.is_file() and "VUID-" not in log and "Validation Error" not in log and "2 luces puntuales locales" in log,(name,log[-1500:])
        rows.append({"name":name,"sha256":sha(dest)});print(variant,name,rows[-1]["sha256"],flush=True)
    assert rows[0]["sha256"]==rows[3]["sha256"]
    images=[Image.open(sub/(n+".png")).convert("RGB") for n in ("r","g","b")]
    faces=Image.open(src/"face.png").convert("RGB")
    assert all(im.size==faces.size==(1280,720) for im in images)
    signal=array.array("f")
    for r,g,b,f in zip(*(im.getdata() for im in images),faces.getdata()):
        if packed(f)==0:
            signal.extend((0.,0.,0.,0.));continue
        vals=[packed(c)/262143 for c in (r,g,b)]
        assert all(0<=v<1 for v in vals)
        signal.extend((*[v/(1-v)/256 for v in vals],0.))
    raw=(src/"face-packet.bin").read_bytes()
    assert len(raw)==1280*720*48 and sha(src/"face-packet.bin")==meta["packet_sha256"]
    packet=sub/"face-packet18.bin"
    with packet.open("wb") as f:
        signal.tofile(f);f.write(raw[1280*720*16:])
    evidence={"source_packet":meta["packet_sha256"],"packet18_sha256":sha(packet),"capture_sha256":rows,"encoding":"18 bit packed direct RGB per channel, unchanged face/normal/depth"}
    (sub/"capture.json").write_text(json.dumps(evidence,indent=2)+"\n")
    with (sub/"audit.log").open("wb") as f:
        res=subprocess.run([str(exe),"--rvs-face-exam","1280","720",str(packet)],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=90)
    log=(sub/"audit.log").read_text(encoding="utf8",errors="replace")
    print(variant,log,flush=True);assert res.returncode==0 and "AA_exact=true" in log and "VUID-" not in log

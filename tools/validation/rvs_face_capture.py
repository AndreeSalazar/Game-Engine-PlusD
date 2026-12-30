"""Bounded local RVS diagnostics, only the authored CINE lab fixture."""
import array, hashlib, json, math, os, struct, subprocess, sys
from pathlib import Path
from PIL import Image

root=Path(sys.argv[1]).resolve()
exe=Path(sys.argv[2]).resolve()
fixture=root/"No incluye"/"H2-PT01"/"Fixture"
suffix=sys.argv[3] if len(sys.argv)>=4 else ""
variant=sys.argv[4] if len(sys.argv)==5 else "constant"
if len(sys.argv)>5 or variant not in ("constant","smooth","gradient"): raise ValueError("variant")
if suffix and not suffix.isdecimal(): raise ValueError("optional numeric run suffix")
stage="H5-RVS04-release" if variant=="constant" else "H5-RVS05-"+variant
out=root/"No incluye"/(stage+("-"+suffix if suffix else ""))
out.mkdir(exist_ok=False)
if variant!="constant":
    import shutil
    source=fixture
    fixture=out/"Fixture"
    shutil.copytree(source,fixture)
    lights=[{"position":[-1.4,2.2,-0.8],"radius":5.5,"color":[1.0,.6,.28],"lumens":2.0},
            {"position":[1.8,1.9,1.2],"radius":3.3,"color":[.3,.7,1.0],"lumens":1.2}]
    if variant=="gradient":
        lights[0]["position"]=[-0.4,1.8,0.7]
        lights[1]["position"]=[1.1,1.3,-1.2]
        # Authored smooth varying vertex albedo; no texture simulation.
        path=fixture/"Assets"/"Room-PBR.ashmesh"
        data=bytearray(path.read_bytes())
        _,nv,_=struct.unpack_from("<4sII",data)
        for i in range(nv):
            at=12+i*48+6*4
            color=struct.unpack_from("<3f",data,at)
            gain=(.45,1.,.72,.85)[i%4]
            struct.pack_into("<3f",data,at,*(c*gain for c in color))
        path.write_bytes(data)
    (fixture/"Assets"/"CineRoom.scene.lights.json").write_text(json.dumps(lights,indent=2))
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
# Audit the actual source topology: disjoint quads, identical authored channels.
mesh=fixture/"Assets"/"Room-PBR.ashmesh"
b=mesh.read_bytes()
magic,nv,ni=struct.unpack_from("<4sII",b)
assert magic==b"ASH2" and nv==56 and ni==84
vertices=list(struct.iter_unpack("<12f",b[12:12+nv*48]))
indices=list(struct.unpack_from("<"+"I"*ni,b,12+nv*48))
for face in range(nv//4):
    k=4*face
    assert indices[6*face:6*face+6]==[k,k+1,k+2,k,k+2,k+3]
    v=vertices[k:k+4]
    assert all(x[3:6]==v[0][3:6] and x[9:]==v[0][9:] for x in v)
    if variant!="gradient": assert all(x[6:9]==v[0][6:9] for x in v)
    a=v[0]; n=a[3:6]
    assert all(abs(sum((x[j]-a[j])*n[j] for j in range(3)))<1e-6 for x in v)
env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
env.update(PLUSD_VK_VALIDATION="1",VK_LAYER_VALIDATE_SYNC="1",PLUSD_VK_FRAMES="4",PLUSD_COMPARAR_PASEO="1",PLUSD_VK_ENTRADA_FIJA="1")
rows=[]
for name,stage in [("direct","rvs-direct"),("face","rvs-face"),("normal","rvs-normal"),("depth","rvs-depth"),("direct_repeat","rvs-direct"),("face_repeat","rvs-face")]:
    dest=out/(name+".png")
    e={**env,"PLUSD_VK_CAPTURA_PNG":str(dest),"PLUSD_SHADOW_STAGE":stage}
    with (out/(name+".log")).open("wb") as f:
        res=subprocess.run([str(exe),"--project",str(fixture)],cwd=root,env=e,stdout=f,stderr=subprocess.STDOUT,timeout=90)
    log=(out/(name+".log")).read_text(encoding="utf8",errors="replace")
    assert res.returncode==0 and dest.is_file(),(name,log[-3000:])
    assert not any(x in log for x in ("Validation Error","VUID-")),(name,log[-3000:])
    if variant!="constant": assert "2 luces puntuales locales" in log,(name,log[-3000:])
    im=Image.open(dest).convert("RGB")
    assert im.size==(1280,720) and im.getbbox() is not None,name
    rows.append({"name":name,"sha256":sha(dest)})
    print(name,rows[-1]["sha256"],flush=True)
assert sha(out/"direct.png")==sha(out/"direct_repeat.png")
assert sha(out/"face.png")==sha(out/"face_repeat.png")
lut=[(i/255)/12.92 if i/255<=.04045 else ((i/255+.055)/1.055)**2.4 for i in range(256)]
def packed(rgb):
    digits=[round(lut[c]*63) for c in rgb]
    assert all(abs(lut[c]*63-d)<.32 for c,d in zip(rgb,digits)),rgb
    return digits[0]+64*digits[1]+4096*digits[2]
imgs=[Image.open(out/(n+".png")).convert("RGB") for n in ("direct","face","normal","depth")]
signal=array.array("f"); geo=array.array("f"); tags=array.array("f"); seen={}; face_colors={}
for direct,face,normal,depth in zip(*(im.getdata() for im in imgs)):
    identity=packed(face)
    if not identity:
        signal.extend((0.,0.,0.,0.));geo.extend((0.,0.,0.,0.));tags.extend((0.,0.,0.,0.))
        continue
    assert max(direct)<255
    s=[lut[c]/max(1.-lut[c],1e-12)/256 for c in direct]
    norm=[2*lut[c]-1 for c in normal]; d=math.sqrt(sum(x*x for x in norm))
    assert .96<d<1.04,(normal,d)
    z=packed(depth)/262143
    assert 0<z<1
    signal.extend((*s,0.));geo.extend((*[x/d for x in norm],10*z/(1-z)));tags.extend((float(identity),0.,0.,1.))
    seen[identity]=seen.get(identity,0)+1
    face_colors.setdefault(identity,set()).add(direct)
assert 2<=len(seen)<=14,seen
assert len({i%4 for i in seen})==1 and max(seen)-min(seen)<=52,seen
if variant!="constant": assert max(map(len,face_colors.values()))>32,face_colors.keys()
packet=out/"face-packet.bin"
with packet.open("wb") as f:
    for buf in (signal,geo,tags):buf.tofile(f)
meta={"mesh_sha256":sha(mesh),"face_topology":"14 disjoint quads, 28 triangles, one provoking vertex per face; normal and PBR channels constant","variant":variant,"color_variants_by_face":{i:len(c) for i,c in face_colors.items()},"capture_sha256":rows,"id_histogram":seen,"packet_sha256":sha(packet),"encoding":"sRGB PNG; packed 18-bit face/depth; normalized quantized normals; direct diffuse rational x256","size":[1280,720]}
(out/"capture.json").write_text(json.dumps(meta,indent=2)+"\n")
print(json.dumps(meta,indent=2))
with (out/"audit.log").open("wb") as f:
    res=subprocess.run([str(exe),"--rvs-face-exam","1280","720",str(packet)],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=90)
log=(out/"audit.log").read_text(encoding="utf8",errors="replace")
print(log)
assert res.returncode==0 and "AA_exact=true" in log and "VUID-" not in log

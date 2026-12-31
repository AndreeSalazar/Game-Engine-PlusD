"""RT diffuse sample LOD: short physical A/B and stress profile, synthetic assets."""
import argparse,json,pathlib,re,statistics,struct,subprocess,sys,os,shutil
from PIL import Image,ImageChops,ImageStat

def camera(project,preset):
    f=project/"Assets/CineRoom.scene.json"
    s=json.loads(f.read_text())
    if preset!="near":
        s["authored_camera"]["basis"]=[[0.,1.35,-60.],[-1.,0.,0.],[0.,1.,0.],[0.,0.,1.]]
        s["authored_camera"]["focal"]=1.0 if preset=="far" else 10.0
        s["authored_camera"]["far"]=150
    f.write_text(json.dumps(s))

def stress(near,dst):
    shutil.copytree(near,dst)
    a=dst/"Assets"
    for name in ("Room-PBR.ashmesh","Emitters.ashmesh"):
        p=a/name;data=p.read_bytes();magic,nv,ni=struct.unpack_from("<4sII",data)
        assert magic in (b"ASH1",b"ASH2")
        step=48 if magic==b"ASH2" else 36
        assert len(data)==12+nv*step+ni*4
        vs=[struct.unpack_from("<"+"f"*(step//4),data,12+i*step) for i in range(nv)]
        ix=struct.unpack_from("<"+"I"*ni,data,12+nv*step)
        result=bytearray();ids=[]
        for y in range(5):
            for x in range(10):
                base=(y*10+x)*nv;off=((x-4.5)*7.,y*3.5,0.)
                for v in vs:
                    result.extend(struct.pack("<"+"f"*len(v),*(tuple(v[k]+off[k] for k in range(3))+v[3:])))
                ids.extend(base+i for i in ix)
        p.write_bytes(struct.pack("<4sII",magic,nv*50,ni*50)+result+struct.pack("<"+"I"*len(ids),*ids))
    f=a/"CineRoom.scene.json";s=json.loads(f.read_text())
    s["authored_camera"]["basis"]=[[0.,8.,-45.],[-1.,0.,0.],[0.,1.,0.],[0.,0.,1.]]
    s["authored_camera"]["focal"]=1.;s["authored_camera"]["far"]=160.
    for l in s["layers"]:l["bounds"]=[-40,-16,40,16]
    f.write_text(json.dumps(s))

def run(root,exe,project,out,name,on,profile=False):
    log=out/(name+".log")
    env={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    env.update(PLUSD_CINE_EMISSION="4",PLUSD_CINE_INDIRECT="2",PLUSD_VK_ENTRADA_FIJA="1",
               PLUSD_MAX_FPS="60",PLUSD_VK_FRAMES="240" if profile else "36",PLUSD_RT_LOD_RAYS="1" if on else "0")
    if profile:env["PLUSD_GPU_TIMINGS"]="1"
    else:env.update(PLUSD_VK_VALIDATION="1",PLUSD_VK_CAPTURA_PNG=str(out/(name+".png")))
    with log.open("xb") as f:
        proc=subprocess.run([str(exe),"--project",str(project),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=180)
    t=log.read_text(encoding="utf8",errors="replace")
    assert proc.returncode==0 and f'{"240" if profile else "36"} frames presentados' in t and "indirect mode 2" in t,t[-3000:]
    assert not any(x in t for x in ("Validation Error","VUID-","CINE fallback")),t[-3000:]
    assert ("RT_LOD_RAYS active" in t)==on
    if profile:
        values=[float(x) for x in re.findall(r"PlusD passes_ms[^\n]*? scene=([\d.]+)",t)]
        assert len(values)>=2
        return values[-2:]

def compare(a,b,box):
    a=Image.open(a).convert("RGB");b=Image.open(b).convert("RGB")
    if box:a=a.crop(box);b=b.crop(box)
    diff=ImageChops.difference(a,b);c=diff.split();pk=ImageChops.lighter(ImageChops.lighter(c[0],c[1]),c[2]);h=pk.histogram();n=a.width*a.height
    return dict(exact=h[0]/n,within1=sum(h[:2])/n,mae=sum(ImageStat.Stat(diff).mean)/3,peak=max(i for i,v in enumerate(h) if v))

def main():
    ap=argparse.ArgumentParser(__doc__);ap.add_argument("root",type=pathlib.Path);ap.add_argument("exe",type=pathlib.Path);ap.add_argument("out",type=pathlib.Path)
    args=ap.parse_args();root,exe,out=(p.resolve() for p in (args.root,args.exe,args.out));out.mkdir()
    for name in ("near","far","zoom"):
        pr=out/name;pr.mkdir()
        subprocess.run([sys.executable,str(root/"tools/validation/cine-room-fixture.py"),str(pr)],check=True)
        camera(pr,name)
    stress(out/"near",out/"stress")
    result={"visual":{},"profile":{}}
    boxes={"near":(200,90,1090,690),"far":(619,351,662,371),"zoom":(435,275,844,445),"stress":(340,285,940,435)}
    for name,box in boxes.items():
        for mode in ("base","lod"):run(root,exe,out/name,out,f"{name}-{mode}",mode=="lod")
        a,b=(out/f"{name}-{mode}.png" for mode in ("base","lod"))
        result["visual"][name]={"full":compare(a,b,None),"roi":compare(a,b,box)}
    for case in ("a1","b1","b2","a2"):result["profile"][case]=run(root,exe,out/"stress",out,"stress-profile-"+case,case.startswith("b"),True)
    a=statistics.median(result["profile"]["a1"]+result["profile"]["a2"]);b=statistics.median(result["profile"]["b1"]+result["profile"]["b2"])
    result["scene_median_ms"]={"base":a,"lod":b,"saving_percent":100*(a-b)/a}
    (out/"result.json").write_text(json.dumps(result,indent=2))
    assert result["visual"]["near"]["roi"]["within1"]>=.999, result["visual"]["near"]
    print(json.dumps(result,indent=2))
if __name__=="__main__":main()

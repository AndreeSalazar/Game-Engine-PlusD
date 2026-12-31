"""Short physical RT/SSR handoff test, using a synthetic wet road."""
import json, math, os, pathlib, subprocess, sys
from PIL import Image, ImageChops
from wet_material_fixture import write_atlas

def fixture(root, eye):
    a=root/"Assets"; a.mkdir(parents=True); (root/"ProjectSettings").mkdir()
    palette=[{"rgb":[128,128,128],"wet":True,"atlas_tile":0},
             {"rgb":[255,90,45],"glow":5.0},
             {"rgb":[70,160,220],"glow":4.0}]
    boxes=[[-160,-2,-256,160,0,256,1],[-75,2,-96,0,48,-94,2],[0,2,-96,75,48,-94,3]]
    (a/"Surfaces.vxl").write_text(json.dumps({"version":1,"cell":.125,"palette":palette,"boxes":boxes}))
    write_atlas(a/"Surfaces.color.rgba",[(128,128,128,255)]*4)
    write_atlas(a/"Surfaces.surface.rgba",[(128,128,38,0)]*4)
    angle=math.radians(12); c=math.cos(angle); s=math.sin(angle)
    scene={"origin":[0,0],"shape":[65,65],"step":[2,2],"heights":[-2]*4225,
           "water":[-30,-30,-25,-25,-4],
           "props":{"source":"placeholder","vertices":[[40,0,40,0,1,0,.5,.5,.5],[41,0,40,0,1,0,.5,.5,.5],[40,0,41,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]},
           "layers":[{"file":"Surfaces.vxl","material":437,"bounds":[-20,-32,20,32]}],
           "authored_camera":{"basis":[[0,2,eye],[1,0,0],[0,c,-s],[0,-s,-c]],"focal":1.5,"near":.03,"far":150,"start_seconds":.25,"playback_rate":0},
           "daylight":{"weather":"clear","hour":22,"dir":[0,1,0],"dir_col":[.4,.5,.7],"sky_col":[.08,.09,.12],"dir_strength":.03,"ambient":.12,"cloud_cover":0.0,"exposure_ev":0}}
    (a/"Sector.scene.json").write_text(json.dumps(scene))
    (root/"ProjectSettings"/"Project.json").write_text(json.dumps({"format_version":1,"name":"QA RT-SSR","start_scene":"Assets/Sector.scene.json","window_size":[1280,720],"surface_quality":"high","max_fps":60}))

def run(exe, project, out, name, enabled, diag):
    env={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    env.update(PLUSD_LIGHTING="selective",PLUSD_RT_SSR_BLEND=str(int(enabled)),PLUSD_RT_LOD="1",PLUSD_VK_ENTRADA_FIJA="1",
               PLUSD_VK_FRAMES="36",PLUSD_MAX_FPS="60",PLUSD_VK_VALIDATION="1",
               PLUSD_VK_CAPTURA_PNG=str(out/(name+".png")))
    if diag: env["PLUSD_SHADOW_STAGE"]=diag
    log=out/(name+".log")
    with log.open("xb") as f:
        r=subprocess.run([str(exe),"--project",str(project),"--resolution","1280x720"],env=env,stdout=f,stderr=subprocess.STDOUT,timeout=150)
    t=log.read_text(encoding="utf8",errors="replace")
    assert r.returncode==0 and "36 frames presentados" in t and "software BVH" in t,t[-2500:]
    assert not any(x in t for x in ("Validation Error","VUID-")),t[-2500:]
    assert ("RT_SSR_BLEND active" in t)==enabled
    return Image.open(out/(name+".png")).convert("RGB")

def main():
    exe,out=(pathlib.Path(x).resolve() for x in sys.argv[1:]);out.mkdir()
    result={}
    for eye in (9,20,26):
        p=out/str(eye);fixture(p,eye);images={}
        for mode in (False,True):
            for diag in ("ray-hit","reflections",None):
                name=f"{eye}-{int(mode)}-{diag or 'final'}"
                images[mode,diag]=run(exe,p,out,name,mode,diag)
        ray0,ray1=(images[x,"ray-hit"] for x in (False,True))
        assert ImageChops.difference(ray0,ray1).getbbox() is None
        a,b=images[False,"reflections"],images[True,"reflections"]
        hit=[rgb[2]>0 for rgb in ray0.getdata()]
        changed_inside=changed_outside=0
        for h,x,y in zip(hit,a.getdata(),b.getdata()):
            if x!=y:
                if h:changed_inside+=1
                else:changed_outside+=1
        assert changed_outside==0,(eye,changed_outside)
        d=ImageChops.difference(images[False,None],images[True,None])
        result[eye]={"ray_hit_pixels":sum(hit),"ssr_recovered_in_rt_hit":changed_inside,"ssr_outside_unchanged":True,"final_changed_bbox":d.getbbox()}
        print(eye,result[eye],flush=True)
    (out/"result.json").write_text(json.dumps(result,indent=2))
    assert sum(v["ssr_recovered_in_rt_hit"] for v in result.values())>0,result
if __name__=="__main__":main()

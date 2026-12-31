"""Synthetic physical Vulkan qualification of exact static authored ray-only LOD.
Run only after compiling the candidate. No official game assets.
python rt_lod_qa.py <PlusD-root> <vulkan-exe> <new-output-dir> [--grid 32] [--seam] [--quick]
"""
from pathlib import Path
import argparse,hashlib,json,math,os,re,struct,subprocess
from PIL import Image,ImageChops,ImageStat

def dump(path,value):
    path.write_text(json.dumps(value,indent=2),encoding="utf8")
def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def quad(points,n,c,rough=.7,metal=0.,f0=.04):
    return (points,n,c,(rough,metal,f0))
def divide(q,n,variant=None):
    p,normal,tint,mat=q
    def point(i,j):
        return tuple(p[0][k]+(p[3][k]-p[0][k])*i/n+(p[1][k]-p[0][k])*j/n for k in range(3))
    for i in range(n):
        for j in range(n):
            if variant=="hole" and n*5//16<=i<n*11//16 and n*5//16<=j<n*11//16:
                continue
            c=(.28,.13,.09) if variant=="seam" and i>=n//2 else tint
            # Duplicate vertices per cell; positions on the shared rectangular lattice
            # are exact binary coordinates (power of two subdivisions).
            yield ([point(i,j),point(i,j+1),point(i+1,j+1),point(i+1,j)],normal,c,mat)
def box(x0,x1,y0,y1,z0,z1,c):
    return [
      quad([(x0,y0,z0),(x0,y1,z0),(x1,y1,z0),(x1,y0,z0)],(0,0,-1),c),
      quad([(x1,y0,z1),(x1,y1,z1),(x0,y1,z1),(x0,y0,z1)],(0,0,1),c),
      quad([(x0,y0,z1),(x0,y1,z1),(x0,y1,z0),(x0,y0,z0)],(-1,0,0),c),
      quad([(x1,y0,z0),(x1,y1,z0),(x1,y1,z1),(x1,y0,z1)],(1,0,0),c),
      quad([(x0,y1,z0),(x0,y1,z1),(x1,y1,z1),(x1,y1,z0)],(0,1,0),c),
      quad([(x0,y0,z1),(x0,y0,z0),(x1,y0,z0),(x1,y0,z1)],(0,-1,0),c)]
def mesh(path,quads,pbr):
    v=[];idx=[]
    for ps,n,c,m in quads:
        base=len(v)
        v.extend((*x,*n,*c,*m) if pbr else (*x,*n,*c) for x in ps)
        idx.extend(base+i for i in (0,1,2,0,2,3))
    assert len(v)>0 and len(idx)%3==0
    data=struct.pack("<4sII",b"ASH2" if pbr else b"ASH1",len(v),len(idx))
    data+=b"".join(struct.pack("<"+"f"*len(x),*x) for x in v)
    data+=struct.pack("<"+"I"*len(idx),*idx)
    path.write_bytes(data)
    return len(idx)//3
def make_fixture(project,n,variant):
    a=project/"Assets";a.mkdir(parents=True)
    (project/"ProjectSettings").mkdir()
    floor=quad([(-3.5,0,-3.5),(-3.5,0,3.5),(3.5,0,3.5),(3.5,0,-3.5)],(0,1,0),(.48,.48,.48),.65)
    wall=quad([(-3,0,2.75),(-3,3,2.75),(3,3,2.75),(3,0,2.75)],(0,0,-1),(.72,.72,.72))
    # This dark planar screen is outside the initial camera frustum but between
    # cyan offscreen emitter and visible floor/back wall. A hole can admit rays.
    blocker=quad([(-4,.25,-1.5),(-4,2.75,-1.5),(-4,2.75,1.5),(-4,.25,1.5)],(1,0,0),(.08,.10,.12),.9)
    blocker_quads=list(divide(blocker,n,variant))
    # Distinct planes from floor and screen; the elevated solid tests edge/contact geometry.
    opaque=list(divide(floor,n))+list(divide(wall,n))+blocker_quads+box(-.625,.125,.125,1.375,.125,.625,(.13,.16,.19))
    tris=mesh(a/"Room-PBR.ashmesh",opaque,True)
    q1=quad([(-4.5,.5,-.5),(-4.5,2.25,-.5),(-4.5,2.25,1.),(-4.5,.5,1.)],(1,0,0),(.12,4.5,7.))
    q2=quad([(4.5,.5,1.),(4.5,2.25,1.),(4.5,2.25,-.5),(4.5,.5,-.5)],(-1,0,0),(7.,1.8,.12))
    emissive=mesh(a/"Emitters.ashmesh",[q1,q2],False)
    assert emissive==4 and tris+emissive<=65536
    v=[(100.,-100.,100.,0.,1.,0.,0.,0.,0.),(100.125,-100.,100.,0.,1.,0.,0.,0.,0.),(100.,-100.,100.125,0.,1.,0.,0.,0.,0.)]
    (a/"Proxy.ashmesh").write_bytes(struct.pack("<4sII",b"ASH1",3,3)+b"".join(struct.pack("<9f",*x) for x in v)+struct.pack("<3I",0,1,2))
    fwd=(0.,-.06,1.);norm=math.sqrt(1.0036);fwd=[x/norm for x in fwd];up=[0.,fwd[2],-fwd[1]]
    camera={"basis":[[0.,1.35,-3.5],[-1.,0.,0.],up,fwd],"focal":2.5,"near":.025,"far":100.,"start_seconds":0.,"playback_rate":0}
    # Verify all vertices of screen are right of the initial viewport.
    px=[]
    for x,y,z in blocker[0]:
        d=[x,y-1.35,z+3.5];depth=sum(a*b for a,b in zip(d,fwd))
        assert depth>0
        px.append(640+900*(-x)/depth)
    assert min(px)>1280,px
    # Reflection variant adds a visible water patch above the room floor. Terrain
    # height is unrelated to this synthetic floor; no water-depth fidelity claim.
    water=[-1.,-1.5,1.5,1.5,.0625] if variant=="reflection" else [220,220,221,221,-10]
    scene={"origin":[-32,-32],"step":[64,64],"shape":[2,2],"heights":[-4.]*4,"water":water,
           "world_walk":False,"actor_position":[0,0,0],"prop_file":"Proxy.ashmesh",
           "layers":[{"file":"Room-PBR.ashmesh","material":438,"bounds":[-16,-16,16,16],"cine_ray_group":True},
                     {"file":"Emitters.ashmesh","material":436,"bounds":[-16,-16,16,16],"cine_ray_group":True}],
           "daylight":{"weather":"clear","hour":22,"dir":[0.,1.,0.],"dir_col":[.4,.5,.7],"sky_col":[.05,.06,.085],"dir_strength":.01,"ambient":.05,"cloud_cover":0.0,"exposure_ev":0.0},
           "authored_camera":camera}
    dump(a/"CineRoom.scene.json",scene)
    dump(project/"ProjectSettings"/"Project.json",
         {"format_version":1,"name":"CINE offscreen emission and occlusion test","start_scene":"Assets/CineRoom.scene.json","window_size":[1280,720],"surface_quality":"standard","max_fps":60})
    # Floor+wall -> two triangles each. Screen is retained in entirety on hole/seam.
    expected=4+(2*len(blocker_quads) if variant in ("hole","seam") else 2)+12+emissive
    return {"grid":n,"variant":variant,"raster_pbr_triangles":tris,"raster_emissive_triangles":emissive,
            "source_triangles":tris+emissive,"expected_rt_triangles":expected,"blocker_triangles":2*len(blocker_quads),
            "offscreen_blocker_projected_x_min":min(px),"sha256":{str(x.relative_to(project)):sha(x) for x in project.rglob("*") if x.is_file()}}
def compare(a,b,box=None):
    a=Image.open(a).convert("RGB");b=Image.open(b).convert("RGB")
    assert a.size==b.size==(1280,720)
    if box:a=a.crop(box);b=b.crop(box)
    d=ImageChops.difference(a,b);r,g,blue=d.split()
    h=ImageChops.lighter(ImageChops.lighter(r,g),blue).histogram();n=sum(h)
    return {"pixels":n,"changed":n-h[0],"exact_fraction":h[0]/n,"within_1_fraction":sum(h[:2])/n,
            "over_4":sum(h[5:]),"over_16":sum(h[17:]),"max_rgb8":max(i for i,v in enumerate(h) if v),
            "mae_rgb8":sum(ImageStat.Stat(d).mean)/3}
def parse(log):
    # Preserve UTF-8 structure but tolerate terminal replacement between fields.
    ray=re.findall(r"software BVH\s+\S+\s+(\d+)\s+nodos\s+\S+\s+(\d+)\s+tri\S+\s+\S+\s+(\d+)\s+bytes",log)
    if not ray: # exact spacing is backend-dependent, delimit on semantic labels
        ray=re.findall(r"software BVH.*?(\d+)\s+nodos.*?(\d+)\s+tri\S+.*?(\d+)\s+bytes",log)
    em=re.findall(r"CINE emitter BVH:\s*(\d+) emissive triangles,\s*(\d+) direct samples,\s*indirect mode (\d+)",log)
    assert ray and em,(ray,em,log[-4000:])
    assert len(set(ray))==1 and len(set(em))==1,(ray,em)
    nodes,t,b=map(int,ray[-1]);emitters,samples,indirect=map(int,em[-1])
    assert emitters==4 and samples==4 and indirect==3
    assert b==4*(9+nodes*10+t*20+emitters*2),(nodes,t,b)
    lod=re.findall(r"RT_LOD_EXACT input=(\d+) output=(\d+) grids=(\d+) saved=(\d+)",log)
    return {"nodes":nodes,"triangles":t,"bytes":b,"emissive_triangles":emitters,
            "direct_samples":samples,"indirect_mode":indirect,"lod_log":[list(map(int,x)) for x in lod]}
def run(root,exe,project,d,on,meta,no_planar=False):
    d.mkdir()
    capture=d/"frames";capture.mkdir()
    env={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    env.update(PLUSD_CINE_EMISSION="4",PLUSD_CINE_INDIRECT="3",PLUSD_VK_ENTRADA_FIJA="1",
               PLUSD_VK_FRAMES="36",PLUSD_VK_VALIDATION="1",VK_LAYER_VALIDATE_SYNC="1",
               PLUSD_CINE_TEMPORAL_QA=str(capture),PLUSD_MAX_FPS="60")
    if on:env["PLUSD_RT_LOD"]="1"
    if no_planar:env["PLUSD_VK_SIN_REFLEJO_PLANAR"]="1"
    logpath=d/"run.log"
    with logpath.open("xb") as f:
        r=subprocess.run([str(exe),"--project",str(project)],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=180)
    log=logpath.read_text(encoding="utf8",errors="replace")
    assert r.returncode==0 and "36 frames presentados" in log and "swapchain 1280x720" in log,(d,r.returncode,log[-4000:])
    assert not any(x in log for x in ("Validation Error","VUID-","SYNC-HAZARD","CINE fallback")),log[-4000:]
    data=parse(log)
    # Raster upload is identical in both routes, not just input files.
    for name,key in (("Room-PBR.ashmesh","raster_pbr_triangles"),("Emitters.ashmesh","raster_emissive_triangles")):
        found=[int(x) for x in re.findall(re.escape(name)+r".*?(\d+)\s+tri\S+",log)]
        assert found and set(found)=={meta[key]},(name,found,meta[key],log[-3000:])
    expected=meta["expected_rt_triangles"] if on else meta["source_triangles"]
    assert data["triangles"]==expected,(d,data,expected)
    if on:
        assert data["lod_log"] and all(i==meta["source_triangles"] and o==expected and g==(2 if meta["variant"] in ("hole","seam") else 3) and saved==i-o for i,o,g,saved in data["lod_log"]),data
    else:assert not data["lod_log"],data
    frames=[capture/f"frame-{i:03}.png" for i in range(36)]
    assert all(p.is_file() for p in frames)
    assert all(sha(project/name)==h for name,h in meta["sha256"].items())
    data["frames_sha256"]=[sha(p) for p in frames]
    print(d.name,data["triangles"],data["bytes"],"bytes",flush=True)
    return data,frames
def main():
    ap=argparse.ArgumentParser(__doc__)
    ap.add_argument("root",type=Path);ap.add_argument("exe",type=Path);ap.add_argument("out",type=Path)
    ap.add_argument("--grid",type=int,choices=(8,16,32,64),default=32)
    ap.add_argument("--seam",action="store_true");ap.add_argument("--quick",action="store_true",help="Only solid + hole; skip water and positive repeat if necessary")
    q=ap.parse_args();root,exe,out=(p.resolve() for p in (q.root,q.exe,q.out));out.mkdir(exist_ok=False)
    variants=["solid","hole"]+([] if q.quick else ["reflection"])+(["seam"] if q.seam else [])
    evidence={"scope":"exact coverage candidate, actual framebuffer A/B; not physically converged GI and not specular CINE RT",
              "frames_per_run":36,"res":[1280,720],"contracts":{"mae_rgb8_max_frame":.20,"within_1_min_fraction":.99,
              "offscreen_occlusion_min_changed_pixels_roi":100,"water_reflection_min_changed_pixels":100},"variants":{}}
    frames={}
    for variant in variants:
        project=out/("Fixture-"+variant)
        meta=make_fixture(project,q.grid,variant)
        d={"fixture":meta,"runs":{}}
        modes=[("off",False,False),("on",True,False)]
        if variant=="solid" and not q.quick:modes.append(("repeat",False,False))
        if variant=="reflection":modes.append(("without-planar",True,True))
        for mode,on,np in modes:
            data,frames[(variant,mode)]=run(root,exe,project,out/f"{variant}-{mode}",on,meta,np)
            d["runs"][mode]=data
        off=d["runs"]["off"];on=d["runs"]["on"]
        assert 0<on["nodes"]<off["nodes"] and 0<on["bytes"]<off["bytes"]
        assert on["emissive_triangles"]==off["emissive_triangles"]==4
        d["byte_saving_percent"]=100*(1-on["bytes"]/off["bytes"])
        def compare_pair(a,b):
            return [{"frame":i,**compare(x,y)} for i,(x,y) in enumerate(zip(frames[(variant,a)],frames[(variant,b)]))]
        d["a_b"]=compare_pair("off","on")
        if "repeat" in d["runs"]:d["a_a"]=compare_pair("off","repeat")
        if "without-planar" in d["runs"]:
            d["planar_control"]=compare(frames[(variant,"on")][0],frames[(variant,"without-planar")][0])
        evidence["variants"][variant]=d
        dump(out/"evidence.json",evidence)
    # Initial camera sees neither screen directly; compare common visible receiver
    # ROI. Open geometry admits a different light path. Negative control is not A/B.
    roi=(320,120,960,650)
    evidence["offscreen_occlusion_control"]={"roi":roi,
      "off":compare(frames[("solid","off")][0],frames[("hole","off")][0],roi),
      "on":compare(frames[("solid","on")][0],frames[("hole","on")][0],roi)}
    dump(out/"evidence.json",evidence)
    for variant,d in evidence["variants"].items():
        for pair in ("a_a","a_b"):
            for row in d.get(pair,[]):
                assert row["mae_rgb8"]<=.20 and row["within_1_fraction"]>=.99,(variant,pair,row)
        if "planar_control" in d:assert d["planar_control"]["changed"]>100,d
    assert all(evidence["offscreen_occlusion_control"][k]["changed"]>100 for k in ("off","on")),evidence
    print("PASS: fixture coverage/raster invariance, emitter count, BVH reduction, A/B pixels, offscreen aperture, reflection control")
if __name__=="__main__":main()

"""Regression for an eight-source bank: fixed reference versus adaptive at three headings."""
import json, math, os, pathlib, subprocess, sys
from PIL import Image, ImageChops

def make(root, degrees, adaptive):
    a=root/"Assets"; a.mkdir(parents=True); (root/"ProjectSettings").mkdir()
    positions=[[-9,3,15],[-9,3,0],[-9,3,-15],[9,3,15],[9,3,0],[9,3,-15],[-3,3,12],[3,3,7]]
    lights=[dict(position=p,radius=9 if i<6 else 12,lumens=950 if i<6 else 1400,color=[.1,.8,1.] if i<6 else [1.,.5,.15]) for i,p in enumerate(positions)]
    yaw=math.radians(degrees); pitch=math.radians(13)
    sy,cy=math.sin(yaw),math.cos(yaw); sp,cp=math.sin(pitch),math.cos(pitch)
    basis=[[2,3,8],[cy,0,sy],[sy*sp,cp,-cy*sp],[sy*cp,-sp,-cy*cp]]
    scene=dict(origin=[0,0],shape=[65,65],step=[2,2],heights=[0.]*4225,
      water=[-45,-45,-40,-40,-4],
      props=dict(source="placeholder",vertices=[[40,0,40,0,1,0,.5,.5,.5],[41,0,40,0,1,0,.5,.5,.5],[40,0,41,0,1,0,.5,.5,.5]],indices=[0,2,1],placements=[]),
      authored_camera=dict(basis=basis,focal=1.4,near=.03,far=150,start_seconds=.25,playback_rate=0),
      daylight=dict(weather="clear",hour=22,dir=[0,1,0],dir_col=[.4,.5,.7],sky_col=[.03,.035,.045],dir_strength=.01,ambient=.06,cloud_cover=0,exposure_ev=0))
    (a/"Sector.scene.json").write_text(json.dumps(scene))
    (a/"Sector.scene.lights.json").write_text(json.dumps(dict(version=1,selection="adaptive",lights=lights) if adaptive else lights))
    (root/"ProjectSettings"/"Project.json").write_text(json.dumps(dict(format_version=1,name="QA turn lights",start_scene="Assets/Sector.scene.json",window_size=[640,360],surface_quality="standard",max_fps=60)))

def run(exe,out,name,heading,adaptive,view,diagnostic):
    p=out/name;make(p,heading,adaptive)
    env={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    env.update(PLUSD_LIGHT_VIEW=str(int(view)),PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_FRAMES="12",
        PLUSD_VK_VALIDATION="1",VK_LAYER_VALIDATE_SYNC="1",PLUSD_MAX_FPS="60",PLUSD_VK_CAPTURA_PNG=str(out/(name+".png")))
    if diagnostic: env["PLUSD_SHADOW_STAGE"]="local-direct"
    with (out/(name+".log")).open("xb") as log:
        # Refuse to overlap another preview before launching our own.
        listing=subprocess.run(["tasklist","/FI","IMAGENAME eq plusd-vulkan.exe"],capture_output=True,text=True,errors="replace")
        assert "plusd-vulkan.exe" not in listing.stdout.lower(),"another renderer active"
        r=subprocess.run([str(exe),"--project",str(p),"--resolution","640x360"],stdout=log,stderr=subprocess.STDOUT,env=env,timeout=180)
    t=(out/(name+".log")).read_text(encoding="utf8",errors="replace")
    assert r.returncode==0 and "12 frames presentados" in t,t[-2500:]
    assert not any(e in t for e in ("VUID-","Validation Error","SYNC-HAZARD")),t[-2500:]
    return Image.open(out/(name+".png")).convert("RGB")

def main():
    exe,out=(pathlib.Path(x).resolve() for x in sys.argv[1:]);out.mkdir()
    result={}
    for deg in (-45,0,45):
        result[deg]={}
        for diagnostic in (True,False):
            mode="direct" if diagnostic else "final"
            a=run(exe,out,f"{deg}-{mode}-fixed",deg,False,False,diagnostic)
            b=run(exe,out,f"{deg}-{mode}-adaptive",deg,True,deg!=0,diagnostic)
            d=ImageChops.difference(a,b);r,g,bl=d.split();h=ImageChops.lighter(ImageChops.lighter(r,g),bl).histogram()
            row={"pixels":sum(h),"exact":h[0],"max_rgb8":max(i for i,v in enumerate(h) if v)}
            result[deg][mode]=row
            print(deg,mode,row,flush=True)
            if diagnostic:
                assert max(v[1] for v in a.getextrema())>8,"empty direct light fixture"
                assert row["max_rgb8"]<=1,(deg,mode,row)
            else:
                assert row["max_rgb8"]<=3,(deg,mode,row)
    (out/"result.json").write_text(json.dumps(result,indent=2))
if __name__=="__main__":main()

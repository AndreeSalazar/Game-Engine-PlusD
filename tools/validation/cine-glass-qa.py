"""Native glass QA: warm/cold, repeated and no-pane reference; explicit moving proxies."""
import hashlib
import json
import math
import os
from pathlib import Path
import re
import subprocess
import statistics
import sys
from PIL import Image, ImageChops, ImageStat

def diff(a,b):
    d=ImageChops.difference(Image.open(a).convert("RGB"),Image.open(b).convert("RGB"))
    r,g,bl=d.split()
    h=ImageChops.lighter(ImageChops.lighter(r,g),bl).histogram()
    return {"exact_pixels":h[0],"pixels":sum(h),"max_rgb8":max(i for i,n in enumerate(h) if n),
            "mae_rgb8":sum(ImageStat.Stat(d).mean)/3,"bbox":d.getbbox()}

def project(world,basis,focal,w,h,frame):
    eye=[basis[0][i]+basis[1][i]*.012*frame for i in range(3)]
    delta=[world[i]-eye[i] for i in range(3)]
    def dot(v):return sum(a*b for a,b in zip(delta,v))
    z=dot(basis[3]); assert z>0
    return (w*.5+dot(basis[1])*focal*h*.5/z,h*.5-dot(basis[2])*focal*h*.5/z)

def expected_bounds(basis,focal,w,h,frame):
    yaw=.32+.012*frame
    x=-.95+.055*frame
    pts=[project((x+a*.73*math.cos(yaw),1.28+b*1.02,.42+a*.73*math.sin(yaw)),
                 basis,focal,w,h,frame) for a in (-1,1) for b in (-1,1)]
    return [max(0,math.floor(min(t[0] for t in pts))-2),max(0,math.floor(min(t[1] for t in pts))-2),
          min(w,math.ceil(max(t[0] for t in pts))+2),min(h,math.ceil(max(t[1] for t in pts))+2)]

def main(exe,out,w,h,water=False,smoke_pane=False):
    out.mkdir();fixture=out/"Fixture";fixture.mkdir()
    subprocess.run([sys.executable,str(Path(__file__).with_name("cine-room-fixture.py")),str(fixture)],check=True)
    proj=fixture/"ProjectSettings"/"Project.json";d=json.loads(proj.read_text())
    d.update(name="CINE glass cadence test",window_size=[w,h]);proj.write_text(json.dumps(d,indent=2))
    scene_file=fixture/"Assets"/"CineRoom.scene.json"
    scene=json.loads(scene_file.read_text());cam=scene["authored_camera"]
    if water:
        # Real visible shallow sheet over the authored y=0 floor, not the
        # old out-of-view negative-sea sentinel. Isolated authored fixture.
        scene["water"]=[-3.4,-2.5,3.4,2.5,.05]
        scene["heights"]=[-.04]*len(scene["heights"])
        scene_file.write_text(json.dumps(scene,indent=2),encoding="utf-8")
    base={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    base.update(PLUSD_CINE_EMISSION="4",PLUSD_CINE_INDIRECT="3",PLUSD_CINE_FILTER="1",PLUSD_CINE_FILTER_DELTA="1",
                PLUSD_GLASS_PANE="1",PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_FRAMES="36",PLUSD_VK_VALIDATION="1",VK_LAYER_VALIDATE_SYNC="1")
    if smoke_pane:base["PLUSD_CINE_GLASS_SMOKE_QA"]="1"
    frames={};hashes={}
    modes=("warm","cold","warm-repeat","no-pane")
    if water:modes+=("warm-no-planar","no-pane-no-planar")
    if smoke_pane:modes+=("warm-legacy-smoke",)
    for mode in modes:
        folder=out/mode;folder.mkdir()
        env={**base,"PLUSD_CINE_TEMPORAL_QA":str(folder)}
        if mode=="cold":env["PLUSD_CINE_EVENT_COLD"]="1"
        if mode.startswith("no-pane"):env["PLUSD_CINE_GLASS_CONTROL"]="1"
        if mode.endswith("-no-planar"):env["PLUSD_VK_SIN_REFLEJO_PLANAR"]="1"
        if mode=="warm-legacy-smoke":env["PLUSD_GLASS_SMOKE_CONTROL"]="1"
        log=out/(mode+".log")
        with log.open("xb") as f:
            r=subprocess.run([str(exe),"--project",str(fixture)],cwd=fixture,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=180)
        t=log.read_text(encoding="utf8",errors="replace")
        assert r.returncode==0 and f"swapchain {w}x{h}" in t and "indirect mode 3" in t and "GLASS_PANE ready" in t,(mode,t[-3000:])
        assert not any(x in t for x in ("VUID-","Validation Error","SYNC-HAZARD","CINE fallback")),(mode,t[-3000:])
        if smoke_pane:
            assert ("GLASS_SMOKE_LAYER ready" in t)==(mode!="warm-legacy-smoke"),(mode,t[-3000:])
            sides=re.findall(r"GLASS_SMOKE_QA frame=(\d+) placement=(\w+)",t)
            assert [(int(i),s) for i,s in sides]==[(i,"front" if 8<=i<=11 else "behind" if 12<=i<=15 or 24<=i<=27 else "off") for i in range(36)]
        rows=re.findall(r"GLASS_QA frame=(\d+) pose24=(\d+) pose60=(\d+) pane=(\w+)",t)
        assert [(int(i),int(a),int(b),v=="true") for i,a,b,v in rows]==[(i,i*24//60,i,4<=i<32 and not mode.startswith("no-pane")) for i in range(36)]
        frames[mode]=[folder/f"frame-{i:03}.png" for i in range(36)]
        hashes[mode]=[hashlib.sha256(x.read_bytes()).hexdigest() for x in frames[mode]]
        print(mode,"done",flush=True)
    aa=[diff(a,b) for a,b in zip(frames["warm"],frames["warm-repeat"])]
    ac=[diff(a,b) for a,b in zip(frames["warm"],frames["cold"])]
    ab=[]
    for i,(a,b) in enumerate(zip(frames["warm"],frames["no-pane"])):
        row=diff(a,b);row["frame"]=i
        if 4<=i<32:
            bounds=expected_bounds(cam["basis"],cam["focal"],w,h,i);row["expected_bounds"]=bounds
            bbox=row["bbox"]
            row["within_expected_bounds"]=bbox is not None and all(bbox[j]>=bounds[j] for j in (0,1)) and all(bbox[j]<=bounds[j] for j in (2,3))
            # Foreground opaque front plane x=-0.35, y=.8, z=.1.
            x,y=project((-.35,.8,.1),cam["basis"],cam["focal"],w,h,i)
            rect=(int(x)-2,int(y)-2,int(x)+3,int(y)+3)
            # A sample of an in-front surface. It should be unchanged, even
            # if the pane rectangle covers its projection.
            d=ImageChops.difference(Image.open(a).convert("RGB").crop(rect),Image.open(b).convert("RGB").crop(rect))
            row["foreground_exact"]=d.getbbox() is None
        ab.append(row)
    evidence={"resolution":[w,h],"captures":36*len(modes),"warm_repeat":aa,"warm_cold":ac,"pane_vs_no_pane":ab,"hashes":hashes,"visible_water":water}
    if water:
        # Difference-of-routes proxy: require pixels where the pane changed
        # the image AND planar-on/off changes the unglazed background.
        # Then measure current planar-on/off changes through the actual pane.
        # A/B across old/new binaries is required; this is not physical truth.
        def peak(a,b,bounds):
            d=ImageChops.difference(Image.open(a).convert("RGB").crop(bounds),Image.open(b).convert("RGB").crop(bounds))
            r,g,bl=d.split();return ImageChops.lighter(ImageChops.lighter(r,g),bl)
        def mask(im):return im.point([0,0,0]+[255]*253)
        rows=[]
        for i in range(4,32):
            bounds=tuple(expected_bounds(cam["basis"],cam["focal"],w,h,i))
            if bounds[0]>=bounds[2] or bounds[1]>=bounds[3]:continue
            source=peak(frames["no-pane"][i],frames["no-pane-no-planar"][i],bounds)
            affected=peak(frames["warm"][i],frames["no-pane"][i],bounds)
            overlap=ImageChops.multiply(mask(source),mask(affected))
            eligible=overlap.histogram()[255]
            through=peak(frames["warm"][i],frames["warm-no-planar"][i],bounds)
            observed=ImageChops.multiply(overlap,mask(through)).histogram()[255]
            rows.append({"frame":i,"overlap_pixels":eligible,"through_gt2":observed,
                         "through_mean_peak":ImageStat.Stat(through,overlap).mean[0] if eligible else 0.0})
        total=sum(r["overlap_pixels"] for r in rows);seen=sum(r["through_gt2"] for r in rows)
        evidence["water_planar_probe"]={"rows":rows,"eligible_pixels":total,"through_gt2":seen,
            "scope":"pane changed pixel and planar affected no-pane background; RGB8 proxy, not exact ray ground truth"}
        print("WATER PLANAR PROBE overlap",total,"through_gt2",seen,flush=True)
        assert total>16,"visible pane/water/planar overlap not proven"
    if smoke_pane:
        # Isolate new composition vs former post-pane alpha overdraw under
        # identical validated fixture input, including smoke absent/front.
        rows=[]
        for i in range(36):
            side="front" if 8<=i<=11 else "behind" if 12<=i<=15 or 24<=i<=27 else "off"
            a=Image.open(frames["warm"][i]).convert("RGB")
            b=Image.open(frames["warm-legacy-smoke"][i]).convert("RGB")
            d=ImageChops.difference(a,b)
            bounds=tuple(expected_bounds(cam["basis"],cam["focal"],w,h,i))
            inside=d.crop(bounds);outside=d.copy()
            outside.paste((0,0,0),bounds)
            def gt2(im):
                r,g,bl=im.split();h=ImageChops.lighter(ImageChops.lighter(r,g),bl).histogram()
                return sum(h[3:])
            rows.append({"frame":i,"side":side,"inside_gt2":gt2(inside),"outside_gt2":gt2(outside),"full":diff(frames["warm"][i],frames["warm-legacy-smoke"][i])})
        evidence["smoke_pane_probe"]={"rows":rows,"inside_gt2_by_side":{k:sum(r["inside_gt2"] for r in rows if r["side"]==k) for k in ("front","behind","off")},
            "outside_gt2":sum(r["outside_gt2"] for r in rows),"scope":"A/B against legacy post-pane overdraw, no physical density truth or generalized order-independent transparency"}
        print("SMOKE PANE PROBE",evidence["smoke_pane_probe"]["inside_gt2_by_side"],"outside",evidence["smoke_pane_probe"]["outside_gt2"],flush=True)
    # RGB8 rounding outside pane is separately counted, not hidden by a box.
    outside=[]
    for row,a,b in zip(ab,frames["warm"],frames["no-pane"]):
        d=ImageChops.difference(Image.open(a).convert("RGB"),Image.open(b).convert("RGB"))
        if bounds:=row.get("expected_bounds"):
            d.paste((0,0,0),tuple(bounds))
        r,g,bl=d.split()
        hst=ImageChops.lighter(ImageChops.lighter(r,g),bl).histogram()
        outside.append({"frame":row["frame"],"outside_changed":sum(hst[1:]),"outside_max":max(j for j,n in enumerate(hst) if n),"outside_gt1":sum(hst[2:])})
    evidence["outside"]=outside
    if (w,h)==(1920,1080):
        for mode in ("warm","no-pane"):
            im=Image.open(frames[mode][24]).convert("RGB")
            markers=[]
            for name,box,match in [("blue",(660,170,830,325),lambda r,g,b:b>r+18 and g>r+15),("green",(690,350,845,465),lambda r,g,b:g>r+22 and g>b+18)]:
                cropped=im.crop(box)
                pts=[(x+box[0],y+box[1]) for y in range(cropped.height) for x in range(cropped.width) if match(*cropped.getpixel((x,y)))]
                markers.append({"name":name,"count":len(pts),"centroid":[statistics.mean(x for x,y in pts),statistics.mean(y for x,y in pts)]})
            evidence[mode+"_markers_frame24"]=markers
    (out/"evidence.json").write_text(json.dumps(evidence,indent=2))
    if smoke_pane:
        # Reproducible acceptance for this controlled synthetic fixture. Logs,
        # images and evidence survive even when a future regression is caught.
        probe=evidence["smoke_pane_probe"]
        sides=probe["inside_gt2_by_side"]
        assert sides["behind"]>16 and sides["front"]==0 and sides["off"]==0,probe
        assert probe["outside_gt2"]==0,probe
        assert all(row["max_rgb8"]==0 for row in aa),"repeated path differs"
        assert all(row.get("foreground_exact",True) for row in ab),"pane affected opaque foreground"
        assert not any(row["outside_gt1"] for row in outside),"pane affected outside bounds"
        if water:assert evidence["water_planar_probe"]["through_gt2"]>16,"planar contribution lost through pane"
    for name,rows in [("A/A",aa),("warm/cold",ac),("glass/control",ab)]:
        print(name,"exact",sum(r["exact_pixels"] for r in rows),"of",sum(r["pixels"] for r in rows),"max",max(r["max_rgb8"] for r in rows),flush=True)
    print("bounds",sum(r.get("within_expected_bounds",False) for r in ab),"of 28; foreground",sum(r.get("foreground_exact",False) for r in ab),"of 28")
    print("pane off",[(r["frame"],r["max_rgb8"]) for r in ab if not 4<=r["frame"]<32])

if __name__=="__main__":
    options=set(sys.argv[5:]);assert len(sys.argv)>=5 and options<={"--water","--smoke-pane"} and len(options)==len(sys.argv[5:])
    main(Path(sys.argv[1]).resolve(),Path(sys.argv[2]).resolve(),int(sys.argv[3]),int(sys.argv[4]),"--water" in options,"--smoke-pane" in options)

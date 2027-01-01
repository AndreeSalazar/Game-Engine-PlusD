"""Real world-atlas gutter A/B with authored high-frequency and mirrored UVs."""
import json
import shutil
import struct
import sys
from pathlib import Path
import numpy as np
from PIL import Image
from pbr_local_f0_qa import fixture, run, CENTERS
from world_atlas_gutters import repair, sha


def chart(project, source, corrected):
    fixture(project,True,False)
    a=project/"Assets"
    vertices=[]; indices=[]
    for slot,x in enumerate(CENTERS):
        for row,repeat in enumerate((.5,4.,12.)):
            # V varies independently, alternating the UV orientation.
            y=.6+row*.95
            start=len(vertices)
            for dx,dy,u,v in ((-.75,0,0,0),(.75,0,repeat,0),(.75,.78,repeat,repeat),(-.75,.78,0,repeat)):
                vertices.append((x+dx,y+dy,0.,0.,0.,1.,.5,.5,.5,-u if row==1 else u,v,float(slot)))
            indices.extend(start+i for i in (0,1,2,0,2,3))
    mesh=a/"Surfaces.ashmesh"
    with mesh.open("xb") as f:
        f.write(struct.pack("<4sII",b"ASH2", len(vertices),len(indices)))
        for v in vertices:f.write(struct.pack("<12f",*v))
        f.write(struct.pack(f"<{len(indices)}I",*indices))
    p=a/"Sector.scene.json"
    scene=json.loads(p.read_text())
    scene["layers"][0]["file"]=mesh.name
    p.write_text(json.dumps(scene))
    for name in ("color","surface"):
        f=source/f"Surfaces.{name}.rgba"
        raw=f.read_bytes(); data=repair(raw)[0] if corrected else raw
        (a/f.name).write_bytes(data)


def main():
    source,exe,root=map(lambda x:Path(x).resolve(),sys.argv[1:4])
    root.mkdir()
    origin={p.name:sha(p.read_bytes()) for p in source.glob("Surfaces.*.rgba")}
    for label,corrected in (("A",False),("B",True)):
        chart(root/label,source,corrected)
    for label,project in (("A1","A"),("B1","B"),("B2","B"),("A2","A")):
        run(exe,root/project,root,label,False)
    images={}
    for label in ("A1","A2","B1","B2"):
        with Image.open(root/f"{label}.png") as im: images[label]=np.asarray(im.convert("RGB"),dtype=np.int16)
    result={}
    for a,b in (("A1","A2"),("B1","B2"),("A1","B1"),("A2","B2")):
        d=np.abs(images[a]-images[b]); value=d.max(axis=2)
        regions=[]
        for x in CENTERS:
            px=round(960+540*1.35*x/7)
            roi=value[405:690,px-75:px+75]
            regions.append({"max":int(roi.max()),"changed_gt2":int((roi>2).sum())})
        result[a+"/"+b]={"max":int(value.max()),"mae":float(d.mean()),"changed_gt2":int((value>2).sum()),"slots":regions}
    assert origin=={p.name:sha(p.read_bytes()) for p in source.glob("Surfaces.*.rgba")}
    (root/"result.json").write_text(json.dumps(result,indent=2))
    print(json.dumps(result,indent=2),flush=True)
    assert result["A1/A2"]["max"]<=1 and result["B1/B2"]["max"]<=1
    assert result["A1/B1"]["slots"][0]["max"]<=1
    assert result["A1/B1"]["changed_gt2"]>0

if __name__=="__main__":main()

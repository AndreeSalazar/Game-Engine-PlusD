"""Verify energy-balanced local direct lobe on previous controlled fixtures."""
import hashlib
import json
from pathlib import Path
import sys
import numpy as np
from PIL import Image
from pbr_local_f0_qa import run, verify, CENTERS

def rgb(p):
    with Image.open(p) as im:
        return np.asarray(im.convert("RGB"),dtype=np.int16)

def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()

def evaluate(out):
    metrics={}
    for scene in ("NightOn","NightOff","DayOn","Original","MetalVariant"):
        for stage in ("direct","final"):
            a,b=(rgb(out/f"{mode}-{scene}-{stage}.png") for mode in ("A1","B1"))
            d=b-a
            row={"mae":float(np.abs(d).mean()),"max_delta":int(np.abs(d).max()),
                 "pixels_darker_gt2":int((d.min(axis=2)<-2).sum()),"pixels_brighter_gt2":int((d.max(axis=2)>2).sum())}
            if scene in ("NightOn","NightOff","DayOn"):
                panels=[]
                for i,c in enumerate(CENTERS):
                    px=round(960+540*1.35*c/(7-.125))
                    x,y=a[495:585,px-40:px+40],b[495:585,px-40:px+40]
                    k=y-x
                    panels.append({"tile":i,"A":x.mean(axis=(0,1)).tolist(),"B":y.mean(axis=(0,1)).tolist(),"mae":float(np.abs(k).mean()),"max":int(np.abs(k).max())})
                row["panels"]=panels
            for mode in ("A","B"):
                if (out/f"{mode}2-{scene}-{stage}.png").exists():
                    x,y=(rgb(out/f"{mode}{i}-{scene}-{stage}.png") for i in (1,2))
                    row[mode+"repeat_max"]=int(np.abs(x-y).max())
            metrics[scene+"-"+stage]=row
    (out/"energy-result.json").write_text(json.dumps(metrics,indent=2),encoding="utf8")
    print(json.dumps(metrics,indent=2),flush=True)
    assert metrics["NightOff-direct"]["max_delta"]<=1
    for scene in ("NightOn","DayOn"):
        direct=metrics[scene+"-direct"]["panels"]
        assert all(direct[i]["mae"]>1 and sum(direct[i]["A"])>sum(direct[i]["B"]) for i in (0,2))
        assert all(direct[i]["max"]<=1 for i in (1,3)), "metal changed"
    for scene in ("Original","MetalVariant"):
        d=metrics[scene+"-direct"]
        assert d["Arepeat_max"]<=1 and d["Brepeat_max"]<=1
        assert d["pixels_darker_gt2"]>100
        assert d["pixels_brighter_gt2"]==0

def main():
    a,b,base,out=map(lambda x:Path(x).resolve(),sys.argv[1:5])
    resume="--resume" in sys.argv[5:]
    fixtures={scene:base/"Charts"/scene for scene in ("NightOn","NightOff","DayOn")}
    fixtures.update({scene:base/"Real437-Calibrated"/scene for scene in ("Original","MetalVariant")})
    identity={"A":sha(a),"B":sha(b),"fixtures":{k:{str(p.relative_to(v)):sha(p) for p in v.rglob("*") if p.is_file()} for k,v in fixtures.items()}}
    if resume:
        assert json.loads((out/"identity.json").read_text())==identity
    else:
        out.mkdir()
        (out/"identity.json").write_text(json.dumps(identity,indent=2),encoding="utf8")
    for scene,fixture in fixtures.items():
        for stage in ("direct","final"):
            modes=(("A1",a),("B1",b),("B2",b),("A2",a)) if scene in ("NightOn","Original","MetalVariant") else (("A1",a),("B1",b))
            for mode,exe in modes:
                label=f"{mode}-{scene}-{stage}"
                if resume and ((out/(label+".png")).exists() or (out/(label+".log")).exists()):
                    verify(out,label)
                else:
                    run(exe,fixture,out,label,stage=="direct")
    evaluate(out)
if __name__=="__main__":
    main()

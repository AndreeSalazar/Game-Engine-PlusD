"""Analyze the CINE-path diagnostics from PlusD (offline, no renderer mutation)."""
import hashlib
import json
import sys
from pathlib import Path
import numpy as np
import struct
import subprocess

def decode(path,pillow_python):
    code='import sys,struct;from PIL import Image;i=Image.open(sys.argv[1]).convert("RGB");sys.stdout.buffer.write(struct.pack("<II",*i.size)+i.tobytes())'
    raw=subprocess.check_output([str(pillow_python),"-B","-c",code,str(path)],timeout=15)
    w,h=struct.unpack("<II",raw[:8]);a=np.frombuffer(raw[8:],dtype=np.uint8).reshape(h,w,3).astype(np.float32)/255.
    return np.where(a<=.04045,a/12.92,((a+.055)/1.055)**2.4)

def encode(a):
    a=np.clip(a,0,1)
    a=np.where(a<=.0031308,12.92*a,1.055*a**(1/2.4)-.055)
    return np.round(a*255).astype(np.uint8)

def shift(a,dy,dx):
    return np.roll(a,(-dy,-dx),axis=(0,1))

def filter_signal(signal,normal,depth,diffuse,valid):
    v=signal.copy();h,w=valid.shape
    y,x=np.ogrid[:h,:w]
    for step in (1,2,4):
        total=v.copy();weights=np.ones(valid.shape,dtype=np.float32)
        for dy,dx in [(-step,0),(step,0),(0,-step),(0,step),
                      (-step,-step),(-step,step),(step,-step),(step,step)]:
            inside=(y+dy>=0)&(y+dy<h)&(x+dx>=0)&(x+dx<w)
            neighbor=shift(valid,dy,dx)
            norm=(normal*shift(normal,dy,dx)).sum(axis=2)
            delta=np.abs(depth-shift(depth,dy,dx))
            material=np.max(np.abs(diffuse-shift(diffuse,dy,dx)),axis=2)
            # Hard guards preserve silhouettes and material/domain edges.
            good=valid&neighbor&inside&(norm>=.95)&(delta<=np.maximum(.035,.03*depth))&(material<=.045)
            weight=good.astype(np.float32)*(0.5 if dy and dx else .75)
            total+=shift(v,dy,dx)*weight[...,None];weights+=weight
        v=np.where(valid[...,None],total/weights[...,None],0.)
    return v

def gradients(signal,normal,depth,diffuse,valid):
    out=[]
    for axis in (0,1):
        a=[slice(None)]*2;b=[slice(None)]*2;a[axis]=slice(1,None);b[axis]=slice(None,-1)
        a=tuple(a);b=tuple(b)
        ok=valid[a]&valid[b]&((normal[a]*normal[b]).sum(axis=2)>=.95)
        ok&=np.abs(depth[a]-depth[b])<=np.maximum(.035,.03*depth[a])
        ok&=np.max(np.abs(diffuse[a]-diffuse[b]),axis=2)<=.045
        out.append(np.mean(np.abs(signal[a]-signal[b]),axis=2)[ok])
    v=np.concatenate(out)
    if not len(v):raise ValueError("no eligible neighbor pairs")
    return {"pairs":int(len(v)),"mean_abs_gradient":float(v.mean()),"p95_abs_gradient":float(np.percentile(v,95))}

def run(directory,pillow_python):
    names=["signal","normal","depth","diffuse"]
    data={n:decode(directory/(n+".png"),pillow_python) for n in names}
    if len({a.shape for a in data.values()})!=1:raise ValueError("diagnostic extent mismatch")
    normal=data["normal"]*2-1
    length=np.linalg.norm(normal,axis=2)
    valid=(np.max(data["normal"],axis=2)>0)&(np.abs(length-1)<.08)&(data["depth"][...,0]>0)
    normal/=np.maximum(length[...,None],1e-6)
    z=data["depth"][...,0]
    depth=10*z/np.maximum(1-z,1e-5)
    mapped=data["signal"]
    signal=mapped/(4*np.maximum(1-mapped,1e-5))
    signal[~valid]=0
    filtered=filter_signal(signal,normal,depth,data["diffuse"],valid)
    # verify background never receives light, and flat signal is invariant.
    assert np.all(filtered[~valid]==0)
    flat=np.ones_like(signal);flat[~valid]=0
    flat_result=filter_signal(flat,normal,depth,data["diffuse"],valid)
    assert np.max(np.abs(flat_result-flat))<1e-5
    out=filtered*4/(1+filtered*4)
    rgb=encode(out)
    code='import sys;from PIL import Image;Image.frombytes("RGB",(int(sys.argv[1]),int(sys.argv[2])),sys.stdin.buffer.read()).save(sys.argv[3])'
    subprocess.run([str(pillow_python),"-B","-c",code,str(rgb.shape[1]),str(rgb.shape[0]),str(directory/"secondary-filtered-oracle.png")],input=rgb.tobytes(),check=True,timeout=15)
    return {"pixels":int(valid.size),"valid_receivers":int(valid.sum()),"raw":gradients(signal,normal,depth,data["diffuse"],valid),
            "filtered":gradients(filtered,normal,depth,data["diffuse"],valid),
            "raw_mean":float(signal[valid].mean()),"filtered_mean":float(filtered[valid].mean()),
            "flat_invariant":True,"background_zero":True,
            "inputs":{n:hashlib.sha256((directory/(n+".png")).read_bytes()).hexdigest() for n in names},
            "output_sha256":hashlib.sha256((directory/"secondary-filtered-oracle.png").read_bytes()).hexdigest(),
            "scope":"offline oracle from 8-bit diagnostics; gradient reduction is not physically correct GI, nor native filter or FPS"}

if __name__=="__main__":
    d=Path(sys.argv[1]);r=run(d,Path(sys.argv[2]));(d/"filter-evidence.json").write_text(json.dumps(r,indent=2)+"\n",encoding="utf8");print(json.dumps(r,indent=2))

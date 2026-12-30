"""Temporal screen-space evidence for the controlled CINE room only.
Reproject fixed front wall by known camera translation; no optical flow guess.
RGB8 values include raster sampling, interpolation and tone mapping, not physical GI.
"""
import json,math,subprocess,struct,sys,hashlib
from pathlib import Path
import numpy as np

def read_rgb(p,pillow):
    code='import sys,struct;from PIL import Image;i=Image.open(sys.argv[1]).convert("RGB");sys.stdout.buffer.write(struct.pack("<II",*i.size)+i.tobytes())'
    data=subprocess.check_output([str(pillow),"-B","-c",code,str(p)],timeout=15)
    w,h=struct.unpack("<II",data[:8]);assert (w,h)==(1280,720)
    return np.frombuffer(data[8:],dtype=np.uint8).reshape(h,w,3)

def pair(a,b):
    d=np.abs(a.astype(np.int16)-b.astype(np.int16))
    return {"exact_pixels":int(np.all(d==0,axis=2).sum()),"pixels":int(d.shape[0]*d.shape[1]),"max_rgb8":int(d.max()),"mae_rgb8":float(d.mean())}

def main(out,pillow,fixture):
    capture=json.loads((out/"capture-evidence.json").read_text(encoding="utf8"))
    scene=json.loads((fixture/"Assets"/"CineRoom.scene.json").read_text(encoding="utf8"))
    camera=scene["authored_camera"];z_delta=2.6-camera["basis"][0][2]
    scale=720*.5*camera["focal"];forward_z=camera["basis"][3][2];up_z=camera["basis"][2][2]
    # Top wall ROI, away from the black blockers and all visible screen borders for <=0.24 m.
    ys=np.arange(130,245);xs=np.arange(360,900)
    depth=z_delta/(forward_z-up_z*(ys+.5-360)/scale)
    same_pairs=[(0,3),(12,15),(16,19),(12,20),(20,23),(31,35),(0,35)]+[(f,34-f) for f in range(4,11)]
    motion_pairs=[(f,f+1) for f in range(3,11)]+[(f,f+1) for f in range(23,31)]
    results={}
    for row in capture:
        mode=row["mode"];folder=out/("motion-"+mode)
        frames=[]
        for f in row["frames"]:
            p=folder/f'frame-{f["frame"]:03}.png'
            assert hashlib.sha256(p.read_bytes()).hexdigest()==f["sha256"]
            frames.append(read_rgb(p,pillow))
        def warp(i):
            offset=np.float32(row["frames"][i]["step"])*np.float32(.03)
            x=xs[None,:]-scale*offset/depth[:,None]
            lo=np.floor(x).astype(int);frac=(x-lo)[...,None]
            assert lo.min()>=0 and lo.max()+1<1280
            return frames[i][ys[:,None],lo]*(1-frac)+frames[i][ys[:,None],lo+1]*frac
        aligned={i:warp(i) for a,b in motion_pairs for i in (a,b)}
        residual=np.array([np.abs(aligned[a]-aligned[b]).mean() for a,b in motion_pairs])
        results[mode]={"same_pose_pairs":[{"a":a,"b":b,**pair(frames[a],frames[b])} for a,b in same_pairs],
             "motion_roi_mean_abs_rgb8":float(residual.mean()),"motion_roi_max_pair_mean_rgb8":float(residual.max()),
             "motion_roi_pair_means_rgb8":[float(v) for v in residual]}
    raw=results["raw"]["motion_roi_mean_abs_rgb8"];filtered=results["graphics"]["motion_roi_mean_abs_rgb8"]
    summary={"roi":[360,130,900,245],"motion_pairs":motion_pairs,"camera_path":"fixed shader time, 0.03m steps, two cuts 2.28m",
      "modes":results,"reprojection_residual_reduction_percent":100*(1-filtered/raw) if raw else None,
      "scope":"matched wall ROI proxy; bilinear horizontal reprojection, not full-frame motion or physical error"}
    (out/"temporal-metrics.json").write_text(json.dumps(summary,indent=2)+"\n",encoding="utf8")
    print(json.dumps(summary,indent=2))
if __name__=="__main__":main(*map(Path,sys.argv[1:]))

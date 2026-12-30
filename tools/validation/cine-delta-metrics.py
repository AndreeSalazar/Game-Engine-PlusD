"""1080p CINE test: matched pose, ROI motion and graphics/delta final RGB8 comparisons."""
import importlib.util,json,subprocess,struct,sys,hashlib
from pathlib import Path
import numpy as np

def read_rgb(p,pillow):
    code='import sys,struct;from PIL import Image;i=Image.open(sys.argv[1]).convert("RGB");sys.stdout.buffer.write(struct.pack("<II",*i.size)+i.tobytes())'
    data=subprocess.check_output([str(pillow),"-B","-c",code,str(p)],timeout=15)
    w,h=struct.unpack("<II",data[:8]);assert (w,h)==(1920,1080)
    return np.frombuffer(data[8:],dtype=np.uint8).reshape(h,w,3)
def pair(a,b):
    d=np.abs(a.astype(np.int16)-b.astype(np.int16))
    return {"exact":int(np.all(d==0,axis=2).sum()),"pixels":int(d.shape[0]*d.shape[1]),"max_rgb8":int(d.max()),"mae_rgb8":float(d.mean())}

def main(out,pillow,fixture):
    caps=json.loads((out/"capture-evidence.json").read_text(encoding="utf8"))
    camera=json.loads((fixture/"Assets"/"CineRoom.scene.json").read_text(encoding="utf8"))["authored_camera"]
    ys=np.arange(195,368);xs=np.arange(540,1350);scale=540*camera["focal"]
    depth=(2.6-camera["basis"][0][2])/(camera["basis"][3][2]-camera["basis"][2][2]*(ys+.5-540)/scale)
    same=[(0,3),(12,15),(16,19),(12,20),(20,23),(31,35),(0,35)]+[(f,34-f) for f in range(4,11)]
    motion=[(f,f+1) for f in range(3,11)]+[(f,f+1) for f in range(23,31)]
    results={};cross=[]
    for row in caps:
        mode=row["mode"];folder=out/("motion-"+mode)
        frames=[]
        for f in row["frames"]:
            p=folder/f'frame-{f["frame"]:03}.png'
            assert hashlib.sha256(p.read_bytes()).hexdigest()==f["sha256"]
            frames.append(read_rgb(p,pillow))
        def warp(i):
            off=np.float32(row["frames"][i]["step"])*np.float32(.03)
            x=xs[None,:]-scale*off/depth[:,None];lo=np.floor(x).astype(int);frac=(x-lo)[...,None]
            assert lo.min()>=0 and lo.max()+1<1920
            return frames[i][ys[:,None],lo]*(1-frac)+frames[i][ys[:,None],lo+1]*frac
        aligned={i:warp(i) for a,b in motion for i in (a,b)}
        residual=[float(np.abs(aligned[a]-aligned[b]).mean()) for a,b in motion]
        results[mode]={"same_pose":[{"a":a,"b":b,**pair(frames[a],frames[b])} for a,b in same],
                       "motion_roi_mean_abs_rgb8":float(np.mean(residual)),"motion_pair_rgb8":residual}
        if mode=="delta":
            for i,img in enumerate(frames):
                baseline=read_rgb(out/"motion-graphics"/f"frame-{i:03}.png",pillow)
                cross.append({"frame":i,**pair(baseline,img)})
        del frames,aligned
    raw=results["raw"]["motion_roi_mean_abs_rgb8"]
    summary={"scope":"matched wall ROI reprojection and full-frame output comparisons; not physical ground truth",
             "roi":[540,195,1350,368],"modes":results,"graphics_delta_frames":cross,
             "delta_exact_fraction":sum(x["exact"] for x in cross)/sum(x["pixels"] for x in cross),
             "delta_max_rgb8":max(x["max_rgb8"] for x in cross),
             "delta_mean_mae_rgb8":float(np.mean([x["mae_rgb8"] for x in cross])),
             "graphics_residual_reduction_percent":100*(1-results["graphics"]["motion_roi_mean_abs_rgb8"]/raw),
             "delta_residual_reduction_percent":100*(1-results["delta"]["motion_roi_mean_abs_rgb8"]/raw)}
    (out/"temporal-metrics.json").write_text(json.dumps(summary,indent=2)+"\n",encoding="utf8")
    print(json.dumps({k:v for k,v in summary.items() if k not in ("modes","graphics_delta_frames")},indent=2))
    for mode,row in results.items():print(mode,row["motion_roi_mean_abs_rgb8"],"same poses exact",sum(x["exact"]==x["pixels"] for x in row["same_pose"]),"/",len(row["same_pose"]))
if __name__=="__main__":main(*map(Path,sys.argv[1:]))

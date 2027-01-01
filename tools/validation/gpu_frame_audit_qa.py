"""Bounded fixed-scene A/B of opt-in timestamp capture; no official game changes."""
import json, os, subprocess, sys, hashlib
from pathlib import Path
from PIL import Image
import numpy as np


def run(exe, project, root, mode):
    for app in ("plusd-vulkan.exe", "PlusD.exe", "blender.exe"):
        if app.casefold() in subprocess.check_output(["tasklist","/FI",f"IMAGENAME eq {app}","/NH"],text=True,errors="replace",timeout=5).casefold():
            raise RuntimeError("active renderer; defer")
    util=int(subprocess.check_output(["nvidia-smi","--query-gpu=utilization.gpu","--format=csv,noheader,nounits"],text=True,timeout=5).splitlines()[0])
    if util>30: raise RuntimeError(f"GPU busy {util}")
    env={k:v for k,v in os.environ.items() if not k.startswith(("PLUSD_","VK_LAYER_"))}
    env.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_FRAMES="121",PLUSD_GPU_TIMINGS="1",PLUSD_GPU_POST_SLICES="1",PLUSD_VK_VALIDATION="1",PLUSD_VK_CAPTURA_PNG=str(root/(mode+".png")))
    if mode=="B":env["PLUSD_GPU_FRAME_AUDIT"]="1"
    with (root/(mode+".log")).open("xb") as log:
        result=subprocess.run([str(exe),"--project",str(project),"--resolution","1920x1080","--surface-quality","high","--world-lighting","raster","--planar-reflections","false"],env=env,stdout=log,stderr=subprocess.STDOUT,timeout=90)
    text=(root/(mode+".log")).read_text(encoding="utf8",errors="replace")
    assert result.returncode==0 and "121 frames presentados" in text,text[-2000:]
    assert not any(v in text for v in ("VUID-","SYNC-HAZARD","Validation Error")),text[-2000:]
    if mode=="A":assert "PlusD gpu_frame_" not in text
    print(mode,"121 frames; no VUID",flush=True)


def verify_means(log):
    lines=log.read_text(encoding="utf8",errors="replace").splitlines()
    def parse(prefix):
        return [dict(item.split("=",1) for item in line.split()[2:]) for line in lines if line.startswith(prefix+" ")]
    frames=parse("PlusD gpu_frame_v1")
    posts=parse("PlusD gpu_frame_post_v1")
    batches=parse("PlusD passes_ms")
    post_batches=parse("PlusD post_slices_ms")
    assert len(frames)==len(posts)==120 and len(batches)==len(post_batches)==2
    keys=("prepare","sun","spot","planar","scene_geometry","path_filter","compose","history")
    pkeys=("radiance","bloom","glass_smoke","classifier","base","overlays","upscale")
    max_error=0.
    for i in range(2):
        for rows,mean,names in ((frames,batches[i],keys),(posts,post_batches[i],pkeys)):
            for k in names:
                d=abs(sum(float(x[k]) for x in rows[i*60:(i+1)*60])/60-float(mean[k]))
                max_error=max(max_error,d)
                assert d<=0.000051,(i,k,d)
    print("30 batch means reconciled to individual query rows; max error",max_error)
    return max_error


def main():
    exe,project,root=map(lambda x:Path(x).resolve(),sys.argv[1:4]); root.mkdir()
    for m in ("A","B"):run(exe,project,root,m)
    a,b=(np.asarray(Image.open(root/(m+".png")).convert("RGB"),dtype=np.int16) for m in ("A","B"))
    d=np.abs(a-b);result={"exe_sha256":hashlib.sha256(exe.read_bytes()).hexdigest(),"rgb_max":int(d.max()),"rgb_mae":float(d.mean()),"within_one":float((d.max(axis=2)<=1).mean())}
    (root/"result.json").write_text(json.dumps(result,indent=2));print(result,flush=True)
    assert d.max()<=1
    verify_means(root/"B.log")

if __name__=="__main__":main()

"""Native Vulkan filter comparison, bounded captures, no active renderer mutation."""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import numpy as np

spec=importlib.util.spec_from_file_location("oracle",Path(__file__).with_name("cine-path-spatial-oracle.py"))
oracle=importlib.util.module_from_spec(spec)
spec.loader.exec_module(oracle)

def case(name,signal,normal,depth,diffuse,valid,folder,exe,repeat=False):
    h,w=valid.shape
    pad=np.zeros((h,w,4),np.float32)
    s=pad.copy();s[...,:3]=signal
    g=pad.copy();g[...,:3]=normal;g[...,3]=depth
    m=pad.copy();m[...,:3]=diffuse;m[...,3]=valid
    inp=folder/(name+".bin")
    with inp.open("xb") as f:
        for a in (s,g,m): f.write(a.astype("<f4").tobytes())
    ref=oracle.filter_signal(signal,normal,depth,diffuse,valid)
    def dispatch(tag):
        out=folder/(tag+".bin")
        env=os.environ.copy();env["PLUSD_VK_VALIDATION"]="1"
        env["VK_LAYER_VALIDATE_SYNC"]="1"
        proc=subprocess.run([str(exe),"--path-filter",str(w),str(h),str(inp)],
                            capture_output=True,timeout=60,env=env)
        log=proc.stderr.decode("utf8",errors="replace")
        (folder/(tag+".log")).write_text(log,encoding="utf8")
        if proc.returncode or "VUID-" in log or "Validation Error" in log:
            raise RuntimeError(log)
        with out.open("xb") as f: f.write(proc.stdout)
        data=np.frombuffer(proc.stdout,dtype="<f4").reshape(h,w,4)
        if not np.isfinite(data).all() or np.any(data[~valid]!=0):
            raise ValueError("native output invalid or background changed")
        return data,log.strip(),hashlib.sha256(out.read_bytes()).hexdigest()
    actual,log,sha=dispatch(name+"-gpu")
    err=np.abs(actual[...,:3]-ref)
    metrics={"shape":[w,h],"max_abs_diff":float(err.max()),"mean_abs_diff":float(err.mean()),
             "p99_abs_diff":float(np.percentile(err,99)),"native_background_zero":True,
             "output_sha256":sha,"log":log}
    assert metrics["max_abs_diff"]<0.00002,metrics
    if repeat:
        second,second_log,second_sha=dispatch(name+"-repeat")
        assert np.array_equal(actual,second)
        metrics.update(aa_exact=True,repeat_log=second_log,repeat_sha256=second_sha)
    return metrics,actual

def main(guides,folder,exe,pillow):
    folder.mkdir()
    h,w=9,13
    valid=np.ones((h,w),bool);valid[:,6]=False
    normal=np.zeros((h,w,3),np.float32);normal[...,2]=1
    depth=np.ones((h,w),np.float32)
    diffuse=np.zeros_like(normal);diffuse[:,:6]=.3;diffuse[:,7:]=.6
    signal=np.zeros_like(normal);signal[:,:6]=.2;signal[:,7:]=.8
    synthetic,raw=case("edge",signal,normal,depth,diffuse,valid,folder,exe)
    assert np.max(np.abs(raw[...,:3]-signal))<1e-6
    d={n:oracle.decode(guides/(n+".png"),pillow) for n in ("signal","normal","depth","diffuse")}
    normal=d["normal"]*2-1;length=np.linalg.norm(normal,axis=2)
    valid=(np.max(d["normal"],axis=2)>0)&(np.abs(length-1)<.08)&(d["depth"][...,0]>0)
    normal/=np.maximum(length[...,None],1e-6)
    z=d["depth"][...,0];depth=10*z/np.maximum(1-z,1e-5)
    signal=d["signal"]/(4*np.maximum(1-d["signal"],1e-5));signal[~valid]=0
    actual,raw=case("cine",signal,normal,depth,d["diffuse"],valid,folder,exe,True)
    actual["raw_gradient"]=oracle.gradients(signal,normal,depth,d["diffuse"],valid)
    actual["gpu_gradient"]=oracle.gradients(raw[...,:3],normal,depth,d["diffuse"],valid)
    actual["mean_signal"]=float(raw[...,:3][valid].mean())
    actual["logical_buffer_bytes"]=int(signal.shape[0]*signal.shape[1]*64)
    out=raw[...,:3]*4/(1+raw[...,:3]*4)
    rgb=oracle.encode(out);h,w=valid.shape
    code='import sys;from PIL import Image;Image.frombytes("RGB",(int(sys.argv[1]),int(sys.argv[2])),sys.stdin.buffer.read()).save(sys.argv[3])'
    subprocess.run([str(pillow),"-B","-c",code,str(w),str(h),str(folder/"cine-native.png")],input=rgb.tobytes(),check=True,timeout=15)
    result={"synthetic":synthetic,"actual":actual,"scope":"isolated compute on real captured guides, not live render composition or FPS"}
    (folder/"evidence.json").write_text(json.dumps(result,indent=2)+"\n",encoding="utf8")
    print(json.dumps(result,indent=2))

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))

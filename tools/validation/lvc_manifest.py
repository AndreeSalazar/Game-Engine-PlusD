"""Exercise authored ASH2 LVC manifests through plusd-vulkan, no window.
Original nested prism reference from lvc_reference; all paths under test output.
"""
import copy
import json
import pathlib
import struct
import subprocess
import sys
from lvc_reference import mesh

def ash2(path,n):
    record=mesh(path,n)
    raw=path.read_bytes()
    _,nv,ni=struct.unpack_from("<4sII",raw)
    data=bytearray(struct.pack("<4sII",b"ASH2",nv,ni))
    for i in range(nv):
        data+=raw[12+i*36:12+(i+1)*36]+struct.pack("<3f",.5,.1,.04)
    data+=raw[12+nv*36:]
    path.write_bytes(data)
    record["bytes"]=len(data)
    return record

def main():
    exe=pathlib.Path(sys.argv[1]).resolve()
    out=pathlib.Path(sys.argv[2]).resolve()
    a=out/"Assets"; a.mkdir(parents=True,exist_ok=False)
    p=out/"ProjectSettings";p.mkdir()
    (p/"Project.json").write_text(json.dumps({"format_version":1,"name":"LVC V2 Original",
        "start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
    files=[a/f"{s}.ashmesh" for s in ("low","medium","high")]
    info=[ash2(f,n) for f,n in zip(files,(8,32,128))]
    scene=a/"Sector.scene.json"
    layer={"file":"high.ashmesh","material":438,"bounds":[-15,-15,15,15],
        "lvc":{"version":1,"low":{"file":"low.ashmesh","error_m":info[0]["error_bound_m"]},
        "medium":{"file":"medium.ashmesh","error_m":info[1]["error_bound_m"]},
        "bounds3":[[-15,0,-15],[15,30,15]]}}
    def write(l):scene.write_text(json.dumps({"layers":[l]}))
    def run(flag,ok=True):
        result=subprocess.run([str(exe),flag,str(out)],capture_output=True,text=True,encoding="utf8",errors="replace",timeout=30)
        assert (result.returncode==0)==ok,result.stderr
        return (json.loads(result.stdout),result.stderr) if ok else result.stderr
    write(layer)
    r,log=run("--validate-lvc")
    v=r["lvc_chains"][0]
    assert [x["triangles"] for x in v["validation"]["decoded"]]==[32,128,512]
    assert len([x for x in log.splitlines() if "PlusD loading request" in x])==3
    assert v["validation"]["peak_staging_bytes"]<=64*1024*1024
    assert not r["runtime_streaming"] and not v["validation"]["gpu_upload"]
    plain,_=run("--plan-assets"); costs,_=run("--plan-asset-costs")
    assert all(plain[k]==costs[k] for k in plain if k!="schema")
    nodes={n["id"]:n for n in r["nodes"]};assert [nodes[x["node"]]["demand"] for x in v["variants"]]==["Deferred","Deferred","Near"]
    tests={}
    def bad(name,l,flag="--validate-lvc"):
        write(l);tests[name]=run(flag,False).strip()
    c=copy.deepcopy(layer);c["lvc"]["low"]["file"]="high.ashmesh";bad("duplicate",c)
    c=copy.deepcopy(layer);c["lvc"]["low"]["file"]="../ProjectSettings/Project.json";bad("outside",c)
    c=copy.deepcopy(layer);c["lvc"]["low"]["error_m"]=0.;bad("inverted_error",c)
    c=copy.deepcopy(layer);c["material"]=437;bad("atlas_not_supported",c)
    c=copy.deepcopy(layer);c["lvc"]["bounds3"][0][0]=-16;bad("inconsistent_bounds",c)
    write(layer)
    low=files[0];good=low.read_bytes()
    for name,offset,value in [("nan_vertex",12,struct.pack("<f",float("nan"))),("out_of_bounds",12,struct.pack("<f",1000)),("invalid_index",len(good)-4,struct.pack("<I",0xffffffff)),("invalid_material",12+36,struct.pack("<f",2.0))]:
        raw=bytearray(good);raw[offset:offset+4]=value;low.write_bytes(raw)
        tests[name]=run("--validate-lvc",False).strip()
        low.write_bytes(good)
    legacy=copy.deepcopy(layer);del legacy["lvc"];write(legacy)
    old,_=run("--plan-asset-costs");assert "lvc_chains" not in old and len(old["nodes"])==3
    write(layer)
    (out/"result.json").write_text(json.dumps({"report":r,"logs":log,"negative":tests,"legacy_nodes":len(old["nodes"])},indent=2))
    print(json.dumps({"decoded":v["validation"],"requests":3,"negative":list(tests),"legacy_nodes":len(old["nodes"])},indent=2))
if __name__=="__main__":main()

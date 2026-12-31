"""Physical test of independent ambient pose cadences. All art is synthetic."""
import json,math,os,pathlib,re,struct,subprocess,sys
def main():
    root,exe,out=(pathlib.Path(x).resolve() for x in sys.argv[1:4])
    out.mkdir(exist_ok=False);pr=out/"QA-LVC-Kilo";a=pr/"Assets";a.mkdir(parents=True);(pr/"ProjectSettings").mkdir()
    layers=[]
    for id,(x,z,w,h,col) in enumerate(((-2.7,-8,1,1,(.8,.3,.2)),(1,-35,6,6,(.2,.75,.5)),(7,-75,1.5,1.5,(.2,.4,.9)))):
        nv=120*4;ni=120*6
        raw=bytearray(struct.pack("<4sII",b"ASH2",nv,ni))
        for f in range(120):
            dx=f*.003
            for u,v in ((-w/2,0),(w/2,0),(w/2,h),(-w/2,h)):
                raw.extend(struct.pack("<12f",x+u+dx,0.15+v,z,0,0,1,*col,.5,.1,.04))
        for f in range(120):
            raw.extend(struct.pack("<6I",*(4*f+i for i in (0,1,2,0,2,3))))
        file=a/f"region{id}.ashmesh";file.write_bytes(raw)
        bounds=[[x-w/2-.01,0.14,z-.01],[x+w/2+.37,h+.16,z+.01]]
        layers.append({"file":file.name,"material":438,"bounds":[bounds[0][0],bounds[0][2],bounds[1][0],bounds[1][2]],
          "ambient":{"frames":120,"indices_per_frame":6,"fps":24,"ping_pong":True,"radius":112,
            "temporal":{"bounds3":bounds,"max_step_m":0.0031}}})
    scene={"origin":[0,0],"step":[32,32],"shape":[65,65],"heights":[0]*4225,"water":[-30,-30,-25,-25,-2],
       "props":{"source":"placeholder","vertices":[[0,0,0,0,1,0,.5,.5,.5],[1,0,0,0,1,0,.5,.5,.5],[0,0,1,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]},
       "layers":layers,"authored_camera":{"basis":[[0,1.7,0],[1,0,0],[0,1,0],[0,0,-1]],"focal":1,"near":.1,"far":500}}
    (a/"Sector.scene.json").write_text(json.dumps(scene))
    (pr/"ProjectSettings/Project.json").write_text(json.dumps({"format_version":1,"name":"QA-LVC-Kilo","start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
    results=[]
    for tag,adaptive in (("native",False),("adaptive",True)):
        d=out/tag;d.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
        env.update(PLUSD_LVC="1",PLUSD_STREAM_ASYNC="1",PLUSD_VK_FRAMES="320",PLUSD_LVC_QA="1",PLUSD_VK_ENTRADA_FIJA="1",
            PLUSD_VK_VALIDATION="1",PLUSD_MAX_FPS="60",PLUSD_LVC_QA_OUTPUT=str(d),PLUSD_TEMPORAL_LOD_QA="1",PLUSD_TEMPORAL_LOD_TRACE="1")
        if adaptive:env["PLUSD_TEMPORAL_LOD"]="1"
        with (d/"run.log").open("wb") as f:
            subprocess.run([str(exe),"--project",str(pr),"--resolution","1280x720","--surface-quality","standard"],
                cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=120)
        log=(d/"run.log").read_text(encoding="utf8",errors="replace")
        assert "320 frames presentados" in log and not re.search(r"Validation Error|VUID-.*ERROR",log)
        mode={i:[] for i in range(3)};phases=[];counts=[0,0,0]
        for line in log.splitlines():
            m=re.search(r"LVC_TEMPORAL id=(\d+) stride=(\d+) clock=([\d.]+)",line)
            if m:mode[int(m[1])].append([int(m[2]),float(m[3])])
            m=re.search(r"LVC_TEMPORAL_SAMPLE id=(\d+) first=(\d+) clock=([\d.]+)",line)
            if m:counts[int(m[1])]+=1
            if "LVC_TEMPORAL_QA frame=" in line:phases.append(counts);counts=[0,0,0]
        assert len(phases)==4 and all(mode.values()),(phases,mode)
        results.append({"tag":tag,"phases":phases,"modes":mode})
    native,adaptive=results
    assert all(x[0]==1 for a in native["modes"].values() for x in a)
    assert adaptive["modes"][0][0][0]==1 and any(x[0]==2 for x in adaptive["modes"][1]) and any(x[0]==4 for x in adaptive["modes"][2]),adaptive
    assert adaptive["modes"][2][-1][0]==1,adaptive
    assert adaptive["phases"][0][2] < native["phases"][0][2] and adaptive["phases"][2][2] < native["phases"][2][2],results
    (out/"result.json").write_text(json.dumps(results,indent=2))
    print(json.dumps(results))
if __name__=="__main__":main()

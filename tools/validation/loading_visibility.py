import os,sys,subprocess,shutil,json
from pathlib import Path
from PIL import Image,ImageChops
root=Path(sys.argv[1]); exe=Path(sys.argv[2]); source=Path(sys.argv[3]); out=Path(sys.argv[4])
out.mkdir(exist_ok=False)
fixture=out/"QA-Loading-Corridor";shutil.copytree(source,fixture)
scene=fixture/"Assets/Sector.scene.json"; j=json.loads(scene.read_text())
j["daylight"]["weather"]="clear";j["daylight"]["cloud_cover"]=0
j["water"]=[90,90,91,91,-9]
scene.write_text(json.dumps(j))
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",
PLUSD_LOADING_REPLAY="1",PLUSD_LOADING_AUDIT="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_WORKERS="2")
results=[]
for frame in (140,360):
    paths={}
    for mode in ("A","B","A2"):
        env=base.copy();env["PLUSD_VK_FRAMES"]=str(frame)
        if mode=="B":env["PLUSD_LOADING_GPU_STAGE"]="1"
        path=out/f"{frame}-{mode}.png";paths[mode]=path;env["PLUSD_VK_CAPTURA_PNG"]=str(path)
        with (out/f"{frame}-{mode}.log").open("wb") as log:
            subprocess.run([str(exe),"--project",str(fixture),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT,check=True,timeout=90)
    ims={k:Image.open(p).convert("RGB") for k,p in paths.items()}
    for mode in ("B","A2"):
        diff=ImageChops.difference(ims["A"],ims[mode]);row={"frame":frame,"mode":mode,"max_rgb":diff.getextrema(),"same":diff.getbbox() is None}
        results.append(row);print(row,flush=True)
    b=(out/f"{frame}-B.log").read_text(encoding="utf8",errors="replace")
    print("B stage/activate",b.count("C07_GPU_STAGE id="),b.count("C07_GPU_ACTIVATE id="),flush=True)
    (out/"comparison.json").write_text(json.dumps(results,indent=2))
assert all(max(x[1] for x in r["max_rgb"])<=1 for r in results), "clear-scene A/A and A/B tolerance: one RGB8 level"